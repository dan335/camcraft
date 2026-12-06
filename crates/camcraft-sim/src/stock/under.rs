//! The material beneath the top of each column, for a stock carried from an
//! earlier setup: a trial for decision 0079, wired into nothing.
//!
//! The stock's height field keeps the top of each column. Beneath it a
//! carried start may have a bottom above the floor and voids, where an earlier
//! setup cut from underneath or from a side. A cutter whose underside only
//! rises away from its axis takes material only from the top of a column, so
//! a run never changes what is beneath: it is built once, when the setup's
//! start is carried, and only read after. A cut that lowers the top into a
//! void leaves the top at the highest material at or under the cut, or at the
//! floor when the column has none left ([`Beneath::snap`]), so the field is
//! always the real top.
//!
//! Two layouts are tried, holding the same thing:
//!
//! - [`Dense`]: a bottom for every column, a bit for each column that has
//!   voids, and the voids themselves row by row, sorted by column.
//! - [`Offsets`]: for each column an offset into one array of bounds, the
//!   column's bottom then each void's two ends; a column with no entries is
//!   solid down to the floor.

use std::ops::Range;

/// Where a cut leaves the top of a column, for the loop that lowers rows.
pub(crate) trait Beneath: Sync {
    /// The top of column `(ix, iy)` after a cut down to `z`, which is under
    /// its top: `z` where there is material at `z`, the top of the highest
    /// material under `z` where `z` is in a void, `floor` where nothing is left
    /// at or under `z`.
    fn snap(&self, ix: u32, iy: u32, z: f32, floor: f32) -> f32;
}

/// Solid from the top to the floor: the material as every stock has it today.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Solid;

impl Beneath for Solid {
    #[inline(always)]
    fn snap(&self, _: u32, _: u32, z: f32, _: f32) -> f32 {
        z
    }
}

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

/// One row of a carried start as it is built: each column's top and bottom,
/// and its voids, sorted by column and then upward.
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

    /// The voids of column `ix`, as places in [`RowBuilder::voids`].
    fn column(&self, ix: u32) -> Range<usize> {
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

    fn set(&mut self, i: usize, top: f32, bottom: f32) {
        if let (Some(t), Some(b)) = (self.top.get_mut(i), self.bottom.get_mut(i)) {
            *t = top;
            *b = bottom;
        }
    }
}

/// A carried start as it is built, row by row: the tops and what is beneath.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnderBuilder {
    pub(crate) nx: u32,
    pub(crate) floor: f32,
    pub(crate) rows: Vec<RowBuilder>,
}

impl UnderBuilder {
    /// Take everything strictly between `lo` and `hi` out of column
    /// `(ix, iy)`.
    pub(crate) fn remove(&mut self, ix: u32, iy: u32, lo: f32, hi: f32) {
        if let Some(row) = self.rows.get_mut(iy as usize) {
            row.remove(ix, lo, hi);
        }
    }

    /// The tops, row by row: the height field the carried start begins with.
    pub(crate) fn tops(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.rows.len() * self.nx as usize);
        for r in &self.rows {
            out.extend_from_slice(&r.top);
        }
        out
    }

    /// What is beneath, laid out as [`Dense`].
    pub(crate) fn dense(&self) -> Dense {
        let cells = self.rows.len() * self.nx as usize;
        let mut bottom = Vec::with_capacity(cells);
        let mut voided = vec![0_u64; cells.div_ceil(64)];
        let mut row_start = Vec::with_capacity(self.rows.len() + 1);
        let mut voids = Vec::with_capacity(self.rows.iter().map(|r| r.voids.len()).sum());
        for (iy, r) in self.rows.iter().enumerate() {
            bottom.extend_from_slice(&r.bottom);
            row_start.push(voids.len());
            voids.extend_from_slice(&r.voids);
            for v in &r.voids {
                let i = iy * self.nx as usize + v.ix as usize;
                if let Some(w) = voided.get_mut(i >> 6) {
                    *w |= 1 << (i & 63);
                }
            }
        }
        row_start.push(voids.len());
        Dense {
            nx: self.nx,
            bottom,
            voided,
            row_start,
            voids,
        }
    }

    /// What is beneath, laid out as [`Offsets`], or `None` when it holds more
    /// bounds than a `u32` counts.
    pub(crate) fn offsets(&self) -> Option<Offsets> {
        let cells = self.rows.len() * self.nx as usize;
        let mut start = Vec::with_capacity(cells + 1);
        let mut bounds = Vec::new();
        for r in &self.rows {
            let mut v = r.voids.iter().peekable();
            for (ix, &b) in (0..).zip(&r.bottom) {
                start.push(u32::try_from(bounds.len()).ok()?);
                let first = bounds.len();
                while let Some(void) = v.next_if(|void| void.ix == ix) {
                    if bounds.len() == first {
                        bounds.push(b);
                    }
                    bounds.push(void.lo);
                    bounds.push(void.hi);
                }
                // A bottom above the floor needs saying even with no voids.
                if bounds.len() == first && b > self.floor {
                    bounds.push(b);
                }
            }
        }
        start.push(u32::try_from(bounds.len()).ok()?);
        Some(Offsets {
            nx: self.nx,
            floor: self.floor,
            start,
            bounds,
        })
    }
}

/// What is beneath, a bottom for every column and the voids sparse, by row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Dense {
    nx: u32,
    bottom: Vec<f32>,
    /// A bit for each column, set where it has voids.
    voided: Vec<u64>,
    /// Where each row's voids start in `voids`, and where the last one's end.
    row_start: Vec<usize>,
    voids: Vec<Void>,
}

impl Dense {
    /// The bottom of column `(ix, iy)` and its voids, rising.
    fn column(&self, ix: u32, iy: u32) -> Option<(f32, &[Void])> {
        let i = iy as usize * self.nx as usize + ix as usize;
        let bottom = *self.bottom.get(i)?;
        let voided = self
            .voided
            .get(i >> 6)
            .is_some_and(|w| (w >> (i & 63)) & 1 == 1);
        if !voided {
            return Some((bottom, &[]));
        }
        let (a, b) = (
            *self.row_start.get(iy as usize)?,
            *self.row_start.get(iy as usize + 1)?,
        );
        let row = self.voids.get(a..b)?;
        let s = row.partition_point(|v| v.ix < ix);
        let rest = row.get(s..)?;
        let n = rest.partition_point(|v| v.ix == ix);
        Some((bottom, rest.get(..n)?))
    }

    /// The highest material of column `(ix, iy)` at or under `z`: `z` itself
    /// where there is material there, `None` where there is none.
    pub(crate) fn top_at_or_below(&self, ix: u32, iy: u32, z: f32) -> Option<f32> {
        let (bottom, voids) = self.column(ix, iy)?;
        if z < bottom {
            return None;
        }
        for v in voids {
            if z <= v.lo {
                return Some(z);
            }
            if z < v.hi {
                return Some(v.lo);
            }
        }
        Some(z)
    }

    /// The material of column `(ix, iy)` under `top`, rising.
    pub(crate) fn material(&self, ix: u32, iy: u32, top: f32) -> impl Iterator<Item = (f32, f32)> {
        let (bottom, voids) = self.column(ix, iy).unwrap_or((f32::INFINITY, &[]));
        material(bottom, voids.iter().map(|v| (v.lo, v.hi)), top)
    }

    /// Bytes it holds.
    pub(crate) fn bytes(&self) -> usize {
        size_of::<f32>() * self.bottom.len()
            + size_of::<u64>() * self.voided.len()
            + size_of::<usize>() * self.row_start.len()
            + size_of::<Void>() * self.voids.len()
    }

    /// Voids it holds.
    pub(crate) fn voids(&self) -> usize {
        self.voids.len()
    }
}

impl Beneath for Dense {
    #[inline]
    fn snap(&self, ix: u32, iy: u32, z: f32, floor: f32) -> f32 {
        self.top_at_or_below(ix, iy, z).unwrap_or(floor)
    }
}

/// What is beneath, each column's bounds found by an offset.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Offsets {
    nx: u32,
    floor: f32,
    /// Where each column's bounds start in `bounds`, and where the last one's
    /// end.
    start: Vec<u32>,
    /// Each column's bottom and then its voids' ends, rising; none for a
    /// column solid to the floor.
    bounds: Vec<f32>,
}

impl Offsets {
    /// The bounds of column `(ix, iy)`.
    fn column(&self, ix: u32, iy: u32) -> Option<&[f32]> {
        let i = iy as usize * self.nx as usize + ix as usize;
        let (a, b) = (*self.start.get(i)?, *self.start.get(i + 1)?);
        self.bounds.get(a as usize..b as usize)
    }

    /// As [`Dense::top_at_or_below`].
    pub(crate) fn top_at_or_below(&self, ix: u32, iy: u32, z: f32) -> Option<f32> {
        let bounds = self.column(ix, iy)?;
        let Some((&bottom, voids)) = bounds.split_first() else {
            return (z >= self.floor).then_some(z);
        };
        if z < bottom {
            return None;
        }
        for &[lo, hi] in voids.as_chunks::<2>().0 {
            if z <= lo {
                return Some(z);
            }
            if z < hi {
                return Some(lo);
            }
        }
        Some(z)
    }

    /// As [`Dense::material`].
    pub(crate) fn material(&self, ix: u32, iy: u32, top: f32) -> impl Iterator<Item = (f32, f32)> {
        let bounds = self.column(ix, iy).unwrap_or_default();
        let (bottom, voids) = bounds
            .split_first()
            .map_or((self.floor, &[][..]), |(b, v)| (*b, v));
        let pairs = voids.as_chunks::<2>().0.iter().map(|&[lo, hi]| (lo, hi));
        material(bottom, pairs, top)
    }

    /// Bytes it holds.
    pub(crate) fn bytes(&self) -> usize {
        size_of::<u32>() * self.start.len() + size_of::<f32>() * self.bounds.len()
    }
}

impl Beneath for Offsets {
    #[inline]
    fn snap(&self, ix: u32, iy: u32, z: f32, floor: f32) -> f32 {
        self.top_at_or_below(ix, iy, z).unwrap_or(floor)
    }
}

/// What is beneath, a third layout tried after the first two were measured:
/// a bottom for every column, as [`Dense`]; and, only where some column has
/// voids, for each column an offset into one array of its voids' ends, as
/// [`Offsets`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hybrid {
    nx: u32,
    bottom: Vec<f32>,
    /// Where each column's voids start in `ends`, and where the last one's
    /// end; none when no column has voids.
    start: Option<Vec<u32>>,
    /// Each void's two ends, column by column, rising.
    ends: Vec<f32>,
}

impl UnderBuilder {
    /// What is beneath, laid out as [`Hybrid`], or `None` when it holds more
    /// ends than a `u32` counts.
    pub(crate) fn hybrid(&self) -> Option<Hybrid> {
        let cells = self.rows.len() * self.nx as usize;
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
                for ix in 0..self.nx {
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
        Some(Hybrid {
            nx: self.nx,
            bottom,
            start,
            ends,
        })
    }
}

impl Hybrid {
    /// The bottom of column `(ix, iy)` and its voids' ends.
    fn column(&self, ix: u32, iy: u32) -> Option<(f32, &[f32])> {
        let i = iy as usize * self.nx as usize + ix as usize;
        let bottom = *self.bottom.get(i)?;
        let Some(start) = &self.start else {
            return Some((bottom, &[]));
        };
        let (a, b) = (*start.get(i)?, *start.get(i + 1)?);
        Some((bottom, self.ends.get(a as usize..b as usize)?))
    }

    /// As [`Dense::top_at_or_below`].
    pub(crate) fn top_at_or_below(&self, ix: u32, iy: u32, z: f32) -> Option<f32> {
        let (bottom, ends) = self.column(ix, iy)?;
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

    /// As [`Dense::material`].
    pub(crate) fn material(&self, ix: u32, iy: u32, top: f32) -> impl Iterator<Item = (f32, f32)> {
        let (bottom, ends) = self.column(ix, iy).unwrap_or((f32::INFINITY, &[]));
        let pairs = ends.as_chunks::<2>().0.iter().map(|&[lo, hi]| (lo, hi));
        material(bottom, pairs, top)
    }

    /// Bytes it holds.
    pub(crate) fn bytes(&self) -> usize {
        size_of::<f32>() * (self.bottom.len() + self.ends.len())
            + size_of::<u32>() * self.start.as_ref().map_or(0, Vec::len)
    }
}

impl Beneath for Hybrid {
    #[inline]
    fn snap(&self, ix: u32, iy: u32, z: f32, floor: f32) -> f32 {
        self.top_at_or_below(ix, iy, z).unwrap_or(floor)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
