//! Where the part has an opening, seen from above, that no tool of a setup
//! fits into: a hole, a slot or a gap narrower than the narrowest of them.
//! Stock left standing there stands where the part has none, and no column
//! of the part is under it to judge it against
//! ([`Stock::verify`](super::Stock::verify) passes over it), so it is found
//! here.
//!
//! # What counts
//!
//! Round the part, and in a hole through it, a tool of radius `r` fits
//! wherever its centre can stand `r` clear of the part; it reaches what is
//! within `r` of there. What it cannot reach is of four kinds, and three of
//! them count:
//!
//! - a hole through the part, or a window, that it does not fit into at all;
//! - a gap or a neck between two separate pieces of the part, which it would
//!   have to pass between;
//! - a notch, reaching further past where it reaches than its own radius.
//!
//! The fourth does not: the fillet a round tool leaves in any inner corner,
//! which touches the part in one piece and reaches less than its radius past
//! where it reaches. Stock left in such a corner, and stock anywhere a tool
//! fits but did not cut, as the slug a cut-out frees from a window, held by
//! its tabs, or the waste round the part, are not counted here.
//!
//! # On how many cells
//!
//! It is worked out on the grid's own cells where they are few enough, and
//! on cells a whole number of them across where they are not
//! ([`MOST_CELLS`]): a cell of those is the part's where any of the grid's in
//! it is, so an opening is found no wider than it is.

use rayon::prelude::*;

use super::{CellRect, LeftoverPlace, PartSurface, Stock};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;

/// Most cells the openings are worked out on, the room round the part
/// included: past it, on cells a whole number of the grid's across.
const MOST_CELLS: usize = 8_000_000;

/// The cells of a setup's grid where the part has an opening no tool of the
/// setup fits into ([`PartSurface::openings`]), and the height stock in them
/// is measured from: the part's bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Openings {
    /// The cells of the grid the openings lie in, where there are any.
    rect: Option<CellRect>,
    /// Whether each cell of `rect` is in one, row by row.
    cells: Vec<bool>,
    /// The height stock standing in them is measured from.
    floor: f64,
    /// The radius of the tool they are too narrow for.
    radius: f64,
}

impl Openings {
    /// None, for a tool of `radius`, stock in them measured from `floor`.
    fn none(radius: f64, floor: f64) -> Self {
        Self {
            rect: None,
            cells: Vec::new(),
            floor,
            radius,
        }
    }

    /// Whether cell `(ix, iy)` of the grid is in an opening.
    pub fn holds(&self, ix: u32, iy: u32) -> bool {
        let Some(rect) = self.rect.filter(|r| r.contains(ix, iy)) else {
            return false;
        };
        let i = (iy - rect.y0) as usize * rect.width() as usize + (ix - rect.x0) as usize;
        self.cells.get(i).copied().unwrap_or(false)
    }

    /// The height stock standing in them is measured from.
    pub fn floor(&self) -> f64 {
        self.floor
    }

    /// The radius of the tool they are too narrow for.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Whether the part has none.
    pub fn is_empty(&self) -> bool {
        self.rect.is_none()
    }
}

impl Stock {
    /// Where stock stands in `openings` more than `limit` above their floor,
    /// place by place, as [`Stock::leftover_places`] gives them: how much is
    /// counted is the material standing above the floor.
    pub fn left_in(&self, openings: &Openings, limit: f64) -> Vec<LeftoverPlace> {
        let Some(rect) = openings.rect else {
            return Vec::new();
        };
        let floor = openings.floor;
        let left: Vec<f64> = (rect.y0..=rect.y1)
            .into_par_iter()
            .flat_map_iter(|iy| {
                (rect.x0..=rect.x1).map(move |ix| {
                    if !openings.holds(ix, iy) {
                        return f64::NAN;
                    }
                    match self.above(ix, iy, floor) {
                        Some(a) if a > limit => a,
                        _ => f64::NAN,
                    }
                })
            })
            .collect();
        self.places_in(rect, left)
    }
}

impl PartSurface {
    /// Where the part has an opening that a tool of `radius` does not fit
    /// into ([the kinds that count](self)), on the grid it is judged on, each
    /// cell more than `near` from the part: nearer, a column of the grid
    /// cannot tell stock standing in the opening from the part's wall
    /// ([`PartSurface::reaching`]). Stock in them is measured from `floor`.
    ///
    /// Parallel only where each row is worked out on its own, so the result
    /// does not depend on how many threads there are.
    pub fn openings(&self, radius: f64, near: f64, floor: f64) -> Openings {
        let none = Openings::none(radius, floor);
        let (_, grid_nx, grid_ny) = self.grid_size();
        let (ax, ay, wx, wy) = self.window_cells();
        if !(radius.is_finite() && radius > 0.0 && near.is_finite()) || wx == 0 || wy == 0 {
            return none;
        }
        let Some(work) = Work::round(self, (radius, near)) else {
            return none;
        };
        let counted = work.unreached_counted(radius, near);
        let Some(rect) = work.on_grid(&counted, (ax, ay), (grid_nx, grid_ny)) else {
            return none;
        };
        let cells: Vec<bool> = (rect.y0..=rect.y1)
            .flat_map(|iy| (rect.x0..=rect.x1).map(move |ix| (ix, iy)))
            .map(|(ix, iy)| {
                work.cell_of(ix, iy, (ax, ay))
                    .is_some_and(|i| counted.get(i).copied().unwrap_or(false))
            })
            .collect();
        if !cells.iter().any(|&c| c) {
            return none;
        }
        Openings {
            rect: Some(rect),
            cells,
            floor,
            radius,
        }
    }
}

/// The part's footprint, on the cells the openings are worked out on: its
/// window of the grid, with room round it for a tool to stand clear of it.
struct Work {
    /// The grid's cells across one of these.
    k: usize,
    /// How wide one is, in millimetres.
    q: f64,
    /// How many of them of room there are round the part's window.
    pad: usize,
    /// How many across, and down.
    w: usize,
    h: usize,
    /// Whether each is the part's, row by row.
    part: Vec<bool>,
}

impl Work {
    /// `part`'s footprint, with room round it for a tool of `radius` to
    /// stand clear of it and reach `near` further: `None` where it has none.
    fn round(part: &PartSurface, (radius, near): (f64, f64)) -> Option<Self> {
        let (pitch, _, _) = part.grid_size();
        let (_, _, wx, wy) = part.window_cells();
        let (wx, wy) = (wx as usize, wy as usize);
        let mut k = 1_usize;
        let (q, pad, w, h) = loop {
            #[allow(clippy::cast_precision_loss)]
            let q = pitch * k as f64;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pad = ((2.0 * radius + near.max(0.0)) / q).ceil() as usize + 2;
            let w = wx.div_ceil(k) + 2 * pad;
            let h = wy.div_ceil(k) + 2 * pad;
            if w * h <= MOST_CELLS || k >= 64 {
                break (q, pad, w, h);
            }
            k += 1;
        };
        // A cell is the part's where any of the grid's cells in it is.
        let mut cells = vec![false; w * h];
        cells.par_chunks_mut(w).enumerate().for_each(|(v, row)| {
            let Some(cy) = v.checked_sub(pad) else { return };
            for fy in cy * k..(cy * k + k).min(wy) {
                for fx in 0..wx {
                    let (Ok(x), Ok(y)) = (u32::try_from(fx), u32::try_from(fy)) else {
                        continue;
                    };
                    if part.covers(x, y)
                        && let Some(c) = row.get_mut(fx / k + pad)
                    {
                        *c = true;
                    }
                }
            }
        });
        cells.iter().any(|&p| p).then_some(Self {
            k,
            q,
            pad,
            w,
            h,
            part: cells,
        })
    }

    /// Whether cell `i` is the part's: off the work, it is not.
    fn is_part(&self, i: usize) -> bool {
        self.part.get(i).copied().unwrap_or(false)
    }

    /// The cells a tool of `radius` does not reach that count, each more
    /// than `near` from the part ([the kinds that count](self)).
    fn unreached_counted(&self, radius: f64, near: f64) -> Vec<bool> {
        let (w, h, q) = (self.w, self.h, self.q);
        let n = w * h;
        let to_part = edt(&self.part, w, h);
        let away = |i: usize| {
            to_part
                .get(i)
                .map_or(f64::INFINITY, |d| f64::from(*d).sqrt() * q)
        };
        // Where the tool's centre stands clear of the part, and what it
        // reaches from there: short of its radius by a margin, so a cell on
        // the edge of what it reaches, where the material may stand, is not
        // taken as reached; where the centre itself stands, it is, however
        // small the tool beside the margin.
        let centre: Vec<bool> = (0..n).map(|i| away(i) >= radius).collect();
        let to_centre = edt(&centre, w, h);
        let from_centre = |i: usize| {
            to_centre
                .get(i)
                .map_or(f64::INFINITY, |d| f64::from(*d).sqrt() * q)
        };
        let reaches = (radius - near.max(q)).max(0.0);
        let unreached: Vec<bool> = (0..n)
            .map(|i| !self.is_part(i) && from_centre(i) > reaches)
            .collect();
        // What is round the part, and each hole through it: whether the tool
        // fits in it anywhere.
        let outside = self.flood_from_edge();
        let (hole_of, hole_fits) = self.holes(&outside, &centre);
        // Each piece of what the tool does not reach: whether it counts.
        let mut counted = vec![false; n];
        let mut seen = vec![false; n];
        let mut stamp = vec![0_u32; n];
        let mut id = 0_u32;
        for start in 0..n {
            let fresh = unreached.get(start).copied().unwrap_or(false)
                && !seen.get(start).copied().unwrap_or(true);
            if !fresh {
                continue;
            }
            let cells = self.component(&unreached, &mut seen, start);
            id += 1;
            let deepest = cells
                .iter()
                .map(|&i| from_centre(i) - radius)
                .fold(f64::NEG_INFINITY, f64::max);
            let too_narrow_a_hole = hole_of
                .get(start)
                .copied()
                .flatten()
                .is_some_and(|hole| !hole_fits.get(hole).copied().unwrap_or(false));
            let counts = too_narrow_a_hole
                || deepest > radius
                || self.pieces_touched(&cells, &mut stamp, id) >= 2;
            if counts {
                for &i in cells.iter().filter(|&&i| away(i) > near) {
                    if let Some(c) = counted.get_mut(i) {
                        *c = true;
                    }
                }
            }
        }
        counted
    }

    /// The cells not the part's that are joined to the work's edge through
    /// others not the part's, side to side.
    fn flood_from_edge(&self) -> Vec<bool> {
        let (w, h) = (self.w, self.h);
        let mut out = vec![false; w * h];
        let mut stack: Vec<usize> = (0..w)
            .flat_map(|x| [x, (h - 1) * w + x])
            .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]))
            .filter(|&i| !self.is_part(i))
            .collect();
        for &i in &stack {
            if let Some(o) = out.get_mut(i) {
                *o = true;
            }
        }
        while let Some(i) = stack.pop() {
            for n in sides(i, w, h) {
                if !self.is_part(n)
                    && let Some(o) = out.get_mut(n).filter(|o| !**o)
                {
                    *o = true;
                    stack.push(n);
                }
            }
        }
        out
    }

    /// Which hole through the part each cell is in, by number, where it is
    /// in one, and for each hole whether a tool's centre stands anywhere in
    /// it: `centre` says where one does.
    fn holes(&self, outside: &[bool], centre: &[bool]) -> (Vec<Option<usize>>, Vec<bool>) {
        let (w, h) = (self.w, self.h);
        let free = |i: usize| !self.is_part(i) && !outside.get(i).copied().unwrap_or(true);
        let mut of: Vec<Option<usize>> = vec![None; w * h];
        let mut fits = Vec::new();
        for start in 0..w * h {
            if !free(start) || of.get(start).is_some_and(Option::is_some) {
                continue;
            }
            let hole = fits.len();
            let mut any = false;
            if let Some(o) = of.get_mut(start) {
                *o = Some(hole);
            }
            let mut stack = vec![start];
            while let Some(i) = stack.pop() {
                any |= centre.get(i).copied().unwrap_or(false);
                for n in sides(i, w, h) {
                    if free(n)
                        && let Some(o) = of.get_mut(n).filter(|o| o.is_none())
                    {
                        *o = Some(hole);
                        stack.push(n);
                    }
                }
            }
            fits.push(any);
        }
        (of, fits)
    }

    /// The cells of `set` joined to `start` side to side, each marked `seen`.
    fn component(&self, set: &[bool], seen: &mut [bool], start: usize) -> Vec<usize> {
        let mut cells = vec![start];
        if let Some(s) = seen.get_mut(start) {
            *s = true;
        }
        let mut k = 0;
        while let Some(&i) = cells.get(k) {
            k += 1;
            for n in sides(i, self.w, self.h) {
                if set.get(n).copied().unwrap_or(false)
                    && let Some(s) = seen.get_mut(n).filter(|s| !**s)
                {
                    *s = true;
                    cells.push(n);
                }
            }
        }
        cells
    }

    /// How many separate pieces of the part, joined side or corner, `cells`
    /// touch, side or corner: two at most, which is all that is asked.
    /// `stamp` marks what is found, by `id`, which must be new each time.
    fn pieces_touched(&self, cells: &[usize], stamp: &mut [u32], id: u32) -> usize {
        let (w, h) = (self.w, self.h);
        let (touched, joined) = (2 * id, 2 * id + 1);
        let mut contact = Vec::new();
        for &i in cells {
            for n in round(i, w, h) {
                if self.is_part(n)
                    && let Some(s) = stamp.get_mut(n).filter(|s| **s != touched)
                {
                    *s = touched;
                    contact.push(n);
                }
            }
        }
        let mut pieces = 0;
        for &c in &contact {
            if stamp.get(c) != Some(&touched) {
                continue;
            }
            pieces += 1;
            if pieces >= 2 {
                break;
            }
            let mut stack = vec![c];
            if let Some(s) = stamp.get_mut(c) {
                *s = joined;
            }
            while let Some(i) = stack.pop() {
                for n in round(i, w, h) {
                    if let Some(s) = stamp.get_mut(n).filter(|s| **s == touched) {
                        *s = joined;
                        stack.push(n);
                    }
                }
            }
        }
        pieces
    }

    /// The cell of the work grid cell `(ix, iy)` is in, its window's first
    /// cell at `(ax, ay)`: `None` off the work.
    fn cell_of(&self, ix: u32, iy: u32, (ax, ay): (u32, u32)) -> Option<usize> {
        let at = |g: u32, a: u32| {
            let off = i64::from(g) - i64::from(a);
            let k = i64::try_from(self.k).ok()?;
            usize::try_from(off.div_euclid(k) + i64::try_from(self.pad).ok()?).ok()
        };
        let (u, v) = (at(ix, ax)?, at(iy, ay)?);
        (u < self.w && v < self.h).then_some(v * self.w + u)
    }

    /// The grid's cells, `n` across and down, that the cells `counted` of
    /// the work cover, the window's first cell at `(ax, ay)`: `None` where
    /// none is counted, or none is on the grid.
    fn on_grid(
        &self,
        counted: &[bool],
        (ax, ay): (u32, u32),
        (nx, ny): (u32, u32),
    ) -> Option<CellRect> {
        let (mut lo, mut hi) = ((usize::MAX, usize::MAX), (0, 0));
        for (i, _) in counted.iter().enumerate().filter(|(_, c)| **c) {
            let (u, v) = (i % self.w, i / self.w);
            lo = (lo.0.min(u), lo.1.min(v));
            hi = (hi.0.max(u), hi.1.max(v));
        }
        if lo.0 == usize::MAX {
            return None;
        }
        let (k, pad) = (i64::try_from(self.k).ok()?, i64::try_from(self.pad).ok()?);
        // The first of the grid's cells in work cell `c`, the window's first
        // at `a`: off the grid, perhaps, either side.
        let first = |c: usize, a: u32| Some(i64::from(a) + (i64::try_from(c).ok()? - pad) * k);
        let (x0, y0) = (first(lo.0, ax)?, first(lo.1, ay)?);
        let (x1, y1) = (first(hi.0, ax)? + k - 1, first(hi.1, ay)? + k - 1);
        if x1 < 0 || y1 < 0 || x0 >= i64::from(nx) || y0 >= i64::from(ny) {
            return None;
        }
        let clip = |v: i64, n: u32| u32::try_from(v.clamp(0, i64::from(n) - 1)).ok();
        Some(CellRect {
            x0: clip(x0, nx)?,
            y0: clip(y0, ny)?,
            x1: clip(x1, nx)?,
            y1: clip(y1, ny)?,
        })
    }
}

/// Squared distance, in cells, from each cell of a `w` by `h` grid to the
/// nearest of `feature`'s, from centre to centre: a great deal where there
/// is none. Exact: each column's distance down it, then each row's lower
/// envelope of the parabolas those give (Felzenszwalb and Huttenlocher).
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn edt(feature: &[bool], w: usize, h: usize) -> Vec<f32> {
    const FAR: f64 = 1.0e20;
    let is = |i: usize| feature.get(i).copied().unwrap_or(false);
    // Down each column: the squared distance to the nearest in it.
    let mut g = vec![FAR; w * h];
    for x in 0..w {
        let mut last: Option<usize> = None;
        for y in 0..h {
            let i = y * w + x;
            if is(i) {
                last = Some(y);
            }
            if let (Some(l), Some(c)) = (last, g.get_mut(i)) {
                *c = ((y - l) * (y - l)) as f64;
            }
        }
        let mut next: Option<usize> = None;
        for y in (0..h).rev() {
            let i = y * w + x;
            if is(i) {
                next = Some(y);
            }
            if let (Some(n), Some(c)) = (next, g.get_mut(i)) {
                *c = c.min(((n - y) * (n - y)) as f64);
            }
        }
    }
    // Along each row, on its own.
    let mut out = vec![0.0_f32; w * h];
    out.par_chunks_mut(w)
        .zip(g.par_chunks(w))
        .for_each(|(row, f)| row_envelope(f, row, FAR));
    out
}

/// One row of [`edt`]: `f`, each cell's squared distance down its column,
/// into `row`, each cell's squared distance to the nearest of all, no more
/// than `far`.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn row_envelope(f: &[f64], row: &mut [f32], far: f64) {
    let n = f.len();
    let at = |i: usize| f.get(i).copied().unwrap_or(far);
    // Where the parabola from `a` and the one from `b` meet.
    let meet = |a: usize, b: usize| {
        ((at(b) + (b * b) as f64) - (at(a) + (a * a) as f64)) / (2.0 * (b as f64 - a as f64))
    };
    // The parabolas of the lower envelope, each with where it begins.
    let mut v: Vec<usize> = Vec::with_capacity(n);
    let mut z: Vec<f64> = Vec::with_capacity(n + 1);
    v.push(0);
    z.push(f64::NEG_INFINITY);
    for qx in 1..n {
        let mut s = v.last().map_or(f64::NEG_INFINITY, |&a| meet(a, qx));
        // The first begins at minus infinity, which nothing is at or below.
        while z.last().is_some_and(|&b| s <= b) {
            v.pop();
            z.pop();
            s = v.last().map_or(f64::NEG_INFINITY, |&a| meet(a, qx));
        }
        v.push(qx);
        z.push(s);
    }
    let mut j = 0;
    for (qx, cell) in row.iter_mut().enumerate() {
        while z.get(j + 1).is_some_and(|&b| b < qx as f64) {
            j += 1;
        }
        let from = v.get(j).copied().unwrap_or(0);
        let d = qx as f64 - from as f64;
        *cell = (d * d + at(from)).min(far) as f32;
    }
}

/// The cells beside cell `i` of a `w` by `h` grid, side to side.
fn sides(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then(|| i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then(|| i + w),
    ]
    .into_iter()
    .flatten()
}

/// The cells round cell `i` of a `w` by `h` grid, side or corner.
fn round(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    (y.saturating_sub(1)..=(y + 1).min(h - 1))
        .flat_map(move |ny| (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |nx| ny * w + nx))
        .filter(move |&n| n != i)
}
