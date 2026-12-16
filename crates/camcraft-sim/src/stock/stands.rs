//! What of a block of stock still stands: the box round its material, and how
//! much of a level of it is still there (decision 0108). A setup's heights and
//! its work zero are measured on the stock as it stands, not on the block as
//! it was bought, and a program says where its zero is against what stands
//! when it starts.

use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::{Stock, laid_span};

/// A hair, in cells, that a column's position may be past the side of a
/// rectangle and still be in it: a rounding's worth.
const ON_SIDE: f64 = 1.0e-9;

impl Stock {
    /// The box round the material in the columns a block whose footprint runs
    /// from `lo` to `hi` is laid on ([`Stock::from_boxes`]), as `(min, max)`:
    /// `None` where none of them holds any.
    ///
    /// Up, each column's material exactly as kept: its top, and its lowest
    /// piece where something lies beneath; where nothing does, every column
    /// is solid down to the floor, which is under the block, and the block
    /// stands on `bottom`, its own bottom. Across, a side is read from the
    /// columns, clipped to the footprint: at the column before the first that
    /// holds material, so the box never takes in less than stands, and is
    /// over by at most a cell where the side was cut back; where the side
    /// still stands, at the side itself.
    pub fn material_within(&self, lo: DVec2, hi: DVec2, bottom: f64) -> Option<(DVec3, DVec3)> {
        let f = &self.field;
        let (pitch, origin, nx, ny) = (f.pitch(), f.origin(), f.nx(), f.ny());
        let (x0, x1) = laid_span(lo.x, hi.x, origin.x, pitch, nx);
        let (y0, y1) = laid_span(lo.y, hi.y, origin.y, pitch, ny);
        let floor = self.floor;
        let beneath = self.under.is_some();
        // Each row's first and last column holding material, its lowest
        // material and its highest.
        type Row = Option<(u32, u32, f64, f64)>;
        let rows: Vec<(u32, Row)> = (y0..=y1)
            .into_par_iter()
            .map(|iy| {
                let mut row: Row = None;
                for ix in x0..=x1 {
                    let Some(top) = f.get(ix, iy) else { continue };
                    if top <= floor {
                        continue;
                    }
                    let low = if beneath {
                        match self.intervals(ix, iy).next() {
                            Some((a, _)) => a,
                            None => continue,
                        }
                    } else {
                        bottom
                    };
                    row = Some(match row {
                        None => (ix, ix, low, top),
                        Some((a, _, l, t)) => (a, ix, l.min(low), t.max(top)),
                    });
                }
                (iy, row)
            })
            .collect();
        let mut first_row = None;
        let mut last_row = None;
        let (mut first_col, mut last_col) = (u32::MAX, 0);
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for (iy, row) in rows {
            let Some((a, b, l, t)) = row else { continue };
            first_row.get_or_insert(iy);
            last_row = Some(iy);
            first_col = first_col.min(a);
            last_col = last_col.max(b);
            low = low.min(l);
            high = high.max(t);
        }
        let (first_row, last_row) = (first_row?, last_row?);
        // A side at the column before the first with material, or after the
        // last, clipped to the footprint.
        let at = |i: f64, o: f64| o + i * pitch;
        let min = DVec2::new(
            at(f64::from(first_col) - 1.0, origin.x).max(lo.x),
            at(f64::from(first_row) - 1.0, origin.y).max(lo.y),
        );
        let max = DVec2::new(
            at(f64::from(last_col) + 1.0, origin.x).min(hi.x),
            at(f64::from(last_row) + 1.0, origin.y).min(hi.y),
        );
        Some((min.extend(low.max(bottom)), max.extend(high)))
    }

    /// Of the columns whose positions lie within the rectangle from `lo` to
    /// `hi`, its sides included, how many hold material at height `z` or
    /// above, and how many there are.
    pub fn reaching(&self, lo: DVec2, hi: DVec2, z: f64) -> (u64, u64) {
        let f = &self.field;
        let (pitch, origin, nx, ny) = (f.pitch(), f.origin(), f.nx(), f.ny());
        let span = |a: f64, b: f64, o: f64, n: u32| -> Option<(u32, u32)> {
            let first = ((a - o) / pitch - ON_SIDE).ceil().max(0.0);
            let last = ((b - o) / pitch + ON_SIDE).floor();
            if last < first || last < 0.0 || first >= f64::from(n) {
                return None;
            }
            Some((
                super::cell_index(first, n),
                super::cell_index(last.min(f64::from(n) - 1.0), n),
            ))
        };
        let (Some((x0, x1)), Some((y0, y1))) = (
            span(lo.x, hi.x, origin.x, nx),
            span(lo.y, hi.y, origin.y, ny),
        ) else {
            return (0, 0);
        };
        let floor = self.floor;
        (y0..=y1)
            .into_par_iter()
            .map(|iy| {
                let mut reach = 0_u64;
                for ix in x0..=x1 {
                    // The top is the highest material in its column, and a
                    // column with none has its top at the floor.
                    if f.get(ix, iy).is_some_and(|t| t > floor && t >= z) {
                        reach += 1;
                    }
                }
                (reach, u64::from(x1 - x0 + 1))
            })
            .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
}
