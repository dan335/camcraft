//! The stock at a level, exactly, and the cells that make asking it cheap.
//!
//! The stock is the level's region as it began, less everything a tool has
//! swept along a move since: each move a straight run of a round tool, its
//! sweep the two discs at its ends and the band between them. Nothing here
//! says otherwise: a question about the stock is answered from that region
//! and those moves, to a rounding.
//!
//! What makes it cheap is a grid of square cells, each in one of three
//! states: **full**, stock all over, for certain; **empty**, none of it
//! stock, for certain; **mixed**, not known. A region laid on the grid makes
//! full only the cells wholly inside it and mixed those its edge crosses; a
//! sweep makes empty only the cells wholly inside it and mixed every full
//! cell it touches, and leaves an empty one empty. So the cells are never
//! wrong, only unsure, and no question changes one: what a question works out
//! it may keep, but only where the next to ask it would work out the same. A
//! mixed cell is asked exactly: its square of the
//! grid, a bucket, lists the moves whose sweep's edge crossed a cell of it
//! that was not empty, and says whether the region's edge crosses it, and
//! those are all that can bound the stock in it.
//!
//! One question is asked of it everywhere the cut is measured: the arcs of a
//! circle that stand in stock ([`LevelStock::arcs`]). The circle's cells are
//! walked a row at a time; a full cell's piece of it is in, an empty one's
//! out, and only in mixed cells is the piece cut where the circle crosses a
//! sweep's edge or the region's, each part between in stock or not as its
//! middle is.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use camcraft_geom::contour::{Contour, Indexed, Region, RegionError, TICK};
use camcraft_geom::engagement::{Engaged, segment_cuts, segment_distance2, sweep_cuts};
use camcraft_geom::steps::bounded_count;
use glam::DVec2;

use super::bits::Bits;

/// A bucket is a square of two to this power cells a side.
const BUCKET: u32 = 3;

/// A tile of the stock as a region is a square of two to this power cells a
/// side: a whole number of words of a row of cells.
const TILE: u32 = 9;

/// The stock in a tile as a region, brought up to date only when asked
/// ([`LevelStock::region_in`]).
#[derive(Debug, Clone, Default)]
struct Tile {
    /// The moves that changed a cell near it, in order.
    moves: Vec<u32>,
    /// The stock in it as it stood after so many of them, a whole number of
    /// [`TOGETHER`], drawn to an arc: none until first asked.
    region: Option<(Region, usize, f64)>,
    /// The stock in it less all of them, as last asked for, how many they
    /// were and the arc it is drawn to: what it is until another comes.
    now: Option<(Region, usize, f64)>,
}

/// How many of a tile's moves are taken out of its region together. A region
/// less two moves together is drawn otherwise, within the arc, than less one
/// and then the other, so they are always taken the same ones together, not
/// those since it was last asked: it is the same region whenever it is asked.
const TOGETHER: usize = 256;

/// The edge of a sweep, to this share of its radius, counts as outside it:
/// the circle ahead of a tool is the edge of what it has swept, and is where
/// it cuts (as [`camcraft_geom::engagement::engaged`] counts a trail's).
const EDGE: f64 = 1e-9;

/// How far past a cell's side, in cells, an edge of the region counts as in
/// it: an edge along a line of the grid makes the cells both sides of it
/// mixed.
const BESIDE: f64 = 1e-9;

/// A move swept: a tool `r` in radius from `a` to `b`.
#[derive(Debug, Clone, Copy)]
struct Move {
    a: DVec2,
    b: DVec2,
    r: f64,
    /// The square of how far from the move a point is inside its sweep.
    inside2: f64,
}

impl Move {
    /// Whether it swept any place within `reach` of `p`.
    fn comes_within(&self, p: DVec2, reach: f64) -> bool {
        p.distance(closest(p, self.a, self.b)) <= self.r + reach
    }
}

/// The moves that have changed the stock since it was last asked for them
/// ([`LevelStock::new_moves`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct NewMoves {
    /// The first of them.
    from: usize,
    /// The box their sweeps are in: each move's own, grown by its radius.
    lo: DVec2,
    hi: DVec2,
}

impl NewMoves {
    /// Whether the box they are in meets that from `lo` to `hi`.
    pub(super) fn meets(&self, lo: DVec2, hi: DVec2) -> bool {
        hi.cmpge(self.lo).all() && lo.cmple(self.hi).all()
    }
}

/// What can bound the stock in a bucket's cells.
#[derive(Debug, Clone, Default)]
struct Near {
    /// Whether the region's edge crosses a cell of it.
    edge: bool,
    /// The moves whose sweep's edge crossed a cell of it that was not empty.
    moves: Vec<u32>,
}

/// What the moves since [`LevelStock::hold`] changed of the cells and their
/// buckets, in order, so they can be put back ([`LevelStock::rewind`]).
#[derive(Debug, Clone, Default)]
struct Held {
    /// How many moves had been swept when it was begun.
    from: usize,
    /// How many of each of the lists below there were as each move since
    /// came: of `words`, of `noted` and of `made`.
    before: Vec<(usize, usize, usize)>,
    /// Each word of the cells a move changed: its place, and the full cells
    /// and the mixed ones in it before.
    words: Vec<(usize, u64, u64)>,
    /// Each bucket a move was noted in, its place in `slots`.
    noted: Vec<usize>,
    /// Each bucket made for a move, its place in `slots`.
    made: Vec<usize>,
}

/// A cell's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Empty,
    Full,
    Mixed,
}

/// What a sweep made of the cells: how many full ones it emptied, how many
/// mixed ones it emptied, and how many full ones it made mixed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Swept {
    pub(super) full: u64,
    pub(super) mixed: u64,
    pub(super) touched: u64,
}

/// What questions asked through `&self` worked out, kept for the next. It is
/// never put into the cells: a cell made empty by a question would have the
/// arcs through it cut elsewhere, and so differ by a rounding, from where it
/// was not asked.
#[derive(Debug, Clone, Default)]
struct Settled {
    /// Mixed cells found to hold no stock, as the cells' words: so until a
    /// sweep's edge next touches the cell ([`LevelStock::touch`]).
    found: Vec<u64>,
    /// The shapes of the mixed cells asked since the stock last changed.
    shapes: std::collections::HashMap<usize, std::sync::Arc<Shape>>,
}

/// The stock in a mixed cell, as far as it does not hang on what asks it:
/// what bounds it there, and the points of those bounds stock stands off
/// that are not on a segment asked of it ([`LevelStock::in_cell`]). None
/// such is no stock in the cell.
#[derive(Debug)]
struct Shape {
    lo: DVec2,
    hi: DVec2,
    /// Whether the level's region's edge crosses the cell.
    edge: bool,
    /// The sweeps whose edge crosses the cell.
    moves: Vec<Move>,
    /// The cell's sides, the region's edges and the sweeps' sides and end
    /// circles, those that cross it.
    curves: Vec<Curve>,
    /// Where two of them cross, and the ends of the lines, that stock stands
    /// off.
    vertices: Vec<DVec2>,
}

impl Shape {
    /// How far off a point stock is looked for, in millimetres: more than
    /// the hair a sweep's edge counts as outside it by.
    const OFF: f64 = 1e-7;
    /// How far outside the cell, in millimetres, a point found on its side
    /// by arithmetic may be.
    const OUT: f64 = 1e-9;

    /// Whether stock stands at `y`, in the cell, `region` the level's.
    fn stands(&self, region: &Indexed, y: DVec2) -> bool {
        y.cmpge(self.lo).all()
            && y.cmple(self.hi).all()
            && (!self.edge || region.contains(y))
            && self
                .moves
                .iter()
                .all(|m| segment_distance2(y, m.a, m.b) >= m.inside2)
    }

    /// Whether `x`, in the cell, is a point of the stock: stock stands a
    /// hair off it into one of the corners the lines going along `t1` and
    /// `t2` there make, either side of the one line, or at it.
    fn off(&self, region: &Indexed, x: DVec2, t1: Option<DVec2>, t2: Option<DVec2>) -> bool {
        if !(x.cmpge(self.lo - Self::OUT).all() && x.cmple(self.hi + Self::OUT).all()) {
            return false;
        }
        let ways: [Option<DVec2>; 4] = match (t1, t2) {
            (Some(a), Some(b)) => match ((a + b).try_normalize(), (a - b).try_normalize()) {
                (Some(u), Some(v)) => [Some(u), Some(-u), Some(v), Some(-v)],
                _ => [Some(a.perp()), Some(-a.perp()), None, None],
            },
            (Some(a), None) | (None, Some(a)) => [Some(a.perp()), Some(-a.perp()), None, None],
            (None, None) => [Some(DVec2::ZERO), None, None, None],
        };
        ways.into_iter()
            .flatten()
            .any(|u| self.stands(region, x.clamp(self.lo, self.hi) + u * Self::OFF))
    }

    /// How near the segment `p`–`q` comes to the stock in the cell, where
    /// that is nearer than `best`: infinitely far where it is not.
    fn nearest(&self, region: &Indexed, p: DVec2, q: DVec2, best: f64) -> f64 {
        let mut least = f64::INFINITY;
        for &x in &self.vertices {
            least = least.min(segment_distance2(x, p, q).sqrt());
        }
        let mut offer = |x: DVec2, t: Option<DVec2>| {
            let d = segment_distance2(x, p, q).sqrt();
            if d < best.min(least) && self.off(region, x, t, None) {
                least = d;
            }
        };
        // On the segment itself: its ends, and where it crosses a line; and
        // where each line comes nearest it.
        offer(p, None);
        offer(q, None);
        let probe = Curve::Line(p, q);
        let mut points: Vec<DVec2> = Vec::new();
        for c in &self.curves {
            points.clear();
            if p != q {
                c.meets(&probe, &mut points);
            }
            c.nearest(p, q, &mut points);
            for &x in &points {
                offer(x, c.along(x));
            }
        }
        if least < best { least } else { f64::INFINITY }
    }
}

/// The stock at a level.
#[derive(Debug, Clone)]
pub(super) struct LevelStock {
    /// The cells that are full, and those that are mixed: none is both.
    full: Bits,
    mixed: Bits,
    /// The level's region as it began.
    region: Indexed,
    /// Every move that changed a cell.
    moves: Vec<Move>,
    /// Each bucket's place in `near`, one more than it: nought for none.
    slots: Vec<u32>,
    /// What the moves since it was last held changed: none until it is.
    held: Option<Held>,
    /// How many moves had changed it when it was last asked what is new
    /// ([`LevelStock::new_moves`]): none before, or where moves it was told of
    /// then have been put back since.
    told: Option<usize>,
    /// Buckets across.
    across: usize,
    near: Vec<Near>,
    /// The region the stock was before anything was swept.
    whole: Region,
    /// What questions worked out of the mixed cells.
    settled: std::cell::RefCell<Settled>,
    /// The stock as a region, in tiles, each brought up to date only when
    /// asked, and how many tiles across.
    tiles: std::cell::RefCell<Vec<Tile>>,
    tiles_across: usize,
}

/// The rows of a grid of cells `h` on a side from `lo` (`inv` is one over
/// `h`), `nx` across and `ny` up, that a tool `r` in radius going from `a` to
/// `b` reaches: each told to `f` with the cells of it the sweep touches at
/// all, from one to before another, and those wholly in it, likewise (none
/// where the second is not past the first).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn stadium_rows(
    (lo, h, inv, nx, ny): (DVec2, f64, f64, usize, usize),
    a: DVec2,
    b: DVec2,
    r: f64,
    mut f: impl FnMut(usize, (usize, usize), (usize, usize)),
) {
    let first = ((a.y.min(b.y) - r - lo.y) * inv).floor().max(0.0);
    let last = ((a.y.max(b.y) + r - lo.y) * inv)
        .floor()
        .min(ny as f64 - 1.0);
    if last < first || nx == 0 {
        return;
    }
    let (first, last) = (first as usize, last as usize);
    let side = (b - a).try_normalize().map(|d| d.perp() * r);
    let r2 = r * r;
    // The sweep along a line of the grid at height `y`: from where to
    // where, if it reaches it.
    let chord = |y: f64| -> Option<(f64, f64)> {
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
        (x0 <= x1).then_some((x0, x1))
    };
    // Its furthest left and right, and the heights it is so far at.
    let heights = |least: bool| {
        #[allow(clippy::float_cmp)]
        if a.x == b.x {
            (a.y.min(b.y), a.y.max(b.y))
        } else if (a.x < b.x) == least {
            (a.y, a.y)
        } else {
            (b.y, b.y)
        }
    };
    let (left, left_at) = (a.x.min(b.x) - r, heights(true));
    let (right, right_at) = (a.x.max(b.x) + r, heights(false));
    let col = |x: f64| ((x - lo.x) * inv).floor().clamp(0.0, nx as f64) as usize;
    let mut lower = chord(lo.y + first as f64 * h);
    for j in first..=last {
        let (y0, y1) = (lo.y + j as f64 * h, lo.y + (j + 1) as f64 * h);
        let upper = chord(y1);
        // Every cell of the row it touches: it is round, so from the
        // least to the most of where it is anywhere in the row.
        let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
        for c in [lower, upper].into_iter().flatten() {
            x0 = x0.min(c.0);
            x1 = x1.max(c.1);
        }
        if left_at.1 >= y0 && left_at.0 <= y1 {
            x0 = x0.min(left);
        }
        if right_at.1 >= y0 && right_at.0 <= y1 {
            x1 = x1.max(right);
        }
        if x0 <= x1 {
            let (o0, o1) = (col(x0), (col(x1) + 1).min(nx));
            // The cells wholly in it: those between where it is along
            // both the row's lines.
            let inner = match (lower, upper) {
                (Some(l), Some(u)) => {
                    let i0 = ((l.0.max(u.0) - lo.x) * inv).ceil().clamp(0.0, nx as f64);
                    let i1 = ((l.1.min(u.1) - lo.x) * inv).floor().clamp(0.0, nx as f64);
                    let (i0, i1) = (i0 as usize, i1 as usize);
                    if i0 < i1 {
                        (i0.clamp(o0, o1), i1.clamp(o0, o1))
                    } else {
                        (o1, o1)
                    }
                }
                _ => (o1, o1),
            };
            f(j, (o0, o1), inner);
        }
        lower = upper;
    }
}

/// A line or a circle that may bound the stock in a cell.
#[derive(Debug, Clone, Copy)]
enum Curve {
    /// The segment between two points.
    Line(DVec2, DVec2),
    /// The circle about a point, of a radius.
    Circle(DVec2, f64),
}

impl Curve {
    /// Whether any of it is in the box from `lo` to `hi`.
    fn crosses(&self, lo: DVec2, hi: DVec2) -> bool {
        match *self {
            Curve::Line(a, b) => box_distance(lo, hi, a, b) <= 0.0,
            Curve::Circle(c, r) => {
                let nearest = c.clamp(lo, hi).distance(c);
                let furthest = (c - lo).abs().max((c - hi).abs()).length();
                nearest <= r && r <= furthest
            }
        }
    }

    /// The way it goes at `x`, a point of it.
    fn along(&self, x: DVec2) -> Option<DVec2> {
        match *self {
            Curve::Line(a, b) => (b - a).try_normalize(),
            Curve::Circle(c, _) => (x - c).try_normalize().map(DVec2::perp),
        }
    }

    /// The points of it that may be its nearest to the segment `p`–`q`.
    fn nearest(&self, p: DVec2, q: DVec2, out: &mut Vec<DVec2>) {
        match *self {
            Curve::Line(a, b) => {
                out.extend([closest(p, a, b), closest(q, a, b), a, b]);
            }
            Curve::Circle(c, r) => {
                let square = (q - p).try_normalize().map(|d| c + d.perp());
                for toward in [Some(p), Some(q), square].into_iter().flatten() {
                    if let Some(u) = (toward - c).try_normalize() {
                        out.extend([c + u * r, c - u * r]);
                    }
                }
            }
        }
    }

    /// Where it meets `other`.
    fn meets(&self, other: &Curve, out: &mut Vec<DVec2>) {
        /// How far past a segment's ends, as a share of it, it still meets.
        const PAST: f64 = 1e-9;
        let on = |t: f64| (-PAST..=1.0 + PAST).contains(&t);
        match (*self, *other) {
            (Curve::Line(a, b), Curve::Line(c, d)) => {
                let (r, s) = (b - a, d - c);
                let cross = r.perp_dot(s);
                if cross.abs() > 1e-18 {
                    let t = (c - a).perp_dot(s) / cross;
                    let u = (c - a).perp_dot(r) / cross;
                    if on(t) && on(u) {
                        out.push(a + r * t);
                    }
                }
            }
            (Curve::Line(a, b), Curve::Circle(c, r)) | (Curve::Circle(c, r), Curve::Line(a, b)) => {
                let (d, f) = (b - a, a - c);
                let qa = d.length_squared();
                if qa > 0.0 {
                    let qb = 2.0 * f.dot(d);
                    let disc = qb * qb - 4.0 * qa * (f.length_squared() - r * r);
                    if disc >= 0.0 {
                        let root = disc.sqrt();
                        for t in [(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)] {
                            if on(t) {
                                out.push(a + d * t);
                            }
                        }
                    }
                }
            }
            (Curve::Circle(c0, r0), Curve::Circle(c1, r1)) => {
                let d = c1 - c0;
                let dist = d.length();
                if dist > 1e-12 && dist <= r0 + r1 && dist >= (r0 - r1).abs() {
                    let along = (dist * dist + r0 * r0 - r1 * r1) / (2.0 * dist);
                    let off = (r0 * r0 - along * along).max(0.0).sqrt();
                    let u = d / dist;
                    out.extend([
                        c0 + u * along + u.perp() * off,
                        c0 + u * along - u.perp() * off,
                    ]);
                }
            }
        }
    }
}

/// The point of the segment `a`–`b` nearest `p`.
fn closest(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 > 0.0 {
        a + ab * ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        a
    }
}

/// How far the segment `p`–`q` is from the box from `lo` to `hi`: nought
/// where it is in it or crosses it.
fn box_distance(lo: DVec2, hi: DVec2, p: DVec2, q: DVec2) -> f64 {
    let off = |x: DVec2| (x - x.clamp(lo, hi)).length();
    let (dp, dq) = (off(p), off(q));
    if dp <= 0.0 || dq <= 0.0 || p == q {
        return dp.min(dq);
    }
    // Whether it crosses the box: the part of it between the box's sides.
    let d = q - p;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (delta, from, least, most) in [(d.x, p.x, lo.x, hi.x), (d.y, p.y, lo.y, hi.y)] {
        if delta.abs() < f64::MIN_POSITIVE {
            if from < least || from > most {
                t0 = 1.0;
                t1 = 0.0;
            }
        } else {
            let (a, b) = ((least - from) / delta, (most - from) / delta);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
    }
    if t0 <= t1 {
        return 0.0;
    }
    // Apart: nearest at an end of the segment, or at a corner of the box.
    [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)]
        .into_iter()
        .map(|c| segment_distance2(c, p, q).sqrt())
        .fold(dp.min(dq), f64::min)
}

/// A count of cells as a real number: counts of cells are far below where a
/// real number stops holding every whole number, and one past `i32` (which
/// no grid comes near) is held at its end.
fn real(n: i64) -> f64 {
    f64::from(i32::try_from(n).unwrap_or(if n < 0 { i32::MIN } else { i32::MAX }))
}

/// [`real`] of a count that cannot be less than nought.
fn real_of(n: usize) -> f64 {
    real(i64::try_from(n).unwrap_or(i64::MAX))
}

/// The arcs of a circle that are in both `a` and `b`, each its start angle
/// and its counter-clockwise sweep, those that meet end to end joined.
fn both(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    /// Arcs nearer end to end than this, in radians, are one.
    const JOIN: f64 = 1e-9;
    // Each as stretches of one turn from nought, an arc past the turn two.
    let flat = |arcs: &[(f64, f64)]| {
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(arcs.len() + 1);
        for &(start, sweep) in arcs {
            if sweep >= TAU {
                out.push((0.0, TAU));
                continue;
            }
            let s = start.rem_euclid(TAU);
            let e = s + sweep;
            if e > TAU {
                out.push((s, TAU));
                out.push((0.0, e - TAU));
            } else {
                out.push((s, e));
            }
        }
        out
    };
    let (a, b) = (flat(a), flat(b));
    let mut met: Vec<(f64, f64)> = Vec::new();
    for &(s0, e0) in &a {
        for &(s1, e1) in &b {
            let (s, e) = (s0.max(s1), e0.min(e1));
            if e > s {
                met.push((s, e));
            }
        }
    }
    met.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut joined: Vec<(f64, f64)> = Vec::with_capacity(met.len());
    for (s, e) in met {
        match joined.last_mut() {
            Some(last) if s <= last.1 + JOIN => last.1 = last.1.max(e),
            _ => joined.push((s, e)),
        }
    }
    // One that ends at the turn and one that starts at it are one arc.
    if joined.len() > 1
        && let (Some(&first), Some(&last)) = (joined.first(), joined.last())
        && first.0 <= JOIN
        && last.1 >= TAU - JOIN
    {
        joined.pop();
        if let Some(head) = joined.first_mut() {
            *head = (last.0 - TAU, first.1);
        }
    }
    joined.into_iter().map(|(s, e)| (s, e - s)).collect()
}

/// The lowest `n` bits of a word.
#[inline]
fn low(n: u32) -> u64 {
    if n >= 64 { u64::MAX } else { (1u64 << n) - 1 }
}

impl LevelStock {
    /// The stock that is `region`, on cells `h` on a side.
    pub(super) fn of(region: &Region, h: f64) -> Self {
        let mut full = Bits::of(region, h);
        let mixed = full.blank();
        let across = (full.nx >> BUCKET) + 1;
        let up = (full.ny >> BUCKET) + 1;
        let tiles_across = (full.nx >> TILE) + 1;
        let tiles_up = (full.ny >> TILE) + 1;
        // A cell the edge crosses is mixed, whichever side its middle is.
        let mut stock = Self {
            slots: vec![0; across * up],
            held: None,
            told: None,
            across,
            near: Vec::new(),
            settled: std::cell::RefCell::default(),
            whole: region.clone(),
            tiles: std::cell::RefCell::new(vec![Tile::default(); tiles_across * tiles_up]),
            tiles_across,
            region: Indexed::of(region),
            moves: Vec::new(),
            mixed,
            full: full.blank(),
        };
        for (a, b) in region.rings().iter().flat_map(Contour::edges) {
            stock.lay_edge(&mut full, a, b);
        }
        stock.full = full;
        stock
    }

    /// A cell's side.
    pub(super) fn pitch(&self) -> f64 {
        self.full.h
    }

    /// Make mixed each cell the edge `a`–`b` of the region crosses, taking
    /// them out of `full`.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn lay_edge(&mut self, full: &mut Bits, a: DVec2, b: DVec2) {
        let (lo, inv) = (full.lo, full.inv);
        let (nx, ny) = (full.nx as f64, full.ny as f64);
        // In cells.
        let (a, b) = ((a - lo) * inv, (b - lo) * inv);
        if !(a.is_finite() && b.is_finite()) {
            return;
        }
        let first = (a.y.min(b.y) - BESIDE).floor().max(0.0);
        let last = (a.y.max(b.y) + BESIDE).floor().min(ny - 1.0);
        if last < first {
            return;
        }
        for j in first as usize..=last as usize {
            // The part of the edge in the row, and a hair past it.
            let (y0, y1) = (j as f64 - BESIDE, j as f64 + 1.0 + BESIDE);
            let (x0, x1) = if (b.y - a.y).abs() <= f64::MIN_POSITIVE {
                (a.x.min(b.x), a.x.max(b.x))
            } else {
                let t = |y: f64| ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
                let (p, q) = (a.x + (b.x - a.x) * t(y0), a.x + (b.x - a.x) * t(y1));
                (p.min(q), p.max(q))
            };
            let i0 = (x0 - BESIDE).floor().max(0.0);
            let i1 = (x1 + BESIDE).floor().min(nx - 1.0);
            if i1 < i0 {
                continue;
            }
            let (i0, i1) = (i0 as usize, i1 as usize + 1);
            self.mixed.set_span(j, i0, i1);
            full.span(j, i0, i1, |w, m| *w &= !m);
            for i in (i0 >> BUCKET)..=((i1 - 1) >> BUCKET) {
                self.near_mut(i, j >> BUCKET).edge = true;
            }
        }
    }

    /// What bounds the stock in bucket (`i`, `j`), made if it is not there.
    #[allow(clippy::cast_possible_truncation)]
    fn near_mut(&mut self, i: usize, j: usize) -> &mut Near {
        let at = j * self.across + i;
        let slot = self.slots.get(at).copied().unwrap_or(0);
        let k = if slot == 0 {
            if let Some(held) = &mut self.held {
                held.made.push(at);
            }
            self.near.push(Near::default());
            if let Some(s) = self.slots.get_mut(at) {
                *s = self.near.len() as u32;
            }
            self.near.len() - 1
        } else {
            slot as usize - 1
        };
        // The place was made above, or was there.
        #[allow(clippy::indexing_slicing)]
        &mut self.near[k]
    }

    /// What bounds the stock in the bucket of cell (`i`, `j`), if anything
    /// was ever said to.
    fn near(&self, i: usize, j: usize) -> Option<&Near> {
        let at = (j >> BUCKET) * self.across + (i >> BUCKET);
        let slot = self.slots.get(at).copied().unwrap_or(0);
        (slot as usize)
            .checked_sub(1)
            .and_then(|k| self.near.get(k))
    }

    /// The state of cell (`i`, `j`): empty outside the grid.
    #[inline]
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    fn state(&self, i: i64, j: i64) -> Cell {
        if i < 0 || j < 0 {
            return Cell::Empty;
        }
        let (i, j) = (i as usize, j as usize);
        if i >= self.full.nx || j >= self.full.ny {
            return Cell::Empty;
        }
        let at = j * self.full.stride + i / 64;
        let bit = 1u64 << (i % 64);
        if self.full.words.get(at).is_some_and(|w| w & bit != 0) {
            Cell::Full
        } else if self.mixed.words.get(at).is_some_and(|w| w & bit != 0) {
            Cell::Mixed
        } else {
            Cell::Empty
        }
    }

    /// Whether `p` is in the stock, asked of what bounds it near: the
    /// region's edge, where it comes near, and each sweep.
    #[cfg(test)]
    fn exactly(&self, p: DVec2, near: Option<&Near>) -> bool {
        let Some(near) = near else {
            return true;
        };
        (!near.edge || self.region.contains(p))
            && near.moves.iter().all(|&m| {
                self.moves
                    .get(m as usize)
                    .is_none_or(|m| segment_distance2(p, m.a, m.b) >= m.inside2)
            })
    }

    /// The cell `p` is in, counted from the grid's corner (a place past
    /// the reach of the counts, or not a number, gives the nearest count).
    #[allow(clippy::cast_possible_truncation)]
    fn cell_of(&self, p: DVec2) -> (i64, i64) {
        let u = ((p - self.full.lo) * self.full.inv).floor();
        (u.x as i64, u.y as i64)
    }

    /// Whether stock stands at `p`.
    #[cfg(test)]
    pub(super) fn stands(&self, p: DVec2) -> bool {
        if !((p - self.full.lo) * self.full.inv).is_finite() {
            return false;
        }
        let (i, j) = self.cell_of(p);
        match self.state(i, j) {
            Cell::Empty => false,
            Cell::Full => true,
            Cell::Mixed => match (usize::try_from(i), usize::try_from(j)) {
                (Ok(i), Ok(j)) => self.exactly(p, self.near(i, j)),
                _ => false,
            },
        }
    }

    /// Take what a tool `wide` in radius sweeps going once round the circle
    /// `r` in radius about `centre` out of the stock, as a helix's last turn,
    /// level at the depth it goes down to, does. Where `r` is no more than
    /// `wide` that is the whole disc of `r + wide`, taken exactly. Where it is
    /// more, a core `r - wide` in radius stands within the ring the tool
    /// sweeps: the ring is taken as legs whose ends are on the circle and
    /// which fall short of it by no more than `eps`, the tool drawn `eps`
    /// narrower, so a point taken is within `wide` of the circle (within
    /// `wide - eps` of a leg, whose nearest point is within `eps` of the
    /// circle), and the stock holds no less than stands either side of the
    /// ring, the core included.
    pub(super) fn sweep_round(&mut self, centre: DVec2, r: f64, wide: f64, eps: f64) {
        if !(r >= 0.0 && wide > 0.0 && eps > 0.0) {
            return;
        }
        if r <= wide {
            self.sweep(centre, centre, r + wide);
            return;
        }
        let narrower = wide - eps;
        if narrower <= 0.0 {
            return;
        }
        // Legs a turn of `step` round, each falling short of the circle by
        // r (1 - cos(step / 2)), no more than `eps`.
        let half = (1.0 - (eps / r).min(1.0)).acos();
        let n =
            camcraft_geom::steps::bounded_count((PI / half.max(1e-6)).ceil().clamp(8.0, 65_536.0));
        let at = |k: u32| centre + DVec2::from_angle(TAU * f64::from(k % n) / f64::from(n)) * r;
        for k in 0..n {
            self.sweep(at(k), at(k + 1), narrower);
        }
    }

    /// Take what a tool `r` in radius sweeps from `a` to `b` out of the
    /// stock: what that made of the cells.
    pub(super) fn sweep(&mut self, a: DVec2, b: DVec2, r: f64) -> Swept {
        self.settled.get_mut().shapes.clear();
        let mut swept = Swept::default();
        if !(a.is_finite() && b.is_finite() && r > 0.0 && r.is_finite()) {
            return swept;
        }
        let grid = (
            self.full.lo,
            self.full.h,
            self.full.inv,
            self.full.nx,
            self.full.ny,
        );
        let id = u32::try_from(self.moves.len()).unwrap_or(u32::MAX);
        let counts = |h: &Held| (h.words.len(), h.noted.len(), h.made.len());
        let before = self.held.as_ref().map(counts);
        let mut noted = false;
        stadium_rows(grid, a, b, r, |j, (o0, o1), (i0, i1)| {
            if i0 < i1 {
                self.empty(j, i0, i1, &mut swept);
            }
            for (e0, e1) in [(o0, i0.min(o1)), (i1.max(o0), o1)] {
                if e0 < e1 && self.touch(j, e0, e1, id, &mut swept) {
                    noted = true;
                }
            }
        });
        // Kept where it changed a cell: in the buckets of the cells its edge
        // crosses, and in each tile it reaches, for the stock as a region.
        if noted || swept.full > 0 || swept.mixed > 0 {
            let inside = r * (1.0 - EDGE);
            if let (Some(held), Some(before)) = (&mut self.held, before) {
                held.before.push(before);
            }
            self.moves.push(Move {
                a,
                b,
                r,
                inside2: inside * inside,
            });
            let reach = DVec2::splat(r);
            let tiles = self.tiles_over(a.min(b) - reach, a.max(b) + reach);
            let mut held = self.tiles.borrow_mut();
            for k in tiles {
                if let Some(t) = held.get_mut(k) {
                    t.moves.push(id);
                }
            }
        }
        swept
    }

    /// Hold the stock as it stands: how many moves have changed it. What is
    /// swept from here on can be put back ([`LevelStock::rewind`]), and what
    /// was before cannot any more.
    pub(super) fn hold(&mut self) -> usize {
        self.held = Some(Held {
            from: self.moves.len(),
            ..Held::default()
        });
        self.moves.len()
    }

    /// How many moves have changed the stock.
    pub(super) fn swept_so_far(&self) -> usize {
        self.moves.len()
    }

    /// The moves that have changed the stock since this was last asked: `None`
    /// where stock that was gone then is back ([`LevelStock::rewind`]), and
    /// nothing found of it then need be so any more.
    pub(super) fn new_moves(&mut self) -> Option<NewMoves> {
        let from = self.told.replace(self.moves.len())?;
        let far = DVec2::splat(f64::INFINITY);
        let (lo, hi) = self
            .moves
            .get(from..)?
            .iter()
            .fold((far, -far), |(lo, hi), m| {
                let r = DVec2::splat(m.r);
                (lo.min(m.a.min(m.b) - r), hi.max(m.a.max(m.b) + r))
            });
        Some(NewMoves { from, lo, hi })
    }

    /// Whether any of the `new` moves swept a place within `reach` of `p`.
    ///
    /// Only those filed in the tiles about `p` are asked, and none is missed. A
    /// move is filed ([`LevelStock::sweep`]) in every tile the box about its
    /// two ends, grown by its radius `r` each way, overlaps; the tiles asked are
    /// those the box about `p`, grown by `reach` each way, overlaps. A move that
    /// swept a place within `reach` of `p` has that place in both boxes, so in a
    /// tile of each. A box past the grid's edge counts there as at the edge,
    /// both alike.
    pub(super) fn swept_near(&self, new: &NewMoves, p: DVec2, reach: f64) -> bool {
        let far = DVec2::splat(reach);
        if !new.meets(p - far, p + far) {
            return false;
        }
        let tiles = self.tiles.borrow();
        self.tiles_over(p - far, p + far)
            .into_iter()
            .filter_map(|k| tiles.get(k))
            .any(|tile| {
                // In the order they were swept, so the new ones are the last.
                tile.moves
                    .iter()
                    .rev()
                    .map(|&id| id as usize)
                    .take_while(|&id| id >= new.from)
                    .filter_map(|id| self.moves.get(id))
                    .any(|m| m.comes_within(p, reach))
            })
    }

    /// The same, of every one of them.
    #[cfg(test)]
    pub(super) fn swept_near_by_all(&self, new: &NewMoves, p: DVec2, reach: f64) -> bool {
        self.moves
            .iter()
            .skip(new.from)
            .any(|m| m.comes_within(p, reach))
    }

    /// Put the stock back to how it stood after its first `k` moves, no fewer
    /// than when it was last held ([`LevelStock::hold`]): every question it is
    /// asked is answered as if the moves since had never been swept.
    pub(super) fn rewind(&mut self, k: usize) {
        let Some(mut held) = self.held.take() else {
            return;
        };
        let k = k.max(held.from);
        let since = k - held.from;
        if let Some(&(words, noted, made)) = held.before.get(since) {
            // The latest change first, so each word ends as it was before them
            // all.
            for (at, full, mixed) in held.words.drain(words..).rev() {
                if let Some(w) = self.full.words.get_mut(at) {
                    *w = full;
                }
                if let Some(w) = self.mixed.words.get_mut(at) {
                    *w = mixed;
                }
            }
            for at in held.noted.drain(noted..) {
                self.forget(at, k);
            }
            // Made in order, so the last made is the last there is.
            for at in held.made.drain(made..).rev() {
                self.near.pop();
                if let Some(slot) = self.slots.get_mut(at) {
                    *slot = 0;
                }
            }
            held.before.truncate(since);
        }
        self.held = Some(held);
        self.settled.get_mut().shapes.clear();
        self.moves.truncate(k);
        // What is swept in the place of moves put back is another's.
        self.told = self.told.filter(|&told| told <= k);
        for tile in self.tiles.get_mut() {
            let had = tile.moves.len();
            while tile.moves.last().is_some_and(|&id| id as usize >= k) {
                tile.moves.pop();
            }
            let kept = tile.moves.len();
            if kept < had {
                tile.now = None;
                if tile
                    .region
                    .as_ref()
                    .is_some_and(|&(_, done, _)| done > kept)
                {
                    tile.region = None;
                }
            }
        }
    }

    /// Take the moves from the `k`th on off the bucket at `at` in `slots`, and
    /// forget which of its cells were found to hold no stock, as one of them
    /// may have emptied it.
    fn forget(&mut self, at: usize, k: usize) {
        let slot = self.slots.get(at).copied().unwrap_or(0) as usize;
        if let Some(near) = slot.checked_sub(1).and_then(|n| self.near.get_mut(n)) {
            while near.moves.last().is_some_and(|&id| id as usize >= k) {
                near.moves.pop();
            }
        }
        let (i, j) = ((at % self.across) << BUCKET, (at / self.across) << BUCKET);
        let cells = low(1 << BUCKET) << (i % 64);
        let found = &mut self.settled.get_mut().found;
        for row in j..j + (1 << BUCKET) {
            if let Some(f) = found.get_mut(row * self.full.stride + i / 64) {
                *f &= !cells;
            }
        }
    }

    /// Each word of a row that holds any of the cells `i0..i1`, with the
    /// mask of those it holds.
    #[inline]
    fn words(i0: usize, i1: usize) -> impl Iterator<Item = (usize, u64)> {
        let (w0, w1) = (i0 / 64, (i1 - 1) / 64);
        (w0..=w1).map(move |w| {
            let from = if w == w0 { i0 % 64 } else { 0 };
            let to = if w == w1 { (i1 - 1) % 64 + 1 } else { 64 };
            #[allow(clippy::cast_possible_truncation)]
            (w, low((to - from) as u32) << from)
        })
    }

    /// Make the cells `i0..i1` of row `j` empty.
    fn empty(&mut self, j: usize, i0: usize, i1: usize, swept: &mut Swept) {
        let base = j * self.full.stride;
        for (w, m) in Self::words(i0, i1) {
            if let (Some(f), Some(x)) = (
                self.full.words.get_mut(base + w),
                self.mixed.words.get_mut(base + w),
            ) {
                if (*f | *x) & m == 0 {
                    continue;
                }
                if let Some(held) = &mut self.held {
                    held.words.push((base + w, *f, *x));
                }
                swept.full += u64::from((*f & m).count_ones());
                swept.mixed += u64::from((*x & m).count_ones());
                *f &= !m;
                *x &= !m;
            }
        }
    }

    /// Make mixed the cells `i0..i1` of row `j` that are not empty, the edge
    /// of move `id`'s sweep crossing them: whether any was not.
    fn touch(&mut self, j: usize, i0: usize, i1: usize, id: u32, swept: &mut Swept) -> bool {
        let base = j * self.full.stride;
        let mut any = false;
        for (w, m) in Self::words(i0, i1) {
            if let Some(f) = self.settled.get_mut().found.get_mut(base + w) {
                *f &= !m;
            }
            let (Some(f), Some(x)) = (
                self.full.words.get_mut(base + w),
                self.mixed.words.get_mut(base + w),
            ) else {
                continue;
            };
            let mut stands = (*f | *x) & m;
            if stands == 0 {
                continue;
            }
            any = true;
            if *f & m != 0 {
                if let Some(held) = &mut self.held {
                    held.words.push((base + w, *f, *x));
                }
                swept.touched += u64::from((*f & m).count_ones());
                *x |= *f & m;
                *f &= !m;
            }
            // Each bucket with one of them, once.
            let span = (1usize << BUCKET) - 1;
            while stands != 0 {
                let k = stands.trailing_zeros() as usize;
                let from = k & !span;
                stands &= !(low(1 << BUCKET) << from);
                let (i, j) = ((w * 64 + from) >> BUCKET, j >> BUCKET);
                let near = self.near_mut(i, j);
                if near.moves.last() != Some(&id) {
                    near.moves.push(id);
                    if let Some(held) = &mut self.held {
                        held.noted.push(j * self.across + i);
                    }
                }
            }
        }
        any
    }

    /// The arcs of the circle about `centre` of `radius` that stand in
    /// stock; with `ahead`, a unit vector, only of the half of it ahead of
    /// its middle going that way, which is all a tool going that way cuts
    /// with: the half behind is in what the move to there sweeps.
    pub(super) fn arcs(&self, centre: DVec2, radius: f64, ahead: Option<DVec2>) -> Engaged {
        self.arcs_after(centre, radius, ahead, &[], 0.0)
    }

    /// Where stock worth a pass touches a tool `radius` in radius standing
    /// at `centre`: the arcs, each its start angle and its counter-clockwise
    /// sweep, over which stock stands both `near` and `far` outside the
    /// tool's edge, those shorter than `least` along that edge left out.
    /// Stock thinner than from `near` to `far`, a film along a wall or
    /// between two passes, stands on one of the two circles and not the
    /// other, or on both over less than it is thick: it is not there to
    /// touch.
    pub(super) fn touching(
        &self,
        centre: DVec2,
        radius: f64,
        (near, far): (f64, f64),
        least: f64,
    ) -> Vec<(f64, f64)> {
        let inner = self.arcs(centre, radius + near, None);
        if inner.arcs().is_empty() {
            return Vec::new();
        }
        let outer = self.arcs(centre, radius + far, None);
        let mut out = both(inner.arcs(), outer.arcs());
        out.retain(|a| a.1 * radius >= least);
        out
    }

    /// [`LevelStock::arcs`], of the stock as it would stand were a tool
    /// `swept` in radius to go along `trail` first: for trying a way before
    /// it is cut.
    pub(super) fn arcs_after(
        &self,
        centre: DVec2,
        radius: f64,
        ahead: Option<DVec2>,
        trail: &[DVec2],
        swept: f64,
    ) -> Engaged {
        if !(centre.is_finite() && radius.is_finite() && radius > 0.0) {
            return Engaged::default();
        }
        let (from, sweep) = match ahead {
            Some(h) => (h.to_angle() - FRAC_PI_2, PI),
            None => (-PI, TAU),
        };
        let mut walk = Walk {
            stock: self,
            centre,
            radius,
            c: (centre - self.full.lo) * self.full.inv,
            r: radius * self.full.inv,
            state: Cell::Empty,
            since: from,
            piece: (from, from),
            buckets: Vec::new(),
            arcs: Vec::new(),
            trail,
            swept,
        };
        // A quarter of the circle at a time: along one, it goes one way
        // across and one way up.
        let end = from + sweep;
        let mut a = from;
        while a < end {
            let mut q = (a / FRAC_PI_2).floor();
            if (q + 1.0) * FRAC_PI_2 <= a {
                q += 1.0;
            }
            let b = ((q + 1.0) * FRAC_PI_2).min(end);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            walk.quarter(a, b, q.rem_euclid(4.0) as usize);
            a = b;
        }
        walk.turn(Cell::Empty, end);
        let mut arcs = walk.arcs;
        // An arc through where the walk began is one arc.
        if ahead.is_none()
            && arcs.len() > 1
            && let (Some(&first), Some(&last)) = (arcs.first(), arcs.last())
            && (first.0 - from).abs() < 1e-12
            && (last.0 + last.1 - end).abs() < 1e-12
        {
            arcs.pop();
            if let Some(f) = arcs.first_mut() {
                *f = (last.0, last.1 + first.1);
            }
        }
        for arc in &mut arcs {
            arc.0 = arc.0.rem_euclid(TAU);
        }
        Engaged::from_arcs(arcs)
    }

    /// The area of stock a tool `radius` in radius newly takes going
    /// straight from `a` to `b`, in square millimetres, asked over
    /// stretches no longer than `longest`: the width of the cut square to
    /// the way it goes, from the arcs of its edge in stock ahead of it,
    /// summed along the move. Where it does not move, nothing: what stands
    /// in the tool's own disc is not asked.
    ///
    /// The width ahead at a point is what going on from it takes, so it
    /// counts up to `b` and not at `b`: stock the tool only stops against is
    /// the next move's. It jumps there by construction, as the tool's own
    /// sweep ends in its circle, so the sum is by a rule that never asks at
    /// an end, Gauss's of three points: along a way already cut it is
    /// nothing. Simpson's gave the end a sixth, and a pass going over its
    /// own way again took that much at every step, for ever.
    ///
    /// Three points sum a smooth width as nearly as makes no matter (exactly
    /// up to a quintic). Where an edge of stock crosses a stretch `h` long
    /// the width is in pieces, and the sum is out by no more than: where it
    /// jumps by `w`, as from what a pass before cut into its end, 2/9 `w h`;
    /// where it starts as a root `c √s`, as onto a flat face, 0.063 `c
    /// h^1.5`; where its slope turns by `m`, as onto a corner, 0.0175 `m
    /// h²`. However long the move, no stretch is longer than `longest`.
    pub(super) fn area_along(&self, a: DVec2, b: DVec2, radius: f64, longest: f64) -> f64 {
        // Where along a stretch from 0 to 1 it asks, and what each counts.
        const ASKED: [(f64, f64); 3] = [
            (0.112_701_665_379_258_3, 5.0 / 18.0),
            (0.5, 8.0 / 18.0),
            (0.887_298_334_620_741_7, 5.0 / 18.0),
        ];
        let length = a.distance(b);
        let Some(h) = (b - a).try_normalize() else {
            return 0.0;
        };
        let n = bounded_count((length / longest).ceil());
        let piece = 1.0 / f64::from(n);
        let mut sum = 0.0;
        for k in 0..n {
            for (at, counts) in ASKED {
                let p = a.lerp(b, (f64::from(k) + at) * piece);
                let ahead = self.arcs(p, radius, Some(h));
                sum += counts * ahead.width(h, radius);
            }
        }
        sum * piece * length
    }

    /// How near stock the segment `a`–`b` comes (a point, where they are
    /// one), up to `reach`: `reach` where nothing is nearer. Exactly: a full
    /// cell is stock all over, and a mixed one is asked what bounds the
    /// stock in it ([`LevelStock::in_cell`]), nearest the segment first, and
    /// only while it could hold stock nearer than any found. It stops at the
    /// first stock found nearer than `enough`, and says how near that is.
    pub(super) fn nearest(&self, a: DVec2, b: DVec2, reach: f64, enough: f64) -> f64 {
        if !(a.is_finite() && b.is_finite() && reach > 0.0 && reach.is_finite()) {
            return reach;
        }
        let (lo, h, inv) = (self.full.lo, self.full.h, self.full.inv);
        let (nx, ny) = (self.full.nx, self.full.ny);
        if nx == 0 || ny == 0 {
            return reach;
        }
        let stride = self.full.stride;
        let mut best = reach;
        // The mixed cells that may hold stock nearer than the full ones, each
        // with how near its square comes.
        let mut mixed: Vec<(f64, usize, usize)> = Vec::new();
        // One found to hold no stock is no nearer than any.
        let settled = self.settled.borrow();
        let empty = |at: usize, bit: u64| settled.found.get(at).is_some_and(|word| word & bit != 0);
        if a == b {
            // From a point: the rows outward from its own, and along each
            // outward from its column each way, as far as anything can
            // still be nearer; a full cell ends a way along a row, as
            // nothing past it is nearer than it.
            let either =
                |j: usize, from: i64| self.full.row_word(j, from) | self.mixed.row_word(j, from);
            let (ic, jc) = self.cell_of(a);
            // The rows within reach: no further from its own either way.
            let rows = (self.cell_of(a + DVec2::splat(reach)).1 - jc)
                .max(jc - self.cell_of(a - DVec2::splat(reach)).1)
                + 1;
            let nxi = i64::try_from(nx).unwrap_or(i64::MAX);
            for k in 0..=rows {
                if k > 0 && real(k - 1) * h >= best {
                    break;
                }
                for jk in [jc + k, jc - k]
                    .into_iter()
                    .take(if k == 0 { 1 } else { 2 })
                {
                    let Some(j) = usize::try_from(jk).ok().filter(|&j| j < ny) else {
                        continue;
                    };
                    let (y0, y1) = (lo.y + real(jk) * h, lo.y + real(jk + 1) * h);
                    let gap = (y0 - a.y).max(a.y - y1).max(0.0);
                    if gap >= best {
                        continue;
                    }
                    for right in [true, false] {
                        let mut i = if right {
                            ic.max(0)
                        } else {
                            (ic - 1).min(nxi - 1)
                        };
                        while i >= 0 && i < nxi {
                            // On to the next cell that is not empty.
                            if right {
                                let word = either(j, i);
                                if word == 0 {
                                    i += 64;
                                } else {
                                    i += i64::from(word.trailing_zeros());
                                }
                            } else {
                                let word = either(j, i - 63);
                                if word == 0 {
                                    i -= 64;
                                } else {
                                    i -= i64::from(word.leading_zeros());
                                }
                            }
                            let Some(iu) = usize::try_from(i).ok().filter(|&i| i < nx) else {
                                break;
                            };
                            let (x0, x1) = (lo.x + real(i) * h, lo.x + real(i + 1) * h);
                            let across = (x0 - a.x).max(a.x - x1).max(0.0);
                            if across >= best {
                                break;
                            }
                            let d = across.hypot(gap);
                            let at = j * stride + iu / 64;
                            let bit = 1u64 << (iu % 64);
                            if self.full.words.get(at).is_some_and(|w| w & bit != 0) {
                                best = best.min(d);
                                break;
                            }
                            if d < best && self.state(i, jk) == Cell::Mixed && !empty(at, bit) {
                                mixed.push((d, iu, j));
                            }
                            i += if right { 1 } else { -1 };
                        }
                        if best < enough {
                            return best;
                        }
                    }
                }
            }
            drop(settled);
            return self.nearest_mixed(&mut mixed, (a, b), best, enough);
        }
        // Along a segment: every cell within reach that is not empty, the
        // full ones first, which cost nothing to ask.
        let grid = (lo, h, inv, nx, ny);
        let square = |i: usize, j: usize| {
            let c = lo + DVec2::new(real_of(i), real_of(j)) * h;
            box_distance(c, c + DVec2::splat(h), a, b)
        };
        stadium_rows(grid, a, b, best, |j, (o0, o1), _| {
            if best < enough || o0 >= o1 {
                return;
            }
            let base = j * stride;
            for (w, m) in Self::words(o0, o1) {
                let mut bits = self.full.words.get(base + w).copied().unwrap_or(0) & m;
                while bits != 0 {
                    let i = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    best = best.min(square(i, j));
                }
            }
        });
        if best < enough {
            return best;
        }
        stadium_rows(grid, a, b, best, |j, (o0, o1), _| {
            if o0 >= o1 {
                return;
            }
            let base = j * stride;
            for (w, m) in Self::words(o0, o1) {
                let known = settled.found.get(base + w).copied().unwrap_or(0);
                let mut bits = self.mixed.words.get(base + w).copied().unwrap_or(0) & m & !known;
                while bits != 0 {
                    let i = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let d = square(i, j);
                    if d < best {
                        mixed.push((d, i, j));
                    }
                }
            }
        });
        drop(settled);
        self.nearest_mixed(&mut mixed, (a, b), best, enough)
    }

    /// [`LevelStock::nearest`] of the mixed cells `cells`, each with how
    /// near its square comes, the full ones having come `best` near: each
    /// asked exactly, the nearest square first, until no square left is
    /// nearer than the stock found.
    fn nearest_mixed(
        &self,
        cells: &mut [(f64, usize, usize)],
        (a, b): (DVec2, DVec2),
        best: f64,
        enough: f64,
    ) -> f64 {
        let mut best = best;
        cells.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then((x.2, x.1).cmp(&(y.2, y.1))));
        for &(d, i, j) in cells.iter() {
            if d >= best || best < enough {
                break;
            }
            best = best.min(self.in_cell(i, j, a, b, best));
        }
        best
    }

    /// How near the segment `p`–`q` comes to the stock in the mixed cell
    /// (`i`, `j`), where that is nearer than `best`: infinitely far where it
    /// is not, or the cell holds none. The stock in the cell is the cell,
    /// in the region, outside every sweep whose edge crosses it; the point
    /// of it nearest the segment is on the segment, or where two of the
    /// lines and circles that bound it cross, or at an end of one of the
    /// lines, or where one of them comes nearest the segment. Each such
    /// point counts if stock stands a hair off it, to one side of the lines
    /// it is on. (A tongue of stock between two sweeps' edges that all but
    /// touch, thinner at its tip than that hair is far, is found only where
    /// it is that thick.) What does not hang on the segment, the cell's
    /// shape ([`Shape`]), is worked out once until the stock next changes.
    fn in_cell(&self, i: usize, j: usize, p: DVec2, q: DVec2, best: f64) -> f64 {
        let h = self.full.h;
        let lo = self.full.lo + DVec2::new(real_of(i), real_of(j)) * h;
        let hi = lo + DVec2::splat(h);
        let d_box = box_distance(lo, hi, p, q);
        if d_box >= best {
            return f64::INFINITY;
        }
        let (at, bit) = (j * self.full.stride + i / 64, 1u64 << (i % 64));
        if self
            .settled
            .borrow()
            .found
            .get(at)
            .is_some_and(|w| w & bit != 0)
        {
            return f64::INFINITY;
        }
        let Some(near) = self.near(i, j) else {
            return d_box;
        };
        let key = j * self.full.nx + i;
        let cached = self.settled.borrow().shapes.get(&key).cloned();
        let shape = match cached {
            Some(shape) => shape,
            None => {
                let shape = std::sync::Arc::new(self.shape(near, lo, hi));
                let mut s = self.settled.borrow_mut();
                if shape.vertices.is_empty() {
                    // Found to hold no stock: so until a sweep touches it.
                    if s.found.is_empty() {
                        s.found = vec![0; self.full.words.len()];
                    }
                    if let Some(w) = s.found.get_mut(at) {
                        *w |= bit;
                    }
                    return f64::INFINITY;
                }
                s.shapes.insert(key, std::sync::Arc::clone(&shape));
                shape
            }
        };
        shape.nearest(&self.region, p, q, best)
    }

    /// The shape of the stock in the mixed cell from `lo` to `hi`, of which
    /// `near` says what can bound it.
    fn shape(&self, near: &Near, lo: DVec2, hi: DVec2) -> Shape {
        let corners = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        // The sweeps whose edge crosses the cell: one that misses it bounds
        // nothing in it.
        let mut moves: Vec<Move> = Vec::new();
        for m in near
            .moves
            .iter()
            .filter_map(|&m| self.moves.get(m as usize))
        {
            if box_distance(lo, hi, m.a, m.b) < m.r {
                moves.push(*m);
            }
        }
        let mut edges: Vec<(DVec2, DVec2)> = Vec::new();
        if near.edge {
            self.region.edges_in(lo, hi, &mut |a, b| {
                if box_distance(lo, hi, a, b) <= 0.0 {
                    edges.push((a, b));
                }
            });
        }
        let mut shape = Shape {
            lo,
            hi,
            edge: near.edge,
            moves,
            curves: Vec::new(),
            vertices: Vec::new(),
        };
        if shape.moves.is_empty() && edges.is_empty() {
            let middle = 0.5 * (lo + hi);
            if shape.stands(&self.region, middle) {
                shape.vertices.extend(corners);
            }
            return shape;
        }
        // What bounds the stock here: the cell's sides, the region's edges,
        // and each sweep's two sides and the circles at its ends.
        let mut curves: Vec<Curve> = Vec::with_capacity(4 + edges.len() + 4 * shape.moves.len());
        for (k, &a) in corners.iter().enumerate() {
            if let Some(&b) = corners.get((k + 1) % 4) {
                curves.push(Curve::Line(a, b));
            }
        }
        curves.extend(edges.iter().map(|&(a, b)| Curve::Line(a, b)));
        for m in &shape.moves {
            curves.push(Curve::Circle(m.a, m.r));
            if let Some(d) = (m.b - m.a).try_normalize() {
                curves.push(Curve::Circle(m.b, m.r));
                let side = d.perp() * m.r;
                curves.push(Curve::Line(m.a + side, m.b + side));
                curves.push(Curve::Line(m.a - side, m.b - side));
            }
        }
        curves.retain(|c| c.crosses(lo, hi));
        // The points that do not hang on the segment: where two cross, and
        // the ends of the lines; those stock stands off.
        let mut vertices = Vec::new();
        let mut points: Vec<DVec2> = Vec::new();
        for (k, c) in curves.iter().enumerate() {
            if let Curve::Line(a, b) = *c {
                for x in [a, b] {
                    if shape.off(&self.region, x, c.along(x), None) {
                        vertices.push(x);
                    }
                }
            }
            for d in curves.iter().skip(k + 1) {
                points.clear();
                c.meets(d, &mut points);
                for &x in &points {
                    if shape.off(&self.region, x, c.along(x), d.along(x)) {
                        vertices.push(x);
                    }
                }
            }
        }
        shape.curves = curves;
        shape.vertices = vertices;
        shape
    }

    /// The stock within the box from `lo` to `hi`, as a region: the region
    /// it was less what every move swept, each drawn within its sweep by no
    /// more than `arc` and two ticks, so more than stands by no more than
    /// that, never less. Asked of the tiles the box touches, each brought up
    /// to date with the moves that changed a cell near it since it was last
    /// asked: a tile nobody asks costs nothing, and one with no cell that is
    /// not empty is none at once.
    pub(super) fn region_in(&self, lo: DVec2, hi: DVec2, arc: f64) -> Result<Region, RegionError> {
        let box_ = Region::rectangle(lo, hi);
        let mut pieces = Vec::new();
        for k in self.tiles_over(lo, hi) {
            let here = self.tile_region(k, arc)?;
            if !here.is_empty() {
                pieces.push(here.intersection(&box_)?);
            }
        }
        Region::union_all(&pieces)
    }

    /// The whole of the stock as a region ([`LevelStock::region_in`]).
    pub(super) fn region(&self, arc: f64) -> Result<Region, RegionError> {
        let n = self.tiles.borrow().len();
        let mut pieces = Vec::new();
        for k in 0..n {
            let here = self.tile_region(k, arc)?;
            if !here.is_empty() {
                pieces.push(here);
            }
        }
        Region::union_all(&pieces)
    }

    /// The box the cells cover: its lower and upper corner.
    pub(super) fn bounds(&self) -> (DVec2, DVec2) {
        let (lo, h) = (self.full.lo, self.full.h);
        (
            lo,
            lo + DVec2::new(real_of(self.full.nx), real_of(self.full.ny)) * h,
        )
    }

    /// The tiles the box from `lo` to `hi` overlaps, each its place in
    /// `tiles`.
    fn tiles_over(&self, lo: DVec2, hi: DVec2) -> Vec<usize> {
        let (nx, ny) = (self.full.nx, self.full.ny);
        if nx == 0 || ny == 0 || !(lo.is_finite() && hi.is_finite()) || hi.x < lo.x || hi.y < lo.y {
            return Vec::new();
        }
        // The cell, held to the grid, and its tile.
        let tile = |c: i64, n: usize| usize::try_from(c.max(0)).unwrap_or(0).min(n - 1) >> TILE;
        let ((i0, j0), (i1, j1)) = (self.cell_of(lo), self.cell_of(hi));
        let across = self.tiles_across;
        (tile(j0, ny)..=tile(j1, ny))
            .flat_map(|tj| (tile(i0, nx)..=tile(i1, nx)).map(move |ti| tj * across + ti))
            .collect()
    }

    /// Whether any cell of tile `k` is not empty.
    fn tile_has_stock(&self, k: usize) -> bool {
        let across = self.tiles_across.max(1);
        let (ti, tj) = (k % across, k / across);
        let words = 1usize << (TILE - 6);
        let stride = self.full.stride;
        let (w0, w1) = ((ti * words).min(stride), ((ti + 1) * words).min(stride));
        let (j0, j1) = (
            (tj << TILE).min(self.full.ny),
            ((tj + 1) << TILE).min(self.full.ny),
        );
        (j0..j1).any(|j| {
            (w0..w1).any(|w| {
                let at = j * stride + w;
                self.full.words.get(at).is_some_and(|x| *x != 0)
                    || self.mixed.words.get(at).is_some_and(|x| *x != 0)
            })
        })
    }

    /// The stock in tile `k` as a region, brought up to date: the region as
    /// it began within the tile, less what the moves noted in it swept
    /// ([`LevelStock::swept`]), [`TOGETHER`] at a time and then the rest.
    fn tile_region(&self, k: usize, arc: f64) -> Result<Region, RegionError> {
        if !self.tile_has_stock(k) {
            return Ok(Region::default());
        }
        let mut tiles = self.tiles.borrow_mut();
        let Some(tile) = tiles.get_mut(k) else {
            return Ok(Region::default());
        };
        #[allow(clippy::float_cmp)]
        if let Some((now, of, to)) = &tile.now
            && *of == tile.moves.len()
            && *to == arc
        {
            return Ok(now.clone());
        }
        #[allow(clippy::float_cmp)]
        let kept = tile.region.take().filter(|&(_, _, to)| to == arc);
        let (mut region, mut done) = match kept {
            Some((region, done, _)) => (region, done),
            None => {
                let across = self.tiles_across.max(1);
                let h = self.full.h;
                let lo = self.full.lo
                    + DVec2::new(real_of((k % across) << TILE), real_of((k / across) << TILE)) * h;
                let side = real_of(1 << TILE) * h;
                let whole = self
                    .whole
                    .intersection(&Region::rectangle(lo, lo + DVec2::splat(side)))?;
                (whole, 0)
            }
        };
        let less = |region: &Region, ids: &[u32]| -> Result<Region, RegionError> {
            if region.is_empty() || ids.is_empty() {
                Ok(region.clone())
            } else {
                region.difference(&self.swept(ids, arc)?)
            }
        };
        let rest = tile.moves.get(done..).unwrap_or(&[]);
        let (whole, last) = rest.as_chunks::<TOGETHER>();
        for together in whole {
            region = less(&region, together)?;
            done += TOGETHER;
        }
        let now = less(&region, last)?;
        tile.region = Some((region, done, arc));
        tile.now = Some((now.clone(), tile.moves.len(), arc));
        Ok(now)
    }

    /// What the moves `ids`, in the order they were made, swept, as a region
    /// drawn within it by no more than `arc` and two ticks: those that follow
    /// one another end to end at one radius as one line.
    fn swept(&self, ids: &[u32], arc: f64) -> Result<Region, RegionError> {
        let mut lines: Vec<(f64, Vec<Vec<DVec2>>)> = Vec::new();
        let mut discs: Vec<Contour> = Vec::new();
        let mut last: Option<(u32, Move)> = None;
        for &id in ids {
            let Some(&m) = usize::try_from(id).ok().and_then(|k| self.moves.get(k)) else {
                continue;
            };
            if m.a == m.b {
                discs.extend(super::disc(m.a, m.r - 2.0 * TICK, arc));
                last = None;
                continue;
            }
            #[allow(clippy::float_cmp)]
            let on = last.is_some_and(|(k, l)| k + 1 == id && l.b == m.a && l.r == m.r);
            #[allow(clippy::float_cmp)]
            let group = match lines.iter().position(|(r, _)| *r == m.r) {
                Some(g) => g,
                None => {
                    lines.push((m.r, Vec::new()));
                    lines.len() - 1
                }
            };
            if let Some((_, of)) = lines.get_mut(group) {
                match of.last_mut() {
                    Some(line) if on => line.push(m.b),
                    _ => of.push(vec![m.a, m.b]),
                }
            }
            last = Some((id, m));
        }
        let mut parts: Vec<Region> = Vec::with_capacity(lines.len() + 1);
        for (r, of) in &lines {
            // Grown by its radius and the arc, chords inside that.
            let within = r - arc - 2.0 * TICK;
            if within > 0.0 {
                parts.push(Region::around_polylines(of, within, arc));
            }
        }
        if !discs.is_empty() {
            parts.push(Region::union_of(&discs)?);
        }
        Region::union_all(&parts)
    }

    /// The cells whose middles are in stock, as bits: the full ones, and
    /// each mixed one whose middle is, asked exactly.
    #[allow(clippy::cast_precision_loss)]
    #[cfg(test)]
    pub(super) fn middles(&self) -> Bits {
        let mut bits = self.full.clone();
        let stride = self.full.stride;
        for (at, &word) in self.mixed.words.iter().enumerate() {
            let mut word = word;
            let (j, w) = (at / stride.max(1), at % stride.max(1));
            while word != 0 {
                let k = word.trailing_zeros() as usize;
                word &= word - 1;
                let i = w * 64 + k;
                if self.exactly(self.full.middle(i, j), self.near(i, j))
                    && let Some(out) = bits.words.get_mut(at)
                {
                    *out |= 1u64 << k;
                }
            }
        }
        bits
    }

    /// How many cells are full, and how many mixed.
    #[cfg(test)]
    pub(super) fn cells(&self) -> (u64, u64) {
        let count = |b: &Bits| {
            b.words
                .iter()
                .map(|w| u64::from(w.count_ones()))
                .sum::<u64>()
        };
        (count(&self.full), count(&self.mixed))
    }
}

/// A walk round a circle's cells, finding its arcs in stock.
struct Walk<'a> {
    stock: &'a LevelStock,
    /// The circle, in millimetres, and in cells from the grid's corner.
    centre: DVec2,
    radius: f64,
    c: DVec2,
    r: f64,
    /// The state of the cells it is in a run of, and the angle the run
    /// began at.
    state: Cell,
    since: f64,
    /// The quarter being walked: the angles it is from and to.
    piece: (f64, f64),
    /// The buckets of a mixed run's cells.
    buckets: Vec<(usize, usize)>,
    arcs: Vec<(f64, f64)>,
    /// A trail a tool `swept` in radius is to have gone along first.
    trail: &'a [DVec2],
    swept: f64,
}

/// Where a walk came into a row: at an angle, or at a point, in cells.
#[derive(Clone, Copy)]
enum Came {
    At(f64),
    Through(DVec2),
}

impl Walk<'_> {
    /// Walk the circle from angle `a` to `b`, both in quarter `q` of it,
    /// counted from +X counter-clockwise.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn quarter(&mut self, a: f64, b: f64, q: usize) {
        self.piece = (a, b);
        let (c, r) = (self.c, self.r);
        let start = c + DVec2::from_angle(a) * r;
        let end = c + DVec2::from_angle(b) * r;
        // Right of the middle, and above it; and which way it goes up.
        let right = q == 0 || q == 3;
        let upper = q == 0 || q == 1;
        let up: i64 = if right { 1 } else { -1 };
        let (mut j, last) = (start.y.floor() as i64, end.y.floor() as i64);
        let mut came = Came::At(a);
        let mut x_in = start.x;
        loop {
            let done = if up > 0 { j >= last } else { j <= last };
            let (x_out, line) = if done {
                (end.x, None)
            } else {
                let y = if up > 0 { (j + 1) as f64 } else { j as f64 };
                let dy = y - c.y;
                let w = (r * r - dy * dy).max(0.0).sqrt();
                (if right { c.x + w } else { c.x - w }, Some(y))
            };
            self.row(j, x_in, x_out, came, upper);
            let Some(y) = line else {
                break;
            };
            came = Came::Through(DVec2::new(x_out, y));
            x_in = x_out;
            j += up;
        }
    }

    /// The angle of a point of the circle, in cells, within the quarter
    /// being walked.
    fn angle(&self, p: DVec2) -> f64 {
        let (a, b) = self.piece;
        let d = ((p - self.c).to_angle() - a + 1e-9).rem_euclid(TAU) - 1e-9;
        a + d.clamp(0.0, b - a)
    }

    /// Walk the cells of row `j` from where the circle is at `x_in` across
    /// to `x_out`, having come into it at `came`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn row(&mut self, j: i64, x_in: f64, x_out: f64, came: Came, upper: bool) {
        let came_at = |walk: &Self| match came {
            Came::At(a) => a,
            Came::Through(p) => walk.angle(p),
        };
        let (ia, ib) = (x_in.floor() as i64, x_out.floor() as i64);
        let (least, most) = (ia.min(ib), ia.max(ib));
        // A row all full or all empty, a word at a time.
        if most - least < 64 && j >= 0 {
            #[allow(clippy::cast_sign_loss)]
            let (n, row) = ((most - least + 1) as u32, j as usize);
            let m = low(n);
            let full = self.stock.full.row_word(row, least) & m;
            let mixed = self.stock.mixed.row_word(row, least) & m;
            let all = if full == m {
                Some(Cell::Full)
            } else if full == 0 && mixed == 0 {
                Some(Cell::Empty)
            } else {
                None
            };
            if let Some(state) = all {
                if state != self.state {
                    let at = came_at(self);
                    self.turn(state, at);
                }
                return;
            }
        }
        let step = if ib >= ia { 1 } else { -1 };
        let mut i = ia;
        loop {
            let state = self.stock.state(i, j);
            if state != self.state {
                let at = if i == ia {
                    came_at(self)
                } else {
                    // Across the line between the cell before and this one.
                    let x = if step > 0 { i as f64 } else { (i + 1) as f64 };
                    let dx = x - self.c.x;
                    let w = (self.r * self.r - dx * dx).max(0.0).sqrt();
                    let y = if upper { self.c.y + w } else { self.c.y - w };
                    self.angle(DVec2::new(x, y))
                };
                self.turn(state, at);
            }
            if state == Cell::Mixed {
                #[allow(clippy::cast_sign_loss)]
                let bucket = ((i as usize) >> BUCKET, (j as usize) >> BUCKET);
                if self.buckets.last() != Some(&bucket) {
                    self.buckets.push(bucket);
                }
            }
            if i == ib {
                break;
            }
            i += step;
        }
    }

    /// The run of cells in one state ends at angle `at`, and one of cells
    /// in `state` begins.
    fn turn(&mut self, state: Cell, at: f64) {
        match self.state {
            Cell::Empty => {}
            Cell::Full if self.trail.len() < 2 => self.keep(self.since, at),
            Cell::Full | Cell::Mixed => self.cut(self.since, at),
        }
        self.state = state;
        self.since = at;
        self.buckets.clear();
    }

    /// The arc from angle `a` to `b` is in stock.
    fn keep(&mut self, a: f64, b: f64) {
        if b <= a {
            return;
        }
        match self.arcs.last_mut() {
            Some(last) if (last.0 + last.1 - a).abs() < 1e-12 => last.1 += b - a,
            _ => self.arcs.push((a, b - a)),
        }
    }

    /// The parts of the arc from angle `a` to `b`, through mixed cells, that
    /// are in stock: cut where the circle crosses the edge of a sweep or of
    /// the region near those cells, each part between kept as its middle is
    /// in stock.
    fn cut(&mut self, a: f64, b: f64) {
        if b - a <= 1e-13 {
            return;
        }
        let stock = self.stock;
        self.buckets.sort_unstable();
        self.buckets.dedup();
        let mut edge = false;
        let mut ids: Vec<u32> = Vec::new();
        for &(i, j) in &self.buckets {
            let slot = stock.slots.get(j * stock.across + i).copied().unwrap_or(0);
            if let Some(near) = (slot as usize)
                .checked_sub(1)
                .and_then(|k| stock.near.get(k))
            {
                edge |= near.edge;
                ids.extend_from_slice(&near.moves);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        // The sweeps that may bound the stock here: those of the cells'
        // buckets, and the trail's.
        let inside = self.swept * (1.0 - EDGE);
        let moves: Vec<Move> = ids
            .iter()
            .filter_map(|&m| stock.moves.get(m as usize).copied())
            .chain(self.trail.windows(2).filter_map(|w| match w {
                &[a, b] => Some(Move {
                    a,
                    b,
                    r: self.swept,
                    inside2: inside * inside,
                }),
                _ => None,
            }))
            .collect();
        let (centre, radius) = (self.centre, self.radius);
        let at = |angle: f64| centre + DVec2::from_angle(angle) * radius;
        let mut raw: Vec<f64> = Vec::new();
        for m in &moves {
            sweep_cuts(centre, radius, m.a, m.b, m.r, &mut raw);
        }
        if edge {
            // The edges near the arc: within the box of its ends, grown by
            // how far it bows out between them.
            let (p, q) = (at(a), at(b));
            let bow = DVec2::splat(radius * (1.0 - (0.5 * (b - a)).cos()) + 1e-9);
            stock
                .region
                .edges_in(p.min(q) - bow, p.max(q) + bow, &mut |e, f| {
                    segment_cuts(centre, radius, e, f, &mut raw);
                });
        }
        let mut cuts = vec![a, b];
        for angle in raw {
            let d = (angle - a).rem_euclid(TAU);
            if d > 0.0 && d < b - a {
                cuts.push(a + d);
            }
        }
        cuts.sort_by(f64::total_cmp);
        let stands = |p: DVec2| {
            (!edge || stock.region.contains(p))
                && moves
                    .iter()
                    .all(|m| segment_distance2(p, m.a, m.b) >= m.inside2)
        };
        for pair in cuts.windows(2) {
            if let &[x, y] = pair
                && y - x > 1e-13
                && stands(at(0.5 * (x + y)))
            {
                self.keep(x, y);
            }
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::float_cmp
)]
mod tests {
    use super::*;
    use camcraft_geom::engagement::engaged;

    /// A number from `seed`, from nought up to one, and the seed moved on.
    fn next(seed: &mut u64) -> f64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 11) as f64 / (1u64 << 53) as f64
    }

    /// An L of stock.
    fn l_region() -> Region {
        let outline = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(30.0, 0.0),
            DVec2::new(30.0, 12.3),
            DVec2::new(14.1, 12.3),
            DVec2::new(11.7, 25.0),
            DVec2::new(0.0, 25.0),
        ];
        Region::union_of(&[Contour::new(outline).unwrap()]).unwrap()
    }

    /// Six wandering trails over the L, and the moves they make in order:
    /// each trail's first place stood at, then each step of it.
    fn trails(seed: &mut u64) -> (Vec<Vec<DVec2>>, Vec<(DVec2, DVec2)>) {
        let (mut trails, mut moves) = (Vec::new(), Vec::new());
        for _ in 0..6 {
            let mut at = DVec2::new(next(seed) * 34.0 - 2.0, next(seed) * 29.0 - 2.0);
            let mut heading = next(seed) * TAU;
            let mut trail = vec![at];
            moves.push((at, at));
            for _ in 0..40 {
                heading += (next(seed) - 0.5) * 0.8;
                let to = at + DVec2::from_angle(heading) * (0.05 + next(seed) * 0.9);
                moves.push((at, to));
                trail.push(to);
                at = to;
            }
            trails.push(trail);
        }
        (trails, moves)
    }

    /// The new moves near a place, asked of the tiles about it, are those of all
    /// of them: about where four tiles meet, for moves along a border and in each
    /// tile, by places whose reach is in one tile, in two and in four.
    #[test]
    fn the_new_moves_by_a_place_are_the_same_by_its_tiles_as_by_all_of_them() {
        let (h, r, reach) = (0.125, 3.0, 3.15);
        let side = f64::from(1u32 << TILE) * h;
        let square = |lo: f64, hi: f64| {
            let at = |x: f64, y: f64| DVec2::new(x, y);
            let ring = vec![at(lo, lo), at(hi, lo), at(hi, hi), at(lo, hi)];
            Region::union_of(&[Contour::new(ring).unwrap()]).unwrap()
        };
        let mut stock = LevelStock::of(&square(0.0, 2.0 * side - 2.0), h);
        // Where the four tiles meet.
        let meet = stock.full.lo + DVec2::splat(side);
        assert_eq!(stock.tiles.borrow().len(), 4);
        assert!(stock.new_moves().is_none());
        let mut seen = std::collections::BTreeMap::new();
        for (a, b) in [
            // Along a border, then across it.
            ((0.0, -20.0), (0.0, -12.0)),
            ((-9.0, 14.0), (9.0, 14.0)),
            // In each tile, its whole sweep in it.
            ((3.5, 3.5), (4.5, 6.0)),
            ((-3.5, 8.0), (-3.5, 3.5)),
            ((-5.0, -3.5), (-3.5, -3.5)),
            ((6.0, -4.0), (3.5, -6.0)),
            // Nowhere near.
            ((40.0, 40.0), (45.0, 40.0)),
        ] {
            stock.sweep(meet + DVec2::from(a), meet + DVec2::from(b), r);
            let new = stock.new_moves().unwrap();
            for i in -40..=40 {
                for j in -40..=40 {
                    let p = meet + 0.5 * DVec2::new(f64::from(i), f64::from(j));
                    let near = stock.swept_near(&new, p, reach);
                    assert_eq!(near, stock.swept_near_by_all(&new, p, reach), "{a:?} {p}");
                    let far = DVec2::splat(reach);
                    let tiles = stock.tiles_over(p - far, p + far).len();
                    *seen.entry((tiles, near)).or_insert(0) += 1;
                }
            }
        }
        for tiles in [1, 2, 4] {
            assert!(
                seen[&(tiles, true)] > 100 && seen[&(tiles, false)] > 100,
                "{seen:?}"
            );
        }
    }

    /// An L of stock, and a path cut through it.
    fn cut(seed: &mut u64, h: f64, r: f64) -> (LevelStock, Region, Vec<Vec<DVec2>>) {
        let region = l_region();
        let mut stock = LevelStock::of(&region, h);
        let (trails, moves) = trails(seed);
        for (a, b) in moves {
            stock.sweep(a, b, r);
        }
        (stock, region, trails)
    }

    /// Whether `p` is in the region and outside every trail's sweep, asked
    /// of them all.
    fn stands(region: &Region, trails: &[Vec<DVec2>], r: f64, p: DVec2) -> bool {
        let inside = (r * (1.0 - EDGE)).powi(2);
        region.contains(p)
            && trails.iter().all(|t| {
                t.windows(2)
                    .all(|w| segment_distance2(p, w[0], w[1]) >= inside)
            })
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_full_cell_is_all_stock_and_an_empty_one_none() {
        let (h, r) = (0.11, 2.0);
        let mut seed = 7;
        let (stock, region, trails) = cut(&mut seed, h, r);
        let (full, mixed) = stock.cells();
        assert!(full > 1000 && mixed > 100, "{full} full, {mixed} mixed");
        let (nx, ny) = (stock.full.nx as i64, stock.full.ny as i64);
        let (mut fulls, mut empties) = (0, 0);
        for _ in 0..200_000 {
            let u = DVec2::new(next(&mut seed) * nx as f64, next(&mut seed) * ny as f64);
            let p = stock.full.lo + u * h;
            let exact = stands(&region, &trails, r, p);
            match stock.state(u.x.floor() as i64, u.y.floor() as i64) {
                Cell::Full => {
                    fulls += 1;
                    assert!(exact, "a full cell holds {p}, which is not stock");
                }
                Cell::Empty => {
                    empties += 1;
                    assert!(!exact, "an empty cell holds {p}, which is stock");
                }
                Cell::Mixed => {}
            }
            assert_eq!(stock.stands(p), exact, "at {p}");
        }
        assert!(fulls > 10_000 && empties > 10_000);
    }

    #[test]
    fn the_arcs_are_those_of_the_region_less_the_sweeps() {
        let (h, r) = (0.11, 2.0);
        let mut seed = 11;
        let (stock, region, trails) = cut(&mut seed, h, r);
        // Asked of everything: each trail's sweep taken off the arcs in the
        // region, a part kept where its middle stands.
        let whole = |c: DVec2, radius: f64| {
            let mut cuts = Vec::new();
            for (a, b) in region.rings().iter().flat_map(Contour::edges) {
                segment_cuts(c, radius, a, b, &mut cuts);
            }
            for t in &trails {
                for w in t.windows(2) {
                    sweep_cuts(c, radius, w[0], w[1], r, &mut cuts);
                }
            }
            let mut cuts: Vec<f64> = cuts.into_iter().map(|a| a.rem_euclid(TAU)).collect();
            cuts.push(0.0);
            cuts.push(TAU);
            cuts.sort_by(f64::total_cmp);
            let mut arcs = Vec::new();
            for w in cuts.windows(2) {
                let mid = c + DVec2::from_angle(0.5 * (w[0] + w[1])) * radius;
                if w[1] > w[0] && stands(&region, &trails, r, mid) {
                    arcs.push((w[0], w[1] - w[0]));
                }
            }
            Engaged::from_arcs(arcs)
        };
        let mut some = 0;
        for k in 0..4000 {
            let c = DVec2::new(next(&mut seed) * 36.0 - 3.0, next(&mut seed) * 31.0 - 3.0);
            let radius = if k % 3 == 0 {
                0.3 + next(&mut seed) * 3.0
            } else {
                r
            };
            let heading = DVec2::from_angle(next(&mut seed) * TAU);
            let want = whole(c, radius);
            let got = stock.arcs(c, radius, None);
            assert!(
                (got.angle() - want.angle()).abs() < 1e-7,
                "about {c} of {radius}: {} for {}\n{got:?}\n{want:?}",
                got.angle(),
                want.angle()
            );
            assert!((got.width(heading, radius) - want.width(heading, radius)).abs() < 1e-7);
            let (right, left) = got.sides(heading);
            let (r0, l0) = want.sides(heading);
            assert!((right - r0).abs() < 1e-7 && (left - l0).abs() < 1e-7);
            // Ahead only: the same width, and the half of the angle ahead.
            let ahead = stock.arcs(c, radius, Some(heading));
            assert!(
                (ahead.width(heading, radius) - want.width(heading, radius)).abs() < 1e-7,
                "ahead about {c}: {} for {}",
                ahead.width(heading, radius),
                want.width(heading, radius)
            );
            some += usize::from(want.angle() > 0.0 && want.angle() < TAU);
        }
        assert!(some > 500, "{some} circles part in stock");
    }

    #[test]
    fn a_circle_that_is_the_edge_of_its_own_sweep_reads_what_is_past_it() {
        // As a trail that ends at the circle's middle does.
        let region = Region::rectangle(DVec2::new(0.0, 0.0), DVec2::new(20.0, 10.0));
        let mut stock = LevelStock::of(&region, 0.1);
        let (r, a, b) = (2.0, DVec2::new(-3.0, 4.0), DVec2::new(6.0, 5.0));
        stock.sweep(a, a, r);
        stock.sweep(a, b, r);
        let want = engaged(b, r, &region, &[a, b], r);
        let got = stock.arcs(b, r, None);
        assert!(want.angle() > 3.0);
        assert!(
            (got.angle() - want.angle()).abs() < 1e-7,
            "{got:?}\n{want:?}"
        );
        let heading = (b - a).normalize();
        assert!((got.width(heading, r) - want.width(heading, r)).abs() < 1e-7);
        let ahead = stock.arcs(b, r, Some(heading));
        assert!(
            (ahead.angle() - want.angle()).abs() < 1e-7,
            "{ahead:?}\n{want:?}"
        );
    }

    #[test]
    fn asked_after_a_trail_it_is_as_if_the_trail_were_swept() {
        let (h, r) = (0.11, 2.0);
        let mut seed = 5;
        let (stock, _, _) = cut(&mut seed, h, r);
        for _ in 0..40 {
            let mut at = DVec2::new(next(&mut seed) * 30.0, next(&mut seed) * 25.0);
            let mut trail = vec![at];
            let mut cut = stock.clone();
            cut.sweep(at, at, r);
            for _ in 0..5 {
                let to = at + DVec2::from_angle(next(&mut seed) * TAU) * (0.2 + next(&mut seed));
                cut.sweep(at, to, r);
                trail.push(to);
                at = to;
            }
            for _ in 0..50 {
                let c = at + DVec2::new(next(&mut seed) - 0.5, next(&mut seed) - 0.5) * 6.0;
                let heading = DVec2::from_angle(next(&mut seed) * TAU);
                let want = cut.arcs(c, r, None);
                let got = stock.arcs_after(c, r, None, &trail, r);
                assert!(
                    (got.angle() - want.angle()).abs() < 1e-7,
                    "about {c}: {} for {}",
                    got.angle(),
                    want.angle()
                );
                assert!((got.width(heading, r) - want.width(heading, r)).abs() < 1e-7);
            }
        }
    }

    #[test]
    fn arcs_in_both_are_joined_round_the_turn() {
        let a = [(-0.5, 1.0), (2.0, 1.0)];
        let b = [(-0.25, 0.5), (0.25, 0.1), (2.5, 3.0)];
        let met = both(&a, &b);
        assert_eq!(met.len(), 2, "{met:?}");
        let near = |x: f64, y: f64| (x - y).abs() < 1e-12;
        // From -0.25 to 0.35, through nought; and from 2.5 to 3.
        assert!(
            met.iter()
                .any(|&(s, w)| near(s.rem_euclid(TAU), TAU - 0.25) && near(w, 0.6)),
            "{met:?}"
        );
        assert!(
            met.iter().any(|&(s, w)| near(s, 2.5) && near(w, 0.5)),
            "{met:?}"
        );
    }

    #[test]
    fn a_film_is_not_there_to_touch_and_a_wall_is() {
        // A wall of stock to the right of x = 3.01, and a film 0.02 thick
        // standing off it, at x from 2.98 to 3.0: a tool 3 in radius at the
        // origin touches the wall and not the film.
        let wall = Region::rectangle(DVec2::new(3.01, -10.0), DVec2::new(8.0, 10.0));
        let film = Region::rectangle(DVec2::new(3.001, -10.0), DVec2::new(3.021, 10.0));
        let (near, far, least) = (0.025, 0.075, 0.05);
        let stock = LevelStock::of(&wall, 0.0625);
        let touching = stock.touching(DVec2::ZERO, 3.0, (near, far), least);
        assert_eq!(touching.len(), 1, "{touching:?}");
        let (start, sweep) = touching.first().copied().unwrap();
        // About straight to the right, as far either way as the nearer
        // circle is past the wall.
        let half = (3.01f64 / 3.025).acos();
        assert!((start + half).abs() < 1e-9 && (sweep - 2.0 * half).abs() < 1e-9);
        let stock = LevelStock::of(&film, 0.0625);
        assert!(
            stock
                .touching(DVec2::ZERO, 3.0, (near, far), least)
                .is_empty()
        );
    }

    #[test]
    fn how_near_stock_a_move_comes_is_how_near_it_stands() {
        let (h, r) = (0.11, 2.0);
        let mut seed = 23;
        let (stock, region, trails) = cut(&mut seed, h, r);
        let reach = 1.5;
        let (mut found, mut witnessed, mut points) = (0, 0, 0);
        for k in 0..300 {
            let a = DVec2::new(next(&mut seed) * 34.0 - 2.0, next(&mut seed) * 29.0 - 2.0);
            let b = if k % 3 == 0 {
                points += 1;
                a
            } else {
                a + DVec2::from_angle(next(&mut seed) * TAU) * (next(&mut seed) * 4.0)
            };
            let got = stock.nearest(a, b, reach, 0.0);
            assert!(got <= reach);
            // Nothing stands nearer: asked of everything at places within
            // that of it.
            let mut witness = false;
            for _ in 0..3000 {
                let t = next(&mut seed);
                let off = DVec2::from_angle(next(&mut seed) * TAU);
                let near = a.lerp(b, t) + off * (got - 1e-6).max(0.0) * next(&mut seed).sqrt();
                assert!(
                    !stands(&region, &trails, r, near) || got <= 1e-6,
                    "from {a} to {b}: {got}, but stock stands at {near}"
                );
                // And something does stand just past it, most times found.
                let past = a.lerp(b, t) + off * (got + 0.04 * next(&mut seed));
                witness |= stands(&region, &trails, r, past);
            }
            if got < reach {
                found += 1;
                witnessed += usize::from(witness);
            }
        }
        assert!(points > 50 && found > 100, "{found} found");
        assert!(witnessed * 10 >= found * 9, "{witnessed} of {found}");
    }

    /// Every bound of the stock walked `step` apart, each sweep's two sides
    /// and the circles at its ends and the region's edges, the points of
    /// them kept that have stock a hair to one side or the other: the
    /// stock's whole edge, thin stock's too, to within `step`.
    fn walked_edge(region: &Region, trails: &[Vec<DVec2>], r: f64, step: f64) -> Vec<DVec2> {
        const HAIR: f64 = 1e-6;
        let mut edge = Vec::new();
        let walk = |a: DVec2, b: DVec2, edge: &mut Vec<DVec2>| {
            let Some(n) = (b - a).try_normalize().map(DVec2::perp) else {
                return;
            };
            let length = a.distance(b);
            let mut along = 0.0_f64;
            loop {
                let p = a + (b - a) * (along.min(length) / length);
                if stands(region, trails, r, p + n * HAIR)
                    || stands(region, trails, r, p - n * HAIR)
                {
                    edge.push(p);
                }
                if along >= length {
                    break;
                }
                along += step;
            }
        };
        for (a, b) in region.rings().iter().flat_map(Contour::edges) {
            walk(a, b, &mut edge);
        }
        for t in trails {
            for w in t.windows(2) {
                if let Some(n) = (w[1] - w[0]).try_normalize().map(DVec2::perp) {
                    for side in [n * r, -n * r] {
                        walk(w[0] + side, w[1] + side, &mut edge);
                    }
                }
            }
            for &c in t {
                let mut turned = 0.0;
                while turned < TAU {
                    let d = DVec2::from_angle(turned);
                    turned += step / r;
                    let p = c + d * r;
                    if stands(region, trails, r, p + d * HAIR)
                        || stands(region, trails, r, p - d * HAIR)
                    {
                        edge.push(p);
                    }
                }
            }
        }
        edge
    }

    #[test]
    fn how_near_stock_a_move_comes_is_how_near_its_walked_edge_is() {
        // An oracle that cannot miss thin stock: the stock's edge walked
        // finely, as a fin's two sides are edge too however thin it is.
        let (h, r, step) = (0.11, 2.0, 0.002);
        let mut seed = 23;
        let (stock, region, trails) = cut(&mut seed, h, r);
        let edge = walked_edge(&region, &trails, r, step);
        assert!(edge.len() > 10_000, "{} points of edge", edge.len());
        let reach = 1.5;
        let (mut found, mut inside) = (0, 0);
        for k in 0..300 {
            let a = DVec2::new(next(&mut seed) * 34.0 - 2.0, next(&mut seed) * 29.0 - 2.0);
            let b = if k % 3 == 0 {
                a
            } else {
                a + DVec2::from_angle(next(&mut seed) * TAU) * (next(&mut seed) * 4.0)
            };
            let got = stock.nearest(a, b, reach, 0.0);
            // In stock at an end: nought. Otherwise the nearest stock is on
            // its edge.
            let want = if stands(&region, &trails, r, a) {
                inside += 1;
                0.0
            } else {
                edge.iter()
                    .map(|&p| segment_distance2(p, a, b).sqrt())
                    .fold(f64::INFINITY, f64::min)
                    .min(reach)
            };
            assert!(
                got <= want + step && got >= want - step,
                "from {a} to {b}: {got}, but the walked edge is {want} from it"
            );
            found += usize::from(want < reach);
        }
        assert!(
            found > 100 && inside > 10,
            "{found} found, {inside} in stock"
        );
    }

    /// Once round a circle wider than the tool, as a helix ends, the tool
    /// takes a ring and leaves its core: the stock holds the core, and holds
    /// no less than stands anywhere, nor more than a ring `2 eps` wide either
    /// side of what was swept; round a circle no wider than the tool, the
    /// whole disc goes.
    #[test]
    fn once_round_a_circle_wider_than_the_tool_the_core_stands() {
        let (centre, wide, eps) = (DVec2::new(10.0, 8.0), 3.0, 0.001);
        let region = Region::rectangle(DVec2::new(0.0, 0.0), DVec2::new(20.0, 16.0));
        for r in [4.5, 3.0, 2.7] {
            let mut stock = LevelStock::of(&region, 0.0625);
            stock.sweep_round(centre, r, wide, eps);
            let core = r - wide;
            if core > 0.0 {
                assert!(stock.stands(centre), "r {r}: the middle of the core");
                assert!(stock.nearest(centre, centre, 5.0, 0.0) < 1e-12);
            } else {
                assert!(!stock.stands(centre), "r {r}");
            }
            // On rays out from the middle, 0.0005 apart: a point is truly
            // swept where it is within `wide` of the circle.
            let mut asked = 0;
            for k in 0..64 {
                let along = DVec2::from_angle(TAU * (f64::from(k) + 0.37) / 64.0);
                let mut d = 0.0_f64;
                while d < r + wide + 0.5 {
                    let p = centre + along * d;
                    let swept = (d - r).abs() <= wide;
                    let stands = stock.stands(p);
                    assert!(
                        stands || swept,
                        "r {r}: {p} at {d} is gone, but was never swept"
                    );
                    assert!(
                        !stands || (d - r).abs() > wide - 2.0 * eps,
                        "r {r}: {p} at {d} stands, well inside what was swept"
                    );
                    asked += 1;
                    d += 0.0005;
                }
            }
            assert!(asked > 64 * 10_000, "{asked}");
        }
    }

    #[test]
    fn a_fin_between_two_sweeps_is_as_near_as_it_stands() {
        // Two sweeps whose sides run 0.01 apart along 4 mm, through some 36
        // cells: all the stock there is, is the fin between them.
        let h = 0.11;
        let region = Region::rectangle(DVec2::new(3.0, 0.5), DVec2::new(7.0, 7.5));
        let mut stock = LevelStock::of(&region, h);
        stock.sweep(DVec2::new(0.0, 2.0), DVec2::new(10.0, 2.0), 2.0);
        stock.sweep(DVec2::new(0.0, 6.01), DVec2::new(10.0, 6.01), 2.0);
        assert!(stock.stands(DVec2::new(5.0, 4.005)));
        assert!(!stock.stands(DVec2::new(5.0, 3.999)));
        assert!(!stock.stands(DVec2::new(5.0, 4.011)));
        for (a, b) in [
            // Along under it, and over it.
            (DVec2::new(4.0, 3.5), DVec2::new(6.0, 3.5)),
            (DVec2::new(4.0, 4.51), DVec2::new(6.0, 4.51)),
            // Up at it, stopping short.
            (DVec2::new(5.2, 2.0), DVec2::new(5.2, 3.5)),
            // From points under, over and beside its end.
            (DVec2::new(5.0, 3.5), DVec2::new(5.0, 3.5)),
            (DVec2::new(3.7, 4.51), DVec2::new(3.7, 4.51)),
            (DVec2::new(2.5, 4.005), DVec2::new(2.5, 4.005)),
        ] {
            let got = stock.nearest(a, b, 1.5, 0.0);
            assert!((got - 0.5).abs() < 1e-6, "from {a} to {b}: {got}");
        }
        // Across it: in it.
        let across = stock.nearest(DVec2::new(5.0, 3.5), DVec2::new(5.0, 4.5), 1.5, 0.0);
        assert!(across < 1e-9, "{across}");
    }

    #[test]
    fn what_a_question_keeps_never_changes_an_answer() {
        // Asked between sweeps, a stock keeps each mixed cell's shape and
        // which mixed cells it found empty: every answer it then gives, to
        // the bit, is what a stock cut the same way and never asked gives.
        let (h, r) = (0.11, 2.0);
        let mut seed = 41;
        let region = l_region();
        let (paths, moves) = trails(&mut seed);
        let questions: Vec<(DVec2, DVec2, f64)> = (0..60)
            .map(|k| {
                let a = DVec2::new(next(&mut seed) * 34.0 - 2.0, next(&mut seed) * 29.0 - 2.0);
                let b = if k % 3 == 0 {
                    a
                } else {
                    a + DVec2::from_angle(next(&mut seed) * TAU) * (next(&mut seed) * 4.0)
                };
                (a, b, 0.3 + next(&mut seed) * 3.0)
            })
            .collect();
        let answers = |s: &LevelStock| -> Vec<String> {
            questions
                .iter()
                .map(|&(a, b, radius)| {
                    format!(
                        "{:?} {:?} {:?} {:?}",
                        s.nearest(a, b, 1.5, 0.0).to_bits(),
                        s.nearest(a, b, 1.5, 0.3).to_bits(),
                        s.arcs(a, radius, None),
                        s.arcs(b, r, Some(DVec2::X)),
                    )
                })
                .collect()
        };
        let fresh = |n: usize| {
            let mut s = LevelStock::of(&region, h);
            for &(a, b) in &moves[..n] {
                s.sweep(a, b, r);
            }
            s
        };
        let mut asked = LevelStock::of(&region, h);
        let mut checked = 0;
        for (n, &(a, b)) in moves.iter().enumerate() {
            asked.sweep(a, b, r);
            // Where it has just cut, so shapes are kept and cells found
            // empty there.
            for _ in 0..3 {
                let p = b + DVec2::from_angle(next(&mut seed) * TAU) * (next(&mut seed) * 3.0);
                let q = p + DVec2::from_angle(next(&mut seed) * TAU) * next(&mut seed);
                asked.nearest(p, q, 1.5, 0.0);
                asked.nearest(p, p, 1.5, 0.0);
                asked.arcs(p, r, None);
            }
            if n % 40 == 39 || n + 1 == moves.len() {
                assert_eq!(
                    answers(&asked),
                    answers(&fresh(n + 1)),
                    "after {} moves",
                    n + 1
                );
                checked += 1;
            }
        }
        assert!(checked >= 6);
        // Cells found empty are empty, and no question changed a cell.
        let never = fresh(moves.len());
        let (am, nm) = (asked.middles(), never.middles());
        let (nx, ny) = nm.dims();
        assert_eq!(am.dims(), (nx, ny));
        let stride = asked.full.stride;
        let mut found_empty = 0u64;
        for j in 0..ny {
            for i in 0..nx {
                assert_eq!(am.stands(i, j), nm.stands(i, j), "middle of {i} {j}");
                let (sa, sn) = (
                    asked.state(i as i64, j as i64),
                    never.state(i as i64, j as i64),
                );
                assert_eq!(sa, sn, "{i} {j}");
                let word = asked.settled.borrow().found[j * stride + i / 64];
                if sa == Cell::Mixed && word >> (i % 64) & 1 == 1 {
                    let mid = nm.middle(i, j);
                    assert_eq!(never.in_cell(i, j, mid, mid, f64::INFINITY), f64::INFINITY);
                    let lo = mid - DVec2::splat(0.5 * h);
                    for u in 0..20 {
                        for v in 0..20 {
                            let p = lo + DVec2::new(u as f64 + 0.5, v as f64 + 0.5) * (h / 20.0);
                            assert!(!stands(&region, &paths, r, p), "stock at {p}");
                        }
                    }
                    found_empty += 1;
                }
            }
        }
        assert_eq!(asked.cells(), never.cells());
        assert!(
            found_empty > 0,
            "no cell was found empty, so nothing was tested"
        );
    }

    #[test]
    fn put_back_the_stock_is_as_if_the_moves_since_were_never_swept() {
        // Runs of moves swept, asked about, put back to some point of the run
        // and gone on from: every answer, to the bit, how near, the arcs, the
        // area a move takes, the cells and the stock as a region, is what a
        // stock cut by the moves kept alone gives.
        let (h, r, arc) = (0.11, 2.0, 0.001);
        let region = l_region();
        let mut seed = 77;
        let point = |seed: &mut u64| DVec2::new(next(seed) * 34.0 - 2.0, next(seed) * 29.0 - 2.0);
        let asks: Vec<(DVec2, DVec2)> = (0..80)
            .map(|k| {
                let a = point(&mut seed);
                let to = DVec2::from_angle(next(&mut seed) * TAU) * (next(&mut seed) * 3.0);
                (a, if k % 3 == 0 { a } else { a + to })
            })
            .collect();
        let answers = |s: &LevelStock, at: &[(DVec2, DVec2)]| -> Vec<String> {
            asks.iter()
                .chain(at)
                .map(|&(a, b)| {
                    format!(
                        "{:?} {:?} {:?} {:?}",
                        s.nearest(a, b, 1.5, 0.0).to_bits(),
                        s.arcs(a, r, None),
                        s.arcs(b, r + 0.005, Some(DVec2::X)),
                        s.area_along(a, b, r, 4.0).to_bits(),
                    )
                })
                .collect()
        };
        let mut stock = LevelStock::of(&region, h);
        let mut kept: Vec<(DVec2, DVec2)> = Vec::new();
        let (mut put_back, mut emptied) = (0, 0);
        for round in 0..60 {
            // A pass: some moves end to end, asked about as each is swept.
            let began = stock.hold();
            let mut at = point(&mut seed);
            let mut ends = vec![began];
            let mut moves = Vec::new();
            for _ in 0..12 {
                let b = at + DVec2::from_angle(next(&mut seed) * TAU) * (next(&mut seed) * 2.5);
                let swept = stock.sweep(at, b, r);
                emptied += swept.full + swept.mixed;
                moves.push((at, b));
                ends.push(stock.swept_so_far());
                stock.nearest(at, b, 1.5, 0.0);
                stock.arcs(b, r, None);
                at = b;
            }
            if round % 7 == 0 {
                stock.region(arc).unwrap();
            }
            // Kept whole, in part, or not at all.
            let n = match round % 4 {
                0 => moves.len(),
                1 => 0,
                _ => 1 + (round * 5) % 11,
            };
            stock.rewind(ends[n]);
            put_back += moves.len() - n;
            kept.extend(&moves[..n]);
            let mut only = LevelStock::of(&region, h);
            for &(a, b) in &kept {
                only.sweep(a, b, r);
            }
            assert_eq!(
                answers(&stock, &moves),
                answers(&only, &moves),
                "round {round}"
            );
            assert_eq!(stock.cells(), only.cells(), "round {round}");
            assert_eq!(stock.swept_so_far(), only.swept_so_far(), "round {round}");
            if round % 5 == 0 || round == 59 {
                assert_eq!(
                    format!("{:?}", stock.region(arc).unwrap()),
                    format!("{:?}", only.region(arc).unwrap()),
                    "the region after round {round}"
                );
            }
        }
        assert!(
            put_back > 200 && kept.len() > 200,
            "{put_back} {}",
            kept.len()
        );
        assert!(emptied > 0);
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn asking_along_passes_changes_no_answer() {
        // Passes side by side round a block, as a tool clears one, each a
        // little further in: every answer asked of the tool's own edge and
        // just past it, at every step, and the stock as a region, are to the
        // bit those of a stock cut the same way that nobody ever asked: only
        // its copies are.
        let (h, r, arc) = (0.0625, 3.0, 0.001);
        let region = Region::rectangle(DVec2::ZERO, DVec2::new(14.0, 9.0));
        let mut moves = Vec::new();
        for k in 0..6 {
            let off = r - 0.6 * f64::from(k + 1);
            let (lo, hi) = (DVec2::splat(-off), DVec2::new(14.0 + off, 9.0 + off));
            let round = [lo, DVec2::new(lo.x, hi.y), hi, DVec2::new(hi.x, lo.y), lo];
            for w in round.windows(2) {
                let n = (w[0].distance(w[1]) / 0.57).ceil();
                for i in 0..n as u32 {
                    let at = |i: u32| w[0].lerp(w[1], f64::from(i) / n);
                    moves.push((at(i), at(i + 1)));
                }
            }
        }
        let ask = |s: &LevelStock, at: DVec2, ahead: DVec2| {
            format!(
                "{:?} {:?} {:?} {:?}",
                s.arcs(at, r, None),
                s.arcs(at, r, Some(ahead)),
                s.arcs(at, r + 0.005, None),
                s.arcs(at, r + 0.015, None),
            )
        };
        let mut asked = LevelStock::of(&region, h);
        let mut never = LevelStock::of(&region, h);
        for (n, &(a, b)) in moves.iter().enumerate() {
            asked.sweep(a, b, r);
            never.sweep(a, b, r);
            let ahead = (b - a).normalize();
            for k in 0..8 {
                let p = b + DVec2::from_angle(TAU * f64::from(k) / 8.0) * 0.3;
                asked.nearest(p, p, 2.0 * r, 0.0);
                asked.nearest(b, p, 2.0 * r, r);
            }
            assert_eq!(
                ask(&asked, b, ahead),
                ask(&never.clone(), b, ahead),
                "step {n}"
            );
            // Round the way ahead too, at steps no cell's side divides, and
            // how near the stock is, which passes over cells found empty.
            for k in 0..12 {
                let turn = DVec2::from_angle(0.13 * f64::from(k - 6));
                let q = b + ahead.rotate(turn) * (0.17 + 0.031 * f64::from(k));
                let first = ask(&asked, q, ahead);
                assert_eq!(first, ask(&never.clone(), q, ahead), "step {n} at {q}");
                assert_eq!(
                    (
                        asked.nearest(q, q, 2.0 * r, 0.0),
                        asked.nearest(b, q, 2.0 * r, r)
                    ),
                    (
                        never.clone().nearest(q, q, 2.0 * r, 0.0),
                        never.clone().nearest(b, q, 2.0 * r, r)
                    ),
                    "how near, step {n} at {q}"
                );
            }
            if n % 23 == 0 {
                asked.region(arc).unwrap();
            }
            if n % 101 == 0 || n + 1 == moves.len() {
                assert_eq!(
                    format!("{:?}", asked.region(arc).unwrap()),
                    format!("{:?}", never.clone().region(arc).unwrap()),
                    "the region after step {n}"
                );
            }
        }
    }

    #[test]
    fn the_stock_as_a_region_is_the_region_less_the_sweeps() {
        // Cells so small the L is several tiles across, asked part way and
        // at the end, so tiles are brought up to date more than once.
        let (h, r, arc) = (0.02, 2.0, 0.002);
        let region = l_region();
        let mut seed = 31;
        let (paths, moves) = trails(&mut seed);
        let mut stock = LevelStock::of(&region, h);
        assert!(
            stock.tiles.borrow().len() >= 6,
            "{} tiles",
            stock.tiles.borrow().len()
        );
        let half = moves.len() / 2;
        for &(a, b) in &moves[..half] {
            stock.sweep(a, b, r);
        }
        let early = stock.region(arc).unwrap();
        let window = (DVec2::new(4.0, 3.0), DVec2::new(19.0, 14.0));
        let early_window = stock.region_in(window.0, window.1, arc).unwrap();
        for &(a, b) in &moves[half..] {
            stock.sweep(a, b, r);
        }
        let whole = stock.region(arc).unwrap();
        let part = stock.region_in(window.0, window.1, arc).unwrap();
        assert!(early.area() > whole.area() && whole.area() > 50.0);
        assert!(early_window.area() >= part.area());
        // At points not within the arc of an edge, as the stock stands.
        let (mut near_edge, mut asked) = (0, 0);
        for _ in 0..20_000 {
            let p = DVec2::new(next(&mut seed) * 34.0 - 2.0, next(&mut seed) * 29.0 - 2.0);
            let stands_now = stands(&region, &paths, r, p);
            // How near the edge of a sweep it is: the region's own edges
            // are drawn as they are, a sweep's within the arc.
            let edge = paths
                .iter()
                .flat_map(|t| t.windows(2))
                .map(|w| (segment_distance2(p, w[0], w[1]).sqrt() - r).abs())
                .fold(f64::INFINITY, f64::min);
            if edge < 2.0 * arc + 1e-3 {
                near_edge += 1;
                continue;
            }
            asked += 1;
            assert_eq!(whole.contains(p), stands_now, "at {p}");
            let in_window =
                p.x > window.0.x && p.y > window.0.y && p.x < window.1.x && p.y < window.1.y;
            assert_eq!(
                part.contains(p),
                stands_now && in_window,
                "at {p} in the window"
            );
        }
        assert!(asked > 15_000, "{asked} asked, {near_edge} near an edge");
    }

    #[test]
    fn the_middles_are_the_cells_whose_middles_stand() {
        let (h, r) = (0.11, 2.0);
        let mut seed = 3;
        let (stock, region, trails) = cut(&mut seed, h, r);
        let bits = stock.middles();
        let (nx, ny) = bits.dims();
        for j in 0..ny {
            for i in 0..nx {
                let p = bits.middle(i, j);
                assert_eq!(bits.stands(i, j), stands(&region, &trails, r, p), "at {p}");
            }
        }
    }
}
