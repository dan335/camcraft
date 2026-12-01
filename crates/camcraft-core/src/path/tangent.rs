//! Smoothing whose pieces join tangentially: a path's runs of short straight
//! moves fitted with arcs and lines, as [`fit_arcs`](super::fit::fit_arcs)
//! fits them, but each piece leaving the one before it in the direction that
//! one ends in, seen from above, so the program turns nowhere at a join.
//!
//! A controller that blends nothing slows wherever one move does not go on in
//! the direction the one before it ended in: a kink costs feed however small
//! it looks. Arcs fitted each on its own meet at a corner, a small one, but one
//! at every join.
//!
//! # How a run is fitted
//!
//! Seen from above. Each point's direction is the tangent there of the circle
//! through it and the points about a millimetre before and after it along the
//! path ([`REACH`]): on a circle that is its tangent exactly, and on any smooth
//! curve near it, since the points it is made from are a millimetre apart, not
//! a step, and rounding in them turns it by no more than their error over a
//! millimetre. At the run's ends the circle through the end and the two points
//! beyond gives the end's tangent. A point where the path turns sharply and
//! its neighbours do not ([`CORNER`]) is a corner: the stretches either side of
//! it are fitted each on its own, and the program turns there as the path does.
//!
//! From where the program has got to, going the way it goes there, a piece
//! reaches the furthest point of the path it can: two arcs meeting
//! tangentially, a biarc, the first leaving in the direction the program goes
//! and the second arriving at the point in that point's direction, their
//! tangent lengths equal; one arc where both are on one circle. An arc so flat
//! or so wide that a line is better ([`FLATTEST`], [`LARGEST_RADIUS`]) is a
//! line along the direction it leaves in, so the line is tangent too. The next
//! piece leaves in the direction the last one ends in, so every join is
//! tangent, to rounding.
//!
//! Its height changes in a straight line with the distance along it seen from
//! above, from where it starts to the height of the point it reaches: each arc
//! a helix about Z, both arcs of a piece climbing at one slope. The slope
//! changes only where pieces meet: by no more than [`SLOPE_KINK`] where a
//! piece that stands for the path can hold that, the furthest that can; and
//! where none can, by what the furthest piece that stands needs. Going on
//! tangentially comes first; how sharply the height bends second.
//!
//! A piece stands for the moves it replaces only if every point of the path
//! along it is within the tolerance of it, in space, each further along it
//! than the one before, and every point of it within the tolerance of the
//! path. Where no piece does, as where the path turns tighter than the
//! smallest arc, the program goes straight to the next point.

use camcraft_geom::arc::turn;
use glam::{DVec2, DVec3};

use super::fit::{FitReport, LARGEST_RADIUS, fit_runs, furthest};
use super::toolpath::{Arc, MoveRole, Toolpath, ToolpathError};

/// How far before and after a point, along the path seen from above, the two
/// points its direction is found from are at least, in millimetres.
const REACH: f64 = 1.0;

/// How sharply the path must turn at a point, in radians, ten degrees, and
/// how many times more sharply than at the points either side of it, for it to
/// be a corner.
const CORNER: (f64, f64) = (0.174_532_925_199_432_95, 3.0);

/// A move shorter than this seen from above, in millimetres, goes in no
/// direction there: up or down, as a line.
const STILL: f64 = 1.0e-4;

/// The smallest radius an arc is fitted with, in millimetres.
///
/// A program's numbers are rounded, each by up to `h`, half its last place, so
/// the radius a controller finds from an arc's start to its centre differs
/// from the one to its end. Its start and end are each rounded, and its centre
/// is the rounded start plus a rounded offset; the two radii then differ by up
/// to `2√2 h (1 + sin(s/2))` for a sweep `s`, `4√2 h` for a half turn: 0.0028 mm
/// at three decimals in millimetres, 0.0072 mm at four in inches. The tightest
/// check controllers make allows 0.1% of the radius, which is inside that in
/// both from 7.2 mm up, and in millimetres by nearly three times at 8.
const SMALLEST_RADIUS: f64 = 8.0;

/// How far an arc must bow out from its chord, in millimetres, to be one: a
/// program's last place. Flatter is a line.
const FLATTEST: f64 = 1.0e-3;

/// The shortest chord an arc is fitted across, in millimetres: twice what a
/// post writes as an arc at all.
const SHORTEST_CHORD: f64 = 0.5;

/// How long the first piece tried from a point is at least, in millimetres:
/// shorter, its arcs are too short to be arcs.
const FIRST_TRY: f64 = 1.0;

/// How far the slope of the program's height may change where two pieces
/// meet, in radians: one degree. At a finishing feed of 8890 mm/min and
/// 500 mm/s², the corner rule open controllers follow, at a corner tolerance
/// of 0.01 mm, holds full feed through a turn of about 2.3 degrees; this takes
/// under half of that. Where no piece that stands for the path holds it, the
/// furthest that stands is taken all the same.
const SLOPE_KINK: f64 = 0.017_453_292_519_943_295;

/// `path` with its runs of short straight moves fitted with arcs and lines,
/// each within `tolerance` of the moves it stands for, every join tangent seen
/// from above but at a corner of the path.
pub fn fit_tangent_arcs(
    path: &Toolpath,
    tolerance: f64,
) -> Result<(Toolpath, FitReport), ToolpathError> {
    fit_runs(path, |out, role, feed, points| {
        let mut to = Writer {
            out,
            role,
            feed,
            arcs: 0,
        };
        Run::new(points, tolerance).fit(&mut to)?;
        Ok(to.arcs)
    })
}

/// Where the fitted moves go: a path, as moves of one role and feed.
struct Writer<'a> {
    out: &'a mut Toolpath,
    role: MoveRole,
    feed: f64,
    arcs: u64,
}

impl Writer<'_> {
    fn line(&mut self, to: DVec3) -> Result<(), ToolpathError> {
        self.out.feed_to(to, self.role, self.feed)
    }

    /// `piece`, from where the path is at height `z`.
    fn piece(&mut self, piece: &Piece, z: f64) -> Result<(), ToolpathError> {
        let mut along = 0.0;
        for e in piece.elements() {
            along += e.length();
            let to = e.to().extend(z + piece.slope * along);
            match *e {
                Element::Line { .. } => self.line(to)?,
                Element::Arc { centre, sweep, .. } => {
                    let arc = Arc {
                        centre: centre.extend(z),
                        axis: DVec3::Z,
                        sweep,
                    };
                    self.out.arc_to(to, arc, self.role, self.feed)?;
                    self.arcs += 1;
                }
            }
        }
        Ok(())
    }
}

/// A run of points to fit, from its first, with what is known of it seen
/// from above.
struct Run<'a> {
    points: &'a [DVec3],
    /// The points seen from above.
    flat: Vec<DVec2>,
    /// How far along the run each point is, seen from above.
    along: Vec<f64>,
    tolerance: f64,
}

/// What a stretch of the run is.
enum Stretch {
    /// The move from this point, up or down with no direction seen from above.
    Still(usize),
    /// The points from the first to the last, with no corner between.
    Smooth(usize, usize),
}

impl<'a> Run<'a> {
    fn new(points: &'a [DVec3], tolerance: f64) -> Self {
        let flat: Vec<DVec2> = points.iter().map(|p| p.truncate()).collect();
        let mut along = Vec::with_capacity(flat.len());
        let mut s = 0.0;
        along.push(s);
        for w in flat.windows(2) {
            if let [a, b] = w {
                s += a.distance(*b);
                along.push(s);
            }
        }
        Self {
            points,
            flat,
            along,
            tolerance,
        }
    }

    fn point(&self, k: usize) -> DVec3 {
        self.points.get(k).copied().unwrap_or_default()
    }

    fn flat(&self, k: usize) -> DVec2 {
        self.flat.get(k).copied().unwrap_or_default()
    }

    fn along(&self, k: usize) -> f64 {
        self.along.get(k).copied().unwrap_or_default()
    }

    /// The last point's index.
    fn last(&self) -> usize {
        self.points.len().saturating_sub(1)
    }

    /// Whether the move from point `k` goes nowhere seen from above.
    fn still(&self, k: usize) -> bool {
        self.flat(k).distance(self.flat(k + 1)) < STILL
    }

    /// How far the path turns at point `k`, seen from above, from the move
    /// into it to the move out: 0 where either goes nowhere, or it is an end.
    fn bend(&self, k: usize) -> f64 {
        if k == 0 || k >= self.last() || self.still(k - 1) || self.still(k) {
            return 0.0;
        }
        let (a, b, c) = (self.flat(k - 1), self.flat(k), self.flat(k + 1));
        turn(b - a, c - b).abs()
    }

    /// Whether the path turns at point `k` as a corner: sharply, and far more
    /// sharply than at the points either side.
    fn corner(&self, k: usize) -> bool {
        let bend = self.bend(k);
        let near = self.bend(k.saturating_sub(1)).max(self.bend(k + 1));
        bend >= CORNER.0 && bend >= CORNER.1 * near
    }

    /// The run in stretches, in order.
    fn stretches(&self) -> Vec<Stretch> {
        let mut out = Vec::new();
        let mut start: Option<usize> = None;
        for k in 0..self.last() {
            if self.still(k) {
                if let Some(a) = start.take() {
                    out.push(Stretch::Smooth(a, k));
                }
                out.push(Stretch::Still(k));
                continue;
            }
            match start {
                Some(a) if self.corner(k) => {
                    out.push(Stretch::Smooth(a, k));
                    start = Some(k);
                }
                Some(_) => {}
                None => start = Some(k),
            }
        }
        if let Some(a) = start {
            out.push(Stretch::Smooth(a, self.last()));
        }
        out
    }

    /// The direction seen from above at each point from `a` to `b`, from the
    /// points of that stretch alone.
    fn directions(&self, a: usize, b: usize) -> Vec<DVec2> {
        // The nearest point before `k` at least `REACH` back, or `a`; and
        // after it at least `REACH` on, or `b`. Both only go forward as `k`
        // does.
        let mut back = a;
        let mut on = a;
        let mut out = Vec::with_capacity(b - a + 1);
        for k in a..=b {
            while back < k && self.along(k) - self.along(back + 1) >= REACH {
                back += 1;
            }
            on = on.max(k);
            while on < b && self.along(on) - self.along(k) < REACH {
                on += 1;
            }
            let t = if back < k && k < on {
                through(self.flat(back), self.flat(k), self.flat(on))
            } else if k < on {
                // The first point: from the circle through it and the two
                // beyond.
                let mut further = on;
                while further < b && self.along(further) - self.along(on) < REACH {
                    further += 1;
                }
                if further > on {
                    let (p, q, r) = (self.flat(k), self.flat(on), self.flat(further));
                    mirrored(through(p, q, r), q - p)
                } else {
                    (self.flat(on) - self.flat(k)).normalize_or_zero()
                }
            } else if back < k {
                // The last: from the circle through it and the two before.
                let mut further = back;
                while further > a && self.along(back) - self.along(further) < REACH {
                    further -= 1;
                }
                if further < back {
                    let (p, q, r) = (self.flat(further), self.flat(back), self.flat(k));
                    mirrored(through(p, q, r), r - q)
                } else {
                    (self.flat(k) - self.flat(back)).normalize_or_zero()
                }
            } else {
                DVec2::ZERO
            };
            out.push(t);
        }
        out
    }

    /// Append the run to `to`, from its first point.
    fn fit(&self, to: &mut Writer<'_>) -> Result<(), ToolpathError> {
        for stretch in self.stretches() {
            match stretch {
                Stretch::Still(k) => to.line(self.point(k + 1))?,
                Stretch::Smooth(a, b) => self.fit_stretch(a, b, to)?,
            }
        }
        Ok(())
    }

    /// Append the stretch from point `a` to point `b` to `to`, which is at `a`.
    fn fit_stretch(&self, a: usize, b: usize, to: &mut Writer<'_>) -> Result<(), ToolpathError> {
        let dirs = self.directions(a, b);
        let dir_at = |k: usize| dirs.get(k - a).copied().unwrap_or_default();
        let mut at = self.point(a);
        let mut going = dir_at(a);
        // The slope the program climbs at as it reaches `at`, as an angle.
        let mut before: Option<f64> = None;
        let mut i = a;
        // The first try from `i` reaches a millimetre on.
        let first_try = |i: usize| {
            let mut first = i + 1;
            while first < b && self.along(first) - self.along(i) < FIRST_TRY {
                first += 1;
            }
            first
        };
        while i < b {
            // The furthest piece going `going` that stands for the path, and
            // whose slope is within the bound of `climb`, where one is given;
            // nearer than the first try only where that finds nothing.
            let reach = |going: DVec2, climb: Option<f64>| {
                let fits = |j: usize| self.piece(at, going, i, j, b, dir_at(j), climb);
                let first = first_try(i);
                furthest(first - 1, b, fits).or_else(|| {
                    (first > i + 1)
                        .then(|| furthest(i, first - 1, fits))
                        .flatten()
                })
            };
            // The furthest piece that stands; where it changes the slope by
            // more than the bound, the furthest that does not, if any does,
            // and else that one all the same: the program going on tangent
            // matters more than how its height bends.
            let tries = |going: DVec2| {
                let longest = reach(going, None)?;
                match before {
                    Some(climb) if (longest.1.slope.atan() - climb).abs() > SLOPE_KINK => {
                        reach(going, Some(climb)).or(Some(longest))
                    }
                    _ => Some(longest),
                }
            };
            // Going on as the program goes; where no piece can, from the
            // path's own direction at the point, which turns there.
            let found = tries(going).or_else(|| {
                let own = dir_at(i);
                (own.distance(going) > 0.0).then(|| tries(own)).flatten()
            });
            match found {
                Some((j, piece)) => {
                    to.piece(&piece, at.z)?;
                    at = piece.end.extend(self.point(j).z);
                    going = piece.going();
                    before = Some(piece.slope.atan());
                    i = j;
                }
                None => {
                    let next = self.point(i + 1);
                    to.line(next)?;
                    let d = next.truncate() - at.truncate();
                    going = d.normalize_or_zero();
                    before = Some((next.z - at.z).atan2(d.length()));
                    at = next;
                    i += 1;
                }
            }
        }
        Ok(())
    }

    /// The piece from `at`, going `going`, that stands for the path from point
    /// `i` to point `j`, arriving there going `arriving`; `b` the stretch's
    /// last point, where a piece ends exactly. `None` where none does, or,
    /// given the slope the program `climb`s at before it, as an angle, where it
    /// would change that by more than [`SLOPE_KINK`].
    #[allow(clippy::too_many_arguments)]
    fn piece(
        &self,
        at: DVec3,
        going: DVec2,
        i: usize,
        j: usize,
        b: usize,
        arriving: DVec2,
        climb: Option<f64>,
    ) -> Option<Piece> {
        let piece = Piece::biarc(at.truncate(), going, self.flat(j), arriving, j == b)?;
        let piece = Piece {
            slope: (self.point(j).z - at.z) / piece.length(),
            ..piece
        };
        if climb.is_some_and(|c| (piece.slope.atan() - c).abs() > SLOPE_KINK) {
            return None;
        }
        self.stands_for(&piece, at, i, j).then_some(piece)
    }

    /// Whether `piece`, from `at`, stands for the path from point `i` to point
    /// `j`: every point of the path within the tolerance of it, in space, each
    /// further along it than the one before; and every point of it within the
    /// tolerance of the path.
    ///
    /// Each point is measured to the point of the piece nearest it seen from
    /// above, so the distance in space is no more than that and the height
    /// between them together. Between two points of the path, the piece is
    /// nowhere further from the move joining them than the further of the two
    /// is from it, and the piece's bow out from its own chord: both run along
    /// at a steady rate, height and all, so how far apart they are changes
    /// steadily from one end to the other, but for the bow.
    fn stands_for(&self, piece: &Piece, at: DVec3, i: usize, j: usize) -> bool {
        let tolerance = self.tolerance;
        let total = piece.length();
        let height = |s: f64| at.z + piece.slope * s;
        let knot = piece.knot().map(|(s, p)| (s, p.extend(height(s))));
        let mut was = (0.0, self.point(i).distance(at));
        if was.1 > tolerance {
            return false;
        }
        for k in i + 1..=j {
            let p = self.point(k);
            let now = if k == j {
                (total, p.distance(piece.end.extend(height(total))))
            } else {
                let (off, s) = piece.nearest(p.truncate());
                (s, off.hypot(p.z - height(s)))
            };
            if now.1 > tolerance || now.0 < was.0 - 1.0e-9 {
                return false;
            }
            let strays = match knot {
                Some((s, q)) if s > was.0 && s < now.0 => {
                    let move_from = self.point(k - 1);
                    was.1.max(now.1).max(to_segment(q, move_from, p))
                        + piece.bow(was.0, s).max(piece.bow(s, now.0))
                }
                _ => was.1.max(now.1) + piece.bow(was.0, now.0),
            };
            if strays > tolerance {
                return false;
            }
            was = now;
        }
        true
    }
}

/// The direction at `b` of the circle through `a`, `b` and `c`, going from `a`
/// to `c`: the chords either side of `b`, each weighted by the other's length,
/// which on a circle make equal angles with the tangent there. Straight on,
/// where they are in a line.
fn through(a: DVec2, b: DVec2, c: DVec2) -> DVec2 {
    let (u, v) = (b - a, c - b);
    (u * v.length_squared() + v * u.length_squared())
        .try_normalize()
        .unwrap_or_else(|| (c - a).normalize_or_zero())
}

/// The direction at one end of a chord, along `chord`, of the circle whose
/// direction at the other end is `t`: `t` mirrored in the chord.
fn mirrored(t: DVec2, chord: DVec2) -> DVec2 {
    let u = chord.normalize_or_zero();
    (u * 2.0 * t.dot(u) - t).normalize_or_zero()
}

/// How far `p` is from the segment from `a` to `b`.
fn to_segment(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    camcraft_geom::mesh::closest_point_on_segment(p, a, b).distance(p)
}

/// A line or an arc seen from above.
#[derive(Debug, Clone, Copy)]
enum Element {
    Line {
        from: DVec2,
        to: DVec2,
    },
    Arc {
        from: DVec2,
        to: DVec2,
        centre: DVec2,
        radius: f64,
        /// Counter-clockwise when positive, less than a half turn.
        sweep: f64,
    },
}

impl Element {
    /// The element from `from`, leaving going `going`, to `to`: an arc, or a
    /// line where an arc would be too flat, along `going` to where it comes
    /// nearest `to`, or to `to` itself where it must `end` there. `None`
    /// where `to` is behind, or the arc would be too tight or too short.
    fn leaving(from: DVec2, going: DVec2, to: DVec2, end: bool) -> Option<Self> {
        let chord = to - from;
        let length = chord.length();
        let ahead = chord.dot(going);
        if length < STILL || ahead <= 0.0 {
            return None;
        }
        // An arc leaving along `going` turns twice as far as its chord does
        // from it.
        let half = turn(going, chord);
        let radius = length / (2.0 * half.sin().abs());
        let bow = 0.5 * length * (0.5 * half).tan().abs();
        if bow < FLATTEST || radius > LARGEST_RADIUS {
            let to = if end { to } else { from + going * ahead };
            return Some(Self::Line { from, to });
        }
        if radius < SMALLEST_RADIUS || length < SHORTEST_CHORD {
            return None;
        }
        let centre = from + going.perp() * radius * half.signum();
        Some(Self::Arc {
            from,
            to,
            centre,
            radius,
            sweep: 2.0 * half,
        })
    }

    fn from(&self) -> DVec2 {
        match *self {
            Self::Line { from, .. } | Self::Arc { from, .. } => from,
        }
    }

    fn to(&self) -> DVec2 {
        match *self {
            Self::Line { to, .. } | Self::Arc { to, .. } => to,
        }
    }

    fn length(&self) -> f64 {
        match *self {
            Self::Line { from, to } => from.distance(to),
            Self::Arc { radius, sweep, .. } => radius * sweep.abs(),
        }
    }

    /// The direction it ends going in.
    fn going(&self) -> DVec2 {
        match *self {
            Self::Line { from, to } => (to - from).normalize_or_zero(),
            Self::Arc {
                from,
                centre,
                sweep,
                ..
            } => DVec2::from_angle(sweep)
                .rotate((from - centre).perp() * sweep.signum())
                .normalize_or_zero(),
        }
    }

    /// How far `p` is from it, and how far along it the nearest point is.
    fn nearest(&self, p: DVec2) -> (f64, f64) {
        match *self {
            Self::Line { from, to } => {
                let d = to - from;
                let l = d.length();
                let s = if l > 0.0 {
                    (p - from).dot(d / l).clamp(0.0, l)
                } else {
                    0.0
                };
                (p.distance(from + d * (s / l.max(f64::MIN_POSITIVE))), s)
            }
            Self::Arc {
                from,
                to,
                centre,
                radius,
                sweep,
            } => {
                let round = turn(from - centre, p - centre) * sweep.signum();
                if (0.0..=sweep.abs()).contains(&round) {
                    (((p - centre).length() - radius).abs(), radius * round)
                } else if p.distance(from) <= p.distance(to) {
                    (p.distance(from), 0.0)
                } else {
                    (p.distance(to), self.length())
                }
            }
        }
    }

    /// How far it bows out, between `s0` and `s1` along it, from the chord
    /// between those points.
    fn bow(&self, s0: f64, s1: f64) -> f64 {
        match *self {
            Self::Line { .. } => 0.0,
            Self::Arc { radius, .. } => {
                let half = ((s1 - s0).abs() / (2.0 * radius)).min(std::f64::consts::FRAC_PI_2);
                radius * (1.0 - half.cos())
            }
        }
    }
}

/// One or two elements, joined tangentially, and the slope its height climbs
/// at along them, seen from above.
#[derive(Debug, Clone, Copy)]
struct Piece {
    first: Element,
    second: Option<Element>,
    /// Where it ends, seen from above.
    end: DVec2,
    slope: f64,
}

impl Piece {
    /// The biarc from `from`, leaving going `going`, to `to`, arriving going
    /// `arriving`: the two arcs' tangent lengths equal. One arc where they
    /// are one; an arc too flat a line along the way it leaves, the second
    /// then leaving the way the line goes, to `to`, or as near as it comes
    /// where it is a line too and need not `end` there.
    fn biarc(from: DVec2, going: DVec2, to: DVec2, arriving: DVec2, end: bool) -> Option<Self> {
        // The joint is halfway between the points a tangent length `d` along
        // each end's direction, with `d` such that it is `d` from both:
        // 2 (1 - t1.t2) d^2 + 2 v.(t1 + t2) d - v.v = 0.
        let v = to - from;
        let qa = 2.0 * (1.0 - going.dot(arriving));
        let qb = 2.0 * v.dot(going + arriving);
        let qc = v.length_squared();
        let root = qb.mul_add(qb, 4.0 * qa * qc).sqrt();
        let d = if qb > 0.0 {
            2.0 * qc / (qb + root)
        } else if qa > 0.0 {
            (root - qb) / (2.0 * qa)
        } else {
            return None;
        };
        if !(d.is_finite() && d > 0.0) {
            return None;
        }
        let joint = (from + to + (going - arriving) * d) * 0.5;
        let first = Element::leaving(from, going, joint, false)?;
        let second = Element::leaving(first.to(), first.going(), to, end)?;
        // One arc, where both are on one circle.
        if let (
            Element::Arc {
                centre: c1,
                radius: r1,
                sweep: s1,
                ..
            },
            Element::Arc {
                to: t2,
                centre: c2,
                sweep: s2,
                ..
            },
        ) = (first, second)
        {
            let sweep = s1 + s2;
            if c1.distance(c2) <= 1.0e-9 * r1.max(1.0)
                && s1 * s2 > 0.0
                && sweep.abs() < std::f64::consts::PI
            {
                let whole = Element::Arc {
                    from,
                    to: t2,
                    centre: c1,
                    radius: r1,
                    sweep,
                };
                return Some(Self {
                    first: whole,
                    second: None,
                    end: t2,
                    slope: 0.0,
                });
            }
        }
        Some(Self {
            first,
            second: Some(second),
            end: second.to(),
            slope: 0.0,
        })
    }

    fn elements(&self) -> impl Iterator<Item = &Element> {
        std::iter::once(&self.first).chain(self.second.as_ref())
    }

    fn length(&self) -> f64 {
        self.elements().map(Element::length).sum()
    }

    /// The direction it ends going in.
    fn going(&self) -> DVec2 {
        self.second.as_ref().unwrap_or(&self.first).going()
    }

    /// Where its two elements meet, and how far along it that is.
    fn knot(&self) -> Option<(f64, DVec2)> {
        self.second.map(|s| (self.first.length(), s.from()))
    }

    /// How far `p` is from it seen from above, and how far along it the
    /// nearest point is.
    fn nearest(&self, p: DVec2) -> (f64, f64) {
        let (off, s) = self.first.nearest(p);
        match self.second {
            Some(second) => {
                let (off2, s2) = second.nearest(p);
                if off2 < off {
                    (off2, self.first.length() + s2)
                } else {
                    (off, s)
                }
            }
            None => (off, s),
        }
    }

    /// How far it bows out between `s0` and `s1` along it, both in one
    /// element, from the chord between those points.
    fn bow(&self, s0: f64, s1: f64) -> f64 {
        let l1 = self.first.length();
        match self.second {
            Some(second) if s0 >= l1 - 1.0e-12 => second.bow(s0 - l1, s1 - l1),
            Some(second) if s1 > l1 + 1.0e-12 => {
                self.first.bow(s0, l1).max(second.bow(0.0, s1 - l1))
            }
            _ => self.first.bow(s0, s1),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
mod tests;
