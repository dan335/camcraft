//! A later setup's start, carried from what earlier setups removed: a trial
//! for decision 0079, wired into nothing.
//!
//! The carried start is the later setup's own fresh blocks, less the region
//! each earlier setup removed, turned from the earlier setup's frame into the
//! later one and resampled once onto the later setup's grid. What an earlier
//! setup removed is its final stock against its own fresh blocks: over each of
//! its columns, from the top it was cut to up to the top of its block. Nothing
//! outside its blocks is removed.
//!
//! - **Upright** (the later Z along the earlier Z, either way: a flip, or the
//!   part turned on the table): each later column reads the earlier column
//!   under it. Heights are carried exactly, but for the `f32` they are kept
//!   in. A later column between earlier ones takes only what all the earlier
//!   columns round it removed.
//! - **Side** (the later Z along the earlier X or Y): each later column is a
//!   line across the earlier grid at one earlier height. An earlier column
//!   says whether the point of the line over it was removed; a run of such
//!   columns is removed from the first to the last, and never past them. So
//!   heights are quantised to the earlier grid and always toward more
//!   material, by less than a cell of it. A line between two earlier rows
//!   takes only what both rows removed.
//!
//! Rows are carried in parallel and joined in order, and only comparisons and
//! exact index arithmetic decide anything, so the result is the same to the
//! bit on any number of threads and on any platform.

use camcraft_geom::heightmap::{cell_index, narrow};
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::Stock;
use super::under::{RowBuilder, UnderBuilder};

/// How far a position may be from a grid node, in cells, and still be on it.
const ON_NODE: f64 = 1.0e-9;

/// An axis-aligned turn and a shift, from an earlier setup's frame into a later
/// one's: the later coordinate `i` is `sign[i]` times the earlier coordinate
/// `axis[i]`, plus `shift[i]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Turn {
    pub(crate) axis: [usize; 3],
    pub(crate) sign: [f64; 3],
    pub(crate) shift: DVec3,
}

impl Turn {
    /// The turn and shift that leave everything where it is.
    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Self {
            axis: [0, 1, 2],
            sign: [1.0; 3],
            shift: DVec3::ZERO,
        }
    }

    /// Every one of the 24 turns that keep a solid as it is (no mirror), with
    /// `shift`.
    #[cfg(test)]
    pub(crate) fn all(shift: DVec3) -> Vec<Self> {
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut out = Vec::new();
        for axis in perms {
            for s in 0..8_u32 {
                let sign = [0, 1, 2].map(|k| if s >> k & 1 == 1 { -1.0 } else { 1.0 });
                let t = Self { axis, sign, shift };
                if t.is_turn() {
                    out.push(t);
                }
            }
        }
        out
    }

    /// Whether it is a turn: the axes each once, each sign one way or the
    /// other, and no mirror.
    pub(crate) fn is_turn(&self) -> bool {
        let mut seen = [false; 3];
        for &a in &self.axis {
            match seen.get_mut(a) {
                Some(s) if !*s => *s = true,
                _ => return false,
            }
        }
        if self
            .sign
            .iter()
            .any(|s| s.abs().to_bits() != 1.0_f64.to_bits())
        {
            return false;
        }
        // The permutation's parity times the signs.
        let [a, b, c] = self.axis;
        let inversions = usize::from(a > b) + usize::from(a > c) + usize::from(b > c);
        let parity = if inversions % 2 == 0 { 1.0 } else { -1.0 };
        parity * self.sign.iter().product::<f64>() > 0.0
    }

    /// Earlier point `p` in the later frame.
    pub(crate) fn apply(&self, p: DVec3) -> DVec3 {
        let p = p.to_array();
        DVec3::from_array([0, 1, 2].map(|i| {
            let (a, s) = self.at(i);
            s * p.get(a).copied().unwrap_or(0.0)
                + self.shift.to_array().get(i).copied().unwrap_or(0.0)
        }))
    }

    /// Later coordinate `i` at `q`, as the earlier coordinate it is.
    pub(crate) fn back(&self, i: usize, q: f64) -> f64 {
        let (_, s) = self.at(i);
        s * (q - self.shift.to_array().get(i).copied().unwrap_or(0.0))
    }

    /// Earlier coordinate `e` along the earlier axis later axis `i` is, in the
    /// later frame.
    pub(crate) fn forth(&self, i: usize, e: f64) -> f64 {
        let (_, s) = self.at(i);
        s * e + self.shift.to_array().get(i).copied().unwrap_or(0.0)
    }

    /// The earlier axis later axis `i` is, and which way.
    fn at(&self, i: usize) -> (usize, f64) {
        (
            self.axis.get(i).copied().unwrap_or(i),
            self.sign.get(i).copied().unwrap_or(1.0),
        )
    }
}

/// What an earlier setup removed: its final stock, the fresh blocks it was
/// made from (`(min, max, top)`, on its floor, as [`Stock::from_boxes`] takes
/// them), and the turn from its frame into the later one's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Removed<'a> {
    pub(crate) after: &'a Stock,
    pub(crate) blocks: &'a [(DVec2, DVec2, f64)],
    pub(crate) turn: Turn,
}

/// `v` rounded to an `f32` at or above it.
pub(crate) fn up(v: f64) -> f32 {
    let f = narrow(v);
    if f64::from(f) < v { f.next_up() } else { f }
}

/// `v` rounded to an `f32` at or below it.
pub(crate) fn down(v: f64) -> f32 {
    let f = narrow(v);
    if f64::from(f) > v { f.next_down() } else { f }
}

/// An earlier setup's grid and what it removed over each of its columns.
struct Earlier<'a> {
    data: &'a [f32],
    n: [u32; 2],
    origin: [f64; 2],
    pitch: f64,
    /// Each block's columns, first and last on each axis, and its top as a
    /// fresh stock holds it.
    blocks: Vec<([u32; 2], [u32; 2], f32)>,
}

impl<'a> Earlier<'a> {
    fn new(r: &Removed<'a>) -> Self {
        let f = r.after.field();
        let (n, origin, pitch) = ([f.nx(), f.ny()], f.origin().to_array(), f.pitch());
        // As `Stock::from_boxes` lays its blocks on its grid.
        let span = |lo: f64, hi: f64, o: f64, n: u32| {
            (
                cell_index(((lo - o) / pitch + 1.0e-9).floor(), n),
                cell_index(((hi - o) / pitch - 1.0e-9).ceil(), n),
            )
        };
        let blocks = r
            .blocks
            .iter()
            .map(|&(lo, hi, top)| {
                let (x0, x1) = span(lo.x, hi.x, origin[0], n[0]);
                let (y0, y1) = span(lo.y, hi.y, origin[1], n[1]);
                ([x0, y0], [x1, y1], narrow(top))
            })
            .collect();
        Self {
            data: f.data(),
            n,
            origin,
            pitch,
            blocks,
        }
    }

    /// What was removed over column `(ix, iy)`, as `(cut to, block top)`, or
    /// `None` where nothing was.
    #[inline]
    fn removed(&self, ix: u32, iy: u32) -> Option<(f32, f32)> {
        let top = self
            .blocks
            .iter()
            .filter(|(lo, hi, _)| (lo[0]..=hi[0]).contains(&ix) && (lo[1]..=hi[1]).contains(&iy))
            .map(|b| b.2)
            .reduce(f32::max)?;
        let h = *self
            .data
            .get(iy as usize * self.n[0] as usize + ix as usize)?;
        (h < top).then_some((h, top))
    }

    /// What every one of the columns `xs` by `ys` removed.
    fn removed_by_all(&self, xs: (u32, u32), ys: (u32, u32)) -> Option<(f32, f32)> {
        let mut out: Option<(f32, f32)> = None;
        for iy in [ys.0, ys.1] {
            for ix in [xs.0, xs.1] {
                let (h, t) = self.removed(ix, iy)?;
                out = Some(out.map_or((h, t), |(a, b)| (a.max(h), b.min(t))));
            }
        }
        out.filter(|(h, t)| h < t)
    }

    /// The earlier nodes along `axis` either side of `c`, the same twice when
    /// `c` is on one, or `None` off the grid.
    fn nodes(&self, axis: usize, c: f64) -> Option<(u32, u32)> {
        let (o, n) = (*self.origin.get(axis)?, *self.n.get(axis)?);
        let f = (c - o) / self.pitch;
        let last = f64::from(n - 1);
        let r = f.round();
        if (f - r).abs() <= ON_NODE && (0.0..=last).contains(&r) {
            let i = cell_index(r, n);
            return Some((i, i));
        }
        if !(f > 0.0 && f < last) {
            return None;
        }
        let i = cell_index(f.floor(), n);
        Some((i, i + 1))
    }

    /// Earlier coordinate of node `k` along `axis`.
    fn at(&self, axis: usize, k: u32) -> f64 {
        self.origin.get(axis).copied().unwrap_or(0.0) + f64::from(k) * self.pitch
    }
}

/// The later grid: its size, origin and pitch.
#[derive(Clone, Copy)]
struct Later {
    n: [u32; 2],
    origin: [f64; 2],
    pitch: f64,
}

impl Later {
    fn count(&self, axis: usize) -> u32 {
        self.n.get(axis).copied().unwrap_or(0)
    }

    fn at(&self, axis: usize, k: u32) -> f64 {
        self.origin.get(axis).copied().unwrap_or(0.0) + f64::from(k) * self.pitch
    }
}

/// What a side carry removes, for each later line whose columns share one
/// earlier row: `(the column along the line, lo, hi)` sorted by column, then
/// upward.
struct Side {
    /// The later axis along which lines are counted: the columns of a line
    /// share their index on it.
    line_axis: usize,
    lines: Vec<Vec<(u32, f32, f32)>>,
}

/// What earlier setup `r` removed seen from the side, line by line of the later
/// grid.
fn side(r: &Removed<'_>, e: &Earlier<'_>, later: Later) -> Side {
    let t = r.turn;
    // The earlier axis that runs along the later columns, and which later axis
    // (X or Y) is the earlier height; the other is the earlier row.
    let along = t.at(2).0;
    let iz = if t.at(0).0 == 2 { 0 } else { 1 };
    let iu = 1 - iz;
    let across = t.at(iu).0;
    let nz = later.count(iz);
    // The earlier height of each later column of a line, rising; and which
    // column each is.
    let mut heights: Vec<(f64, u32)> = (0..nz).map(|j| (t.back(iz, later.at(iz, j)), j)).collect();
    heights.sort_by(|a, b| a.0.total_cmp(&b.0));
    let zs: Vec<f64> = heights.iter().map(|h| h.0).collect();
    let column: Vec<u32> = heights.iter().map(|h| h.1).collect();
    let n_along = e.n.get(along).copied().unwrap_or(0);
    let line = |g: u32| -> Vec<(u32, f32, f32)> {
        let mut out = Vec::new();
        let Some(rows) = e.nodes(across, t.back(iu, later.at(iu, g))) else {
            return out;
        };
        let node = |k: u32, row: u32| {
            if along == 0 {
                e.removed(k, row)
            } else {
                e.removed(row, k)
            }
        };
        // First rank whose height is over `v`, walked from where it was.
        let walk = |mut i: usize, v: f32| {
            let v = f64::from(v);
            while i > 0 && zs.get(i - 1).is_some_and(|&z| z > v) {
                i -= 1;
            }
            while zs.get(i).is_some_and(|&z| z <= v) {
                i += 1;
            }
            i
        };
        let mut start = vec![u32::MAX; zs.len()];
        let mut cursors = [[0_usize; 2]; 2];
        let (mut a, mut b) = (0_usize, 0_usize);
        let close = |out: &mut Vec<(u32, f32, f32)>, rank: usize, last: u32, start: &mut [u32]| {
            let Some(s) = start.get_mut(rank) else {
                return;
            };
            let first = std::mem::replace(s, u32::MAX);
            if first < last {
                let (p, q) = (
                    t.forth(2, e.at(along, first)),
                    t.forth(2, e.at(along, last)),
                );
                let (lo, hi) = (up(p.min(q)), down(p.max(q)));
                if lo < hi
                    && let Some(&j) = column.get(rank)
                {
                    out.push((j, lo, hi));
                }
            }
        };
        for k in 0..=n_along {
            // The ranks the line's point over node `k` was removed at: by
            // every row it lies between.
            let (c, d) = if k == n_along {
                (0, 0)
            } else {
                let mut range = (0, zs.len());
                let both = if rows.0 == rows.1 { 1 } else { 2 };
                for (w, row) in [rows.0, rows.1].into_iter().enumerate().take(both) {
                    let cur = cursors.get_mut(w).map_or([0, 0], |c| *c);
                    match node(k, row) {
                        Some((h, top)) => {
                            let lo = walk(cur[0], h);
                            let hi = walk(cur[1], top);
                            if let Some(c) = cursors.get_mut(w) {
                                *c = [lo, hi];
                            }
                            range = (range.0.max(lo), range.1.min(hi));
                        }
                        None => range = (0, 0),
                    }
                }
                if range.0 < range.1 { range } else { (0, 0) }
            };
            // Runs that end at the node before: in the old ranks, not the new.
            if k > 0 {
                for rank in (a..b.min(c)).chain(a.max(d)..b) {
                    close(&mut out, rank, k - 1, &mut start);
                }
            }
            // Runs that start here.
            for rank in (c..d.min(a)).chain(c.max(b)..d) {
                if let Some(s) = start.get_mut(rank) {
                    *s = k;
                }
            }
            (a, b) = (c, d);
        }
        out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
        out
    };
    Side {
        line_axis: iu,
        lines: (0..later.count(iu)).into_par_iter().map(line).collect(),
    }
}

/// How an earlier setup's removal is read, made ready once.
enum Reader<'a> {
    Upright {
        e: Earlier<'a>,
        turn: Turn,
        /// For each later column along X, then each row along Y, the earlier
        /// nodes either side of it on the earlier axis it is.
        xs: Vec<Option<(u32, u32)>>,
        ys: Vec<Option<(u32, u32)>>,
    },
    Side(Side),
}

/// The later setup's start, carried from `fresh`, its own fresh blocks as a
/// stock, less what each of `removed` removed: the tops and what is beneath,
/// row by row. `None` when a turn is not one.
pub(crate) fn carry(fresh: &Stock, removed: &[Removed<'_>]) -> Option<UnderBuilder> {
    let f = fresh.field();
    let later = Later {
        n: [f.nx(), f.ny()],
        origin: f.origin().to_array(),
        pitch: f.pitch(),
    };
    let floor = narrow(fresh.floor());
    let mut readers = Vec::with_capacity(removed.len());
    for r in removed {
        if !r.turn.is_turn() {
            return None;
        }
        let e = Earlier::new(r);
        let t = r.turn;
        readers.push(if t.at(2).0 == 2 {
            let table = |i: usize| -> Vec<Option<(u32, u32)>> {
                (0..later.count(i))
                    .map(|k| e.nodes(t.at(i).0, t.back(i, later.at(i, k))))
                    .collect()
            };
            let (xs, ys) = (table(0), table(1));
            Reader::Upright { e, turn: t, xs, ys }
        } else {
            Reader::Side(side(r, &e, later))
        });
    }
    let nx = later.n[0] as usize;
    let row = |(iy, tops): (usize, &[f32])| -> RowBuilder {
        let mut b = RowBuilder::solid(tops, floor);
        let Ok(iy) = u32::try_from(iy) else {
            return b;
        };
        for reader in &readers {
            match reader {
                Reader::Upright { e, turn, xs, ys } => {
                    let Some(Some(y)) = ys.get(iy as usize) else {
                        continue;
                    };
                    for (ix, x) in (0..).zip(xs) {
                        let Some(x) = *x else {
                            continue;
                        };
                        let (ex, ey) = if turn.axis[0] == 0 { (x, *y) } else { (*y, x) };
                        if let Some((h, top)) = e.removed_by_all(ex, ey) {
                            let (p, q) =
                                (turn.forth(2, f64::from(h)), turn.forth(2, f64::from(top)));
                            b.remove(ix, up(p.min(q)), down(p.max(q)));
                        }
                    }
                }
                Reader::Side(s) => {
                    if s.line_axis == 1 {
                        // The row is one line: its removals in column order.
                        for &(ix, lo, hi) in s.lines.get(iy as usize).map_or(&[][..], Vec::as_slice)
                        {
                            b.remove(ix, lo, hi);
                        }
                    } else {
                        for (ix, line) in (0..).zip(&s.lines) {
                            let first = line.partition_point(|v| v.0 < iy);
                            for &(_, lo, hi) in line
                                .get(first..)
                                .unwrap_or_default()
                                .iter()
                                .take_while(|v| v.0 == iy)
                            {
                                b.remove(ix, lo, hi);
                            }
                        }
                    }
                }
            }
        }
        b
    };
    let rows = f.data().par_chunks(nx).enumerate().map(row).collect();
    Some(UnderBuilder {
        nx: later.n[0],
        floor,
        rows,
    })
}

/// The carried start's top as a stock on `fresh`'s grid.
pub(crate) fn top_stock(fresh: &Stock, built: &UnderBuilder) -> Stock {
    let mut s = fresh.clone();
    let tops = built.tops();
    let data = s.field.data_mut();
    if data.len() == tops.len() {
        data.copy_from_slice(&tops);
    }
    s
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]
mod tests;
