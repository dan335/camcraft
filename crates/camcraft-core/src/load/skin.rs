//! The stock an operation left on the part, measured square to the part's
//! surface, against what it was asked to leave there ([decision 0069]).
//!
//! Over a steep wall a height reads many times the stock truly left: a wall
//! 6 mm tall with 0.5 mm beside it reads, as a height above the part at the
//! wall's foot, the wall's whole height. So the stock is measured from the
//! part's surface out along its normal: from points spread over each face
//! that faces up or sideways, how far out along the face's normal the
//! simulated material goes, and how far the stock it was asked to leave goes.
//!
//! # What it was asked to leave
//!
//! An operation leaving radial stock `b` and axial stock `a` cuts with its
//! tool grown by the rounded cylinder `S(b, a)`, a cylinder `b − m` across
//! and `a − m` tall grown by a ball of `m = min(a, b)`
//! ([`crate::cutter::allowance`]): so what it is asked to leave is the part
//! grown by that solid, its envelope. Seen from above, as a 3-axis tool
//! sees it, the part is its top surface and all below it, and the envelope
//! is too: its top at a column is the highest of the part's top within `b`
//! of it, raised by the height `S` stands at that distance. Below the lowest
//! level the operation cut to, it is asked to leave everything.
//!
//! Each point's ray out along its normal is followed in the material and in
//! the envelope, each from the point to where it first leaves it: what is
//! there and what was asked. What is there past what was asked is the
//! excess. A wall's foot under the stock left on the floor beside it is
//! inside the envelope for as long as it is in the material, at any wall's
//! slope, and has none.
//!
//! [decision 0069]: ../../../../docs/decisions/0069-what-adaptive-clearing-is-for.md

use camcraft_geom::heightmap::HeightMap;
use camcraft_geom::mesh::TriMesh;
use camcraft_sim::stock::{PartSurface, Stock};
use glam::DVec3;
use rayon::prelude::*;

use super::engagement::IN_MATERIAL;

/// The stock left on a part, square to its surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    /// The stock asked to be left, radial and axial, in millimetres.
    pub leave: (f64, f64),
    /// The least of what is there, out along the normal, in millimetres.
    pub least: f64,
    /// The median by area.
    pub median: f64,
    /// The most.
    pub most: f64,
    /// The median of what was asked to be there, out along the normal, by
    /// area, in millimetres: the radial stock on a wall, the axial on a floor,
    /// as the envelope has it between.
    pub asked: f64,
    /// The most of what is there past what was asked, in millimetres.
    pub excess: f64,
    /// Where that most was measured, on the part.
    pub most_at: DVec3,
    /// The share of the area measured with more than the tolerance and a
    /// cell past what was asked: what is there and what was asked are each
    /// a column's edge, known to half a cell.
    pub over: f64,
    /// How much of the part's surface was measured, in square millimetres.
    pub area: f64,
    /// Of it, how much had material further out than the reach and further
    /// than was asked: not a skin but material left, which the least, median
    /// and most leave out.
    pub beyond: f64,
    /// How far out a point was followed, in millimetres.
    pub reach: f64,
    /// The most measured as a height above the part, over the faces that
    /// face up, for comparison: what a height overstates.
    pub as_height: f64,
    /// The cell of the material it was read from, in millimetres.
    pub pitch: f64,
}

/// What [`Skin::of`] measures with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asked {
    /// The stock asked to be left, radial and axial, in millimetres.
    pub leave: (f64, f64),
    /// The job's tolerance, in millimetres.
    pub tolerance: f64,
    /// The lowest the operation cut to, its tip, in millimetres: below it,
    /// it was asked to leave everything.
    pub lowest: f64,
    /// How far out from the part a point is followed, at most, in
    /// millimetres: one further reads as that far.
    pub reach: f64,
    /// How far apart the points measured are spread over the part, about, in
    /// millimetres: no nearer than the material's cell.
    pub spacing: f64,
}

/// One point measured: its place, its area, what is there and what was
/// asked out along its normal, and as a height where its face faces up.
#[derive(Debug, Clone, Copy)]
struct Point {
    at: DVec3,
    area: f64,
    thick: f64,
    asked: f64,
    height: Option<f64>,
}

/// The cell of `field` nearest `p`: nothing outside the grid.
fn cell(field: &HeightMap, p: DVec3) -> Option<(u32, u32)> {
    let rel = (p.truncate() - field.origin()) / field.pitch();
    let (fx, fy) = (rel.x.round(), rel.y.round());
    if !(fx >= 0.0 && fy >= 0.0 && fx < f64::from(field.nx()) && fy < f64::from(field.ny())) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = (fx as u32, fy as u32);
    Some(at)
}

/// The height of the material in the column at `p`, the cell nearest it:
/// nothing outside the grid.
fn column(field: &HeightMap, p: DVec3) -> Option<f64> {
    cell(field, p).and_then(|(ix, iy)| field.get(ix, iy))
}

/// Whether `p` is under the column `field` holds there.
fn under(field: &HeightMap, p: DVec3) -> bool {
    column(field, p).is_some_and(|h| p.z < h)
}

/// What a ray out from the part is followed through: columns solid from
/// their tops down, as the envelope is and a stock with nothing beneath; or
/// a stock's columns piece by piece, where something lies beneath its tops,
/// so a point under a top but in a void, or under a raised bottom, is not in
/// it ([decision 0079]).
///
/// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
#[derive(Clone, Copy)]
enum Through<'a> {
    Tops(&'a HeightMap),
    Pieces(&'a Stock),
}

impl<'a> Through<'a> {
    /// `stock`, as its columns are: by their tops where nothing lies
    /// beneath them.
    fn of(stock: &'a Stock) -> Self {
        match stock.under() {
            None => Self::Tops(stock.top()),
            Some(_) => Self::Pieces(stock),
        }
    }

    /// The tops.
    fn field(self) -> &'a HeightMap {
        match self {
            Self::Tops(field) => field,
            Self::Pieces(stock) => stock.top(),
        }
    }

    /// Whether `p` is in it, in the column nearest it.
    fn holds(self, p: DVec3) -> bool {
        match self {
            Self::Tops(field) => under(field, p),
            Self::Pieces(stock) => cell(stock.top(), p)
                .is_some_and(|(ix, iy)| stock.intervals(ix, iy).any(|(a, b)| a <= p.z && p.z < b)),
        }
    }
}

/// How many halvings take a crossing found to a cell's step `step` down to
/// what the reading tells, a micron ([`IN_MATERIAL`]): further would refine
/// a place the material's own heights do not hold.
fn halvings(step: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (step / IN_MATERIAL).log2().ceil().clamp(0.0, 52.0) as u32;
    n
}

/// How far out from `p` along `n` it stays in `through`, from `p` to where
/// it first leaves it, to a micron, and no further than `reach`; and, where
/// `before` is given, whether any column it crossed holds less than
/// `before` did there.
fn out_along(
    through: Through<'_>,
    before: Option<&HeightMap>,
    p: DVec3,
    n: DVec3,
    reach: f64,
) -> (f64, bool) {
    let field = through.field();
    let step = field.pitch();
    let mut lowered = false;
    let mut low = 0.0;
    let mut u = 0.0;
    loop {
        let q = p + n * u;
        if let (Some(a), Some(b)) = (column(field, q), before.and_then(|b| column(b, q))) {
            lowered |= a < b - 1.0e-6;
        }
        if !through.holds(q) {
            break;
        }
        low = u;
        if u >= reach {
            return (reach, lowered);
        }
        u = (u + step).min(reach);
    }
    if u <= 0.0 {
        return (0.0, lowered);
    }
    let mut high = u;
    for _ in 0..halvings(step) {
        let mid = 0.5 * (low + high);
        if through.holds(p + n * mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    (0.5 * (low + high), lowered)
}

/// How high the rounded cylinder `S(b, a)` stands at a distance `r` from its
/// axis, above its foot, where it reaches that far: a cylinder `b − m`
/// across and `a − m` tall grown by a ball of `m = min(a, b)`.
fn stands(b: f64, a: f64, r: f64) -> Option<f64> {
    let m = a.min(b);
    let core = b - m;
    if r <= core {
        Some(a)
    } else if r <= b {
        let d = r - core;
        Some(a - m + (m * m - d * d).max(0.0).sqrt())
    } else {
        None
    }
}

/// What the operation was asked to leave, as columns on `field`'s grid over
/// the tiles `worked` and as far round them as `reach`: the part's top
/// within `b` of each grown by how high `S(b, a)` stands there, and no lower
/// than `lowest`. Columns it does not cover hold nothing.
fn envelope(
    field: &HeightMap,
    top: &PartSurface,
    worked: &Worked,
    (b, a): (f64, f64),
    (lowest, reach): (f64, f64),
) -> HeightMap {
    let pitch = field.pitch();
    let (nx, ny) = (field.nx(), field.ny());
    let mut out = HeightMap::filled(field.origin(), pitch, nx, ny, f64::NAN)
        .unwrap_or_else(|_| field.clone());
    // The part's top a column a cell, read once.
    let tops: Vec<f32> = (0..ny)
        .into_par_iter()
        .flat_map_iter(|iy| {
            (0..nx).map(move |ix| {
                top.top_at(ix, iy).map_or(f32::NAN, |h| {
                    #[allow(clippy::cast_possible_truncation)]
                    let h = h as f32;
                    h
                })
            })
        })
        .collect();
    // The rounded cylinder's top at each cell's offset within its reach.
    #[allow(clippy::cast_possible_truncation)]
    let k = (b / pitch).ceil() as i64;
    let mut kernel = Vec::new();
    for dy in -k..=k {
        for dx in -k..=k {
            #[allow(clippy::cast_precision_loss)]
            let r = pitch * ((dx * dx + dy * dy) as f64).sqrt();
            if let Some(h) = stands(b, a, r) {
                kernel.push((dx, dy, h));
            }
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let grow = ((reach + b) / (pitch * f64::from(TILE))).ceil() as i64 + 1;
    let (w, h) = (i64::from(nx), i64::from(ny));
    let rows: Vec<Vec<f32>> = (0..ny)
        .into_par_iter()
        .map(|iy| {
            let mut row = vec![f32::NAN; nx as usize];
            let ty = i64::from(iy / TILE);
            for ix in 0..nx {
                let tx = i64::from(ix / TILE);
                if !worked.any_within((tx, ty), grow) {
                    continue;
                }
                let mut most = lowest;
                for &(dx, dy, s) in &kernel {
                    let (x, y) = (i64::from(ix) + dx, i64::from(iy) + dy);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                    let t = tops.get((y * w + x) as usize).copied().unwrap_or(f32::NAN);
                    if t.is_finite() {
                        most = most.max(f64::from(t) + s);
                    }
                }
                if let Some(slot) = row.get_mut(ix as usize) {
                    #[allow(clippy::cast_possible_truncation)]
                    let most = most as f32;
                    *slot = most;
                }
            }
            row
        })
        .collect();
    for (iy, row) in (0..ny).zip(rows) {
        for (ix, v) in (0..nx).zip(row) {
            out.set(ix, iy, f64::from(v));
        }
    }
    out
}

impl Skin {
    /// The stock `after` leaves on `part`, square to its surface, against
    /// the envelope it was asked to leave, where the operation that left it
    /// worked: points on faces that face up or sideways, where `before` had
    /// material out along the normal past the envelope and some column out
    /// along it was lowered. `None` where no point is.
    pub fn of(part: &TriMesh, before: &Stock, after: &Stock, asked: &Asked) -> Option<Self> {
        let (field, was) = (after.top(), before.top());
        let pitch = field.pitch();
        // Stock to leave below nought cuts past the part: measured against
        // the part itself.
        let (radial, axial) = (asked.leave.0.max(0.0), asked.leave.1.max(0.0));
        let worked = Worked::of(was, field);
        let far =
            field.origin() + glam::dvec2(f64::from(field.nx()), f64::from(field.ny())) * pitch;
        let top = PartSurface::from_mesh(part, field.origin(), far, pitch).ok()?;
        let env = envelope(
            field,
            &top,
            &worked,
            (radial, axial),
            (asked.lowest, asked.reach),
        );
        let points: Vec<Point> = (0..part.len())
            .into_par_iter()
            .flat_map_iter(|k| {
                let mut out = Vec::new();
                let Some([a, b, c]) = part.triangle(k) else {
                    return out;
                };
                let cross = (b - a).cross(c - a);
                let twice = cross.length();
                if twice <= 0.0 || !twice.is_finite() {
                    return out;
                }
                let n = cross / twice;
                // A face faces down where its normal points down by more
                // than its corners' rounding allows: a mesh's corners come as
                // single floats, so an upright wall's normal tilts by up to
                // their rounding, 2⁻²⁴ of their size, over its shortest edge.
                let shortest = (b - a).length().min((c - b).length()).min((a - c).length());
                let size = a.abs().max(b.abs()).max(c.abs()).max_element().max(1.0);
                let slack = f64::from(f32::EPSILON) * size / shortest.max(f64::MIN_POSITIVE);
                if n.z < -slack || !worked.near_any(field, [a, b, c]) {
                    return out;
                }
                // As many pieces a side as give a point to each square of the
                // spacing, or so: the measure is of an area, and points nearer
                // than a cell would only repeat its column.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let pieces = (twice.sqrt() / asked.spacing.max(pitch))
                    .ceil()
                    .clamp(1.0, 1.0e5) as u32;
                let k = f64::from(pieces);
                let each = 0.5 * twice / (k * k);
                for i in 0..pieces {
                    for j in 0..pieces - i {
                        let (fi, fj) = (f64::from(i), f64::from(j));
                        let upper = i + j + 1 < pieces;
                        let at = [
                            Some((fi + 1.0 / 3.0, fj + 1.0 / 3.0)),
                            upper.then_some((fi + 2.0 / 3.0, fj + 2.0 / 3.0)),
                        ];
                        for (u, v) in at.into_iter().flatten() {
                            let p = a + (b - a) * (u / k) + (c - a) * (v / k);
                            if !worked.near(field, p) {
                                continue;
                            }
                            // What was asked, and whether the operation had
                            // more than that to take there.
                            let (wanted, _) =
                                out_along(Through::Tops(&env), None, p, n, asked.reach);
                            let (had, _) = out_along(Through::of(before), None, p, n, asked.reach);
                            if had <= wanted + IN_MATERIAL {
                                continue;
                            }
                            let (thick, lowered) =
                                out_along(Through::of(after), Some(was), p, n, asked.reach);
                            if !lowered {
                                continue;
                            }
                            let height = (n.z > 0.0)
                                .then(|| {
                                    cell(field, p).and_then(|(ix, iy)| after.above(ix, iy, p.z))
                                })
                                .flatten();
                            out.push(Point {
                                at: p,
                                area: each,
                                thick,
                                asked: wanted,
                                height,
                            });
                        }
                    }
                }
                out
            })
            .collect();
        let all: f64 = points.iter().map(|p| p.area).sum();
        if points.is_empty() || all <= 0.0 {
            return None;
        }
        // Material past the reach, where less was asked: not a skin.
        let past = |p: &Point| p.thick >= asked.reach && p.asked < asked.reach;
        let beyond: f64 = points.iter().filter(|p| past(p)).map(|p| p.area).sum();
        let points: Vec<Point> = points.into_iter().filter(|p| !past(p)).collect();
        let area: f64 = points.iter().map(|p| p.area).sum();
        if points.is_empty() || area <= 0.0 {
            return None;
        }
        let excess = |p: &Point| (p.thick - p.asked).max(0.0);
        // Each of the two crossings is a column's edge, known to half a
        // cell: the excess is known to a cell.
        let margin = asked.tolerance + pitch;
        let over: f64 = points
            .iter()
            .filter(|p| excess(p) > margin)
            .map(|p| p.area)
            .sum();
        let worst = points
            .iter()
            .max_by(|x, y| excess(x).total_cmp(&excess(y)))
            .copied();
        let median = |of: &dyn Fn(&Point) -> f64| {
            let mut sorted: Vec<(f64, f64)> = points.iter().map(|p| (of(p), p.area)).collect();
            sorted.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut seen = 0.0;
            sorted
                .iter()
                .find(|(_, a)| {
                    seen += a;
                    seen >= area / 2.0
                })
                .map_or(0.0, |(t, _)| *t)
        };
        Some(Self {
            leave: asked.leave,
            least: points.iter().map(|p| p.thick).fold(f64::INFINITY, f64::min),
            median: median(&|p| p.thick),
            most: points.iter().map(|p| p.thick).fold(0.0, f64::max),
            asked: median(&|p| p.asked),
            excess: worst.map_or(0.0, |p| excess(&p)),
            most_at: worst.map_or(DVec3::ZERO, |p| p.at),
            over: over / area,
            area: all,
            beyond,
            reach: asked.reach,
            as_height: points.iter().filter_map(|p| p.height).fold(0.0, f64::max),
            pitch,
        })
    }
}

/// How many cells a side a tile of [`Worked`] is.
const TILE: u32 = 16;

/// Which tiles of the material an operation lowered any cell in: where it
/// worked, to keep the measure to.
struct Worked {
    tiles: Vec<bool>,
    across: u32,
    down: u32,
}

impl Worked {
    /// The tiles where `after` stands lower than `before`, on the same grid.
    fn of(before: &HeightMap, after: &HeightMap) -> Self {
        let (nx, ny) = (after.nx(), after.ny());
        let (across, down) = (nx.div_ceil(TILE), ny.div_ceil(TILE));
        let rows: Vec<Vec<bool>> = (0..down)
            .into_par_iter()
            .map(|ty| {
                let mut row = vec![false; across as usize];
                for iy in ty * TILE..((ty + 1) * TILE).min(ny) {
                    for ix in 0..nx {
                        if let (Some(b), Some(a)) = (before.get(ix, iy), after.get(ix, iy))
                            && a < b - 1.0e-6
                            && let Some(t) = row.get_mut((ix / TILE) as usize)
                        {
                            *t = true;
                        }
                    }
                }
                row
            })
            .collect();
        Self {
            tiles: rows.concat(),
            across,
            down,
        }
    }

    /// The tile `p` lies in, on `field`'s grid, as signed whole tiles.
    #[allow(clippy::cast_possible_truncation)]
    fn tile(field: &HeightMap, x: f64, y: f64) -> (i64, i64) {
        let t = f64::from(TILE) * field.pitch();
        let o = field.origin();
        (
            ((x - o.x) / t).floor() as i64,
            ((y - o.y) / t).floor() as i64,
        )
    }

    /// Whether any tile from `lo` to `hi`, and one round them, was worked.
    fn any(&self, lo: (i64, i64), hi: (i64, i64)) -> bool {
        let (w, h) = (i64::from(self.across), i64::from(self.down));
        let (x0, x1) = ((lo.0 - 1).max(0), (hi.0 + 1).min(w - 1));
        let (y0, y1) = ((lo.1 - 1).max(0), (hi.1 + 1).min(h - 1));
        (y0..=y1).any(|ty| {
            (x0..=x1).any(|tx| {
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                let k = (ty * w + tx) as usize;
                self.tiles.get(k).copied().unwrap_or(false)
            })
        })
    }

    /// Whether any tile within `grow` tiles of tile `at` was worked.
    fn any_within(&self, at: (i64, i64), grow: i64) -> bool {
        let g = (grow - 1).max(0);
        self.any((at.0 - g, at.1 - g), (at.0 + g, at.1 + g))
    }

    /// Whether the operation worked within a tile of `p`.
    fn near(&self, field: &HeightMap, p: DVec3) -> bool {
        let t = Self::tile(field, p.x, p.y);
        self.any(t, t)
    }

    /// Whether it worked within a tile of a triangle's corners' extent.
    fn near_any(&self, field: &HeightMap, corners: [DVec3; 3]) -> bool {
        let lo = corners.iter().fold(DVec3::INFINITY, |m, c| m.min(*c));
        let hi = corners.iter().fold(DVec3::NEG_INFINITY, |m, c| m.max(*c));
        self.any(Self::tile(field, lo.x, lo.y), Self::tile(field, hi.x, hi.y))
    }
}
