//! A sweep under way: moves the stock has not been cut by yet, waiting to
//! cut it together, and the stock, which cannot be looked at past them.
//!
//! A finish makes hundreds of thousands of short moves, each lowering a few
//! thousand cells: too little for one move to be worth handing to several
//! threads. So where nothing looks at the stock between moves, they wait,
//! in order, and cut it together, a band of rows a thread, each row cut by the
//! moves that reach it in their order. Rows are independent, so every cell and
//! what is said of every move come out as cutting move by move makes them.
//!
//! [`Making`] holds the stock while it lasts, by a borrow nothing else can look
//! past, and never gives it out: what watches the sweep and what rides with the
//! tool are shown it here, after what waits has cut it. Let go of at any point,
//! it first cuts what still waits. The one thing it asks of the stock without
//! cutting is whether the body riding with the tool is clear of it, which what
//! waits can only make truer.

use glam::DVec3;
use rayon::prelude::*;

use super::super::under::Beneath;
use super::super::{
    CellRect, Guard, MoveClass, MoveCut, SimMove, Stock, Swept, SweptTool, Watcher,
};
use super::{Laid, On, PARALLEL_CELLS, Piece, RowCut, gathered, lower_rows};

/// The most rows of cells, and stamps of sloping moves, that wait: counted once
/// for each piece of a move that reaches the row. What each holds until it is
/// told, and the pieces themselves, come to some ten megabytes at the most, and
/// a finish's tool a hundred cells across waits a few thousand moves, a turn or
/// so of a spiral, enough to give every thread rows of its own.
pub(in crate::stock) const MOST_WAITING: usize = 1 << 18;

/// The rows one band of them holds: few enough to share the stock out evenly
/// among threads, enough that a piece falls in a few bands only.
const BAND: usize = 16;

/// Pieces of moves waiting to cut the stock, the stock, and what is told of it.
pub(super) struct Making<'s, 'g, 'b, T: SweptTool, B: Beneath, G: SweptTool> {
    stock: &'s mut Stock,
    on: On<'s, T, B>,
    watch: &'s mut dyn Watcher,
    guard: Option<&'g mut Guard<'b, G>>,
    /// The straight pieces waiting, in order.
    pieces: Vec<Laid>,
    /// The moves they are of, in order: which each is, what it may touch, and
    /// where its pieces end.
    moves: Vec<(usize, MoveClass, usize)>,
    /// What waits, counted as [`MOST_WAITING`] says, and the cells it works out.
    waiting: usize,
    work: u64,
    /// The most that may wait before it cuts, counted so.
    most: usize,
    swept: Swept,
}

impl<'s, 'g, 'b, T: SweptTool, B: Beneath, G: SweptTool> Making<'s, 'g, 'b, T, B, G> {
    /// Nothing waiting to cut `stock` with `tool`, `beneath` lying under its
    /// tops; `watch` to be told of each move, and `guard`'s body, where there is
    /// one, riding with the tool. No more than `most` waits.
    pub(super) fn new(
        stock: &'s mut Stock,
        (tool, beneath): (&'s T, &'s B),
        guard: Option<&'g mut Guard<'b, G>>,
        watch: &'s mut dyn Watcher,
        most: usize,
    ) -> Self {
        Self {
            on: stock.on(tool, beneath),
            stock,
            watch,
            guard,
            pieces: Vec::new(),
            moves: Vec::new(),
            waiting: 0,
            work: 0,
            most,
            swept: Swept::default(),
        }
    }

    /// Show the stock, as every move given so far leaves it, to what watches,
    /// where it looks before move `i`.
    pub(super) fn show(&mut self, i: usize) {
        if self.watch.looks(i) {
            self.make();
            self.watch.before(self.stock, i);
        }
    }

    /// How far the stock, as every move given so far leaves it, stands into
    /// the body riding with the tool along move `m` from `from`, and how far from
    /// the axis: `None` where it does not, or nothing rides.
    ///
    /// Asked first of the stock with what waits not yet cut. It stands no lower
    /// so than it will, so where the body is clear of it, it is clear; and it
    /// mostly is.
    pub(super) fn met(&mut self, from: DVec3, m: &SimMove) -> Option<(f64, f64)> {
        self.stock.guarded_move(from, m, self.guard.as_deref()?)?;
        self.make();
        let guard = self.guard.as_deref_mut()?;
        guard.catch_up(self.stock);
        self.stock.guarded_move(from, m, guard)
    }

    /// Move `i`, `m` from `from`, to cut the stock after those given before it,
    /// the first given of itself stamped at its start, and each a guard rides
    /// with: any other's was stamped as the end of the move before.
    pub(super) fn add(&mut self, i: usize, from: DVec3, m: &SimMove) {
        // An arc is swept as chords within a tenth of a cell of it; a
        // straight move is its one chord.
        let chords;
        let ends: &[DVec3] = match m.arc {
            None => std::slice::from_ref(&m.to),
            Some(arc) => {
                chords = self.stock.chords(arc, from, m.to);
                &chords
            }
        };
        let mut whole = i == 1 || self.guard.is_some();
        let mut a = from;
        for &b in ends {
            if let Some(laid) = self.stock.piece((a, b), self.on.tool.max_radius(), whole) {
                self.waiting += laid.rows();
                self.work = self.work.saturating_add(laid.work);
                self.pieces.push(laid);
            }
            whole = false;
            a = b;
        }
        self.moves.push((i, m.class, self.pieces.len()));
        if self.waiting >= self.most {
            self.make();
        }
    }

    /// Cut the stock by what waits, and tell of it.
    fn make(&mut self) {
        if self.moves.is_empty() {
            return;
        }
        let nx = self.stock.field.nx() as usize;
        let on = &self.on;
        let data = self.stock.field.data_mut();
        let cell = on.pitch * on.pitch;
        let cuts: Vec<Piece> = if self.pieces.len() > 1 && self.work >= PARALLEL_CELLS {
            in_bands(data, (nx, cell), &self.pieces, on)
        } else {
            self.pieces
                .iter()
                .map(|p| lower_rows(data, (nx, cell), p, on))
                .collect()
        };
        self.pieces.clear();
        self.waiting = 0;
        self.work = 0;
        let mut cuts = cuts.into_iter();
        let mut done = 0;
        for (i, class, end) in self.moves.drain(..) {
            let mut cut = MoveCut::default();
            for piece in cuts.by_ref().take(end - done) {
                cut.deepest = cut.deepest.max(piece.deepest);
                cut.removed += piece.removed;
                self.swept.touched = CellRect::join(self.swept.touched, piece.touched);
                if let (Some(guard), Some(rect)) = (self.guard.as_deref_mut(), piece.touched) {
                    guard.lowered(rect);
                }
            }
            done = end;
            self.watch.cut(i, cut);
            if class == MoveClass::Rapid && cut.deepest > on.pitch * 0.01 {
                self.swept.rapid_contacts += 1;
                self.swept.deepest_rapid_contact_mm =
                    self.swept.deepest_rapid_contact_mm.max(cut.deepest);
            }
        }
    }

    /// Every move given made, and the guard kept to the stock.
    fn end(&mut self) {
        self.make();
        if let Some(guard) = self.guard.as_deref_mut() {
            guard.catch_up(self.stock);
        }
    }

    /// Every move given made: what they did. Letting go of it then finds nothing
    /// waiting and nothing stale.
    pub(super) fn finish(mut self) -> Swept {
        self.end();
        self.swept
    }
}

/// Let go of before it is finished, the moves given cut the stock all the same.
/// Not where a panic unwinds through it: the panic may be of what it would tell.
impl<T: SweptTool, B: Beneath, G: SweptTool> Drop for Making<'_, '_, '_, T, B, G> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.end();
        }
    }
}

/// Lower `data`, a field `nx` cells across, by `pieces` in their order, bands of
/// rows in parallel, a cell being `cell` square millimetres. Returns what each
/// piece cut, as [`lower_rows`] gives it.
fn in_bands<T: SweptTool, B: Beneath>(
    data: &mut [f32],
    (nx, cell): (usize, f64),
    pieces: &[Laid],
    on: &On<'_, T, B>,
) -> Vec<Piece> {
    // Each band's cuts: by piece, and of a piece by row, both rising.
    let bands: Vec<Vec<(usize, u32, RowCut)>> = data
        .par_chunks_mut((nx * BAND).max(1))
        .enumerate()
        .map(|(k, cells)| {
            let first = k * BAND;
            let rows = cells.len() / nx.max(1);
            let mut cuts = Vec::new();
            for (n, piece) in pieces.iter().enumerate() {
                let (y0, y1) = (piece.rect.y0 as usize, piece.rect.y1 as usize + 1);
                let (lo, hi) = (y0.max(first), y1.min(first + rows));
                let Some(cells) = (lo < hi)
                    .then(|| cells.get_mut((lo - first) * nx..(hi - first) * nx))
                    .flatten()
                else {
                    continue;
                };
                let from = piece.rect.y0.max(u32::try_from(first).unwrap_or(u32::MAX));
                for (row, iy) in cells.chunks_mut(nx).zip(from..) {
                    if let Some(c) = piece.lower_row(iy, row, on) {
                        cuts.push((n, iy, c));
                    }
                }
            }
            cuts
        })
        .collect();
    // A piece's rows, from its first band to its last, are its rows in order.
    let mut left: Vec<_> = bands.iter().map(|cuts| cuts.iter().peekable()).collect();
    pieces
        .iter()
        .enumerate()
        .map(|(n, piece)| {
            let bands = piece.rect.y0 as usize / BAND..=piece.rect.y1 as usize / BAND;
            let rows = left.get_mut(bands).unwrap_or_default().iter_mut();
            gathered(
                rows.flat_map(|cuts| {
                    std::iter::from_fn(|| cuts.next_if(|c| c.0 == n)).map(|&(_, iy, c)| (iy, c))
                }),
                cell,
            )
        })
        .collect()
}
