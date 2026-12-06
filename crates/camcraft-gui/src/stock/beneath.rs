//! What lies beneath the material's tops, as the stock shader draws it
//! ([decision 0079](../../../../docs/decisions/0079-material-beneath-the-top.md)).
//!
//! A stock carried from an earlier setup holds, under the top of each column,
//! a bottom above the floor where that setup cut from underneath, and voids
//! where it cut from a side. The top changes with every step of playback;
//! what is beneath never does, so it is laid out here once for a run, in the
//! viewport's tiles ([`crate::stock::gpu_tiles`]), uploaded once, and drawn
//! with the top as it stands: a column's material is its bottom up to its
//! top, less its voids.
//!
//! For each tile, beside the top's texture and its pyramid of maxima
//! ([`crate::stock::pyramid`]):
//!
//! - **the bottoms, and a pyramid of their minima**: a ray that passes under
//!   the lowest bottom of a square passes under everything in it, and skips it
//!   in one step, as a ray over the highest top does;
//! - **the voids, two a column** ([`LAYERS`]), the lowest two, and a pyramid
//!   of the voids common to every column of a square: a ray that stays inside
//!   one passes through the square without meeting material, so a ray along a
//!   slot does not visit every column of it. A column with more voids than
//!   that is drawn with the ones above them filled, never with material
//!   missing, and [`BeneathImage::filled`] counts such columns. Only a tile
//!   some column of which has a void holds voids at all.
//!
//! A void is open, `(lo, hi)`: no material strictly between its ends. A pair
//! of [`NONE`] is no void. The rule the shader traces by is kept here too, in
//! Rust ([`trace`]), and its tests are the shader's: see that module.

use std::sync::Arc;

use camcraft_sim::stock::{CellRect, Stock, Under};

use crate::stock::gpu_tiles::{self, Tile};
use crate::stock::stock_ao;
use crate::stock::stock_view::StockImage;

/// Voids a column keeps for drawing: its lowest. The stock shader reads them
/// as one four-channel texel, `(lo, hi, lo, hi)`.
pub const LAYERS: usize = 2;

/// No void, at both ends; also the bottom of a column that holds nothing. A
/// finite number, since a shader may assume it meets no infinity; the stock
/// shader's `NONE`, which a test holds to it.
pub const NONE: f32 = 3.0e38;

/// The voids of a place past the stock, which holds no material at any
/// height: one from end to end.
const OPEN: [f32; 4] = [-NONE, NONE, NONE, NONE];

/// One level of a pyramid: its size and its texels, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Mip<T> {
    /// Texels across.
    pub w: u32,
    /// Texels down.
    pub h: u32,
    /// Row by row.
    pub data: Vec<T>,
}

impl<T: Copy> Mip<T> {
    /// The texel at `(x, y)`, if there is one.
    pub fn get(&self, x: u32, y: u32) -> Option<T> {
        if x >= self.w || y >= self.h {
            return None;
        }
        self.data
            .get(y as usize * self.w as usize + x as usize)
            .copied()
    }
}

/// Each level from `base`, `w` by `h` (powers of two), down to one texel,
/// each texel of a level the join of the texels under it, as the top's
/// pyramid halves ([`crate::stock::pyramid::Pyramid`]), so all three share
/// their levels.
fn mips<T: Copy>(w: u32, h: u32, base: Vec<T>, join: impl Fn(&[T]) -> T) -> Vec<Mip<T>> {
    let mut levels = vec![Mip { w, h, data: base }];
    let (mut bw, mut bh) = (w.max(1), h.max(1));
    while bw > 1 || bh > 1 {
        let (lw, lh) = ((bw / 2).max(1), (bh / 2).max(1));
        let Some(below) = levels.last() else { break };
        let mut data = Vec::with_capacity(lw as usize * lh as usize);
        let mut under = Vec::with_capacity(4);
        for y in 0..lh {
            for x in 0..lw {
                under.clear();
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if let Some(v) = below.get(2 * x + dx, 2 * y + dy) {
                        under.push(v);
                    }
                }
                data.push(join(&under));
            }
        }
        levels.push(Mip { w: lw, h: lh, data });
        (bw, bh) = (lw, lh);
    }
    levels
}

/// The lowest of `bottoms`.
fn lowest(bottoms: &[f32]) -> f32 {
    bottoms.iter().copied().fold(NONE, f32::min)
}

/// The voids every one of `columns` holds, each `(lo, hi, lo, hi)`: the two
/// longest of the places where one void of each overlaps, so a ray inside one
/// meets no material in any of them; [`NONE`] where there are fewer.
fn common(columns: &[[f32; 4]]) -> [f32; 4] {
    let pairs = |v: &[f32; 4]| {
        [(v[0], v[1]), (v[2], v[3])]
            .into_iter()
            .filter(|(lo, hi)| lo < hi)
    };
    let mut kept: Vec<(f32, f32)> = match columns.first() {
        Some(first) => pairs(first).collect(),
        None => Vec::new(),
    };
    for column in columns.iter().skip(1) {
        let mut next: Vec<(f32, f32)> = Vec::with_capacity(4);
        for &(a, b) in &kept {
            for (c, d) in pairs(column) {
                let (lo, hi) = (a.max(c), b.min(d));
                if lo < hi {
                    next.push((lo, hi));
                }
            }
        }
        next.sort_by(|x, y| (y.1 - y.0).total_cmp(&(x.1 - x.0)));
        next.truncate(LAYERS);
        kept = next;
    }
    kept.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = [NONE; 4];
    for (slot, (lo, hi)) in out.as_chunks_mut::<2>().0.iter_mut().zip(kept) {
        slot.copy_from_slice(&[lo, hi]);
    }
    out
}

/// One column as drawn: its bottom, its lowest voids, and whether it has
/// voids, and more than are kept.
fn column(under: &Under, ix: u32, iy: u32) -> (f32, [f32; 4], bool, bool) {
    // Its pieces of material under no top at all: everything beneath.
    let mut pieces = under.material(ix, iy, f32::INFINITY);
    let Some((bottom, mut end)) = pieces.next() else {
        return (NONE, [NONE; 4], false, false);
    };
    let mut voids = [NONE; 4];
    let (mut any, mut more) = (false, false);
    for (k, (a, b)) in pieces.enumerate() {
        any = true;
        match voids.get_mut(2 * k..2 * k + 2) {
            Some(slot) => slot.copy_from_slice(&[end, a]),
            None => more = true,
        }
        end = b;
    }
    (bottom, voids, any, more)
}

/// What lies beneath the tops of one tile, as uploaded: each level from 0.
#[derive(Debug, Clone, PartialEq)]
pub struct BeneathTile {
    /// The bottoms, and their minima: [`NONE`] past the stock.
    pub bottoms: Vec<Mip<f32>>,
    /// How much of the room under each bottom it sees ([`sky_below`]), one
    /// level: [`stock_ao::OPEN`] past the stock.
    pub sky: Mip<u8>,
    /// The voids, `(lo, hi, lo, hi)` a texel, and the voids common to each
    /// square above; none when no column the tile holds has one.
    pub voids: Option<Vec<Mip<[f32; 4]>>>,
}

impl BeneathTile {
    /// Bytes it holds.
    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        let b: usize = self.bottoms.iter().map(|m| m.data.len() * 4).sum();
        let v: usize = self.voids.iter().flatten().map(|m| m.data.len() * 16).sum();
        b + v + self.sky.data.len()
    }
}

/// What lies beneath a stock's tops, laid out in the viewport's tiles, the
/// order [`gpu_tiles::tiles`] gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct BeneathImage {
    /// The stock's columns across.
    pub nx: u32,
    /// Its rows.
    pub ny: u32,
    /// Each tile's.
    pub tiles: Vec<BeneathTile>,
    /// Columns with a void.
    pub voided: u64,
    /// Columns with more voids than [`LAYERS`], drawn with those above filled.
    pub filled: u64,
}

impl BeneathImage {
    /// What lies beneath `stock`'s tops, or `None` when nothing does.
    pub fn of(stock: &Stock) -> Option<Self> {
        use rayon::prelude::*;
        let under = stock.under()?;
        let (nx, ny) = (stock.top().nx(), stock.top().ny());
        let sky = sky_below(stock, under);
        let built: Vec<(BeneathTile, u64, u64)> = gpu_tiles::tiles(nx, ny)
            .par_iter()
            .map(|t| tile(under, &sky, *t, nx, ny))
            .collect();
        let (mut voided, mut filled) = (0, 0);
        let tiles = built
            .into_iter()
            .map(|(t, v, f)| {
                voided += v;
                filled += f;
                t
            })
            .collect();
        Some(Self {
            nx,
            ny,
            tiles,
            voided,
            filled,
        })
    }

    /// Bytes it holds.
    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        self.tiles.iter().map(BeneathTile::bytes).sum()
    }
}

/// How much of the open room under each column's bottom it sees, row by row,
/// [`stock_ao::OPEN`] where all of it: the occlusion the tops are shaded by
/// ([`stock_ao`]), found on the bottoms turned upside down. So a bottom
/// raised into a pocket cut from the other side is shaded by the pocket's
/// walls, as the floor of a pocket cut from above is by its own, and the
/// flat underside round it is not shaded at all, as a stock's underside is
/// not. A column with no material is as deep as the deepest pocket, as is
/// the room past the stock, so neither shades what is beside it.
fn sky_below(stock: &Stock, under: &Under) -> Vec<u8> {
    use rayon::prelude::*;
    let field = stock.top();
    let (nx, ny) = (field.nx(), field.ny());
    if nx == 0 || ny == 0 {
        return Vec::new();
    }
    let bottoms: Vec<Option<f32>> = (0..ny)
        .into_par_iter()
        .flat_map_iter(|iy| {
            (0..nx).map(move |ix| under.material(ix, iy, f32::INFINITY).next().map(|(b, _)| b))
        })
        .collect();
    let deepest = -bottoms
        .iter()
        .flatten()
        .copied()
        .reduce(f32::max)
        .unwrap_or(0.0);
    let upside_down = StockImage {
        nx,
        ny,
        origin: field.origin(),
        pitch: field.pitch(),
        floor: f64::from(deepest),
        heights: bottoms.iter().map(|b| b.map_or(deepest, |b| -b)).collect(),
        ..StockImage::empty()
    };
    stock_ao::Occluder::new(&upside_down).shade(&upside_down, CellRect::all(nx, ny))
}

/// Tile `t` of a stock `nx` by `ny` with `under` beneath its tops, whose
/// bottoms see `sky` ([`sky_below`]): its levels, and its own columns that
/// have voids and more than are kept.
fn tile(under: &Under, sky: &[u8], t: Tile, nx: u32, ny: u32) -> (BeneathTile, u64, u64) {
    let cells = t.tex_w as usize * t.tex_h as usize;
    // Past the stock there is no material: no bottom, so the squares at the
    // stock's edge are as low as the stock's own bottoms.
    let mut bottoms = vec![NONE; cells];
    let mut open = vec![stock_ao::OPEN; cells];
    // Made only once a column with a void is met: most tiles have none.
    let mut voids: Option<Vec<[f32; 4]>> = None;
    let (mut voided, mut filled) = (0, 0);
    for y in 0..t.h {
        for x in 0..t.w {
            let Some((gx, gy)) = t.global(x, y, nx, ny) else {
                continue;
            };
            let (bottom, v, any, more) = column(under, gx, gy);
            let i = y as usize * t.tex_w as usize + x as usize;
            if let Some(b) = bottoms.get_mut(i) {
                *b = bottom;
            }
            if let (Some(o), Some(&s)) = (
                open.get_mut(i),
                sky.get(gy as usize * nx as usize + gx as usize),
            ) {
                *o = s;
            }
            if any
                && let Some(slot) = voids
                    .get_or_insert_with(|| vec![[NONE; 4]; cells])
                    .get_mut(i)
            {
                *slot = v;
            }
            if t.core.contains(gx, gy) {
                voided += u64::from(any);
                filled += u64::from(more);
            }
        }
    }
    if let Some(voids) = &mut voids {
        // Past the stock there is no material at any height: one void from
        // end to end, so the squares at the stock's edge share its voids.
        let texels = (0..t.tex_h).flat_map(|y| (0..t.tex_w).map(move |x| (x, y)));
        for ((x, y), slot) in texels.zip(voids.iter_mut()) {
            if x >= t.w || y >= t.h || t.global(x, y, nx, ny).is_none() {
                *slot = OPEN;
            }
        }
    }
    let tile = BeneathTile {
        sky: Mip {
            w: t.tex_w,
            h: t.tex_h,
            data: open,
        },
        bottoms: mips(t.tex_w, t.tex_h, bottoms, lowest),
        voids: voids.map(|v| mips(t.tex_w, t.tex_h, v, common)),
    };
    (tile, voided, filled)
}

/// What is beneath a run's stocks, laid out once: kept while the stocks
/// shown share one [`Under`], laid out again when one does not.
///
/// Known by the `Under` itself, as the stocks share it
/// ([`Stock::under_shared`]), and the grid's size and floor. It holds that
/// `Under` while it keeps what was laid out from it, so no other can be taken
/// for it.
#[derive(Debug, Default)]
pub struct Kept {
    key: Option<(Arc<Under>, (u32, u32, u64))>,
    image: Option<Arc<BeneathImage>>,
}

impl Kept {
    /// What lies beneath `stock`'s tops, as drawn: laid out only when it is
    /// not what was last.
    pub fn of(&mut self, stock: &Stock) -> Option<Arc<BeneathImage>> {
        let under = stock.under_shared()?;
        let size = (stock.top().nx(), stock.top().ny(), stock.floor().to_bits());
        let same = self
            .key
            .as_ref()
            .is_some_and(|(kept, s)| Arc::ptr_eq(kept, under) && *s == size);
        if !same {
            self.image = BeneathImage::of(stock).map(Arc::new);
            self.key = Some((Arc::clone(under), size));
        }
        self.image.clone()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::print_stdout,
    clippy::neg_cmp_op_on_partial_ord
)]
pub mod trace;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::print_stdout,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap
)]
mod tests;
