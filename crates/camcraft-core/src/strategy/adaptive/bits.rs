//! The stock at a level as rows of bits (trial): one bit a square cell, set
//! where stock stands at the cell's middle.
//!
//! Cutting clears bits: what a tool sweeps along a move is taken out row by
//! row, each row's stretch with whole-word operations, and the bits cleared
//! are counted, so the area a move newly takes is a count. Reading the load
//! where a step would end is a scan of the tool's edge against the bits
//! ([`Bits::read`]). Neither depends on how much has been cut before.
//!
//! The bits say where stock is, to a cell: they steer, and say what is worth
//! a pass. No point of a path comes from a cell, and where the tool may be is
//! asked of the exact region.

use camcraft_geom::contour::{Contour, Region, simplify};
use glam::DVec2;

/// How far past the tool's edge the ring that reads the stock is, in cells:
/// further than the middle of a cell can be from a point in it, so no cell
/// the ring reads is one the tool's own disc, standing where the step
/// starts, has already cleared.
pub(super) const AHEAD_CELLS: f64 = 0.75;

/// How many samples the ring has to a cell of the tool's width: two, so a
/// cell is not stepped over.
const SAMPLES_A_CELL: f64 = 2.0;

/// Every so many'th sample of the ring is read first, and those between
/// only where two of them differ: stock narrower than this many samples
/// across the ring may go unseen, which is under two cells.
const COARSE: usize = 4;

/// Where a grid of cells lies.
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// The lower corner of cell (0, 0).
    lo: DVec2,
    /// A cell's side, and one over it.
    h: f64,
    inv: f64,
    /// Cells across and up.
    nx: usize,
    ny: usize,
}

/// The stock at a level, as rows of bits.
#[derive(Debug, Clone)]
pub(super) struct Bits {
    frame: Frame,
    /// The frame's, beside the bits, as every read asks them.
    lo: DVec2,
    h: f64,
    inv: f64,
    nx: usize,
    ny: usize,
    /// Words in a row.
    stride: usize,
    words: Vec<u64>,
}

/// The ring a tool's edge is read on: the half ahead of its middle, a hair
/// outside it, at places evenly spaced across the way it goes.
#[derive(Debug, Clone)]
pub(super) struct Ring {
    /// Each sample's place from the tool's middle, in cells: along the way
    /// it goes, and to its left.
    along: Vec<f64>,
    left: Vec<f64>,
    /// The angle from the way it goes up to each sample's near edge, from
    /// the right: one more than the samples.
    angle: Vec<f64>,
    /// How far apart the samples are across the way it goes, in millimetres.
    apart: f64,
    /// How far outside the tool's edge the ring is, in millimetres.
    ahead: f64,
    /// The angle at each end of the ring that lies beside the tool, past its
    /// edge: stock there stands clear of it.
    beside: f64,
}

/// What a ring read: the stock the tool's edge meets going a way.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Reading {
    /// The width of the cut square to the way it goes (decision 0073).
    pub(super) width: f64,
    /// The angle of the edge in stock right of the way it goes, and left.
    pub(super) right: f64,
    pub(super) left: f64,
    /// The largest share of the chip load a tooth takes
    /// (`Engaged::lead`): the cosine of the angle in stock nearest straight
    /// ahead.
    pub(super) lead: f64,
    /// How many of the ring's samples are in stock right of the way it
    /// goes, and left.
    pub(super) on_right: usize,
    pub(super) on_left: usize,
}

impl Ring {
    /// The ring of a tool `radius` in radius over cells `h` on a side.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(super) fn new(radius: f64, h: f64) -> Self {
        Self::ahead_by(radius, h, AHEAD_CELLS)
    }

    /// The ring of a tool `radius` in radius over cells `h` on a side, so
    /// many `cells` outside its edge.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(super) fn ahead_by(radius: f64, h: f64, cells: f64) -> Self {
        let ahead = cells * h;
        let ring = radius + ahead;
        // A whole number of coarse strides, so the last sample is one of
        // those read first.
        let n = ((2.0 * ring / h * SAMPLES_A_CELL / COARSE as f64).ceil() as usize).max(2) * COARSE;
        let apart = 2.0 * ring / n as f64;
        let mut along = Vec::with_capacity(n);
        let mut left = Vec::with_capacity(n);
        let mut angle = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let edge = (-ring + apart * i as f64) / ring;
            angle.push(edge.clamp(-1.0, 1.0).asin());
            if i < n {
                let y = -ring + apart * (i as f64 + 0.5);
                left.push(y / h);
                along.push((ring * ring - y * y).max(0.0).sqrt() / h);
            }
        }
        Self {
            along,
            left,
            angle,
            apart,
            ahead,
            beside: std::f64::consts::FRAC_PI_2 - (radius / ring).clamp(-1.0, 1.0).asin(),
        }
    }

    /// How finely a width is read, in millimetres: a sample.
    pub(super) fn resolution(&self) -> f64 {
        self.apart
    }
}

impl Frame {
    /// The cells of a row whose middles are from `x0` up to `x1`: the first,
    /// and one past the last.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn columns(self, x0: f64, x1: f64) -> (usize, usize) {
        let col = |x: f64| {
            ((x - self.lo.x) * self.inv - 0.5)
                .ceil()
                .clamp(0.0, self.nx as f64) as usize
        };
        (col(x0), col(x1))
    }

    /// Each row the tool's sweep along `a`–`b` covers, a tool `r` in radius,
    /// with the cells of it whose middles are inside the sweep: the row, the
    /// first cell and one past the last.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn swept_rows(self, a: DVec2, b: DVec2, r: f64, mut each: impl FnMut(usize, usize, usize)) {
        if !(a.is_finite() && b.is_finite() && r > 0.0) {
            return;
        }
        let row = |y: f64| ((y - self.lo.y) * self.inv - 0.5).ceil();
        let first = row(a.y.min(b.y) - r).max(0.0) as usize;
        let last = row(a.y.max(b.y) + r).min(self.ny as f64) as usize;
        // The sweep's two straight sides, each from beside `a` to beside
        // `b`: none where it does not move.
        let side = (b - a).try_normalize().map(|d| d.perp() * r);
        let r2 = r * r;
        for j in first..last {
            let y = self.lo.y + (j as f64 + 0.5) * self.h;
            let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
            for c in [a, b] {
                let dy = y - c.y;
                if dy * dy < r2 {
                    let w = (r2 - dy * dy).sqrt();
                    x0 = x0.min(c.x - w);
                    x1 = x1.max(c.x + w);
                }
            }
            if let Some(side) = side {
                for off in [side, -side] {
                    let (p, q) = (a + off, b + off);
                    if (p.y > y) != (q.y > y) {
                        let x = p.x + (y - p.y) / (q.y - p.y) * (q.x - p.x);
                        x0 = x0.min(x);
                        x1 = x1.max(x);
                    }
                }
            }
            if x0 < x1 {
                let (i0, i1) = self.columns(x0, x1);
                if i0 < i1 {
                    each(j, i0, i1);
                }
            }
        }
    }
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
            frame: Frame {
                lo,
                h,
                inv: 1.0 / h,
                nx,
                ny,
            },
            lo,
            h,
            inv: 1.0 / h,
            nx,
            ny,
            stride,
            words: vec![0; stride * ny],
        }
    }

    /// A cell's side.
    pub(super) fn pitch(&self) -> f64 {
        self.h
    }

    /// A cell's area.
    pub(super) fn cell_area(&self) -> f64 {
        self.h * self.h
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

    /// The box the cells cover: its lower and upper corner.
    pub(super) fn bounds(&self) -> (DVec2, DVec2) {
        #[allow(clippy::cast_precision_loss)]
        let size = DVec2::new(self.nx as f64, self.ny as f64) * self.h;
        (self.lo, self.lo + size)
    }

    /// Clear every cell whose middle is outside `region`.
    pub(super) fn keep_within(&mut self, region: &Region) {
        let mut mask = Self {
            words: vec![0; self.words.len()],
            ..*self
        };
        mask.fill(region);
        for (w, m) in self.words.iter_mut().zip(&mask.words) {
            *w &= m;
        }
    }

    /// Set each cell whose middle is inside `region`.
    fn fill(&mut self, region: &Region) {
        self.each_span(region, |bits, j, i0, i1| bits.set_span(j, i0, i1));
    }

    /// Take `region` out of the stock: how many cells it cleared.
    pub(super) fn clear_region(&mut self, region: &Region) -> u64 {
        let mut cleared = 0u64;
        self.each_span(region, |bits, j, i0, i1| {
            bits.span(j, i0, i1, |w, m| {
                cleared += u64::from((*w & m).count_ones());
                *w &= !m;
            });
        });
        cleared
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
    fn columns(&self, x0: f64, x1: f64) -> (usize, usize) {
        self.frame.columns(x0, x1)
    }

    /// Set the cells `i0..i1` of row `j`.
    fn set_span(&mut self, j: usize, i0: usize, i1: usize) {
        self.span(j, i0, i1, |w, m| {
            *w |= m;
        });
    }

    /// Each word of row `j` that holds any of the cells `i0..i1`, with the
    /// mask of those it holds.
    fn span(&mut self, j: usize, i0: usize, i1: usize, mut each: impl FnMut(&mut u64, u64)) {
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

    /// [`Bits::span`], reading only.
    fn span_read(&self, j: usize, i0: usize, i1: usize, mut each: impl FnMut(u64)) {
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
            if let Some(word) = self.words.get(base + w) {
                each(word & mask);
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
    fn row_word(&self, j: usize, from: i64) -> u64 {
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

    /// Whether stock stands at the point (`x`, `y`), given in cells from
    /// the grid's corner.
    #[inline]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn at_cells(&self, x: f64, y: f64) -> bool {
        // A negative or not-a-number place is no cell: the cast gives nought
        // only for those under one, so they are told apart first.
        x >= 0.0 && y >= 0.0 && self.cell(x as usize, y as usize)
    }

    /// Take what a tool `r` in radius sweeps along `a`–`b` out of the stock:
    /// how many cells it cleared.
    pub(super) fn clear_swept(&mut self, a: DVec2, b: DVec2, r: f64) -> u64 {
        let mut cleared = 0u64;
        let frame = self.frame;
        frame.swept_rows(a, b, r, |j, i0, i1| {
            self.span(j, i0, i1, |w, m| {
                cleared += u64::from((*w & m).count_ones());
                *w &= !m;
            });
        });
        cleared
    }

    /// The stock round `centre` out to `half` either way, drawn `n` characters
    /// a side, the top row the highest: `#` stock, `.` none, `o` the edge of
    /// a tool `r` in radius standing there, `>` where it is heading. For the
    /// trial's walk only.
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn picture(&self, centre: DVec2, heading: DVec2, r: f64, half: f64, n: usize) -> String {
        let step = 2.0 * half / n as f64;
        let mut out = String::new();
        for row in 0..n {
            let y = centre.y + half - (row as f64 + 0.5) * step;
            for col in 0..n {
                let x = centre.x - half + (col as f64 + 0.5) * step;
                let p = DVec2::new(x, y);
                let c = (p - self.lo) * self.inv;
                let stock = self.at_cells(c.x, c.y);
                let d = p.distance(centre);
                let ahead = (p - (centre + heading * r)).length() < 0.75 * step;
                out.push(if ahead {
                    '>'
                } else if (d - r).abs() < 0.5 * step {
                    if stock { '@' } else { 'o' }
                } else if stock {
                    '#'
                } else {
                    '.'
                });
            }
            out.push('\n');
        }
        out
    }

    /// How many cells of stock stand in what a tool `r` in radius sweeps
    /// along `a`–`b`.
    pub(super) fn count_swept(&self, a: DVec2, b: DVec2, r: f64) -> u64 {
        let mut count = 0u64;
        self.frame.swept_rows(a, b, r, |j, i0, i1| {
            self.span_read(j, i0, i1, |w| count += u64::from(w.count_ones()));
        });
        count
    }

    /// Whether the cell (`i`, `j`) is stock in a block of four: one of a
    /// square of two cells by two all standing. A cell alone, or a row of
    /// single cells, such as a cut leaves along its edge, is not.
    fn solid(&self, i: usize, j: usize) -> bool {
        let at = |di: usize, dj: usize| {
            // One less than nought is no cell.
            match ((i + di).checked_sub(1), (j + dj).checked_sub(1)) {
                (Some(x), Some(y)) => self.cell(x, y),
                _ => false,
            }
        };
        // The cell is (1, 1) of a three by three; each of the four squares
        // it is a corner of.
        at(1, 1)
            && ((at(0, 0) && at(1, 0) && at(0, 1))
                || (at(1, 0) && at(2, 0) && at(2, 1))
                || (at(0, 1) && at(0, 2) && at(1, 2))
                || (at(2, 1) && at(1, 2) && at(2, 2)))
    }

    /// How near the segment `a`–`b` comes to the middle of a cell of stock
    /// in a block of four ([`Bits::solid`]), up to `reach`: `reach` where
    /// nothing is nearer.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub(super) fn near_solid(&self, a: DVec2, b: DVec2, reach: f64) -> f64 {
        use camcraft_geom::engagement::segment_distance2;
        let mut least = reach * reach;
        self.frame.swept_rows(a, b, reach, |j, i0, i1| {
            let y = self.lo.y + (j as f64 + 0.5) * self.h;
            let mut i = i0;
            while i < i1 {
                // A word at a time: most hold nothing.
                let word = self.row_word(j, i as i64);
                let width = (i1 - i).min(64);
                let mut bits = if width == 64 {
                    word
                } else {
                    word & ((1u64 << width) - 1)
                };
                while bits != 0 {
                    let k = i + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if self.solid(k, j) {
                        let x = self.lo.x + (k as f64 + 0.5) * self.h;
                        least = least.min(segment_distance2(DVec2::new(x, y), a, b));
                    }
                }
                i += 64;
            }
        });
        least.sqrt()
    }

    /// How many cells of stock stand in all.
    pub(super) fn count(&self) -> u64 {
        self.words.iter().map(|w| u64::from(w.count_ones())).sum()
    }

    /// What the tool's edge meets with its middle at `centre`, going along
    /// `heading`, a unit vector: read on `ring`, a hair outside the edge,
    /// every few samples and between them only where two differ.
    pub(super) fn read(&self, ring: &Ring, centre: DVec2, heading: DVec2) -> Reading {
        let c = (centre - self.lo) * self.inv;
        let (ux, uy) = (heading.x, heading.y);
        let n = ring.along.len();
        let sample = |i: usize| -> bool {
            let (Some(&f), Some(&l)) = (ring.along.get(i), ring.left.get(i)) else {
                return false;
            };
            self.at_cells(c.x + f * ux - l * uy, c.y + f * uy + l * ux)
        };
        // The samples in stock, as stretches of them: each from its first to
        // one past its last.
        let mut reading = Reading::default();
        let mut count = 0usize;
        let half = n / 2;
        let angle = |i: usize| ring.angle.get(i).copied().unwrap_or(0.0);
        let mut close = |from: usize, to: usize, reading: &mut Reading| {
            count += to - from;
            // Right of the way it goes is the first half of the samples;
            // what reaches an end of the ring stands beside the tool there,
            // clear of its edge.
            if from < half {
                reading.on_right += to.min(half) - from;
                let right = angle(to.min(half)) - angle(from);
                reading.right += if from == 0 {
                    (right - ring.beside).max(0.0)
                } else {
                    right
                };
            }
            if to > half {
                reading.on_left += to - from.max(half);
                let left = angle(to) - angle(from.max(half));
                reading.left += if to == n {
                    (left - ring.beside).max(0.0)
                } else {
                    left
                };
            }
            // Straight ahead inside it, or the nearer of its ends.
            let lead = if from <= half && to > half {
                1.0
            } else if to <= half {
                angle(to).cos()
            } else {
                angle(from).cos()
            };
            reading.lead = reading.lead.max(lead);
        };
        let mut open: Option<usize> = None;
        let mut last = sample(0);
        if last {
            open = Some(0);
        }
        let first = last;
        let mut i = 0;
        while i + 1 < n {
            let next = (i + COARSE).min(n - 1);
            let there = sample(next);
            if there == last {
                i = next;
                continue;
            }
            // Between two that differ: each in turn.
            for k in i + 1..=next {
                let now = if k == next { there } else { sample(k) };
                if now != last {
                    match open.take() {
                        Some(from) => close(from, k, &mut reading),
                        None => open = Some(k),
                    }
                    last = now;
                }
            }
            i = next;
        }
        if let Some(from) = open {
            close(from, n, &mut reading);
        }
        // Stock that reaches an end of the ring stands beside the tool, past
        // its edge by what the ring is outside it: that much is not the
        // tool's to cut.
        #[allow(clippy::cast_precision_loss)]
        let mut width = ring.apart * count as f64;
        if first {
            width -= ring.ahead;
        }
        if last {
            width -= ring.ahead;
        }
        reading.width = width.max(0.0);
        reading
    }

    /// The stock in the box from `lo` to `hi` as a region: traced round the
    /// cells' middles, thinned to within `tolerance`. For what still asks
    /// regions of the stock; nothing a path follows.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        clippy::cast_possible_wrap
    )]
    pub(super) fn region_in(&self, lo: DVec2, hi: DVec2, tolerance: f64) -> Region {
        if self.nx == 0 || self.ny == 0 {
            return Region::default();
        }
        // The cells whose middles are in the box.
        let (i0, i1) = self.columns(lo.x, hi.x);
        let row = |y: f64| {
            ((y - self.lo.y) * self.inv - 0.5)
                .ceil()
                .clamp(0.0, self.ny as f64) as usize
        };
        let (j0, j1) = (row(lo.y), row(hi.y));
        if i0 >= i1 || j0 >= j1 {
            return Region::default();
        }
        // A row of the box's cells as words, the first cell at bit one of
        // the first word, so the cell before it, and after the last, read
        // as empty.
        let width = i1 - i0;
        let words = (width + 2).div_ceil(64);
        let fill = |out: &mut Vec<u64>, j: Option<usize>| {
            out.clear();
            out.resize(words, 0);
            let Some(j) = j.filter(|j| (j0..j1).contains(j)) else {
                return;
            };
            for (d, w) in out.iter_mut().enumerate() {
                // The word's first bit is the cell before the box's `d * 64`th.
                let from = (i0 + d * 64) as i64 - 1;
                let mut bits = self.row_word(j, from);
                // Nothing of the cell before the box, nor past its last.
                if d == 0 {
                    bits &= !1;
                }
                let past = (i1 as i64 - from).clamp(0, 64);
                if past < 64 {
                    bits &= (1u64 << past) - 1;
                }
                *w = bits;
            }
        };
        // Marching squares between rows: each square has a cell's middle at
        // each corner, and a segment where they differ, the stock on its
        // right. Points are kept as twice their place in cells, whole
        // numbers, so segments that meet are known to.
        let mut next: std::collections::HashMap<(i64, i64), (i64, i64)> =
            std::collections::HashMap::new();
        let (mut lower, mut upper) = (Vec::new(), Vec::new());
        fill(&mut lower, None);
        for jj in j0..=j1 {
            // The square between row `jj - 1` (lower) and row `jj` (upper).
            fill(&mut upper, (jj < j1).then_some(jj));
            for w in 0..words {
                let word = |row: &[u64], w: usize| row.get(w).copied().unwrap_or(0);
                let (a, b) = (word(&lower, w), word(&upper, w));
                // Each with its neighbour to the right brought beside it.
                let a1 = a >> 1 | word(&lower, w + 1) << 63;
                let b1 = b >> 1 | word(&upper, w + 1) << 63;
                let mut mixed = (a ^ a1) | (b ^ b1) | (a ^ b);
                while mixed != 0 {
                    let bit = mixed.trailing_zeros() as usize;
                    mixed &= mixed - 1;
                    let at = |v: u64| v >> bit & 1 == 1;
                    let (l0, l1, u0, u1) = (at(a), at(a1), at(b), at(b1));
                    let code =
                        u8::from(l0) | u8::from(l1) << 1 | u8::from(u1) << 2 | u8::from(u0) << 3;
                    // The square's lower left corner is the middle of cell
                    // (`k - 1`, `jj - 1`) of the box, `k` the bit's place.
                    let k = (w * 64 + bit) as i64;
                    let (x, y) = (2 * (i0 as i64 + k - 1) + 1, 2 * (jj as i64 - 1) + 1);
                    let bottom = (x + 1, y);
                    let right = (x + 2, y + 1);
                    let top = (x + 1, y + 2);
                    let left = (x, y + 1);
                    let mut seg = |p: (i64, i64), q: (i64, i64)| {
                        next.insert(p, q);
                    };
                    match code {
                        1 => seg(left, bottom),
                        2 => seg(bottom, right),
                        3 => seg(left, right),
                        4 => seg(right, top),
                        5 => {
                            seg(left, top);
                            seg(right, bottom);
                        }
                        6 => seg(bottom, top),
                        7 => seg(left, top),
                        8 => seg(top, left),
                        9 => seg(top, bottom),
                        10 => {
                            seg(top, right);
                            seg(bottom, left);
                        }
                        11 => seg(top, right),
                        12 => seg(right, left),
                        13 => seg(right, bottom),
                        14 => seg(bottom, left),
                        _ => {}
                    }
                }
            }
            std::mem::swap(&mut lower, &mut upper);
        }
        // Joined into rings, in the order of their first points, so the same
        // bits give the same region.
        let mut starts: Vec<(i64, i64)> = next.keys().copied().collect();
        starts.sort_unstable();
        let mut rings = Vec::new();
        let place = |p: (i64, i64)| self.lo + DVec2::new(p.0 as f64, p.1 as f64) * (0.5 * self.h);
        for start in starts {
            let mut ring: Vec<DVec2> = Vec::new();
            let mut at = start;
            // Bounded: each turn of the loop takes a segment away.
            while let Some(to) = next.remove(&at) {
                ring.push(place(at));
                at = to;
                if at == start {
                    break;
                }
            }
            if ring.len() >= 3
                && let Some(c) = Contour::new(simplify(&ring, true, tolerance))
            {
                rings.push(c);
            }
        }
        Region::new(rings)
    }

    /// The whole of the stock as a region ([`Bits::region_in`]).
    pub(super) fn region(&self, tolerance: f64) -> Region {
        #[allow(clippy::cast_precision_loss)]
        let hi = self.lo + DVec2::new(self.nx as f64, self.ny as f64) * self.h;
        self.region_in(self.lo, hi, tolerance)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn block(lo: DVec2, hi: DVec2, h: f64) -> Bits {
        Bits::of(&Region::rectangle(lo, hi), h)
    }

    /// A block's bits count its area, and a sweep through it takes the
    /// sweep's area, each cell once.
    #[test]
    fn a_sweep_takes_its_area_once() {
        let h = 0.05;
        let mut bits = block(DVec2::ZERO, DVec2::new(40.0, 30.0), h);
        let all = bits.count() as f64 * bits.cell_area();
        assert!((all - 1200.0).abs() < 1200.0 * 2e-3, "{all}");
        let (a, b, r) = (DVec2::new(10.0, 10.0), DVec2::new(25.0, 18.0), 3.0);
        let want = PI * r * r + 2.0 * r * a.distance(b);
        let took = bits.clear_swept(a, b, r) as f64 * bits.cell_area();
        assert!((took - want).abs() < want * 5e-3, "{took} against {want}");
        // Again, it takes nothing: every cell was counted once.
        assert_eq!(bits.clear_swept(a, b, r), 0);
        assert_eq!(bits.count_swept(a, b, r), 0);
        let left = bits.count() as f64 * bits.cell_area();
        assert!((all - left - took).abs() < 1e-9);
    }

    /// Many short steps take what one long sweep takes: the steps' counts add
    /// up to the sweep's, as each cell is cleared once.
    #[test]
    fn steps_add_up_to_the_sweep() {
        let h = 0.0625;
        let mut one = block(DVec2::ZERO, DVec2::new(40.0, 30.0), h);
        let mut many = one.clone();
        let (a, b, r) = (DVec2::new(8.0, 9.0), DVec2::new(30.0, 20.0), 3.0);
        let whole = one.clear_swept(a, b, r);
        let mut sum = 0;
        let n = 57;
        for k in 0..n {
            let (p, q) = (
                a.lerp(b, k as f64 / n as f64),
                a.lerp(b, (k + 1) as f64 / n as f64),
            );
            sum += many.clear_swept(p, q, r);
        }
        assert_eq!(whole, sum);
        assert_eq!(one.count(), many.count());
    }

    /// A side cut reads as wide as it is deep, a slot the tool's width, and
    /// nothing reads nothing: each to within a cell.
    #[test]
    fn the_ring_reads_the_width_of_cut() {
        let (r, h) = (3.0, 3.0 / 48.0);
        let ring = Ring::new(r, h);
        // Stock below y = 10, the tool going along +X with it on its right,
        // `ae` deep: its middle at y = 10 + r - ae. Its own disc where it
        // stands is cut first, as a step's start is.
        for ae in [0.3, 1.0, 2.0, 2.9] {
            for slant in [0.0_f64, 0.2, 0.7, 1.3] {
                let dir = DVec2::from_angle(slant);
                let normal = dir.perp();
                // The wall through the origin along `dir`, stock on its right.
                let wall = Region::new(vec![
                    Contour::new(vec![
                        dir * -40.0,
                        dir * 40.0,
                        dir * 40.0 - normal * 40.0,
                        dir * -40.0 - normal * 40.0,
                    ])
                    .unwrap(),
                ]);
                let mut bits = Bits::of(&wall, h);
                let at = normal * (r - ae) + dir * 3.3;
                bits.clear_swept(at - dir * 20.0, at, r);
                let next = at + dir * 0.4;
                let read = bits.read(&ring, next, dir);
                assert!(
                    (read.width - ae).abs() < h,
                    "side cut {ae} deep at {slant}: read {}",
                    read.width
                );
                assert!(read.left < 1e-9, "nothing on the left: {}", read.left);
                assert!(read.right > 0.0);
            }
        }
        // A slot: stock all round.
        let mut bits = block(DVec2::splat(-30.0), DVec2::splat(30.0), h);
        bits.clear_swept(DVec2::new(-10.0, 0.0), DVec2::ZERO, r);
        let read = bits.read(&ring, DVec2::new(0.4, 0.0), DVec2::X);
        assert!((read.width - 2.0 * r).abs() < h, "slot: {}", read.width);
        assert!((read.lead - 1.0).abs() < 1e-9);
        // Air.
        let bits = Bits::new(DVec2::splat(-30.0), DVec2::splat(30.0), h);
        assert_eq!(bits.read(&ring, DVec2::ZERO, DVec2::X), Reading::default());
    }

    /// The bits traced back to a region cover what they covered, to a cell.
    #[test]
    fn traced_back_it_is_the_same_stock() {
        let h = 0.1;
        let mut bits = block(DVec2::ZERO, DVec2::new(20.0, 12.0), h);
        bits.clear_swept(DVec2::new(5.0, 6.0), DVec2::new(15.0, 6.0), 2.0);
        let area = bits.count() as f64 * bits.cell_area();
        let traced = bits.region(0.5 * h);
        assert!((traced.area() - area).abs() < area * 0.01, "{} {area}", traced.area());
        // The hole is a hole.
        assert!(!traced.contains(DVec2::new(10.0, 6.0)));
        assert!(traced.contains(DVec2::new(1.0, 1.0)));
        // A window of it holds only what is in the window.
        let part = bits.region_in(DVec2::new(0.0, 0.0), DVec2::new(4.0, 4.0), 0.5 * h);
        assert!((part.area() - 16.0).abs() < 0.5, "{}", part.area());
        // Back to bits, it is the same cells but some of those on its edge,
        // which the thinning may leave outside by up to half a cell.
        let again = Bits::of(&traced, h);
        let moved = (again.count() as f64 - bits.count() as f64).abs() * bits.cell_area();
        assert!(moved < area * 0.02, "{moved}");
    }
}
