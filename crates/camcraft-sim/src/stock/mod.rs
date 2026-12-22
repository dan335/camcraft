//! Material removal simulation: the stock model and the gouge oracle.
//!
//! These are deliberately the same code. Simulating a toolpath *is* how stock is
//! updated, so rest machining is not a feature — it is what happens when operation
//! two runs after operation one. And because the simulator already knows where the
//! material went, it can answer the questions no geometric check can:
//!
//! - did the tool end up **below the part**, and by how much
//! - did a **rapid touch material**, a defect CAM programs have shipped with
//!
//! Simulating the emitted program and comparing the result with the part is the
//! primary regression test for the whole system: it finds real defects without
//! anyone reading G-code.
//!
//! # Removal is an erosion, the dual of the cutter-location dilation
//!
//! A tool tip at `(x, y, z)` occupies, at radial distance `d` from its axis, every
//! height at or above `z + h(d)`. So removing it from the stock field is
//!
//! ```text
//! Zstock(px, py) <- min( Zstock(px, py), z + h(d) )
//! ```
//!
//! over the tool footprint — exactly the mirror of how the CL surface is built.
//!
//! # What lies beneath the top
//!
//! The height field is the top of each column. A stock may also hold what lies
//! beneath it ([`Under`]): a bottom above the floor, where an earlier setup cut
//! from underneath, and voids, where one cut from a side. A cutter from above
//! takes material only from the top of a column, so a cut never changes what
//! lies beneath; it is shared by every copy of the stock. A cut whose depth is
//! in a void leaves the top at the highest material under it, or at the floor,
//! so the field is always the real top, and what a cut is said to take, how
//! deep it went and the volume count material, not voids. A stock with nothing
//! beneath (`None`), every stock nothing has carried, is solid from its tops
//! down to the floor and swept by the same loop as always.
//!
//! A later setup's start is carried from what earlier setups removed
//! ([`Stock::carried`]), on a grid laid on the earlier one's wherever it can
//! be ([`lined_up`], [`Stock::from_boxes_on`]); no run builds one yet
//! (decision 0079).
//!
//! # Why this crate defines its own traits
//!
//! `camcraft-core` depends on this crate, not the other way round, so nothing here
//! can name `Toolpath` or `ToolProfile` without creating a cycle. [`SweptTool`] and
//! [`SimMove`] are the minimum the simulator actually needs — a footprint, a profile
//! and whether a move is allowed to touch material — and core implements them for
//! its own types. The restriction is useful rather than merely tolerated: it keeps
//! the simulator a geometry service that cannot quietly grow CAM opinions.

mod carry;
mod guard;
mod openings;
mod packed;
mod part;
mod pieces;
mod stands;
mod sweep;
mod under;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;

use camcraft_geom::arc::Arc;
use camcraft_geom::heightmap::{HeightMap, HeightMapError, cell_index, narrow};
use glam::{DVec2, DVec3};
use rayon::prelude::*;

pub use carry::{Removed, Turn, lined_up};
pub use guard::{Collision, Guard};
pub use openings::Openings;
pub use packed::PackedStock;
pub use part::PartSurface;
pub use pieces::Pieces;
pub use under::{Under, UnderBuilder};

/// The minimum a simulator needs to know about a cutter.
pub trait SweptTool: Sync {
    /// Largest radius anywhere on the cutting portion.
    fn max_radius(&self) -> f64;

    /// Height of the tool surface at radial distance `d` above the tip, or `None`
    /// beyond the tool.
    fn height_at(&self, d: f64) -> Option<f64>;
}

/// What one move of a sweep did to the material.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveCut {
    /// How far into the material it cut, at most, in millimetres: nothing
    /// where it met none.
    pub deepest: f64,
    /// How much material it took, in cubic millimetres: each cell it lowered,
    /// by how far, times a cell's area. A sweep's moves together take what
    /// the material's volume ([`Stock::volume`]) falls by, but for rounding.
    pub removed: f64,
}

/// What watches a sweep move by move ([`Stock::sweep_watched`]): shown the
/// material before each move it looks at cuts, and told what every move cut,
/// in order. It only looks: what it is shown it cannot change.
pub trait Watcher {
    /// Whether it looks at the material before move `i` cuts. Where it does not,
    /// [`Watcher::before`] is not called for the move, and the moves before it
    /// may cut together, sooner told of: a sweep nothing looks at is made on
    /// several threads.
    fn looks(&self, _i: usize) -> bool {
        true
    }

    /// Move `i` is about to cut `stock`, as it stands.
    fn before(&mut self, stock: &Stock, i: usize);
    /// Move `i` has cut, as `cut` says.
    fn cut(&mut self, i: usize, cut: MoveCut);
}

/// Watches nothing: a sweep as [`Stock::sweep`] makes it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unwatched;

impl Watcher for Unwatched {
    fn looks(&self, _: usize) -> bool {
        false
    }

    fn before(&mut self, _: &Stock, _: usize) {}

    fn cut(&mut self, _: usize, _: MoveCut) {}
}

/// Whether a move is permitted to be in material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveClass {
    /// Cutting, plunging, ramping or leading. May remove material.
    MayCut,
    /// A traverse at full speed. Must never touch material; if it does, that is a
    /// defect worth stopping for.
    Rapid,
}

/// One move, reduced to what the simulator needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimMove {
    /// Where the tool tip ends up.
    pub to: DVec3,
    /// Whether it may be in material.
    pub class: MoveClass,
    /// The arc it follows there from where the move before it ended, or `None`
    /// for a straight move.
    pub arc: Option<Arc>,
}

impl SimMove {
    /// The first `t` of it, from `from`, as a move of its own.
    pub fn part(&self, from: DVec3, t: f64) -> Self {
        match self.arc {
            None => Self {
                to: from.lerp(self.to, t),
                ..*self
            },
            Some(a) => {
                let (first, to, _) = a.split(from, self.to, t);
                Self {
                    to,
                    arc: Some(first),
                    ..*self
                }
            }
        }
    }

    /// Points along it within `tolerance` of it, from `from`, the start left out
    /// and its end last.
    pub fn chords(&self, from: DVec3, tolerance: f64) -> Vec<DVec3> {
        match self.arc {
            None => vec![self.to],
            Some(a) => a.chords(from, self.to, tolerance),
        }
    }
}

/// A block of material: the top of each column, as a height field, and what
/// lies beneath it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stock {
    /// The top of each column: always the highest material in it, or the
    /// floor where it holds none.
    field: HeightMap,
    /// The floor, as the field holds a height ([`held_floor`]): a column
    /// with nothing in it, its top at the floor, holds exactly that, and so
    /// holds nothing.
    floor: f64,
    /// What lies beneath the tops, shared by every copy and never changed by
    /// a cut; `None` is solid from each top down to the floor, as every stock
    /// not carried from an earlier setup is.
    under: Option<std::sync::Arc<Under>>,
}

/// Stock that could not be created.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StockError {
    /// The grid was unusable.
    #[error("cannot build the stock grid: {0}")]
    Grid(#[from] HeightMapError),
    /// There were no blocks to make stock from.
    #[error("there is no stock")]
    NoBlocks,
    /// The block had no height.
    #[error("stock top {top} is not above its floor {floor}")]
    Inverted {
        /// Requested top.
        top: f64,
        /// Requested floor.
        floor: f64,
    },
    /// The grid given starts past the blocks it was to cover.
    #[error("the stock grid starts past its blocks")]
    Uncovered,
    /// A turn from one setup's frame into another's was not a turn: an axis
    /// twice, or a mirror.
    #[error("a setup's turn into the next is not a turn")]
    NotATurn,
    /// What lies beneath a carried stock holds more void ends than are
    /// counted.
    #[error("the carried stock holds more voids than can be counted")]
    TooManyVoids,
}

/// What simulating a path did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SimReport {
    /// Approximate volume removed, in cubic millimetres.
    pub removed_mm3: f64,
    /// Rapid moves that passed through material.
    ///
    /// Any non-zero value is a defect: a rapid is a full-speed traverse and is not
    /// supposed to be cutting anything.
    pub rapid_contacts: u64,
    /// Deepest a rapid went into material, in millimetres.
    pub deepest_rapid_contact_mm: f64,
}

impl SimReport {
    /// Whether anything here should stop a program being run.
    pub fn is_clean(&self) -> bool {
        self.rapid_contacts == 0
    }
}

/// A rectangle of stock cells, inclusive on every side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRect {
    /// First column.
    pub x0: u32,
    /// First row.
    pub y0: u32,
    /// Last column.
    pub x1: u32,
    /// Last row.
    pub y1: u32,
}

impl CellRect {
    /// The one cell `(ix, iy)`.
    pub fn cell(ix: u32, iy: u32) -> Self {
        Self {
            x0: ix,
            y0: iy,
            x1: ix,
            y1: iy,
        }
    }

    /// Every cell of a grid `nx` columns across and `ny` rows down.
    pub fn all(nx: u32, ny: u32) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: nx.saturating_sub(1),
            y1: ny.saturating_sub(1),
        }
    }

    /// The smallest rectangle holding both.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    /// Either, or the rectangle holding both.
    pub fn join(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        }
    }

    /// Columns across.
    pub fn width(&self) -> u32 {
        self.x1 - self.x0 + 1
    }

    /// Rows down.
    pub fn height(&self) -> u32 {
        self.y1 - self.y0 + 1
    }

    /// How many cells it holds.
    pub fn cells(&self) -> u64 {
        u64::from(self.width()) * u64::from(self.height())
    }

    /// Whether `(ix, iy)` is inside.
    pub fn contains(&self, ix: u32, iy: u32) -> bool {
        (self.x0..=self.x1).contains(&ix) && (self.y0..=self.y1).contains(&iy)
    }
}

/// What a sweep did, short of the volume it removed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Swept {
    /// Rapid moves that passed through material.
    pub rapid_contacts: u64,
    /// Deepest a rapid went into material, in millimetres.
    pub deepest_rapid_contact_mm: f64,
    /// The cells it lowered, or `None` when it removed nothing.
    pub touched: Option<CellRect>,
}

/// How the simulated result compares with the part.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VerifyReport {
    /// Columns compared.
    pub compared: u64,
    /// Columns where the simulated surface is below the part.
    pub gouged: u64,
    /// Deepest such excursion, in millimetres.
    pub deepest_gouge_mm: f64,
    /// Columns where material remains well above the part: beside a wall,
    /// above the highest the part comes within the reach across
    /// ([`PartSurface::lookup`]).
    pub leftover: u64,
    /// Most material left anywhere, in millimetres, measured as `leftover` is.
    pub tallest_leftover_mm: f64,
}

/// One place where material is left well above the part ([`Stock::leftover_places`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeftoverPlace {
    /// How much of the part it covers, seen from above, in square millimetres.
    pub area_mm2: f64,
    /// The least X and Y of the columns in it.
    pub lo: DVec2,
    /// The greatest.
    pub hi: DVec2,
    /// The most material left on it above the part, in millimetres.
    pub tallest_mm: f64,
}

impl VerifyReport {
    /// Whether the result is within tolerance of the part.
    ///
    /// Leftover does not count: an unfinished region is a planning question, while a
    /// gouge is a ruined part.
    pub fn is_clean(&self) -> bool {
        self.gouged == 0
    }
}

/// How a column of material compares with the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Below the part by more than the budget: a ruined part.
    Gouge,
    /// On the part, within the budget and the leftover limit.
    OnPart,
    /// Further above the part than the leftover limit: where the cutter did not
    /// reach, or has not yet.
    Leftover,
    /// Material the part does not cover.
    OffPart,
}

/// Classify a column of material `stock` high against the part there, as
/// [`PartSurface::lookup`] gives it: `(the height leftover is measured above,
/// how far the material is below it)`, or `None` where there is no part. Below
/// by more than `budget` is a gouge; otherwise more than `leftover_limit` above
/// is leftover.
///
/// The rule [`Stock::verify`] counts by, so whatever shows material by it agrees
/// with the verdict cell for cell.
pub fn classify(stock: f64, part: Option<(f64, f64)>, budget: f64, leftover_limit: f64) -> Class {
    let Some((part, under)) = part else {
        return Class::OffPart;
    };
    if under > budget {
        Class::Gouge
    } else if stock - part > leftover_limit {
        Class::Leftover
    } else {
        Class::OnPart
    }
}

/// Where the colour of material left over is at its strongest, in
/// millimetres above the part ([`leftover_shade`]).
pub const LEFTOVER_SATURATES: f64 = 5.0;

/// How far into the colour of material left over a column `above`
/// millimetres over the part is drawn: 0 just over `leftover_limit`, the
/// run's, where [`classify`] begins to call it left over, rising to 1 at
/// [`LEFTOVER_SATURATES`] or more. The one ramp the app and the command
/// line's picture both colour by.
pub fn leftover_shade(above: f64, leftover_limit: f64) -> f64 {
    ((above - leftover_limit) / (LEFTOVER_SATURATES - leftover_limit)).clamp(0.0, 1.0)
}

/// The cells along one axis a block from `lo` to `hi` is laid on, on a grid
/// whose first cell is at `o`, `pitch` apart, `n` of them: from the one at or
/// below its low edge to the one at or beyond its high edge, so that a lone
/// block covers the whole grid, as [`Stock::block`].
pub(crate) fn laid_span(lo: f64, hi: f64, o: f64, pitch: f64, n: u32) -> (u32, u32) {
    (
        cell_index(((lo - o) / pitch + 1.0e-9).floor(), n),
        cell_index(((hi - o) / pitch - 1.0e-9).ceil(), n),
    )
}

/// Cells added up as one part of a volume: fixed, so the parts, and the order
/// they are added in, do not depend on how many threads there are.
const VOLUME_CELLS: usize = 1 << 14;

/// `floor` as a column's top holds it: the field keeps each height in single
/// precision, so a top set to the floor reads back as this, and a floor
/// kept any finer would see a sliver of material, up to a few ten-millionths
/// of a millimetre, in every column with none: between separate blocks,
/// and wherever a cut went down to the floor.
fn held_floor(floor: f64) -> f64 {
    f64::from(narrow(floor))
}

impl Stock {
    /// A rectangular block covering `[min, max]`, its top at `top`.
    pub fn block(
        min: DVec2,
        max: DVec2,
        top: f64,
        floor: f64,
        pitch: f64,
    ) -> Result<Self, StockError> {
        if top <= floor || !top.is_finite() || !floor.is_finite() {
            return Err(StockError::Inverted { top, floor });
        }
        Ok(Self {
            field: HeightMap::covering(min, max, pitch, top)?,
            floor: held_floor(floor),
            under: None,
        })
    }

    /// Several rectangular blocks as one stock, each `(min, max, top)`.
    ///
    /// The field covers all of them. A cell takes the highest top of the blocks
    /// over it, and a cell no block covers holds `floor`: no material. One block is
    /// exactly [`Stock::block`]. Blocks stacked at the same XY cannot be told apart,
    /// since the field holds one height per column.
    pub fn from_boxes(
        boxes: &[(DVec2, DVec2, f64)],
        floor: f64,
        pitch: f64,
    ) -> Result<Self, StockError> {
        let (min, max) = Self::extent(boxes, floor)?;
        let field = HeightMap::covering(min, max, pitch, floor)?;
        Ok(Self::laid(boxes, floor, field))
    }

    /// The blocks as [`Stock::from_boxes`] makes them, on a grid whose cell
    /// `(0, 0)` is at `origin`, at or before every block's least X and Y, and
    /// whose cells are `pitch` apart: for a setup whose grid is laid on an
    /// earlier one's ([`lined_up`]). It reaches from `origin` to the first
    /// cell at or past the blocks' greatest X and Y.
    pub fn from_boxes_on(
        boxes: &[(DVec2, DVec2, f64)],
        floor: f64,
        origin: DVec2,
        pitch: f64,
    ) -> Result<Self, StockError> {
        let (min, max) = Self::extent(boxes, floor)?;
        if !pitch.is_finite() || pitch <= 0.0 {
            return Err(HeightMapError::BadPitch(pitch).into());
        }
        if !origin.is_finite() {
            return Err(HeightMapError::BadOrigin(origin).into());
        }
        // A rounding's worth past the blocks' start is on it.
        if (origin - min).max_element() > 1.0e-9 * pitch {
            return Err(StockError::Uncovered);
        }
        let (nx, ny) = HeightMap::covering_size(origin, max, pitch);
        let field = HeightMap::filled(origin, pitch, nx, ny, floor)?;
        Ok(Self::laid(boxes, floor, field))
    }

    /// The least and greatest X and Y of `boxes`, each checked to stand on
    /// `floor`.
    fn extent(boxes: &[(DVec2, DVec2, f64)], floor: f64) -> Result<(DVec2, DVec2), StockError> {
        let Some(&(min0, max0, _)) = boxes.first() else {
            return Err(StockError::NoBlocks);
        };
        let (mut min, mut max) = (min0, max0);
        for &(lo, hi, top) in boxes {
            if top <= floor || !top.is_finite() || !floor.is_finite() {
                return Err(StockError::Inverted { top, floor });
            }
            min = min.min(lo);
            max = max.max(hi);
        }
        Ok((min, max))
    }

    /// `boxes` laid on `field`, every cell of which holds `floor`.
    fn laid(boxes: &[(DVec2, DVec2, f64)], floor: f64, mut field: HeightMap) -> Self {
        let pitch = field.pitch();
        let (nx, ny, origin) = (field.nx(), field.ny(), field.origin());
        let span = |lo: f64, hi: f64, o: f64, n: u32| laid_span(lo, hi, o, pitch, n);
        for &(lo, hi, top) in boxes {
            let (x0, x1) = span(lo.x, hi.x, origin.x, nx);
            let (y0, y1) = span(lo.y, hi.y, origin.y, ny);
            for iy in y0..=y1 {
                for ix in x0..=x1 {
                    if field.get(ix, iy).is_none_or(|h| h < top) {
                        field.set(ix, iy, top);
                    }
                }
            }
        }
        Self {
            field,
            floor: held_floor(floor),
            under: None,
        }
    }

    /// The top of the material, one height a column.
    pub fn top(&self) -> &HeightMap {
        &self.field
    }

    /// The bottom of the block.
    pub fn floor(&self) -> f64 {
        self.floor
    }

    /// What lies beneath the tops, or `None` when every column is solid from
    /// its top down to the floor.
    pub fn under(&self) -> Option<&Under> {
        self.under.as_deref()
    }

    /// What lies beneath the tops as it is shared: one for every stock a run
    /// cuts from the same start, its keyframes and its playback's
    /// ([`Arc::ptr_eq`](std::sync::Arc::ptr_eq) tells them so), or `None`
    /// when every column is solid from its top down to the floor.
    pub fn under_shared(&self) -> Option<&std::sync::Arc<Under>> {
        self.under.as_ref()
    }

    /// The material of column `(ix, iy)`, each piece as `(bottom, top)`,
    /// rising: none off the grid, or where the column holds none.
    pub fn intervals(&self, ix: u32, iy: u32) -> impl Iterator<Item = (f64, f64)> {
        let top = self.field.get(ix, iy);
        let (solid, beneath) = match (&self.under, top) {
            (_, None) => (None, None),
            (None, Some(t)) => ((t > self.floor).then_some((self.floor, t)), None),
            (Some(under), Some(t)) => (None, Some(under.material(ix, iy, narrow(t)))),
        };
        solid.into_iter().chain(
            beneath
                .into_iter()
                .flatten()
                .map(|(a, b)| (f64::from(a), f64::from(b))),
        )
    }

    /// How much material stands in column `(ix, iy)` between the heights
    /// `lo` and `hi`, in millimetres.
    pub fn standing(&self, ix: u32, iy: u32, lo: f64, hi: f64) -> f64 {
        self.intervals(ix, iy)
            .map(|(a, b)| (b.min(hi) - a.max(lo)).max(0.0))
            .sum()
    }

    /// How much material stands in column `(ix, iy)` above the height `z`,
    /// in millimetres: `None` off the grid or where the column is unset.
    /// With nothing beneath it is the top less `z`, none where the top is no
    /// higher, as every reader worked it out before anything lay beneath;
    /// where something does, only the material, not the voids or what is
    /// under a raised bottom.
    pub fn above(&self, ix: u32, iy: u32, z: f64) -> Option<f64> {
        let top = self.field.get(ix, iy)?;
        Some(match self.under {
            None => (top - z).max(0.0),
            Some(_) => self.standing(ix, iy, z, f64::INFINITY),
        })
    }

    /// The tops of the columns in which some material stands from `lo` up to
    /// `hi`, `lo` included and `hi` not, every other column unset: where a
    /// level at `lo`, cutting what stands up to `hi`, has material to cut.
    /// With nothing beneath, every column whose top is at or above `lo` and
    /// whose floor is under `hi`.
    pub fn tops_within(&self, lo: f64, hi: f64) -> HeightMap {
        let mut out = self.field.clone();
        let nx = self.field.nx() as usize;
        out.data_mut()
            .par_chunks_mut(nx.max(1))
            .zip(0..self.field.ny())
            .for_each(|(row, iy)| {
                for (cell, ix) in row.iter_mut().zip(0_u32..) {
                    let stands = self.intervals(ix, iy).any(|(a, b)| b >= lo && a < hi);
                    if !stands {
                        *cell = f32::NAN;
                    }
                }
            });
        out
    }

    /// Whether there is material in column `(ix, iy)` at height `z`, its
    /// bottom and top included.
    pub fn stands_at(&self, ix: u32, iy: u32, z: f64) -> bool {
        self.intervals(ix, iy).any(|(a, b)| a <= z && z <= b)
    }

    /// Whether there is material at `p`, in the column nearest it: none off
    /// the grid, more than half a cell past its last column.
    pub fn has_material(&self, p: DVec3) -> bool {
        let f = &self.field;
        let at = |v: f64, o: f64, n: u32| {
            let i = ((v - o) / f.pitch()).round();
            (i >= 0.0 && i < f64::from(n)).then(|| cell_index(i, n))
        };
        match (at(p.x, f.origin().x, f.nx()), at(p.y, f.origin().y, f.ny())) {
            (Some(ix), Some(iy)) => self.stands_at(ix, iy, p.z),
            _ => false,
        }
    }

    /// Height of material at a column, or `None` outside the block.
    pub fn height_at(&self, x: f64, y: f64) -> Option<f64> {
        self.field.sample(x, y)
    }

    /// The heights of the cells in `rect`, row by row, exactly as stored.
    pub fn read_cells(&self, rect: CellRect) -> Vec<f32> {
        let nx = self.field.nx() as usize;
        let data = self.field.data();
        let mut out = Vec::with_capacity(rect.width() as usize * rect.height() as usize);
        for iy in rect.y0..=rect.y1 {
            let row = iy as usize * nx;
            if let Some(cells) = data.get(row + rect.x0 as usize..=row + rect.x1 as usize) {
                out.extend_from_slice(cells);
            }
        }
        out
    }

    /// Put back cells read by [`Stock::read_cells`] from the same `rect`.
    pub fn write_cells(&mut self, rect: CellRect, cells: &[f32]) {
        let nx = self.field.nx() as usize;
        let w = rect.width() as usize;
        let data = self.field.data_mut();
        for (iy, src) in (rect.y0..=rect.y1).zip(cells.chunks_exact(w)) {
            let row = iy as usize * nx;
            if let Some(dst) = data.get_mut(row + rect.x0 as usize..=row + rect.x1 as usize) {
                dst.copy_from_slice(src);
            }
        }
    }

    /// Volume of material remaining, in cubic millimetres: each column's
    /// material ([`Stock::intervals`]), from its top down to the floor where
    /// nothing lies beneath.
    ///
    /// Added up in parts of a fixed size in parallel, then the parts in order, so
    /// it comes out the same to the bit on any number of threads.
    pub fn volume(&self) -> f64 {
        let cell = self.field.pitch() * self.field.pitch();
        let floor = self.floor;
        let chunks = self.field.data().par_chunks(VOLUME_CELLS);
        let parts: Vec<f64> = match &self.under {
            None => chunks
                .map(|cells| {
                    cells
                        .iter()
                        .map(|v| {
                            let h = f64::from(*v);
                            if h.is_finite() {
                                (h - floor).max(0.0)
                            } else {
                                0.0
                            }
                        })
                        .sum::<f64>()
                })
                .collect(),
            // Each column's pieces of material, in the same parts.
            Some(under) => chunks
                .enumerate()
                .map(|(k, cells)| {
                    cells
                        .iter()
                        .zip(k * VOLUME_CELLS..)
                        .map(|(v, i)| {
                            under
                                .material_at(i, *v)
                                .map(|(a, b)| f64::from(b) - f64::from(a))
                                .sum::<f64>()
                        })
                        .sum::<f64>()
                })
                .collect(),
        };
        parts.iter().sum::<f64>() * cell
    }

    /// Compare the simulated result against the part it was meant to produce.
    ///
    /// This is the oracle. Below the part by more than `tolerance` is a gouge, which
    /// is a ruined part; well above it is leftover, which is only unfinished. Below
    /// is measured from the lowest the part comes nearby when it was given a reach
    /// ([`PartSurface::reaching`]), so a wall's height is not a gouge beside it.
    /// Each column is judged by [`classify`].
    ///
    /// Rows are judged in parallel. Their counts add and their extremes are
    /// maxima, so the report does not depend on the order they are combined in.
    pub fn verify(&self, part: &PartSurface, tolerance: f64, leftover_limit: f64) -> VerifyReport {
        let part_at = part.lookup(&self.field, leftover_limit);
        let row = |iy: u32| {
            let mut r = VerifyReport::default();
            for ix in 0..self.field.nx() {
                let (Some(p), Some(stock)) = (self.field.position(ix, iy), self.field.get(ix, iy))
                else {
                    continue;
                };
                let near = part_at(ix, iy, p, stock, tolerance);
                let Some((target, under)) = near else {
                    continue;
                };
                r.compared += 1;
                match classify(stock, near, tolerance, leftover_limit) {
                    Class::Gouge => {
                        r.gouged += 1;
                        r.deepest_gouge_mm = r.deepest_gouge_mm.max(under);
                    }
                    Class::Leftover => {
                        r.leftover += 1;
                        r.tallest_leftover_mm = r.tallest_leftover_mm.max(stock - target);
                    }
                    Class::OnPart | Class::OffPart => {}
                }
            }
            r
        };
        (0..self.field.ny())
            .into_par_iter()
            .map(row)
            .reduce(VerifyReport::default, |a, b| VerifyReport {
                compared: a.compared + b.compared,
                gouged: a.gouged + b.gouged,
                deepest_gouge_mm: a.deepest_gouge_mm.max(b.deepest_gouge_mm),
                leftover: a.leftover + b.leftover,
                tallest_leftover_mm: a.tallest_leftover_mm.max(b.tallest_leftover_mm),
            })
    }

    /// Where [`Stock::verify`] finds leftover, place by place: the columns it
    /// counts that touch, side or corner, are one place. The largest first,
    /// then from the front left.
    pub fn leftover_places(
        &self,
        part: &PartSurface,
        tolerance: f64,
        leftover_limit: f64,
    ) -> Vec<LeftoverPlace> {
        let part_at = part.lookup(&self.field, leftover_limit);
        let (nx, ny) = (self.field.nx(), self.field.ny());
        // How much is left on each cell counted as leftover; NaN elsewhere.
        let row = |iy: u32| -> Vec<f64> {
            (0..nx)
                .map(|ix| {
                    let (Some(p), Some(stock)) =
                        (self.field.position(ix, iy), self.field.get(ix, iy))
                    else {
                        return f64::NAN;
                    };
                    let near = part_at(ix, iy, p, stock, tolerance);
                    match (classify(stock, near, tolerance, leftover_limit), near) {
                        (Class::Leftover, Some((target, _))) => stock - target,
                        _ => f64::NAN,
                    }
                })
                .collect()
        };
        let left: Vec<f64> = (0..ny).into_par_iter().flat_map_iter(row).collect();
        self.places_in(CellRect::all(nx, ny), left)
    }

    /// The places of the cells of `rect` that `left` says how much is left
    /// on, row by row, NaN on none: the cells that touch, side or corner,
    /// are one place. The largest first, then from the front left.
    fn places_in(&self, rect: CellRect, mut left: Vec<f64>) -> Vec<LeftoverPlace> {
        let (w, h) = (rect.width() as usize, rect.height() as usize);
        let cell = self.field.pitch() * self.field.pitch();
        let mut places = Vec::new();
        let mut stack = Vec::new();
        for start in 0..left.len() {
            let mut place = LeftoverPlace {
                area_mm2: 0.0,
                lo: DVec2::splat(f64::INFINITY),
                hi: DVec2::splat(f64::NEG_INFINITY),
                tallest_mm: 0.0,
            };
            // Each cell is taken into the place as it is first reached, and
            // taken off the grid, so none is reached twice.
            let mut take = |i: usize, stack: &mut Vec<usize>| {
                let Some(v) = left.get_mut(i).filter(|v| !v.is_nan()) else {
                    return;
                };
                place.tallest_mm = place.tallest_mm.max(*v);
                place.area_mm2 += cell;
                *v = f64::NAN;
                if let (Ok(x), Ok(y)) = (u32::try_from(i % w), u32::try_from(i / w))
                    && let Some(p) = self.field.position(rect.x0 + x, rect.y0 + y)
                {
                    place.lo = place.lo.min(p);
                    place.hi = place.hi.max(p);
                }
                stack.push(i);
            };
            take(start, &mut stack);
            while let Some(i) = stack.pop() {
                let (ix, iy) = (i % w, i / w);
                // The eight round it, those on the grid.
                for y in iy.saturating_sub(1)..=(iy + 1).min(h - 1) {
                    for x in ix.saturating_sub(1)..=(ix + 1).min(w - 1) {
                        take(y * w + x, &mut stack);
                    }
                }
            }
            if place.area_mm2 > 0.0 {
                places.push(place);
            }
        }
        places.sort_by(|a, b| {
            b.area_mm2
                .total_cmp(&a.area_mm2)
                .then(a.lo.y.total_cmp(&b.lo.y))
                .then(a.lo.x.total_cmp(&b.lo.x))
        });
        places
    }

    /// Write the field as a 16-bit grayscale PGM, for eyeballing.
    ///
    /// Cheap to produce and worth a great deal when a number looks wrong and the
    /// question is *where*.
    #[cfg(test)]
    pub(crate) fn to_pgm(&self) -> String {
        let (nx, ny) = (self.field.nx(), self.field.ny());
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        for v in self.field.data() {
            let h = f64::from(*v);
            if h.is_finite() {
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        let span = if hi > lo { hi - lo } else { 1.0 };
        let mut s = format!("P2\n{nx} {ny}\n65535\n");
        for iy in (0..ny).rev() {
            for ix in 0..nx {
                let v = self.field.get(ix, iy).unwrap_or(lo);
                let t = ((v - lo) / span * 65535.0).clamp(0.0, 65535.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let t = t as u32;
                s.push_str(&t.to_string());
                s.push(' ');
            }
            s.push('\n');
        }
        s
    }
}
