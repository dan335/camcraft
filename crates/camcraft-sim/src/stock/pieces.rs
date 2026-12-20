//! The stock's pieces: material joined to material through the columns
//! beside it (decision 0123). A cut that goes right round a part and down
//! through the stock parts it from the rest; a tab, a web or a bridge it
//! leaves keeps the two one piece.
//!
//! Each column's material is a few pieces one above another
//! ([`Stock::intervals`]); each is joined to a piece of any of the eight
//! columns round it that it overlaps by more than a given thickness. Across
//! a corner counts, so a wall thinner than a cell running across the grid
//! is not broken into crumbs; a slot a tool cut is many cells wide, so it
//! never joins what it parts.

use rayon::prelude::*;

use super::Stock;

/// The stock's material split into pieces ([`Stock::joined`]).
#[derive(Debug, Clone, Default)]
pub struct Pieces {
    /// The grid's columns and rows.
    nx: u32,
    ny: u32,
    /// Where each column's spans start in `spans` and `piece`, row by row:
    /// one more than there are columns.
    starts: Vec<u32>,
    /// Each column's material counted, rising, as `(bottom, top)`.
    spans: Vec<(f32, f32)>,
    /// Each span's piece, numbered from zero in the order the first span of
    /// each is met, row by row.
    piece: Vec<u32>,
    /// How many pieces there are.
    count: usize,
}

impl Stock {
    /// Its material in pieces: in each column, every piece of material above
    /// `bottom` more than `thin` thick, joined to every such piece of the
    /// eight columns round it that it overlaps by more than `thin`. Below
    /// `bottom` nothing counts: a fresh stock's columns reach a millimetre
    /// under the block they are laid from.
    pub fn joined(&self, bottom: f64, thin: f64) -> Pieces {
        let f = &self.field;
        let (nx, ny) = (f.nx(), f.ny());
        // Each row's spans, and where each of its columns' ends.
        let rows: Vec<Row> = (0..ny)
            .into_par_iter()
            .map(|iy| {
                let mut ends = Vec::with_capacity(nx as usize);
                let mut spans = Vec::new();
                for ix in 0..nx {
                    for (a, b) in self.intervals(ix, iy) {
                        let a = a.max(bottom);
                        if b - a > thin {
                            #[allow(clippy::cast_possible_truncation)]
                            spans.push((a as f32, b as f32));
                        }
                    }
                    ends.push(u32::try_from(spans.len()).unwrap_or(u32::MAX));
                }
                (ends, spans)
            })
            .collect();
        let cells = nx as usize * ny as usize;
        let mut starts = Vec::with_capacity(cells + 1);
        let mut spans = Vec::with_capacity(rows.iter().map(|r| r.1.len()).sum());
        starts.push(0_u32);
        for (ends, row) in rows {
            let base = u32::try_from(spans.len()).unwrap_or(u32::MAX);
            starts.extend(ends.into_iter().map(|e| base.saturating_add(e)));
            spans.extend(row);
        }
        // Nothing beneath the tops: each column holds one span at most, every
        // one from the same bottom, so any two beside each other overlap by
        // more than `thin`, as each is thicker than that.
        let single = self.under.is_none();
        let column = |ix: u32, iy: u32| iy as usize * nx as usize + ix as usize;
        let of = |c: usize| -> std::ops::Range<usize> {
            let a = starts.get(c).copied().unwrap_or(0) as usize;
            let b = starts.get(c + 1).copied().unwrap_or(0) as usize;
            a..b
        };
        let touch = |s: usize, t: usize| {
            single
                || match (spans.get(s), spans.get(t)) {
                    (Some(&(a, b)), Some(&(c, d))) => {
                        f64::from(b.min(d)) - f64::from(a.max(c)) > thin
                    }
                    _ => false,
                }
        };
        // Row `iy`'s spans joined to those beside them that touch: to the
        // right, and the three in the next row where `below`.
        let join_row = |sets: &mut Sets<'_>, iy: u32, below: bool| {
            for ix in 0..nx {
                let here = of(column(ix, iy));
                if here.is_empty() {
                    continue;
                }
                let down = below && iy + 1 < ny;
                let next = [
                    (ix + 1 < nx).then(|| column(ix + 1, iy)),
                    (down && ix > 0).then(|| column(ix - 1, iy + 1)),
                    down.then(|| column(ix, iy + 1)),
                    (down && ix + 1 < nx).then(|| column(ix + 1, iy + 1)),
                ];
                for there in next.into_iter().flatten().map(of) {
                    for s in here.clone() {
                        for t in there.clone() {
                            if touch(s, t) {
                                sets.join(s, t);
                            }
                        }
                    }
                }
            }
        };
        // In bands of rows, each joined on its own at once, then each band
        // to the next across the rows where they meet. Each set's root is
        // its lowest span however it was joined, so the pieces are the same
        // whatever the bands.
        let total = spans.len();
        let mut parent: Vec<u32> = (0..u32::try_from(total).unwrap_or(u32::MAX)).collect();
        let threads = u32::try_from(rayon::current_num_threads()).unwrap_or(u32::MAX);
        let rows_each = (ny / threads.saturating_mul(4).max(1)).max(16);
        let mut bands: Vec<(u32, u32, usize, &mut [u32])> = Vec::new();
        let mut rest: &mut [u32] = &mut parent;
        let mut first = 0_u32;
        while first < ny {
            let end = first.saturating_add(rows_each).min(ny);
            let base = starts.get(column(0, first)).copied().unwrap_or(0) as usize;
            let past = if end < ny {
                starts.get(column(0, end)).copied().unwrap_or(0) as usize
            } else {
                total
            };
            let (band, after) = std::mem::take(&mut rest).split_at_mut(past - base);
            bands.push((first, end, base, band));
            rest = after;
            first = end;
        }
        let meet: Vec<u32> = bands.iter().map(|b| b.1).filter(|&e| e < ny).collect();
        bands.par_iter_mut().for_each(|(first, end, base, band)| {
            let mut sets = Sets {
                parent: band,
                base: *base,
            };
            for iy in *first..*end {
                join_row(&mut sets, iy, iy + 1 < *end);
            }
        });
        let mut sets = Sets {
            parent: &mut parent,
            base: 0,
        };
        for end in meet {
            // The last row of a band to the first of the next, below it.
            let iy = end - 1;
            for ix in 0..nx {
                let here = of(column(ix, iy));
                if here.is_empty() {
                    continue;
                }
                let next = [
                    (ix > 0).then(|| column(ix - 1, iy + 1)),
                    Some(column(ix, iy + 1)),
                    (ix + 1 < nx).then(|| column(ix + 1, iy + 1)),
                ];
                for there in next.into_iter().flatten().map(of) {
                    for s in here.clone() {
                        for t in there.clone() {
                            if touch(s, t) {
                                sets.join(s, t);
                            }
                        }
                    }
                }
            }
        }
        let (piece, count) = sets.numbered();
        Pieces {
            nx,
            ny,
            starts,
            spans,
            piece,
            count,
        }
    }
}

impl Pieces {
    /// How many pieces there are.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The grid's columns and rows.
    pub fn size(&self) -> (u32, u32) {
        (self.nx, self.ny)
    }

    /// Column `c`, counted row by row, as two slices alike long: the piece
    /// of each span of its material, and each span as `(bottom, top)`,
    /// rising. Empty off the grid.
    pub fn column(&self, c: usize) -> (&[u32], &[(f32, f32)]) {
        let a = self.starts.get(c).copied().unwrap_or(0) as usize;
        let b = self.starts.get(c + 1).copied().unwrap_or(0) as usize;
        (
            self.piece.get(a..b).unwrap_or(&[]),
            self.spans.get(a..b).unwrap_or(&[]),
        )
    }

    /// The material counted in column `(ix, iy)`, rising, each span as
    /// `(bottom, top)` with the piece it is of: none off the grid.
    pub fn at(&self, ix: u32, iy: u32) -> impl Iterator<Item = (usize, (f64, f64))> + '_ {
        let range = if ix < self.nx && iy < self.ny {
            let c = iy as usize * self.nx as usize + ix as usize;
            let a = self.starts.get(c).copied().unwrap_or(0) as usize;
            let b = self.starts.get(c + 1).copied().unwrap_or(0) as usize;
            a..b
        } else {
            0..0
        };
        range.filter_map(move |s| {
            let p = *self.piece.get(s)? as usize;
            let (a, b) = *self.spans.get(s)?;
            Some((p, (f64::from(a), f64::from(b))))
        })
    }
}

/// One row's spans, and where each of its columns' spans end among them.
type Row = (Vec<u32>, Vec<(f32, f32)>);

/// Disjoint sets of spans, joined as they are found to touch: the parents
/// of spans `base` on, each a span's own number, which only ever names a
/// span among them.
struct Sets<'p> {
    parent: &'p mut [u32],
    base: usize,
}

impl Sets<'_> {
    /// The set span `i` is in, halving the path to it on the way.
    fn find(&mut self, mut i: usize) -> usize {
        loop {
            let Some(&p) = self.parent.get(i - self.base) else {
                return i;
            };
            if p as usize == i {
                return i;
            }
            let grand = self
                .parent
                .get(p as usize - self.base)
                .copied()
                .unwrap_or(p);
            if let Some(slot) = self.parent.get_mut(i - self.base) {
                *slot = grand;
            }
            i = grand as usize;
        }
    }

    /// `a`'s set and `b`'s made one, under the lower of the two.
    fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return;
        }
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        if let Some(slot) = self.parent.get_mut(hi - self.base) {
            *slot = u32::try_from(lo).unwrap_or(u32::MAX);
        }
    }

    /// Each span's set numbered from zero in the order its first span comes,
    /// and how many sets there are.
    fn numbered(mut self) -> (Vec<u32>, usize) {
        let n = self.parent.len();
        let mut number = vec![u32::MAX; n];
        let mut out = Vec::with_capacity(n);
        let mut count = 0_u32;
        for i in 0..n {
            let r = self.find(i + self.base) - self.base;
            let k = match number.get_mut(r) {
                Some(k) if *k != u32::MAX => *k,
                Some(k) => {
                    *k = count;
                    count += 1;
                    *k
                }
                None => u32::MAX,
            };
            out.push(k);
        }
        (out, count as usize)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
