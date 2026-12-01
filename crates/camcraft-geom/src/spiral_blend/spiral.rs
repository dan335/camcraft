//! One spiral over a chain of bands: the count of turns over the whole
//! surface, the line where that count less the fraction of a revolution
//! round a centre is a whole number, and that line smoothed within a bound.
//!
//! # The count of turns
//!
//! A band's turns are the lines of its blend at the levels chosen for them
//! ([`super::turns`]). Relabelled so that it goes up by exactly one from each
//! level to the next, straight between, the blend counts turns ([`counted`]);
//! the counts of a chain of bands, joined end to end at the borders they
//! share, count them over the whole surface ([`chain`]). The count is
//! continuous across a border, a whole number there; only its steepness
//! changes.
//!
//! # The spiral
//!
//! With a second coordinate that goes once round, the fraction of a
//! revolution about a centre seen from above ([`fraction`]), the line where
//! the count less the fraction is a whole number is one curve that moves out
//! one turn per revolution: at the fraction's cut, where it falls from one to
//! nought, the line at one whole number runs on as the line at the next.
//! [`spiral`] draws it triangle by triangle, the fraction taken continuous
//! within each triangle across the cut, and follows it as one curve.
//!
//! # Smoothing
//!
//! A line drawn across triangles is straight within each and turns where it
//! crosses an edge: corners of a few degrees on a curve that has none.
//! [`smoothed`] takes them out by resampling the line evenly and averaging
//! each point with its neighbours along it, no point moving further than a
//! bound from where it was on the line.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::TAU;

use glam::{DVec2, DVec3};

/// The count of turns at blend value `value` of a band whose turns are at
/// `levels`, increasing: nought at the first, one more at each next, straight
/// between; before the first and past the last, on at the nearest step's
/// rate. Nought where there are fewer than two levels.
pub fn counted(levels: &[f64], value: f64) -> f64 {
    let n = levels.len();
    if n < 2 {
        return 0.0;
    }
    let i = levels.partition_point(|&l| l <= value).clamp(1, n - 1);
    let (Some(&a), Some(&b)) = (levels.get(i - 1), levels.get(i)) else {
        return 0.0;
    };
    let before = usize_f64(i - 1);
    if b > a {
        before + (value - a) / (b - a)
    } else {
        before
    }
}

/// `n` as a float: exact for any count of turns or points held in memory.
#[allow(clippy::cast_precision_loss)]
fn usize_f64(n: usize) -> f64 {
    n as f64
}

/// A band's share of a chain's count of turns ([`chain`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Count {
    /// The band's levels, increasing.
    pub levels: Vec<f64>,
    /// The count where the chain enters the band.
    pub from: f64,
    /// Whether the chain crosses the band against its levels, from its last
    /// to its first.
    pub against: bool,
}

impl Count {
    /// How many steps between turns the band holds.
    pub fn steps(&self) -> f64 {
        usize_f64(self.levels.len().saturating_sub(1))
    }

    /// The chain's count at blend value `value` of the band.
    pub fn at(&self, value: f64) -> f64 {
        let c = counted(&self.levels, value);
        if self.against {
            self.from + self.steps() - c
        } else {
            self.from + c
        }
    }
}

/// The count of turns over a chain of bands, each given in the order the
/// count runs through them by its levels and whether it is crossed against
/// them: each band's count starts where the one before ends, so that the
/// count is continuous across the borders they share, nought at the first
/// band's start.
pub fn chain(bands: Vec<(Vec<f64>, bool)>) -> Vec<Count> {
    let mut from = 0.0;
    bands
        .into_iter()
        .map(|(levels, against)| {
            let c = Count {
                levels,
                from,
                against,
            };
            from += c.steps();
            c
        })
        .collect()
}

/// Where a count of turns lies among a chain's steps ([`step_at`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Which band, in the chain's order.
    pub band: usize,
    /// Which of its steps, from its turn `step` to the next in the order of
    /// its levels.
    pub step: usize,
    /// How far into the step the count is, from where the chain's count
    /// enters it, from 0 to 1.
    pub along: f64,
}

/// Which step of `counts`, a chain's ([`chain`]), count `c` lies in; `None`
/// before the chain's first turn or past its last.
pub fn step_at(counts: &[Count], c: f64) -> Option<Step> {
    if !c.is_finite() {
        return None;
    }
    counts.iter().enumerate().find_map(|(band, k)| {
        let steps = k.levels.len().checked_sub(1).filter(|&s| s > 0)?;
        let local = c - k.from;
        if local < 0.0 || local > usize_f64(steps) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = (local.floor() as usize).min(steps - 1);
        let along = local - usize_f64(i);
        let step = if k.against { steps - 1 - i } else { i };
        Some(Step { band, step, along })
    })
}

/// How far under the stepover a step is tightened to bring the spiral, as a
/// share of it: half a hundredth.
const UNDER: f64 = 0.005;

/// The least share of a gap a step is taken to hold: a point barely into its
/// step asks it to take the whole excess over so little of it, and at a
/// quarter it asks four times the excess at the most. On the bowl in the
/// tests an eighth posts the same programs, and a half leaves the spiral as
/// cut 2.4% wider than the stepover where the test allows 2%.
const LEAST_SHARE: f64 = 0.25;

/// The most a step is tightened in one round, as a share of what it was held
/// within: by half, also where nothing a revolution before is near enough to
/// measure, so the rounds close in on the stepover rather than past it.
const MOST: f64 = 0.5;

/// The steps of a chain's turns to tighten where the spiral over them is
/// farther than `stepover` from itself a revolution before: `counts` the
/// chain's ([`chain`]), `turn` the count of turns at each point of the
/// spiral, and `apart` how far each is from it a revolution before, NaN
/// where nothing is. Each step by its band and number, and the share of
/// what it is held within it is to be held within now, the least any point
/// asks.
///
/// A point a count of turns `c` out lies between two turns, the spiral a
/// revolution before it at `c − 1` between the two before them, and the gap
/// spans the end of the inner step and the start of the outer. Of the two,
/// the one tightened is the one whose turn is chosen later, the outer where
/// a band's turns are chosen out from its inner border, the inner where the
/// chain crosses a band against its levels, as a disc's are chosen in from
/// its border, and the outer band's where the two are in two bands; its
/// share of the gap is how far into it the point, or the spiral a
/// revolution before, lies. Tightened by the excess over that share, to
/// half a hundredth under the stepover, and by half at most.
pub fn blame(
    counts: &[Count],
    (turn, apart): (&[f64], &[f64]),
    stepover: f64,
) -> BTreeMap<(usize, usize), f64> {
    let target = (1.0 - UNDER) * stepover;
    let mut out: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (&g, &c) in apart.iter().zip(turn) {
        if g.is_nan() || g <= stepover {
            continue;
        }
        let (outer, inner) = (step_at(counts, c), step_at(counts, c - 1.0));
        let (step, share) = match (outer, inner) {
            (Some(o), Some(i)) if o.band == i.band && i.step > o.step => (i, 1.0 - i.along),
            (Some(o), _) => (o, o.along),
            (None, Some(i)) => (i, 1.0 - i.along),
            (None, None) => continue,
        };
        let by = if g.is_finite() {
            1.0 - (g - target) / (share.max(LEAST_SHARE) * g)
        } else {
            MOST
        };
        let at = out.entry((step.band, step.step)).or_insert(1.0);
        *at = at.min(by.clamp(MOST, 1.0));
    }
    out
}

/// The fraction of a revolution about `centre`, seen from above, at which
/// `at` lies: nought along the way of X from it, rising anticlockwise, in
/// `[0, 1)`.
pub fn fraction(at: DVec3, centre: DVec2) -> f64 {
    let d = at.truncate() - centre;
    let f = (d.y.atan2(d.x) / TAU).rem_euclid(1.0);
    if f < 1.0 { f } else { 0.0 }
}

/// A point of a spiral ([`spiral`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Where it is.
    pub at: DVec3,
    /// The edge it lies on, by its ends, and how far along from the first,
    /// from 0 to 1; none for its first point, which lies inside a face.
    pub edge: Option<((u32, u32), f64)>,
    /// The face the spiral runs through from it to the next; at its last,
    /// the one it came through.
    pub face: u32,
    /// The count of turns there.
    pub turn: f64,
    /// The fraction of a revolution there.
    pub fraction: f64,
}

/// A spiral over a surface's faces ([`spiral`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spiral {
    /// Its points, from where the count is the one asked for outwards.
    pub points: Vec<Point>,
    /// Faces left out because the fraction goes once round within them:
    /// the faces round the centre.
    pub centred: usize,
    /// Pieces of the lines that are not the spiral, open or closed: none
    /// where the count and the fraction cross everywhere.
    pub others: usize,
    /// A place on the first of them, in the order of the crossings.
    pub other_at: Option<DVec3>,
    /// How many revolutions it makes, the fraction's rise along it.
    pub revolutions: f64,
}

/// Where a line crosses an edge, and the faces it runs through either side.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    ends: (u32, u32),
    along: f64,
    links: [Option<(u32, u32)>; 2],
}

/// A corner of a face: its vertex, count and fraction, and the whole
/// revolutions that bring its fraction within half of the face's first.
#[derive(Debug, Clone, Copy)]
struct Corner {
    n: u32,
    t: f64,
    f: f64,
    r: i64,
}

impl Corner {
    /// The count less the fraction, its own.
    fn g(self) -> f64 {
        self.t - self.f
    }

    /// Whether it is above the face's whole-number `level`: where its own
    /// value is at least the level moved into its own revolution, a whole
    /// number compared exactly, so the same from every face it is a corner
    /// of.
    fn above(self, level: i64) -> bool {
        self.g() >= int_f64(level + self.r)
    }
}

/// The whole number of revolutions that brings fraction `b` within half of
/// fraction `a`.
#[allow(clippy::cast_possible_truncation)]
fn shift(a: f64, b: f64) -> i64 {
    (a - b).round() as i64
}

/// An integer as a float: exact for the counts of turns a surface holds.
#[allow(clippy::cast_precision_loss)]
fn int_f64(k: i64) -> f64 {
    k as f64
}

/// The fraction's rise from `a` to `b`, the nearer way round.
pub fn rise(a: f64, b: f64) -> f64 {
    let d = (b - a).rem_euclid(1.0);
    if d > 0.5 { d - 1.0 } else { d }
}

/// The count of turns and the fraction of a revolution, each given at each
/// vertex.
#[derive(Clone, Copy)]
struct Values<'a> {
    turn: &'a [f64],
    fraction: &'a [f64],
}

impl Values<'_> {
    /// The count and the fraction at vertex `v`.
    fn at(&self, v: u32) -> Option<(f64, f64)> {
        let t = *self.turn.get(v as usize)?;
        let f = *self.fraction.get(v as usize)?;
        Some((t, f))
    }
}

/// The spiral over the surface of `places` and `faces` where the count of
/// turns `turn` less the fraction of a revolution `fraction`, both given at
/// each vertex, is a whole number: drawn triangle by triangle, the fraction
/// taken continuous within each across its cut, each crossing of an edge
/// found once from the edge's ends, so the triangles either side meet there
/// exactly; and followed as one curve from its end where the count is
/// greatest inwards, to where the count falls to `from`, a point placed
/// there within its face; given outwards. A face in which the fraction goes
/// once round, round the centre, is left out, and counted. `None` where no
/// line has an end.
pub fn spiral(
    places: &[DVec3],
    faces: &[[u32; 3]],
    turn: &[f64],
    fraction: &[f64],
    from: f64,
) -> Option<Spiral> {
    let values = Values { turn, fraction };
    let (crossings, centred) = drawn(faces, values);
    let place = |c: &Crossing| placed(c, places, values);
    let (inwards, others, other_at) = followed(&crossings, &place)?;
    let points = outwards(&inwards, &crossings, &place, from);
    let mut revolutions = 0.0;
    for w in points.windows(2) {
        if let [a, b] = w {
            revolutions += rise(a.fraction, b.fraction);
        }
    }
    Some(Spiral {
        points,
        centred,
        others,
        other_at,
        revolutions,
    })
}

/// The lines of [`spiral`] drawn over `faces`, triangle by triangle: each
/// crossing of an edge, found once from the edge's ends, linked to the next
/// through each face it runs through; and how many faces were left out
/// because the fraction goes once round within them.
fn drawn(faces: &[[u32; 3]], values: Values<'_>) -> (Vec<Crossing>, usize) {
    let mut ids: HashMap<(u32, u32, i64), u32> = HashMap::new();
    let mut crossings: Vec<Crossing> = Vec::new();
    let mut centred = 0;
    for (fi, face) in (0u32..).zip(faces) {
        let [Some(c0), Some(c1), Some(c2)] = face.map(|n| {
            values
                .at(n)
                .filter(|(t, f)| t.is_finite() && f.is_finite())
                .map(|(t, f)| Corner { n, t, f, r: 0 })
        }) else {
            continue;
        };
        // Each corner's whole revolutions that bring it within half of the
        // first's fraction; the face is round the centre where going round
        // its edges so does not come back to nought.
        let corners = [c0, c1, c2].map(|c| Corner {
            r: shift(c0.f, c.f),
            ..c
        });
        let [c0, c1, c2] = corners;
        let edges = [(c0, c1), (c1, c2), (c2, c0)];
        if edges.iter().any(|(x, y)| shift(x.f, y.f) != y.r - x.r) {
            centred += 1;
            continue;
        }
        // The count less the fraction at each corner as seen from the first
        // corner, `r` revolutions on.
        let seen = corners.map(|c| c.g() - int_f64(c.r));
        let lo = seen.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = seen.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        #[allow(clippy::cast_possible_truncation)]
        let (k0, k1) = (lo.floor() as i64, hi.floor() as i64 + 1);
        for level in k0..=k1 {
            let above = corners.map(|c| c.above(level));
            if above.iter().all(|&a| a) || above.iter().all(|&a| !a) {
                continue;
            }
            let mut ends = [None, None];
            let mut found = 0;
            for &(x, y) in &edges {
                if x.above(level) == y.above(level) {
                    continue;
                }
                let (a, b) = if x.n < y.n { (x, y) } else { (y, x) };
                // On the edge seen from its first end.
                let k = level + a.r;
                let id = *ids.entry((a.n, b.n, k)).or_insert_with(|| {
                    let ga = a.g();
                    let gb = b.g() - int_f64(shift(a.f, b.f));
                    let along = if (gb - ga).abs() > 0.0 {
                        ((int_f64(k) - ga) / (gb - ga)).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    crossings.push(Crossing {
                        ends: (a.n, b.n),
                        along,
                        links: [None, None],
                    });
                    u32::try_from(crossings.len() - 1).unwrap_or(u32::MAX)
                });
                if let Some(slot) = ends.get_mut(found) {
                    *slot = Some(id);
                }
                found += 1;
            }
            if let [Some(p), Some(q)] = ends {
                for (x, y) in [(p, q), (q, p)] {
                    if let Some(c) = crossings.get_mut(x as usize)
                        && let Some(slot) = c.links.iter_mut().find(|s| s.is_none())
                    {
                        *slot = Some((fi, y));
                    }
                }
            }
        }
    }
    (crossings, centred)
}

/// Where crossing `c` is, of the surface of `places`, and the count and the
/// fraction there.
fn placed(c: &Crossing, places: &[DVec3], values: Values<'_>) -> Option<(DVec3, f64, f64)> {
    let (a, b) = c.ends;
    let (pa, pb) = (*places.get(a as usize)?, *places.get(b as usize)?);
    let ((ta, fa), (tb, fb)) = (values.at(a)?, values.at(b)?);
    let fb = fb + int_f64(shift(fa, fb));
    let t = c.along;
    Some((
        pa.lerp(pb, t),
        ta + (tb - ta) * t,
        (fa + (fb - fa) * t).rem_euclid(1.0),
    ))
}

/// The line of `crossings` followed from its end where the count is
/// greatest, `place` giving each crossing's: each crossing along it and the
/// face it is left through; and how many other pieces there are, each
/// counted once whatever it is joined to, with a place on the first.
/// `None` where no line has an end.
#[allow(clippy::type_complexity)]
fn followed(
    crossings: &[Crossing],
    place: &impl Fn(&Crossing) -> Option<(DVec3, f64, f64)>,
) -> Option<(Vec<(u32, Option<u32>)>, usize, Option<DVec3>)> {
    let degree = |c: &Crossing| c.links.iter().filter(|l| l.is_some()).count();
    // From the end where the count is greatest.
    let start = (0u32..)
        .zip(crossings)
        .filter(|(_, c)| degree(c) == 1)
        .filter_map(|(i, c)| Some((i, place(c)?.1)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let mut seen = vec![false; crossings.len()];
    // Follows the line from crossing `s`: each crossing and the face it is
    // left through.
    let walk = |s: u32, seen: &mut Vec<bool>| -> Vec<(u32, Option<u32>)> {
        let mut out = Vec::new();
        let (mut cur, mut came) = (s, None::<u32>);
        loop {
            if let Some(x) = seen.get_mut(cur as usize) {
                *x = true;
            }
            let Some(c) = crossings.get(cur as usize) else {
                break;
            };
            let next = c
                .links
                .iter()
                .flatten()
                .find(|(f, _)| Some(*f) != came)
                .copied();
            out.push((cur, next.map(|n| n.0)));
            match next {
                Some((f, n)) if !seen.get(n as usize).copied().unwrap_or(true) => {
                    (cur, came) = (n, Some(f));
                }
                _ => break,
            }
        }
        out
    };
    let inwards = walk(start, &mut seen);
    // Every other piece, each counted once, whatever it is joined to.
    let mut others = 0;
    let mut other_at = None;
    for i in 0..crossings.len() {
        if seen.get(i).copied().unwrap_or(true) {
            continue;
        }
        others += 1;
        if other_at.is_none() {
            other_at = crossings.get(i).and_then(place).map(|p| p.0);
        }
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            match seen.get_mut(j) {
                Some(x) if !*x => *x = true,
                _ => continue,
            }
            if let Some(c) = crossings.get(j) {
                stack.extend(c.links.iter().flatten().map(|l| l.1 as usize));
            }
        }
    }
    Some((inwards, others, other_at))
}

/// The points of the line `inwards`, its crossings of `crossings` each with
/// the face it is left through, `place` giving each crossing's: inwards to
/// where the count falls below `from`, a point placed there within its face,
/// then given outwards, each point's face the one through to the next.
fn outwards(
    inwards: &[(u32, Option<u32>)],
    crossings: &[Crossing],
    place: &impl Fn(&Crossing) -> Option<(DVec3, f64, f64)>,
    from: f64,
) -> Vec<Point> {
    // Points inwards, to where the count falls below `from`.
    let mut points: Vec<Point> = Vec::new();
    for &(id, onward) in inwards {
        let Some(c) = crossings.get(id as usize) else {
            break;
        };
        let Some((at, t, f)) = place(c) else { break };
        let face = onward
            .or_else(|| points.last().map(|p| p.face))
            .unwrap_or(u32::MAX);
        let here = Point {
            at,
            edge: Some((c.ends, c.along)),
            face,
            turn: t,
            fraction: f,
        };
        if t < from {
            if let Some(last) = points.last() {
                let u = (last.turn - from) / (last.turn - t);
                points.push(Point {
                    at: last.at.lerp(at, u),
                    edge: None,
                    face: last.face,
                    turn: from,
                    fraction: (last.fraction + rise(last.fraction, f) * u).rem_euclid(1.0),
                });
            }
            break;
        }
        points.push(here);
    }
    // Outwards: each point's face the one through to the next.
    points.reverse();
    let n = points.len();
    let faces_out: Vec<u32> = (0..n)
        .map(|j| {
            let k = if j + 1 < n { j + 1 } else { j };
            points.get(k).map_or(u32::MAX, |p| p.face)
        })
        .collect();
    for (p, f) in points.iter_mut().zip(faces_out) {
        p.face = f;
    }
    if let Some(last) = points.last_mut()
        && n >= 2
    {
        // The last came through the face before it.
        last.face = inwards.first().and_then(|x| x.1).unwrap_or(last.face);
    }
    points
}

/// A line smoothed ([`smoothed`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Smoothed {
    /// Its points.
    pub points: Vec<DVec3>,
    /// Each point's piece of the line given, by the index of the point it
    /// starts at, on which it lay before it was moved.
    pub on: Vec<usize>,
    /// How far each point moved from where it lay on the line given.
    pub moved: Vec<f64>,
}

/// Open line `line` smoothed: resampled at even spacing no more than
/// `spacing` along it, its ends kept, then `passes` times each point inside
/// moved to a quarter of each neighbour and half itself, and back within
/// `bound` of where it lay on the line where it moved further.
pub fn smoothed(line: &[DVec3], spacing: f64, passes: u32, bound: f64) -> Smoothed {
    let lengths: Vec<f64> = line
        .iter()
        .zip(line.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .collect();
    let total: f64 = lengths.iter().sum();
    if line.len() < 2 || spacing.is_nan() || spacing <= 0.0 || total.is_nan() || total <= 0.0 {
        return Smoothed {
            points: line.to_vec(),
            on: (0..line.len())
                .map(|i| i.min(line.len().saturating_sub(2)))
                .collect(),
            moved: vec![0.0; line.len()],
        };
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = ((total / spacing).ceil() as usize).max(1);
    let h = total / usize_f64(n);
    let mut base = Vec::with_capacity(n + 1);
    let mut on = Vec::with_capacity(n + 1);
    let (mut seg, mut start) = (0usize, 0.0f64);
    for i in 0..=n {
        let s = if i == n { total } else { usize_f64(i) * h };
        while seg + 1 < lengths.len() && start + lengths.get(seg).copied().unwrap_or(0.0) < s {
            start += lengths.get(seg).copied().unwrap_or(0.0);
            seg += 1;
        }
        let len = lengths.get(seg).copied().unwrap_or(0.0);
        let u = if len > 0.0 {
            ((s - start) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (Some(&a), Some(&b)) = (line.get(seg), line.get(seg + 1)) else {
            break;
        };
        base.push(a.lerp(b, u));
        on.push(seg);
    }
    let mut points = base.clone();
    let mut next = points.clone();
    for _ in 0..passes {
        for i in 1..points.len().saturating_sub(1) {
            let (Some(&a), Some(&p), Some(&b), Some(&o)) = (
                points.get(i - 1),
                points.get(i),
                points.get(i + 1),
                base.get(i),
            ) else {
                continue;
            };
            let q = 0.25 * a + 0.5 * p + 0.25 * b;
            let d = q - o;
            let len = d.length();
            if let Some(x) = next.get_mut(i) {
                *x = if len > bound {
                    o + d * (bound / len)
                } else {
                    q
                };
            }
        }
        std::mem::swap(&mut points, &mut next);
        next.clone_from(&points);
    }
    let moved = points
        .iter()
        .zip(&base)
        .map(|(p, o)| p.distance(*o))
        .collect();
    Smoothed { points, on, moved }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn counts_turns_straight_between_levels() {
        let levels = [0.0, 1.0, 3.0];
        assert_eq!(counted(&levels, 0.0), 0.0);
        assert_eq!(counted(&levels, 1.0), 1.0);
        assert_eq!(counted(&levels, 2.0), 1.5);
        assert_eq!(counted(&levels, 3.0), 2.0);
        assert_eq!(counted(&levels, 4.0), 2.5);
        assert_eq!(counted(&levels, -0.5), -0.5);
        let c = chain(vec![
            (vec![0.0, 2.0, 4.0], true),
            (vec![0.0, 0.5, 1.0], false),
        ]);
        assert_eq!(c[0].at(4.0), 0.0);
        assert_eq!(c[0].at(0.0), 2.0);
        assert_eq!(c[1].at(0.0), 2.0);
        assert_eq!(c[1].at(1.0), 4.0);
    }

    /// A flat ring from radius 10 to 20, `nr` by `nt` cells, each split in two.
    fn ring(nr: u32, nt: u32) -> (Vec<DVec3>, Vec<[u32; 3]>) {
        let mut places = Vec::new();
        for i in 0..=nr {
            let r = 10.0 + 10.0 * f64::from(i) / f64::from(nr);
            for j in 0..nt {
                let a = TAU * (f64::from(j) + 0.37) / f64::from(nt);
                places.push(DVec3::new(r * a.cos(), r * a.sin(), 0.0));
            }
        }
        let id = |i: u32, j: u32| i * nt + j % nt;
        let mut faces = Vec::new();
        for i in 0..nr {
            for j in 0..nt {
                faces.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
                faces.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
            }
        }
        (places, faces)
    }

    #[test]
    fn a_ring_is_one_spiral_out_one_turn_a_revolution() {
        let (places, faces) = ring(40, 360);
        let turn: Vec<f64> = places
            .iter()
            .map(|p| p.truncate().length() - 10.0)
            .collect();
        let frac: Vec<f64> = places.iter().map(|&p| fraction(p, DVec2::ZERO)).collect();
        let s = spiral(&places, &faces, &turn, &frac, 0.5).unwrap();
        assert_eq!(s.centred, 0);
        assert_eq!(s.others, 0, "every piece of the lines is the spiral");
        assert!((s.revolutions - 9.5).abs() < 1e-6, "{}", s.revolutions);
        let first = s.points.first().unwrap();
        let last = s.points.last().unwrap();
        assert!((first.turn - 0.5).abs() < 1e-9);
        assert!((last.turn - 10.0).abs() < 1e-9);
        for p in &s.points {
            let g = p.turn - p.fraction;
            let off = (g - g.round()).abs();
            // A whole number, or one less a whole revolution at the cut.
            assert!(
                off < 1e-6 || (1.0 - p.fraction) < 1e-6 || p.fraction < 1e-6,
                "{g}"
            );
            // On the ring the count is the radius, so the line is where it is.
            assert!((p.at.truncate().length() - 10.0 - p.turn).abs() < 0.01);
        }
        for w in s.points.windows(2) {
            assert!(w[1].turn >= w[0].turn - 1e-9, "outwards all along");
            assert!(w[0].at.distance(w[1].at) < 1.0);
        }
    }

    #[test]
    fn smoothing_takes_out_corners_within_its_bound() {
        // A straight line with a zigzag of a hundredth on it, 0.6 apart.
        let line: Vec<DVec3> = (0..200)
            .map(|i| DVec3::new(0.6 * f64::from(i), if i % 2 == 0 { 0.0 } else { 0.01 }, 0.0))
            .collect();
        let s = smoothed(&line, 0.2, 30, 0.02);
        assert!(s.moved.iter().all(|&m| m <= 0.02 + 1e-12));
        let worst = s
            .points
            .windows(3)
            .map(|w| (w[1] - w[0]).angle_between(w[2] - w[1]).to_degrees())
            .fold(0.0, f64::max);
        let before = line
            .windows(3)
            .map(|w| (w[1] - w[0]).angle_between(w[2] - w[1]).to_degrees())
            .fold(0.0, f64::max);
        assert!(before > 1.8 && worst < 0.2, "{before} -> {worst}");
        assert_eq!(s.points.first(), line.first());
        assert_eq!(s.points.last(), line.last());
        assert_eq!(s.points.len(), s.on.len());
    }
}
