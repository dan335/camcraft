//! A later setup's start, carried from what earlier setups removed (decision
//! 0079), and the grid a carrying setup is best laid on.
//!
//! The carried start is the later setup's own fresh blocks, less the region
//! each earlier setup removed, turned from the earlier setup's frame into the
//! later one and resampled once onto the later setup's grid. What an earlier
//! setup removed is its final stock against its own fresh blocks: over each of
//! its columns, from the top it was cut to up to the top of its blocks there,
//! and only within its blocks as they truly are, not as its grid grows them
//! outward to whole cells. The later grid grows its own fresh blocks so too,
//! up to a cell past their edges; a later column there takes what was removed
//! at the nearest point of the blocks, so that where the earlier setup cut a
//! block's edge away, no wall a cell thick stands past it.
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
//!   material. A line between two earlier rows takes only what both rows
//!   removed.
//!
//! Nothing is ever read as less material than is there. Every point carried
//! as material lies within one earlier cell, measured across the earlier
//! frame, of material that is there; where the later columns lie on the
//! earlier nodes (upright) or rows (side), the over-read along a column is at
//! most one earlier cell too, and upright it is none. [`lined_up`] gives the
//! later grid that lies on them wherever one can.
//!
//! A chain (B started from A, C starts from B) names every earlier setup the
//! later one follows, each with its own stock and turn: C takes what A
//! removed from A's grid and what B removed from B's. What lies beneath an
//! earlier stock is not read, only its tops: beneath it lies what the setups
//! before it removed, which the chain names itself.
//!
//! Rows are carried in parallel in bands of a fixed size and joined in order,
//! and only comparisons and exact index arithmetic decide anything, so the
//! result is the same to the bit on any number of threads and on any platform.

use camcraft_geom::heightmap::{HeightMap, cell_index, narrow};
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::under::{RowBuilder, UnderBuilder};
use super::{Stock, StockError, laid_span};

/// How far a position may be from a grid node, in cells, and still be on it.
const ON_NODE: f64 = 1.0e-9;

/// Rows of the later grid carried together: fixed, so what is worked out
/// does not depend on the number of threads.
const BAND: u32 = 16;

/// An axis-aligned turn and a shift, from an earlier setup's frame into a later
/// one's: the later coordinate `i` is `sign[i]` times the earlier coordinate
/// `axis[i]`, plus `shift[i]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    /// The earlier axis each later axis is.
    pub axis: [usize; 3],
    /// Which way along it: `1.0` or `-1.0`.
    pub sign: [f64; 3],
    /// Where the earlier origin is in the later frame.
    pub shift: DVec3,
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
    pub fn is_turn(&self) -> bool {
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

    /// Whether the later Z is along the earlier Z, either way: a flip, or the
    /// part turned on the table, rather than stood on a side.
    pub fn upright(&self) -> bool {
        self.at(2).0 == 2
    }

    /// Earlier point `p` in the later frame.
    pub fn apply(&self, p: DVec3) -> DVec3 {
        let p = p.to_array();
        DVec3::from_array(
            [0, 1, 2].map(|i| self.forth(i, p.get(self.at(i).0).copied().unwrap_or(0.0))),
        )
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
/// made from (`(min, max, top)`, on the stock's floor, as
/// [`Stock::from_boxes`] takes them), and the turn from its frame into the
/// later one's. Its removal is clipped to these blocks as they are, and to
/// the stock's floor.
#[derive(Debug, Clone, Copy)]
pub struct Removed<'a> {
    /// The earlier setup's stock when it is done. Only its tops are read.
    pub after: &'a Stock,
    /// The fresh blocks it began as.
    pub blocks: &'a [(DVec2, DVec2, f64)],
    /// From its frame into the later setup's.
    pub turn: Turn,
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

/// Coordinate `axis` (0 or 1) of `v`.
fn coord(v: DVec2, axis: usize) -> f64 {
    if axis == 0 { v.x } else { v.y }
}

/// An earlier setup's grid and what it removed over each of its columns.
struct Earlier<'a> {
    data: &'a [f32],
    n: [u32; 2],
    origin: [f64; 2],
    pitch: f64,
    /// Each block's columns, first and last on each axis, and its top, as
    /// [`Stock::from_boxes`] lays it on the grid.
    laid: Vec<([u32; 2], [u32; 2], f32)>,
    /// The blocks as they are.
    blocks: &'a [(DVec2, DVec2, f64)],
    floor: f64,
}

impl<'a> Earlier<'a> {
    fn new(r: &Removed<'a>) -> Self {
        let f = r.after.top();
        let (n, origin, pitch) = ([f.nx(), f.ny()], f.origin().to_array(), f.pitch());
        // As `Stock::from_boxes` lays its blocks on its grid.
        let span = |lo: f64, hi: f64, o: f64, n: u32| laid_span(lo, hi, o, pitch, n);
        let laid = r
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
            laid,
            blocks: r.blocks,
            floor: r.after.floor(),
        }
    }

    /// What was removed over column `(ix, iy)`, as `(cut to, block top)`, or
    /// `None` where nothing was.
    #[inline]
    fn removed(&self, ix: u32, iy: u32) -> Option<(f32, f32)> {
        let top = self
            .laid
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

    /// What every one of the earlier columns `nx` by `ny` removed, as `(lo,
    /// hi)` in earlier Z, clipped to the floor and to `top`, the top of the
    /// blocks over the point they are round.
    fn removed_at(&self, nx: (u32, u32), ny: (u32, u32), top: f64) -> Option<(f64, f64)> {
        let (h, laid) = self.removed_by_all(nx, ny)?;
        let (lo, hi) = (f64::from(h).max(self.floor), f64::from(laid).min(top));
        (lo < hi).then_some((lo, hi))
    }

    /// What was removed over earlier point `p` (earlier X and Y), outside
    /// every block, for a later column there: a later grid grows its blocks
    /// to whole cells, so a later fresh block holds material up to a later
    /// cell past their edges. Such a column takes what was removed at the
    /// nearest point of each block within `reach` of `p` along both axes,
    /// the least of them, so that where the earlier setup cut a block's edge
    /// away the column past it is cut as the edge was, and where it did not,
    /// keeps its material. `None` where no block is that near or one of them
    /// had nothing removed at that point.
    fn removed_past(&self, p: DVec2, reach: f64) -> Option<(f64, f64)> {
        let mut out: Option<(f64, f64)> = None;
        for &(lo, hi, top) in self.blocks {
            let q = p.clamp(lo, hi);
            if (q - p).abs().max_element() >= reach {
                continue;
            }
            let (Some(nx), Some(ny)) = (self.nodes(0, q.x), self.nodes(1, q.y)) else {
                return None;
            };
            let (a, b) = self.removed_at(nx, ny, top)?;
            out = Some(out.map_or((a, b), |(lo, hi)| (lo.max(a), hi.min(b))));
        }
        out.filter(|(lo, hi)| lo < hi)
    }

    /// Whether some block's extent along grid axis `axis` comes within
    /// `reach` of `c`.
    fn near(&self, axis: usize, c: f64, reach: f64) -> bool {
        self.blocks
            .iter()
            .any(|&(lo, hi, _)| (c.clamp(coord(lo, axis), coord(hi, axis)) - c).abs() < reach)
    }

    /// `c`, a coordinate along grid axis `axis` outside every block's extent
    /// along it, moved onto the nearest block's end, if one is within
    /// `reach`: the side carry's line past the blocks, as
    /// [`Earlier::removed_past`] takes a column upright. `None` where none
    /// is that near, or blocks either side are, whose ends differ.
    fn onto_blocks(&self, axis: usize, c: f64, reach: f64) -> Option<f64> {
        let mut out: Option<f64> = None;
        for &(lo, hi, _) in self.blocks {
            let q = c.clamp(coord(lo, axis), coord(hi, axis));
            if (q - c).abs() >= reach {
                continue;
            }
            match out {
                Some(o) if o.to_bits() != q.to_bits() => return None,
                _ => out = Some(q),
            }
        }
        out
    }

    /// The blocks over coordinate `c` along grid axis `axis`, their ends
    /// included: each one's extent along the other grid axis, and its top.
    fn blocks_at(&self, axis: usize, c: f64) -> Vec<(f64, f64, f64)> {
        let other = 1 - axis.min(1);
        self.blocks
            .iter()
            .filter(|(lo, hi, _)| coord(*lo, axis) <= c && c <= coord(*hi, axis))
            .map(|&(lo, hi, top)| (coord(lo, other), coord(hi, other), top))
            .collect()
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

/// A run of removed nodes along a line, `first` to `last`, at the earlier
/// height of later column `j`, clipped to the blocks over the line as they
/// are and to the earlier floor, onto `out` as `(j, lo, hi)` in later Z.
struct Clip<'b> {
    turn: Turn,
    floor: f64,
    /// The blocks over the line: each one's extent along it, and its top.
    blocks: &'b [(f64, f64, f64)],
}

impl Clip<'_> {
    fn push(&self, out: &mut Vec<(u32, f32, f32)>, j: u32, z: f64, run: (f64, f64)) {
        for &(lo, hi, top) in self.blocks {
            if !(self.floor <= z && z <= top) {
                continue;
            }
            let (a, b) = (run.0.max(lo), run.1.min(hi));
            if a >= b {
                continue;
            }
            let (p, q) = (self.turn.forth(2, a), self.turn.forth(2, b));
            let (lo, hi) = (up(p.min(q)), down(p.max(q)));
            if lo < hi {
                out.push((j, lo, hi));
            }
        }
    }
}

/// What a side carry removes, for each later line whose columns share one
/// earlier row: `(the column along the line, lo, hi)` in column order.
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
    // The earlier height of each later column of a line, rising, the rank of
    // each: rising with the column, or falling, as the turn has it.
    let rising = t.at(iz).1 > 0.0;
    let column = |rank: usize| -> u32 {
        let rank = u32::try_from(rank).unwrap_or(u32::MAX);
        if rising { rank } else { nz - 1 - rank }
    };
    // A later grid grows the blocks to whole cells, so its first or last
    // column may lie up to a cell past the earlier floor or the blocks' top:
    // it is read at the floor or the top, the nearest height of the blocks.
    let ceiling = e.blocks.iter().map(|b| b.2).fold(e.floor, f64::max);
    let zs: Vec<f64> = (0..nz)
        .map(|r| {
            t.back(iz, later.at(iz, column(r as usize)))
                .max(e.floor)
                .min(ceiling)
        })
        .collect();
    let n_along = e.n.get(along).copied().unwrap_or(0);
    let line = |s: &mut LineScratch, g: u32| -> Vec<(u32, f32, f32)> {
        let LineScratch {
            start,
            out,
            at,
            sorted,
        } = s;
        out.clear();
        let mut c = t.back(iu, later.at(iu, g));
        let mut blocks = e.blocks_at(across, c);
        if blocks.is_empty() {
            // A line past the blocks, where the later grid grows them to
            // whole cells: read at the nearest block's end.
            let Some(end) = e.onto_blocks(across, c, later.pitch) else {
                return Vec::new();
            };
            c = end;
            blocks = e.blocks_at(across, c);
        }
        let Some(rows) = e.nodes(across, c) else {
            return Vec::new();
        };
        let clip = Clip {
            turn: t,
            floor: e.floor,
            blocks: &blocks,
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
        start.clear();
        start.resize(zs.len(), u32::MAX);
        let mut cursors = [[0_usize; 2]; 2];
        let (mut a, mut b) = (0_usize, 0_usize);
        let close = |out: &mut Vec<(u32, f32, f32)>, rank: usize, last: u32, start: &mut [u32]| {
            let Some(s) = start.get_mut(rank) else {
                return;
            };
            let first = std::mem::replace(s, u32::MAX);
            if first < last
                && let Some(&z) = zs.get(rank)
            {
                clip.push(
                    out,
                    column(rank),
                    z,
                    (e.at(along, first), e.at(along, last)),
                );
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
                    close(out, rank, k - 1, start);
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
        by_column(out, nz, at, sorted).to_vec()
    };
    Side {
        line_axis: iu,
        lines: (0..later.count(iu))
            .into_par_iter()
            .map_init(LineScratch::default, line)
            .collect(),
    }
}

/// What a side carry works a line out in, kept from one line to the next on
/// a thread so that a line allocates only what it keeps.
#[derive(Default)]
struct LineScratch {
    start: Vec<u32>,
    out: Vec<(u32, f32, f32)>,
    at: Vec<usize>,
    sorted: Vec<(u32, f32, f32)>,
}

/// `cuts` put in column order, each column's in the order they came, by
/// counting, `n` columns: `cuts` itself when it is, else `sorted`.
fn by_column<'s>(
    cuts: &'s [(u32, f32, f32)],
    n: u32,
    at: &mut Vec<usize>,
    sorted: &'s mut Vec<(u32, f32, f32)>,
) -> &'s [(u32, f32, f32)] {
    if cuts.is_sorted_by_key(|c| c.0) {
        return cuts;
    }
    at.clear();
    at.resize(n as usize + 1, 0);
    for c in cuts {
        if let Some(k) = at.get_mut(c.0 as usize + 1) {
            *k += 1;
        }
    }
    for i in 1..at.len() {
        let before = at.get(i - 1).copied().unwrap_or(0);
        if let Some(k) = at.get_mut(i) {
            *k += before;
        }
    }
    sorted.clear();
    sorted.resize(cuts.len(), (0, 0.0, 0.0));
    for &c in cuts {
        if let Some(k) = at.get_mut(c.0 as usize)
            && let Some(slot) = sorted.get_mut(*k)
        {
            *slot = c;
            *k += 1;
        }
    }
    sorted
}

/// How an earlier setup's removal is read, made ready once.
enum Reader<'a> {
    Upright {
        e: Earlier<'a>,
        turn: Turn,
        /// For each later column along X, then each row along Y, the earlier
        /// nodes either side of it on the earlier axis it is, and the earlier
        /// coordinate it is.
        xs: Vec<(Option<(u32, u32)>, f64)>,
        ys: Vec<(Option<(u32, u32)>, f64)>,
        /// How far past an earlier block a later column may be and still
        /// hold material: a later cell.
        reach: f64,
    },
    Side(Side),
}

impl Reader<'_> {
    /// Made ready for the band of later rows from `r0`: for a side carry
    /// whose lines run across the later rows, where each line's removals for
    /// the band begin; nothing for any other.
    fn band(&self, r0: u32) -> Vec<usize> {
        match self {
            Reader::Side(s) if s.line_axis == 0 => s
                .lines
                .iter()
                .map(|l| l.partition_point(|v| v.0 < r0))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// What it removes from later row `iy`, in column order, onto `out`;
    /// `at` as [`Reader::band`] made it for the band, its rows taken in
    /// order.
    fn row(&self, iy: u32, at: &mut [usize], out: &mut Vec<(u32, f32, f32)>) {
        match self {
            Reader::Upright {
                e,
                turn,
                xs,
                ys,
                reach,
            } => {
                let (ax, ay) = (turn.at(0).0, turn.at(1).0);
                let Some(&(y, ey)) = ys.get(iy as usize) else {
                    return;
                };
                // The blocks over the row as they are, along the earlier
                // axis the later X is.
                let blocks = e.blocks_at(ay, ey);
                if blocks.is_empty() && !e.near(ay, ey, *reach) {
                    return;
                }
                for (ix, &(x, ex)) in (0..).zip(xs) {
                    let inside = blocks
                        .iter()
                        .filter(|b| b.0 <= ex && ex <= b.1)
                        .map(|b| b.2)
                        .reduce(f64::max);
                    let removed = match (inside, x, y) {
                        (Some(top), Some(x), Some(y)) => {
                            let (nx, ny) = if ax == 0 { (x, y) } else { (y, x) };
                            e.removed_at(nx, ny, top)
                        }
                        (Some(_), _, _) => None,
                        (None, _, _) => {
                            let p = if ax == 0 {
                                DVec2::new(ex, ey)
                            } else {
                                DVec2::new(ey, ex)
                            };
                            e.removed_past(p, *reach)
                        }
                    };
                    let Some((lo, hi)) = removed else {
                        continue;
                    };
                    let (p, q) = (turn.forth(2, lo), turn.forth(2, hi));
                    out.push((ix, up(p.min(q)), down(p.max(q))));
                }
            }
            Reader::Side(s) if s.line_axis == 1 => {
                // The row is one line, its removals in column order.
                if let Some(line) = s.lines.get(iy as usize) {
                    out.extend_from_slice(line);
                }
            }
            Reader::Side(s) => {
                // Each column is one line, its removals in row order: each
                // line's for this row, from where the row before left it.
                for ((ix, line), k) in (0..).zip(&s.lines).zip(at.iter_mut()) {
                    while let Some(&(r, lo, hi)) = line.get(*k)
                        && r == iy
                    {
                        out.push((ix, lo, hi));
                        *k += 1;
                    }
                }
            }
        }
    }
}

/// The rows of the later setup's start, carried from `fresh`, its own fresh
/// blocks as a stock, each column's bottom at the bottom of the blocks over
/// it, `bottoms`, less what each of `removed` removed.
pub(crate) fn rows(
    fresh: Stock,
    bottoms: &[(DVec2, DVec2, f64)],
    removed: &[Removed<'_>],
) -> Result<UnderBuilder, StockError> {
    let f = fresh.top();
    // Each block's columns, first and last on each axis, as the fresh stock
    // lays them, and its bottom: nothing stands under it. The bottom is
    // rounded as a carried cut's low end is, up: where an earlier setup cut
    // right to the face the block stands on, the cut's end and the bottom are
    // the same height, and no sheet a rounding thick is left under the cut.
    let under: Vec<([u32; 2], [u32; 2], f32)> = bottoms
        .iter()
        .map(|&(lo, hi, bottom)| {
            let (o, p) = (f.origin(), f.pitch());
            let (x0, x1) = laid_span(lo.x, hi.x, o.x, p, f.nx());
            let (y0, y1) = laid_span(lo.y, hi.y, o.y, p, f.ny());
            ([x0, y0], [x1, y1], up(bottom))
        })
        .collect();
    let later = Later {
        n: [f.nx(), f.ny()],
        origin: f.origin().to_array(),
        pitch: f.pitch(),
    };
    let mut readers = Vec::with_capacity(removed.len());
    for r in removed {
        if !r.turn.is_turn() {
            return Err(StockError::NotATurn);
        }
        let e = Earlier::new(r);
        let t = r.turn;
        readers.push(if t.upright() {
            let table = |i: usize| -> Vec<(Option<(u32, u32)>, f64)> {
                (0..later.count(i))
                    .map(|k| {
                        let c = t.back(i, later.at(i, k));
                        (e.nodes(t.at(i).0, c), c)
                    })
                    .collect()
            };
            let (xs, ys) = (table(0), table(1));
            Reader::Upright {
                e,
                turn: t,
                xs,
                ys,
                reach: later.pitch,
            }
        } else {
            Reader::Side(side(r, &e, later))
        });
    }
    let (nx, ny) = (f.nx(), f.ny());
    let data = f.data();
    let band = |b: u32| -> Vec<RowBuilder> {
        let r0 = b * BAND;
        let r1 = r0.saturating_add(BAND).min(ny);
        // Each row's cuts and voids are worked out in buffers the band keeps
        // from row to row, so that a row allocates only what it keeps: with
        // a list for every row, a flip took six times as long.
        let mut starts: Vec<Vec<usize>> = readers.iter().map(|r| r.band(r0)).collect();
        let (mut cuts, mut voids) = (Vec::new(), Vec::new());
        (r0..r1)
            .map(|iy| {
                cuts.clear();
                for (reader, at) in readers.iter().zip(starts.iter_mut()) {
                    reader.row(iy, at, &mut cuts);
                }
                if readers.len() > 1 {
                    // Several readers' cuts, each in column order: put in
                    // column order together, each column's as they came.
                    cuts.sort_by_key(|v| v.0);
                }
                let at = iy as usize * nx as usize;
                let tops = data.get(at..at + nx as usize).unwrap_or_default();
                let mut row = RowBuilder::of(&fresh, iy, tops);
                row.stand_on(iy, &under);
                row.carve(&mut cuts, &mut voids);
                row
            })
            .collect()
    };
    let rows: Vec<Vec<RowBuilder>> = (0..ny.div_ceil(BAND)).into_par_iter().map(band).collect();
    let rows = rows.into_iter().flatten().collect();
    Ok(UnderBuilder::from_rows(fresh, rows))
}

impl Stock {
    /// A later setup's start, carried: `fresh`, the later setup's own fresh
    /// blocks as a stock ([`Stock::from_boxes`] or, on a grid
    /// [`lined_up`] gives, [`Stock::from_boxes_on`]), less what each of
    /// `removed` removed, each read from its own grid and turned into the
    /// later frame. A chain names every setup before: C, started from B
    /// which started from A, takes both A's removal and B's.
    ///
    /// Nothing stands below the blocks: `bottoms`, the later setup's blocks
    /// as `(min, max, bottom)`, give each column the bottom of the blocks
    /// over it, the lowest where several are, where `fresh` is solid down to
    /// its floor, which a run lays under the blocks so that a cut through
    /// reads as through. The floor stays the height a column's top falls to
    /// when nothing is left in it.
    ///
    /// Fails when a turn is not one ([`StockError::NotATurn`]) or what lies
    /// beneath holds more void ends than a `u32` counts
    /// ([`StockError::TooManyVoids`]).
    pub fn carried(
        fresh: Stock,
        bottoms: &[(DVec2, DVec2, f64)],
        removed: &[Removed<'_>],
    ) -> Result<Stock, StockError> {
        rows(fresh, bottoms, removed)?
            .build()
            .ok_or(StockError::TooManyVoids)
    }
}

/// The grid a later setup's material is laid on when it carries from the
/// setup whose material lies on `earlier`, turned by `turn`, as `(origin,
/// pitch)`: its nodes are earlier nodes turned into the later frame, at the
/// earlier pitch or that pitch divided by a whole number, the coarsest such
/// no coarser than `own`, the pitch the later setup would have on its own,
/// and covering `blocks`, the later setup's fresh blocks, from up to a cell
/// before them to up to a cell past them. Turned upright both of its axes lie
/// on earlier nodes; stood on a side only the one along an earlier grid axis
/// does, the other lying along the earlier Z, which has none, and it starts
/// where the blocks do.
///
/// `None` when no such grid has a pitch no finer than `finest` and
/// `max_cells` cells or fewer, counted as a run's own pitch counts them (the
/// blocks' area over a cell's), or `turn` is not a turn: the later setup then
/// keeps its own grid.
pub fn lined_up(
    earlier: &HeightMap,
    turn: &Turn,
    blocks: &[(DVec2, DVec2, f64)],
    own: f64,
    max_cells: f64,
    finest: f64,
) -> Option<(DVec2, f64)> {
    let &(lo0, hi0, _) = blocks.first()?;
    let (lo, hi) = blocks
        .iter()
        .fold((lo0, hi0), |(lo, hi), b| (lo.min(b.0), hi.max(b.1)));
    let ep = earlier.pitch();
    if !turn.is_turn() || !own.is_finite() || own <= 0.0 || !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    // The fewest whole divisions of the earlier pitch that bring it to the
    // later setup's own or finer.
    let m = (ep / own - 1.0e-9).ceil().max(1.0);
    let pitch = ep / m;
    if !pitch.is_finite() || pitch < finest * (1.0 - 1.0e-12) {
        return None;
    }
    let eo = earlier.origin().to_array();
    let mut origin = lo.to_array();
    for (k, o) in origin.iter_mut().enumerate() {
        let (a, s) = turn.at(k);
        let Some(&e0) = eo.get(a) else {
            // Along the earlier Z: where the blocks start.
            continue;
        };
        let shift = turn.shift.to_array().get(k).copied().unwrap_or(0.0);
        // The earlier coordinate, on a node of the finer earlier grid, that
        // turns to the last place at or before the blocks' start.
        let q = if s > 0.0 {
            ((*o - shift - e0) / pitch + 1.0e-9).floor()
        } else {
            ((shift - *o - e0) / pitch - 1.0e-9).ceil()
        };
        *o = turn.forth(k, e0 + q * pitch);
    }
    // The cap as a run's own pitch keeps to it: the blocks' area over a
    // cell's, the node or so the grid grows past them not counted, so that
    // a setup at the cap can lie on another at the cap.
    let size = hi - lo;
    let cells = size.x * size.y / (pitch * pitch);
    (cells <= max_cells * (1.0 + 1.0e-9)).then_some((DVec2::from_array(origin), pitch))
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
