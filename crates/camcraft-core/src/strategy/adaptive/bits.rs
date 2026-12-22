//! A grid of square cells as rows of bits, one bit a cell: set where a
//! region stands at the cell's middle, or as its owner sets it. The exact
//! stock at a level keeps which of its cells are full and which mixed so
//! ([`super::stock::LevelStock`]), and a way round keeps where the tool may
//! stand so ([`super::way::Lattice`]). No point of a path comes from a cell.

use camcraft_geom::contour::{Contour, Region};
use glam::DVec2;

/// A grid of cells, as rows of bits.
#[derive(Debug, Clone)]
pub(super) struct Bits {
    /// The lower corner of cell (0, 0), a cell's side and one over it, and
    /// how many cells across and up.
    pub(super) lo: DVec2,
    pub(super) h: f64,
    pub(super) inv: f64,
    pub(super) nx: usize,
    pub(super) ny: usize,
    /// Words in a row.
    pub(super) stride: usize,
    pub(super) words: Vec<u64>,
}

impl Bits {
    /// Bits `h` on a side covering the box from `lo` to `hi`, none set.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(super) fn new(lo: DVec2, hi: DVec2, h: f64) -> Self {
        let count = |extent: f64| ((extent / h).ceil().max(1.0) as usize) + 2;
        let lo = lo - DVec2::splat(h);
        let (nx, ny) = (count(hi.x - lo.x), count(hi.y - lo.y));
        let stride = nx.div_ceil(64);
        Self {
            lo,
            h,
            inv: 1.0 / h,
            nx,
            ny,
            stride,
            words: vec![0; stride * ny],
        }
    }

    /// Bits over the same cells, none set.
    pub(super) fn blank(&self) -> Self {
        Self {
            words: vec![0; self.words.len()],
            ..*self
        }
    }

    /// The bits of `region`: each cell whose middle is inside it.
    pub(super) fn of(region: &Region, h: f64) -> Self {
        let Some((lo, hi)) = region.bounds() else {
            return Self::new(DVec2::ZERO, DVec2::ZERO, h);
        };
        let mut bits = Self::new(lo, hi, h);
        bits.fill(region);
        bits
    }

    /// How many cells it is across, and up.
    pub(super) fn dims(&self) -> (usize, usize) {
        (self.nx, self.ny)
    }

    /// The middle of cell (`i`, `j`).
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn middle(&self, i: usize, j: usize) -> DVec2 {
        self.lo + DVec2::new(i as f64 + 0.5, j as f64 + 0.5) * self.h
    }

    /// Whether cell (`i`, `j`) is set; none is outside the grid.
    pub(super) fn stands(&self, i: usize, j: usize) -> bool {
        self.cell(i, j)
    }

    /// Set each cell whose middle is inside `region`.
    fn fill(&mut self, region: &Region) {
        self.each_span(region, |bits, j, i0, i1| bits.set_span(j, i0, i1));
    }

    /// Each row's stretches of cells whose middles are inside `region`, by
    /// the even-odd rule, as [`Region::contains`] counts it: the row, the
    /// first cell and one past the last.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn each_span(&mut self, region: &Region, mut each: impl FnMut(&mut Self, usize, usize, usize)) {
        let mut crossings: Vec<Vec<f64>> = vec![Vec::new(); self.ny];
        for (a, b) in region.rings().iter().flat_map(Contour::edges) {
            if a.y == b.y {
                continue;
            }
            let (low, high) = if a.y < b.y { (a, b) } else { (b, a) };
            // Rows whose middle is at or above the lower end and below the
            // upper: `(a.y > y) != (b.y > y)`.
            let first = ((low.y - self.lo.y) * self.inv - 0.5).ceil().max(0.0) as usize;
            for j in first..self.ny {
                let y = self.lo.y + (j as f64 + 0.5) * self.h;
                if y >= high.y {
                    break;
                }
                if y < low.y {
                    continue;
                }
                let x = low.x + (y - low.y) / (high.y - low.y) * (high.x - low.x);
                if let Some(row) = crossings.get_mut(j) {
                    row.push(x);
                }
            }
        }
        for (j, mut row) in crossings.into_iter().enumerate() {
            row.sort_by(f64::total_cmp);
            for pair in row.chunks_exact(2) {
                if let &[x0, x1] = pair {
                    let (i0, i1) = self.columns(x0, x1);
                    each(self, j, i0, i1);
                }
            }
        }
    }

    /// The cells of a row whose middles are from `x0` up to `x1`: the first,
    /// and one past the last.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn columns(&self, x0: f64, x1: f64) -> (usize, usize) {
        let col = |x: f64| {
            ((x - self.lo.x) * self.inv - 0.5)
                .ceil()
                .clamp(0.0, self.nx as f64) as usize
        };
        (col(x0), col(x1))
    }

    /// Set the cells `i0..i1` of row `j`.
    pub(super) fn set_span(&mut self, j: usize, i0: usize, i1: usize) {
        self.span(j, i0, i1, |w, m| {
            *w |= m;
        });
    }

    /// Each word of row `j` that holds any of the cells `i0..i1`, with the
    /// mask of those it holds.
    pub(super) fn span(
        &mut self,
        j: usize,
        i0: usize,
        i1: usize,
        mut each: impl FnMut(&mut u64, u64),
    ) {
        let i1 = i1.min(self.nx);
        if j >= self.ny || i0 >= i1 {
            return;
        }
        let (w0, w1) = (i0 / 64, (i1 - 1) / 64);
        let base = j * self.stride;
        for w in w0..=w1 {
            let from = if w == w0 { i0 % 64 } else { 0 };
            let to = if w == w1 { (i1 - 1) % 64 + 1 } else { 64 };
            let mask = if to - from == 64 {
                u64::MAX
            } else {
                ((1u64 << (to - from)) - 1) << from
            };
            if let Some(word) = self.words.get_mut(base + w) {
                each(word, mask);
            }
        }
    }

    /// Whether stock stands at cell (`i`, `j`); none outside the grid.
    #[inline]
    fn cell(&self, i: usize, j: usize) -> bool {
        i < self.nx
            && j < self.ny
            && self
                .words
                .get(j * self.stride + i / 64)
                .is_some_and(|w| w >> (i % 64) & 1 == 1)
    }

    /// The 64 cells of row `j` from cell `from` on, as a word, the first its
    /// lowest bit: none where there is no cell.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn row_word(&self, j: usize, from: i64) -> u64 {
        if j >= self.ny {
            return 0;
        }
        let base = j * self.stride;
        let word = |w: i64| -> u64 {
            if w < 0 || w as usize >= self.stride {
                0
            } else {
                self.words.get(base + w as usize).copied().unwrap_or(0)
            }
        };
        let (w, shift) = (from.div_euclid(64), from.rem_euclid(64) as u32);
        if shift == 0 {
            word(w)
        } else {
            word(w) >> shift | word(w + 1) << (64 - shift)
        }
    }
}
