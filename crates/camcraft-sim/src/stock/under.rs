//! What lies beneath the top of each column: the material a stock carried
//! from an earlier setup holds under its top (decision 0079).
//!
//! The stock's height field keeps the top of each column. Beneath it a
//! carried start may have a bottom above the floor, where an earlier setup
//! cut from underneath, and voids, where one cut from a side. A cutter whose
//! underside only rises away from its axis takes material only from the top
//! of a column, so a run never changes what is beneath: it is built once,
//! when the setup's start is carried, and only read after, shared by every
//! copy of the stock. A cut that lowers the top into a void leaves the top at
//! the highest material at or under the cut, or at the floor when the column
//! has none left, so the height field is always the real top.
//!
//! [`Under`] holds a bottom for every column and, only where some column has
//! voids, for every column an offset into one array of its voids' ends: a
//! bottom is read directly, a column's voids by two offsets, with no search.
//! The record keeps what two other layouts measured.

use camcraft_geom::heightmap::narrow;

use super::Stock;

/// One void in a column: no material strictly between `lo` and `hi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Void {
    /// The column, along its row.
    pub(crate) ix: u32,
    /// The top of the material under it.
    pub(crate) lo: f32,
    /// The bottom of the material over it.
    pub(crate) hi: f32,
}

/// The material of a column from its bottom, its voids (each `(lo, hi)`,
/// rising) and its top: each piece as `(bottom, top)`, rising, none of no
/// thickness. A top under the bottom, as a column cut to the floor has, is no
/// material at all.
fn material(
    bottom: f32,
    voids: impl Iterator<Item = (f32, f32)> + Clone,
    top: f32,
) -> impl Iterator<Item = (f32, f32)> {
    let starts = std::iter::once(bottom).chain(voids.clone().map(|v| v.1));
    let ends = voids.map(|v| v.0).chain(std::iter::once(f32::INFINITY));
    starts
        .zip(ends)
        .map(move |(a, b)| (a, b.min(top)))
        .filter(|(a, b)| a < b)
}

/// One row of a stock's material as it is built: each column's top and
/// bottom, and its voids, sorted by column and then upward.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowBuilder {
    pub(crate) top: Vec<f32>,
    pub(crate) bottom: Vec<f32>,
    pub(crate) voids: Vec<Void>,
    floor: f32,
    /// What [`RowBuilder::remove`] works a column out in.
    scratch: Vec<(f32, f32)>,
}

impl RowBuilder {
    /// A row solid from each top down to `floor`; a column whose top is at
    /// the floor holds nothing.
    pub(crate) fn solid(top: &[f32], floor: f32) -> Self {
        Self {
            top: top.to_vec(),
            bottom: vec![floor; top.len()],
            voids: Vec::new(),
            floor,
            scratch: Vec::new(),
        }
    }

    /// Row `iy` of `stock`, whose tops are `top`: each column's top, and its
    /// bottom and voids where something lies beneath, solid to the floor
    /// where nothing does.
    pub(crate) fn of(stock: &Stock, iy: u32, top: &[f32]) -> Self {
        let mut row = Self::solid(top, narrow(stock.floor));
        if let Some(under) = &stock.under {
            for ix in 0..stock.field.nx() {
                let Some((bottom, ends)) = under.column(ix, iy) else {
                    continue;
                };
                if let Some(b) = row.bottom.get_mut(ix as usize) {
                    *b = bottom;
                }
                for &[lo, hi] in ends.as_chunks::<2>().0 {
                    row.voids.push(Void { ix, lo, hi });
                }
            }
        }
        row
    }

    /// Row `iy` standing on the blocks `under`, each its columns, first and
    /// last on each axis, and its bottom: each column the blocks cover holds
    /// nothing under the lowest bottom of those that do, where it is solid
    /// down to the floor; one no block covers is left as it is.
    pub(crate) fn stand_on(&mut self, iy: u32, under: &[([u32; 2], [u32; 2], f32)]) {
        for &(lo, hi, bottom) in under {
            if !(lo[1]..=hi[1]).contains(&iy) || bottom <= self.floor {
                continue;
            }
            let (x0, x1) = (lo[0] as usize, hi[0] as usize);
            let (Some(tops), Some(bottoms)) = (self.top.get(x0..=x1), self.bottom.get_mut(x0..=x1))
            else {
                continue;
            };
            for (b, &t) in bottoms.iter_mut().zip(tops) {
                // A bottom another block put lower stays; a top at or under
                // the bottom is no material, and is left so.
                if t > bottom && (*b <= self.floor || bottom < *b) {
                    *b = bottom;
                }
            }
        }
    }

    /// The voids of column `ix`, as places in [`RowBuilder::voids`].
    fn column(&self, ix: u32) -> std::ops::Range<usize> {
        let a = self.voids.partition_point(|v| v.ix < ix);
        let b = a + self
            .voids
            .get(a..)
            .unwrap_or_default()
            .partition_point(|v| v.ix == ix);
        a..b
    }

    /// Take everything strictly between `lo` and `hi` out of column `ix`.
    pub(crate) fn remove(&mut self, ix: u32, lo: f32, hi: f32) {
        if lo.is_nan() || hi.is_nan() || lo >= hi {
            return;
        }
        let i = ix as usize;
        let (Some(&top), Some(&bottom)) = (self.top.get(i), self.bottom.get(i)) else {
            return;
        };
        if top.is_nan() || top <= self.floor || hi <= bottom || lo >= top {
            return;
        }
        let range = self.column(ix);
        if range.is_empty() {
            // The common case: one piece, no voids yet.
            let (t, b) = match (lo <= bottom, hi >= top) {
                (true, true) => (self.floor, self.floor),
                (false, true) => (lo, bottom),
                (true, false) => (top, hi),
                (false, false) => {
                    self.voids.insert(range.start, Void { ix, lo, hi });
                    return;
                }
            };
            self.set(i, t, b);
            return;
        }
        let mut pieces = std::mem::take(&mut self.scratch);
        pieces.clear();
        let voids = self.voids.get(range.clone()).unwrap_or_default();
        for (a, b) in material(bottom, voids.iter().map(|v| (v.lo, v.hi)), top) {
            if b <= lo || a >= hi {
                pieces.push((a, b));
                continue;
            }
            if a < lo {
                pieces.push((a, lo));
            }
            if b > hi {
                pieces.push((hi, b));
            }
        }
        let new: Vec<Void> = pieces
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some(Void {
                    ix,
                    lo: a.1,
                    hi: b.0,
                }),
                _ => None,
            })
            .collect();
        match (pieces.first(), pieces.last()) {
            (Some(first), Some(last)) => self.set(i, last.1, first.0),
            _ => self.set(i, self.floor, self.floor),
        }
        self.voids.splice(range, new);
        self.scratch = pieces;
    }

    /// Take out of the row everything strictly between the ends of each of
    /// `cuts`, `(column, lo, hi)`: what [`RowBuilder::remove`] does for each
    /// in turn, in one pass over the row. `cuts` must be in column order; a
    /// column's own may be in any order, and are sorted here. A cut with no
    /// length, or not a height, takes nothing. The row's voids are worked out
    /// in `into`, which is left holding them, and kept at their own size.
    pub(crate) fn carve(&mut self, cuts: &mut [(u32, f32, f32)], into: &mut Vec<Void>) {
        if cuts.is_empty() {
            return;
        }
        let old = std::mem::take(&mut self.voids);
        let voids = into;
        voids.clear();
        let mut pieces = std::mem::take(&mut self.scratch);
        // Into `old`: the voids of the columns before the one being carved.
        let mut k = 0;
        let mut rest = cuts;
        while let Some(&(ix, _, _)) = rest.first() {
            let n = rest.iter().take_while(|c| c.0 == ix).count();
            let (group, tail) = rest.split_at_mut(n);
            rest = tail;
            let start = k;
            while old.get(k).is_some_and(|v| v.ix < ix) {
                k += 1;
            }
            voids.extend_from_slice(old.get(start..k).unwrap_or_default());
            if let [(_, lo, hi)] = *group
                && old.get(k).is_none_or(|v| v.ix > ix)
            {
                // The common case, one cut from a column with no voids.
                self.cut_solid(ix, lo, hi, voids);
                continue;
            }
            let start = k;
            while old.get(k).is_some_and(|v| v.ix == ix) {
                k += 1;
            }
            let column = old.get(start..k).unwrap_or_default();
            let i = ix as usize;
            let (Some(&top), Some(&bottom)) = (self.top.get(i), self.bottom.get(i)) else {
                voids.extend_from_slice(column);
                continue;
            };
            if top.is_nan() || top <= self.floor {
                voids.extend_from_slice(column);
                continue;
            }
            group.sort_unstable_by(|p, q| p.1.total_cmp(&q.1).then(p.2.total_cmp(&q.2)));
            // Each piece of the column less every cut, the cuts rising by
            // their low ends: a cut reaching past a piece is kept for the
            // next.
            pieces.clear();
            let mut j = 0;
            for (a, b) in material(bottom, column.iter().map(|v| (v.lo, v.hi)), top) {
                let mut s = a;
                while let Some(&(_, lo, hi)) = group.get(j) {
                    if lo.is_nan() || hi.is_nan() || lo >= hi || hi <= s {
                        j += 1;
                        continue;
                    }
                    if lo >= b {
                        break;
                    }
                    if lo > s {
                        pieces.push((s, lo));
                    }
                    s = hi;
                    if s >= b {
                        break;
                    }
                    j += 1;
                }
                if s < b {
                    pieces.push((s, b));
                }
            }
            for w in pieces.windows(2) {
                if let [a, b] = w {
                    voids.push(Void {
                        ix,
                        lo: a.1,
                        hi: b.0,
                    });
                }
            }
            match (pieces.first(), pieces.last()) {
                (Some(first), Some(last)) => self.set(i, last.1, first.0),
                _ => self.set(i, self.floor, self.floor),
            }
        }
        voids.extend_from_slice(old.get(k..).unwrap_or_default());
        self.voids = voids.as_slice().to_vec();
        self.scratch = pieces;
    }

    /// Take everything strictly between `lo` and `hi` out of column `ix`,
    /// which has no voids, a void it leaves pushed onto `voids`.
    fn cut_solid(&mut self, ix: u32, lo: f32, hi: f32, voids: &mut Vec<Void>) {
        let i = ix as usize;
        let (Some(&top), Some(&bottom)) = (self.top.get(i), self.bottom.get(i)) else {
            return;
        };
        if lo.is_nan()
            || hi.is_nan()
            || lo >= hi
            || top.is_nan()
            || top <= self.floor
            || hi <= bottom
            || lo >= top
        {
            return;
        }
        match (lo <= bottom, hi >= top) {
            (true, true) => self.set(i, self.floor, self.floor),
            (false, true) => self.set(i, lo, bottom),
            (true, false) => self.set(i, top, hi),
            (false, false) => voids.push(Void { ix, lo, hi }),
        }
    }

    fn set(&mut self, i: usize, top: f32, bottom: f32) {
        if let (Some(t), Some(b)) = (self.top.get_mut(i), self.bottom.get_mut(i)) {
            *t = top;
            *b = bottom;
        }
    }
}

/// A stock's material as it is built, row by row: the tops and what is
/// beneath them, from a stock and what is taken out of it
/// ([`UnderBuilder::remove`]), made a stock again by [`UnderBuilder::build`].
#[derive(Debug, Clone, PartialEq)]
pub struct UnderBuilder {
    /// The stock it was begun from: its grid and floor.
    stock: Stock,
    pub(crate) floor: f32,
    pub(crate) rows: Vec<RowBuilder>,
}

impl UnderBuilder {
    /// Begun from `stock`: its tops, and what lies beneath them, solid to its
    /// floor where it holds nothing beneath.
    pub fn new(stock: Stock) -> Self {
        let floor = narrow(stock.floor);
        let nx = stock.field.nx() as usize;
        let rows = stock
            .field
            .data()
            .chunks_exact(nx)
            .zip(0_u32..)
            .map(|(tops, iy)| RowBuilder::of(&stock, iy, tops))
            .collect();
        Self { stock, floor, rows }
    }

    /// Begun from `stock` with `rows` already worked out, one for each of its
    /// rows: for the carry, which builds them in parallel.
    pub(crate) fn from_rows(stock: Stock, rows: Vec<RowBuilder>) -> Self {
        let floor = narrow(stock.floor);
        Self { stock, floor, rows }
    }

    /// Take everything strictly between `lo` and `hi` out of column
    /// `(ix, iy)`. Taken through its top, the top falls to the highest
    /// material left under `lo`, or to the floor when none is left.
    pub fn remove(&mut self, ix: u32, iy: u32, lo: f32, hi: f32) {
        if let Some(row) = self.rows.get_mut(iy as usize) {
            row.remove(ix, lo, hi);
        }
    }

    /// What is beneath, laid out, or `None` when it holds more void ends than
    /// a `u32` counts.
    pub(crate) fn under(&self) -> Option<Under> {
        let nx = self.stock.field.nx();
        let cells = self.rows.len() * nx as usize;
        let mut bottom = Vec::with_capacity(cells);
        for r in &self.rows {
            bottom.extend_from_slice(&r.bottom);
        }
        let any = self.rows.iter().any(|r| !r.voids.is_empty());
        let mut ends = Vec::new();
        let start = if any {
            let mut start = Vec::with_capacity(cells + 1);
            for r in &self.rows {
                let mut v = r.voids.iter().peekable();
                for ix in 0..nx {
                    start.push(u32::try_from(ends.len()).ok()?);
                    while let Some(void) = v.next_if(|void| void.ix == ix) {
                        ends.push(void.lo);
                        ends.push(void.hi);
                    }
                }
            }
            start.push(u32::try_from(ends.len()).ok()?);
            Some(start)
        } else {
            None
        };
        Some(Under {
            nx,
            bottom,
            start,
            ends,
        })
    }

    /// The stock it was begun from with its tops and what lies beneath them
    /// as built, or `None` when what is beneath holds more void ends than a
    /// `u32` counts. Where every column is solid from its top to the floor,
    /// the stock holds nothing beneath, as every stock not carried.
    pub fn build(self) -> Option<Stock> {
        let under = self.under()?;
        let Self {
            mut stock,
            floor,
            rows,
        } = self;
        let nx = stock.field.nx() as usize;
        for (cells, row) in stock.field.data_mut().chunks_exact_mut(nx).zip(&rows) {
            if cells.len() == row.top.len() {
                cells.copy_from_slice(&row.top);
            }
        }
        let solid = under.start.is_none() && under.bottom.iter().all(|&b| b <= floor);
        stock.under = (!solid).then(|| std::sync::Arc::new(under));
        Some(stock)
    }
}

/// What lies beneath the top of each column of a stock: a bottom for every
/// column and, only where some column has voids, for every column an offset
/// into one array of its voids' ends. Built once ([`UnderBuilder`]) and only
/// read after.
#[derive(Debug, Clone, PartialEq)]
pub struct Under {
    nx: u32,
    bottom: Vec<f32>,
    /// Where each column's voids start in `ends`, and where the last one's
    /// end; none when no column has voids.
    start: Option<Vec<u32>>,
    /// Each void's two ends, column by column, rising.
    ends: Vec<f32>,
}

impl Under {
    /// The bottom of column `(ix, iy)` and its voids' ends, rising.
    fn column(&self, ix: u32, iy: u32) -> Option<(f32, &[f32])> {
        if ix >= self.nx {
            return None;
        }
        self.column_at(iy as usize * self.nx as usize + ix as usize)
    }

    /// The bottom of the column `i` cells from the first, row by row, and its
    /// voids' ends, rising.
    fn column_at(&self, i: usize) -> Option<(f32, &[f32])> {
        let bottom = *self.bottom.get(i)?;
        let Some(start) = &self.start else {
            return Some((bottom, &[]));
        };
        let (a, b) = (*start.get(i)?, *start.get(i + 1)?);
        Some((bottom, self.ends.get(a as usize..b as usize)?))
    }

    /// The highest material of column `(ix, iy)` at or under `z`: `z` itself
    /// where there is material there, the top of the material under a void
    /// `z` is in, `None` where there is none at or under `z`.
    pub fn top_at_or_below(&self, ix: u32, iy: u32, z: f32) -> Option<f32> {
        let (bottom, ends) = self.column(ix, iy)?;
        at_or_below(bottom, ends, z)
    }

    /// The material of column `(ix, iy)` under `top`, each piece as
    /// `(bottom, top)`, rising: none off the grid.
    pub fn material(&self, ix: u32, iy: u32, top: f32) -> impl Iterator<Item = (f32, f32)> {
        Self::pieces(self.column(ix, iy), top)
    }

    /// As [`Under::material`], of the column `i` cells from the first.
    pub(crate) fn material_at(&self, i: usize, top: f32) -> impl Iterator<Item = (f32, f32)> {
        Self::pieces(self.column_at(i), top)
    }

    /// The pieces of a column, its bottom and its voids' ends, under `top`:
    /// none under a top that is not a height.
    fn pieces(column: Option<(f32, &[f32])>, top: f32) -> impl Iterator<Item = (f32, f32)> {
        let top = if top.is_nan() { f32::NEG_INFINITY } else { top };
        let (bottom, ends) = column.unwrap_or((f32::INFINITY, &[]));
        let pairs = ends.as_chunks::<2>().0.iter().map(|&[lo, hi]| (lo, hi));
        material(bottom, pairs, top)
    }

    /// Bytes it holds.
    pub fn bytes(&self) -> usize {
        size_of::<f32>() * (self.bottom.len() + self.ends.len())
            + size_of::<u32>() * self.start.as_ref().map_or(0, Vec::len)
    }

    /// How many voids it holds, in how many columns, and how many columns
    /// have a bottom over `floor`: for the measurements.
    #[cfg(test)]
    pub(crate) fn counts(&self, floor: f32) -> (usize, usize, usize) {
        let voided = self.start.as_ref().map_or(0, |s| {
            s.windows(2).filter(|w| w.first() != w.last()).count()
        });
        let raised = self.bottom.iter().filter(|&&b| b > floor).count();
        (self.ends.len() / 2, voided, raised)
    }
}

/// The highest material at or under `z` of a column whose bottom is `bottom`
/// and whose voids' ends are `ends`, rising, as [`Under::top_at_or_below`].
fn at_or_below(bottom: f32, ends: &[f32], z: f32) -> Option<f32> {
    if z < bottom {
        return None;
    }
    for &[lo, hi] in ends.as_chunks::<2>().0 {
        if z <= lo {
            return Some(z);
        }
        if z < hi {
            return Some(lo);
        }
    }
    Some(z)
}

/// What a cut does to a column, for the loop that lowers rows: chosen once
/// a sweep, by what lies beneath its stock, so a stock with nothing beneath
/// is cut by the loop as it always was.
pub(crate) trait Beneath: Sync {
    /// Cut column `(ix, iy)`, its top at `cur`, down to `depth`, which is
    /// under `cur` and not under `floor`. Returns the column's new top: the
    /// highest material at or under `depth`, or `floor` where none is left;
    /// how far into material the cut reached, the material standing between
    /// `depth` and `cur`; and how much it took, the material between the new
    /// top and `cur`; both in millimetres.
    fn cut(&self, ix: u32, iy: u32, cur: f64, depth: f64, floor: f64) -> (f32, f64, f64);
}

/// Solid from the top to the floor: the material of every stock not carried.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Solid;

impl Beneath for Solid {
    #[inline(always)]
    fn cut(&self, _: u32, _: u32, cur: f64, depth: f64, _: f64) -> (f32, f64, f64) {
        let top = narrow(depth);
        (top, cur - depth, cur - f64::from(top))
    }
}

impl Beneath for Under {
    #[inline]
    fn cut(&self, ix: u32, iy: u32, cur: f64, depth: f64, floor: f64) -> (f32, f64, f64) {
        // The loop asks only of columns on the grid.
        let Some((bottom, ends)) = self.column(ix, iy) else {
            return (narrow(floor), 0.0, 0.0);
        };
        let top = at_or_below(bottom, ends, narrow(depth)).unwrap_or_else(|| narrow(floor));
        let new = f64::from(top);
        if ends.is_empty() {
            // One piece, from the bottom up to `cur`: what the loop meets
            // most, worked out directly.
            let b = f64::from(bottom);
            return (
                top,
                (cur - depth.max(b)).max(0.0),
                (cur - new.max(b)).max(0.0),
            );
        }
        // Each piece of material under `cur`, which is a cell's height and
        // so the `f32` it was read from: how much of it is over the depth,
        // and over the new top.
        let pairs = ends.as_chunks::<2>().0.iter().map(|&[lo, hi]| (lo, hi));
        let (mut deepest, mut lowered) = (0.0, 0.0);
        for (a, b) in material(bottom, pairs, narrow(cur)) {
            let (a, b) = (f64::from(a), f64::from(b));
            deepest += (b - a.max(depth)).max(0.0);
            lowered += (b - a.max(new)).max(0.0);
        }
        (top, deepest, lowered)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
