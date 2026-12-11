//! A closed pass round a wall, read against the stock's grain ([decision
//! 0097], stage 4): where it turns its corners, at which of them the cutting
//! edge leaves end grain for long grain, and where along it the grain runs.
//! Every strategy that goes round walls with *Use grain direction* on reads
//! its closed passes here, and starts and orders them by what it reads.
//!
//! # The edge's way
//!
//! Seen from above, a clockwise spindle's edge sweeps along a wall the way a
//! pass runs with the part on its left, and against it with the part on its
//! right; a counter-clockwise spindle's the other way. At a corner the edge
//! leaves the face before it, in its own way, and comes onto the face after.
//!
//! # Corners
//!
//! A corner is where the pass turns at least [`CORNER_TURN`] within
//! [`CORNER_WITHIN`] tool radii of itself. Round a sharp outside corner the
//! tool's centre goes round an arc of its own radius, a quarter turn in a
//! path of half pi radii; round a rounded one, an arc the rounding wider,
//! which turns less within two radii: a rounding up to nine tenths of the
//! tool's radius is still a corner, a wider one a curve the edge goes round
//! as round any other. A disc has none. A corner is outside where the pass
//! turns towards the part, as it does round a boss; inside where it turns
//! away, into a pocket's corner.
//!
//! # Weak corners
//!
//! Each face between two corners is as far across the grain as the sines of
//! its wall's angles to the grain come to, its length weighing each:
//! nothing along it, one square across it, end grain. An outside corner is
//! weak where the face the edge leaves there is more across than the face it
//! comes onto by [`WEAKER`]: the edge runs out of end grain at the corner,
//! with nothing beyond to hold its last fibres, and splits them off. Cut first,
//! the face the edge leaves still has the other face's stock beyond its
//! corner to hold them, and what splits off goes with that stock when the
//! other face is cut. With the grain along X and a clockwise spindle, a
//! rectangle's weak corners are its +X+Y and −X−Y ones.
//!
//! # What is cut first
//!
//! A climbing pass comes to the face the edge leaves at a corner after the
//! face it comes onto, so at a weak corner it would cut the end grain last,
//! with the long grain beyond already gone. So the corner is cut first, on
//! its own: in from past it, along the face [`FIRST_RUN`] tool radii, and
//! [`PAST`] off the wall; then the pass goes round as it would, meeting the
//! face's stock where the corner's cut left it. A contour cuts each such
//! corner at every level one after another before its rings
//! (decision 0097, where the trial that chose this is). A conventional pass
//! comes to that face first, and
//! has nothing to cut first. Only the weak corners: at the others the pass
//! already cuts the face more across the grain first.
//!
//! # Where a pass starts
//!
//! On long grain: halfway along the longest stretch whose wall runs within
//! [`ALONG`] of the grain, the band that reads neither for nor against it, and
//! a tool's radius clear of every corner. Where it has none, halfway along
//! the face least across the grain. Never at a corner, and never on end
//! grain, where a pass's start and end leave their marks the most.
//!
//! [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md

use glam::DVec2;

/// The least a pass turns within [`CORNER_WITHIN`] tool radii of itself to
/// turn a corner there: a sixth of a turn.
pub const CORNER_TURN: f64 = std::f64::consts::FRAC_PI_3;

/// How many tool radii of the pass a corner's turn is counted within.
pub const CORNER_WITHIN: f64 = 2.0;

/// The sine of the most a wall may lean from the grain and still run along
/// it: 20°, where the grain reads neither for nor against a wall
/// ([`AGAINST`](crate::load::AGAINST)).
pub const ALONG: f64 = 0.342_020_143_325_668_7;

/// How much more across the grain, as a sine, the face the edge leaves at an
/// outside corner must be than the face it comes onto for the corner to be
/// weak.
pub const WEAKER: f64 = 0.2;

/// How far past the tool's radius a face cut first runs on past its weak
/// corner, in millimetres: so the tool comes down, or goes up, with all of
/// it clear of the other face and of a finishing allowance on it up to half a
/// millimetre, with half a millimetre to spare.
pub const PAST: f64 = 1.0;

/// How far along the face past its weak corner the tool's centre runs as it
/// cuts the corner first, in tool radii: a diameter. The pass going round
/// then meets the face's stock a diameter and a radius from the corner, far
/// enough that the fibres there have the part's own beside them back to it,
/// with a radius's margin for the stock left. A face shorter than twice that
/// is cut whole.
pub const FIRST_RUN: f64 = 2.0;

/// The least a pass turns at a point for the point to be in a corner's turn:
/// a degree.
const TURNING: f64 = 0.017_453_292_519_943_295;

/// How a strategy's closed passes round walls read the grain: along it, seen
/// from above, a unit vector, and which way its spindle turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallGrain {
    /// The grain, along it, seen from above: a unit vector.
    pub grain: DVec2,
    /// Whether the spindle turns clockwise, seen from above.
    pub clockwise: bool,
}

/// What reading a strategy's closed passes against the grain came to, in
/// all of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WallCount {
    /// Closed passes read.
    pub passes: u64,
    /// Outside corners they turn.
    pub corners: u64,
    /// Of those, weak ones.
    pub weak: u64,
    /// Weak corners cut first, on their own, before the pass went round.
    pub first: u64,
    /// Corners whose face would have been cut first but had no room to run
    /// on past them, clear of the part and within the area: cut as round.
    pub no_room: u64,
}

impl std::ops::AddAssign for WallCount {
    fn add_assign(&mut self, o: Self) {
        self.passes += o.passes;
        self.corners += o.corners;
        self.weak += o.weak;
        self.first += o.first;
        self.no_room += o.no_room;
    }
}

/// A corner of a closed pass, as it is cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// The first point of its turn, and the last; the last before the first
    /// where it turns over the pass's start.
    pub first: usize,
    /// The last point of its turn.
    pub last: usize,
    /// Whether it turns round the part, as a boss's does.
    pub outside: bool,
    /// Whether the edge leaves the face before it, as the pass is cut, and
    /// comes onto the face after; else the other way round.
    pub leaves_before: bool,
    /// Whether it is weak: outside, the face the edge leaves more across the
    /// grain than the face it comes onto, by [`WEAKER`].
    pub weak: bool,
}

/// A face of a closed pass, between two corners, as it is cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// Its first point, the last of the corner before it.
    pub first: usize,
    /// Its last point, the first of the corner after it.
    pub last: usize,
    /// How far across the grain its wall runs: the mean of the sine of its
    /// angle to the grain along it.
    pub across: f64,
}

/// A closed pass round a wall, read against the grain.
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    /// Its points, as it is cut; the first is not repeated at the end.
    points: Vec<DVec2>,
    /// How far along it each point is from the first.
    at: Vec<f64>,
    /// Its length, round.
    length: f64,
    /// The way along each of its stretches, from each point to the next.
    ways: Vec<DVec2>,
    /// The grain along which it is read.
    grain: DVec2,
    /// The tool's radius, in millimetres.
    radius: f64,
    /// Whether the part is on its left.
    part_left: bool,
    /// Its corners, in the order it is cut; face `k` runs from corner `k` to
    /// corner `k + 1`.
    pub corners: Vec<Corner>,
    /// Its faces.
    pub faces: Vec<Face>,
}

impl Wall {
    /// Closed pass `points`, as it is cut, by a tool of `radius` whose
    /// spindle and the grain are `grain`'s, the part on its left where
    /// `part_left`. `None` where it has fewer than three points or no length.
    pub fn read(points: &[DVec2], part_left: bool, radius: f64, grain: &WallGrain) -> Option<Self> {
        let n = points.len();
        if n < 3 || radius.is_nan() || radius <= 0.0 {
            return None;
        }
        let next = |i: usize| points.get((i + 1) % n).copied();
        let mut ways = Vec::with_capacity(n);
        let mut at = Vec::with_capacity(n);
        let mut length = 0.0;
        let mut last = DVec2::ZERO;
        for (i, &p) in points.iter().enumerate() {
            at.push(length);
            let q = next(i)?;
            let way = (q - p).try_normalize().unwrap_or(last);
            length += p.distance(q);
            ways.push(way);
            last = way;
        }
        if length <= 1e-9 {
            return None;
        }
        // A point's turn: from the way into it to the way out.
        let turn = |i: usize| {
            let (into, out) = (
                ways.get((i + n - 1) % n).copied().unwrap_or(DVec2::ZERO),
                ways.get(i).copied().unwrap_or(DVec2::ZERO),
            );
            into.perp_dot(out).atan2(into.dot(out))
        };
        let turns: Vec<f64> = (0..n).map(turn).collect();
        let mut wall = Self {
            points: points.to_vec(),
            at,
            length,
            ways,
            grain: grain.grain,
            radius,
            part_left,
            corners: Vec::new(),
            faces: Vec::new(),
        };
        // A pass no longer than its window turns all its turning within it:
        // a small boss's ring, a disc.
        let window = CORNER_WITHIN * radius;
        if length <= window {
            return Some(wall);
        }
        let within: Vec<f64> = (0..n)
            .map(|i| wall.turn_within(i, &turns, window / 2.0))
            .collect();
        let cornered = |i: usize| within.get(i).is_some_and(|w| w.abs() >= CORNER_TURN);
        // Begun where it is not in a corner, so none runs over the start.
        let Some(open) = (0..n).find(|&i| !cornered(i)) else {
            return Some(wall);
        };
        // Whether a point turns left, seen from above.
        let left = |i: usize| within.get(i).is_some_and(|w| *w > 0.0);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut k = 0;
        while k < n {
            let i = (open + k) % n;
            if !cornered(i) {
                k += 1;
                continue;
            }
            let l = left(i);
            let mut j = k;
            while j + 1 < n && cornered((open + j + 1) % n) && left((open + j + 1) % n) == l {
                j += 1;
            }
            runs.push((i, (open + j) % n));
            k = j + 1;
        }
        // Each corner's turn: on out from its middle to the points either
        // side that still turn its way, within a tool's radius.
        let turning = |i: usize, l: bool| {
            turns
                .get(i)
                .is_some_and(|t| (*t > 0.0) == l && t.abs() >= TURNING)
        };
        let edge_along = part_left == grain.clockwise;
        let mut corners: Vec<Corner> = runs
            .iter()
            .map(|&(a, b)| {
                let l = left(a);
                let mut first = a;
                loop {
                    let before = (first + n - 1) % n;
                    if before == b || wall.gap(before, a) > radius || !turning(before, l) {
                        break;
                    }
                    first = before;
                }
                let mut last = b;
                loop {
                    let after = (last + 1) % n;
                    if after == first || wall.gap(b, after) > radius || !turning(after, l) {
                        break;
                    }
                    last = after;
                }
                Corner {
                    first,
                    last,
                    outside: l == part_left,
                    leaves_before: edge_along,
                    weak: false,
                }
            })
            .collect();
        // Turns that meet are one corner.
        corners.dedup_by(|b, a| {
            a.outside == b.outside && wall.gap(a.last, b.first) <= 1e-9 && {
                a.last = b.last;
                true
            }
        });
        let m = corners.len();
        let faces: Vec<Face> = (0..m)
            .filter_map(|k| {
                let (a, b) = (corners.get(k)?, corners.get((k + 1) % m)?);
                Some(Face {
                    first: a.last,
                    last: b.first,
                    across: wall.across(a.last, b.first),
                })
            })
            .collect();
        for (k, corner) in corners.iter_mut().enumerate() {
            let (Some(before), Some(after)) = (faces.get((k + m - 1) % m), faces.get(k)) else {
                continue;
            };
            let (leaves, onto) = if corner.leaves_before {
                (before, after)
            } else {
                (after, before)
            };
            corner.weak = corner.outside && leaves.across > onto.across + WEAKER;
        }
        wall.corners = corners;
        wall.faces = faces;
        Some(wall)
    }

    /// How far along the pass from point `a` on to point `b`.
    fn gap(&self, a: usize, b: usize) -> f64 {
        let (sa, sb) = (
            self.at.get(a).copied().unwrap_or(0.0),
            self.at.get(b).copied().unwrap_or(0.0),
        );
        if sb >= sa {
            sb - sa
        } else {
            self.length - sa + sb
        }
    }

    /// How much the pass turns at the points within `half` of point `i`
    /// along it, either way.
    fn turn_within(&self, i: usize, turns: &[f64], half: f64) -> f64 {
        let n = self.points.len();
        let mut sum = turns.get(i).copied().unwrap_or(0.0);
        for k in 1..n {
            let j = (i + k) % n;
            if self.gap(i, j) > half || 2 * k >= n {
                break;
            }
            sum += turns.get(j).copied().unwrap_or(0.0);
        }
        for k in 1..n {
            let j = (i + n - k) % n;
            if self.gap(j, i) > half || 2 * k > n {
                break;
            }
            sum += turns.get(j).copied().unwrap_or(0.0);
        }
        sum
    }

    /// How far across the grain the pass runs from point `a` on to point
    /// `b`: the sine of its angle to the grain, its mean by length; where
    /// they are one point, the sine of the way on from it.
    fn across(&self, a: usize, b: usize) -> f64 {
        let n = self.points.len();
        let sine = |i: usize| {
            self.ways
                .get(i)
                .map_or(0.0, |w| w.perp_dot(self.grain).abs())
        };
        let (mut sum, mut long) = (0.0, 0.0);
        let mut i = a;
        while i != b {
            let l = self.gap(i, (i + 1) % n);
            sum += l * sine(i);
            long += l;
            i = (i + 1) % n;
        }
        if long > 1e-12 { sum / long } else { sine(a) }
    }

    /// The point `s` along the pass from its first: the stretch it is on
    /// and how far along that, `0..1`.
    fn locate(&self, s: f64) -> (usize, f64) {
        let s = s.rem_euclid(self.length);
        let i = self.at.partition_point(|&a| a <= s).saturating_sub(1);
        let n = self.points.len();
        let l = self.gap(i, (i + 1) % n);
        let t = if l > 1e-12 {
            ((s - self.at.get(i).copied().unwrap_or(0.0)) / l).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (i, t)
    }

    /// Whether the point `s` along the pass is within a tool's radius of a
    /// corner's turn.
    fn near_corner(&self, s: f64) -> bool {
        self.corners.iter().any(|c| {
            let from = self.at.get(c.first).copied().unwrap_or(0.0) - self.radius;
            let span = self.gap(c.first, c.last) + 2.0 * self.radius;
            (s - from).rem_euclid(self.length) <= span
        })
    }

    /// Where the pass should start: the stretch it is on and how far along
    /// that, `0..1`, as the module says.
    pub fn start(&self) -> (usize, f64) {
        // Samples a quarter of a radius apart, or closer on a short pass.
        let step = (self.radius / 4.0).min(self.length / 64.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = ((self.length / step).ceil() as usize).max(1);
        #[allow(clippy::cast_precision_loss)]
        let s_of = |k: usize| self.length * k as f64 / count as f64;
        let sine = |s: f64| {
            let (i, _) = self.locate(s);
            self.ways
                .get(i)
                .map_or(1.0, |w| w.perp_dot(self.grain).abs())
        };
        let good: Vec<bool> = (0..count)
            .map(|k| {
                let s = s_of(k);
                sine(s) <= ALONG && !self.near_corner(s)
            })
            .collect();
        if let Some((from, run)) = longest_run(&good) {
            #[allow(clippy::cast_precision_loss)]
            let middle = self.length * (from as f64 + (run - 1) as f64 / 2.0) / count as f64;
            return self.locate(middle);
        }
        // No stretch along it: halfway along the face least across, or the
        // point least across where there are no faces.
        if let Some(face) = self
            .faces
            .iter()
            .min_by(|a, b| a.across.total_cmp(&b.across))
        {
            let from = self.at.get(face.first).copied().unwrap_or(0.0);
            return self.locate(from + self.gap(face.first, face.last) / 2.0);
        }
        let least = (0..count)
            .map(s_of)
            .min_by(|a, b| sine(*a).total_cmp(&sine(*b)))
            .unwrap_or(0.0);
        self.locate(least)
    }

    /// Its points from the start [`start`](Self::start) gives, a point put
    /// there where it falls between two, round to the one before it.
    pub fn started(&self) -> Vec<DVec2> {
        let (i, t) = self.start();
        started_at(&self.points, i, t, DVec2::lerp)
    }

    /// The faces to cut before the pass goes round: at each weak corner
    /// where the pass comes to the face the edge leaves after the face it
    /// comes onto, as a climbing pass does, the face it leaves, as open
    /// points the way the pass is cut, from past the corner by the tool's
    /// radius and [`PAST`] where every point on the way is `clear`. A pass
    /// that comes to the face the edge leaves first, as a conventional one
    /// does, has nothing to cut first. A weak corner without the room is cut
    /// as the pass goes round, and counted. What it came to is added to
    /// `count`.
    pub fn first_cuts(
        &self,
        clear: impl Fn(DVec2) -> bool,
        count: &mut WallCount,
    ) -> Vec<Vec<DVec2>> {
        count.passes += 1;
        count.corners += self.corners.iter().filter(|c| c.outside).count() as u64;
        count.weak += self.corners.iter().filter(|c| c.weak).count() as u64;
        let mut first = Vec::new();
        // The corner is at the start of the face after it, which the pass
        // comes to after the face before; where the edge leaves the face
        // after, that face is cut first.
        let leaving_after = self
            .corners
            .iter()
            .enumerate()
            .filter(|(_, c)| c.weak && !c.leaves_before);
        for (k, _) in leaving_after {
            let Some(face) = self.faces.get(k) else {
                continue;
            };
            match self.run_on(face) {
                Some((from, to)) if self.clear_between(from, to, &clear) => {
                    let mut points = self.along(face, FIRST_RUN * self.radius);
                    points.insert(0, to);
                    // Off the wall at its end, into the waste.
                    if let (Some(&end), Some(way)) = (points.last(), self.way_at_end(&points)) {
                        let away = if self.part_left {
                            -way.perp()
                        } else {
                            way.perp()
                        };
                        let off = end + away * PAST;
                        if self.clear_between(end, off, &clear) {
                            points.push(off);
                        }
                    }
                    first.push(points);
                }
                _ => count.no_room += 1,
            }
        }
        count.first += first.len() as u64;
        first
    }

    /// `face` from its start for `length` along it, a point put where that
    /// ends; whole where the face is shorter than twice it.
    fn along(&self, face: &Face, length: f64) -> Vec<DVec2> {
        let whole = self.span(face.first, face.last);
        let steps = || whole.iter().zip(whole.iter().skip(1));
        let total: f64 = steps().map(|(a, b)| a.distance(*b)).sum();
        let Some(&start) = whole.first() else {
            return whole;
        };
        if total < 2.0 * length {
            return whole;
        }
        let mut out = vec![start];
        let mut gone = 0.0;
        for (&a, &b) in steps() {
            let d = a.distance(b);
            if gone + d >= length {
                out.push(a.lerp(b, (length - gone) / d));
                return out;
            }
            gone += d;
            out.push(b);
        }
        out
    }

    /// The way along `points` at their last.
    fn way_at_end(&self, points: &[DVec2]) -> Option<DVec2> {
        let n = points.len();
        let (a, b) = (points.get(n.checked_sub(2)?)?, points.get(n - 1)?);
        (*b - *a).try_normalize()
    }

    /// The points from point `a` on to point `b`, both in.
    fn span(&self, a: usize, b: usize) -> Vec<DVec2> {
        let n = self.points.len();
        let mut out = Vec::new();
        let mut i = a;
        loop {
            out.extend(self.points.get(i).copied());
            if i == b || out.len() > n {
                break;
            }
            i = (i + 1) % n;
        }
        out
    }

    /// The straight back past the corner at `face`'s start: from where the
    /// face meets the corner, along the face's line, the tool's radius and
    /// [`PAST`] back. `None` where the face has no way there.
    fn run_on(&self, face: &Face) -> Option<(DVec2, DVec2)> {
        let p = *self.points.get(face.first)?;
        let way = self.ways.get(face.first)?;
        Some((p, p - *way * (self.radius + PAST)))
    }

    /// Whether every point from `from` to `to`, a sixteenth of the tool's
    /// radius apart, `from` itself left out, is `clear`.
    fn clear_between(&self, from: DVec2, to: DVec2, clear: &impl Fn(DVec2) -> bool) -> bool {
        let step = self.radius / 16.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let k = ((from.distance(to) / step).ceil() as u32).max(1);
        (1..=k).all(|j| clear(from.lerp(to, f64::from(j) / f64::from(k))))
    }
}

/// The longest run of `true` in `flags`, taken round as a ring: where it
/// starts and how long it is. `None` where there is none; where every one is,
/// the whole of it from the first.
fn longest_run(flags: &[bool]) -> Option<(usize, usize)> {
    let n = flags.len();
    if flags.iter().all(|&f| f) {
        return (n > 0).then_some((0, n));
    }
    // Begun after a `false`, so no run is cut in two at the start.
    let off = flags.iter().position(|&f| !f)?;
    let mut best: Option<(usize, usize)> = None;
    let mut run: Option<(usize, usize)> = None;
    for k in 1..=n {
        let i = (off + k) % n;
        if flags.get(i).copied().unwrap_or(false) {
            run = Some(run.map_or((i, 1), |(s, l)| (s, l + 1)));
        } else if let Some(r) = run.take()
            && best.is_none_or(|b| r.1 > b.1)
        {
            best = Some(r);
        }
    }
    best
}

/// Closed `points` started at stretch `i`, a fraction `t` along it: a point
/// put there, `between` the two it falls between, where it is not at one.
pub fn started_at<P: Copy>(
    points: &[P],
    i: usize,
    t: f64,
    between: impl Fn(P, P, f64) -> P,
) -> Vec<P> {
    let n = points.len();
    let (Some(&a), Some(&b)) = (points.get(i), points.get((i + 1) % n)) else {
        return points.to_vec();
    };
    let (from, inserted) = if t <= 1e-6 {
        (i, None)
    } else if t >= 1.0 - 1e-6 {
        ((i + 1) % n, None)
    } else {
        ((i + 1) % n, Some(between(a, b, t)))
    };
    inserted
        .into_iter()
        .chain((0..n).filter_map(|k| points.get((from + k) % n).copied()))
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
