//! How far a tool moved straight along a line goes into the part, exactly,
//! one triangle at a time: the module's docs, "Along a straight move".

use std::cell::{Cell, RefCell};

use camcraft_job::tool_shape::ToolProfile;
use glam::{DVec2, DVec3};

use crate::cutter::allowance::EffectiveTool;
use crate::cutter::dropcutter::{DropCutter, DropTest, IN_TRI_EPS, ceiling, room};

/// How far past the slack a tool must come to rest to be in the part, in
/// millimetres: rounding.
pub(super) const ROUNDING: f64 = 1e-9;

/// How near its greatest a search for how deep a move goes comes, in
/// millimetres, where the deepest is wanted.
const CLOSE: f64 = 1e-7;

/// A stretch of a move no longer than this share of it is not looked into
/// further: rounding, along the move.
const NARROWEST: f64 = 1e-14;

/// The most points one triangle's search looks at. A concave function's
/// bound closes on its greatest long before; past this the search stops and
/// takes the bound, which is sound, as the answer.
const MOST: usize = 400;

/// The tool as it meets one group of the part's faces, its drops taken
/// `lower` lower.
#[derive(Debug, Clone)]
pub(super) struct Faces<'s> {
    pub(super) cutter: DropCutter<'s>,
    pub(super) tool: EffectiveTool,
    pub(super) lower: f64,
}

/// What a move's triangles told.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Found {
    /// How far the tool came to rest above its tip at worst, and how far
    /// along: `None` where nowhere past rounding.
    pub(super) deepest: Option<(f64, f64)>,
    /// Single-triangle tests made.
    pub(super) tests: u64,
}

impl Found {
    fn deeper(&mut self, over: f64, t: f64) {
        if self.deepest.is_none_or(|(d, _)| over > d) {
            self.deepest = Some((over, t));
        }
    }

    /// Both added.
    pub(super) fn and(&mut self, other: &Found, at: impl Fn(f64) -> f64) {
        if let Some((over, t)) = other.deepest {
            self.deeper(over, at(t));
        }
        self.tests += other.tests;
    }
}

/// The tool of `faces`, its tip moved straight from `a` to `b`: how far it
/// goes in at worst, past rounding, or, given `first`, the first triangle
/// it is found in at all. Triangles are taken in a fixed order.
pub(super) fn into(faces: &[Faces<'_>], (a, b): (DVec3, DVec3), first: bool) -> Found {
    thread_local! {
        static SCRATCH: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }
    SCRATCH.with(|s| match s.try_borrow_mut() {
        Ok(mut scratch) => into_with(faces, (a, b), first, &mut scratch),
        Err(_) => into_with(faces, (a, b), first, &mut Vec::new()),
    })
}

fn into_with(
    faces: &[Faces<'_>],
    (a, b): (DVec3, DVec3),
    first: bool,
    scratch: &mut Vec<u32>,
) -> Found {
    let mut found = Found::default();
    let flat = (a.truncate(), b.truncate());
    let lowest = a.z.min(b.z);
    for f in faces {
        // Where it touches a triangle, the tool's tip is no higher than the
        // triangle's highest point and what it is held off by.
        let lift = f.tool.above_contact() - f.lower;
        let r = f.tool.max_radius();
        let reach = r + ROUNDING;
        f.cutter
            .candidates_along(flat, reach, lowest - lift, scratch);
        for &i in scratch.iter() {
            let Some(tri) = f.cutter.triangle(i) else {
                continue;
            };
            let top = tri[0].z.max(tri[1].z).max(tri[2].z);
            if top + lift - lowest <= ROUNDING {
                continue;
            }
            let Some((near, apart)) = nearest(flat, &tri, reach) else {
                continue;
            };
            // Nowhere nearer the triangle than `apart` seen from above, the
            // tool touches it no nearer its axis, where its profile has
            // risen so far above its tip.
            let rim_of = |apart: f64, low: f64| top + lift - rise(&f.tool, apart, r) - low;
            if rim_of(apart, lowest) <= ROUNDING {
                continue;
            }
            // The same, of the stretch from `t0` to `t1` of the move.
            let rim = |t0: f64, t1: f64| {
                let (p, q) = (a.lerp(b, t0), a.lerp(b, t1));
                nearest((p.truncate(), q.truncate()), &tri, reach)
                    .map_or(f64::NEG_INFINITY, |(_, apart)| rim_of(apart, p.z.min(q.z)))
            };
            let g = |t: f64| {
                let p = a.lerp(b, t);
                f.tool
                    .drop_triangle(p.x, p.y, &tri)
                    .map_or(f64::NEG_INFINITY, |z| z - f.lower - p.z)
            };
            if let Some((over, t)) = greatest((&g, &rim), (near, ROUNDING), first, &mut found) {
                found.deeper(over, t);
                if first {
                    return found;
                }
            }
        }
    }
    found
}

/// What a straight move of a tool meets first.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum First {
    /// Nothing, all along it.
    Never,
    /// It starts already in the part: in triangle `triangle` of `faces[face]`.
    StartsIn { face: usize, triangle: u32 },
    /// It first goes into the part a share `t` of the way along: each of
    /// `by`, a triangle of `faces[face]` as `(face, triangle)`, there to
    /// rounding.
    At { t: f64, by: Vec<(usize, u32)> },
}

/// How near two shares of a move are to touch at once: rounding.
const TIE: f64 = 1e-12;

/// How far a triangle's own drop must stand above the tip, in millimetres,
/// for the tool to be in the part, not standing on it: past the rounding of
/// a drop onto a level face at the tip's height, which reaches a few parts in
/// 1e15 for a ball and was measured at 1.05e-12 on a real job, so a floor at
/// the move's level is stood on all along and never gone into; and far under
/// any tolerance, so a face rising above the level is gone into where it
/// does, to rounding. Against looking a ten-thousandth of a millimetre apart
/// along some 470 level moves of real jobs, 1e-10 and 1e-9 agreed everywhere,
/// and nought and 1e-12 entered a floor at the level.
pub(super) const ABOVE: f64 = 1e-10;

/// Where the tool of `faces`, its tip moved straight from `a` to `b`, first
/// goes into the part: the first place where some triangle's own drop stands
/// more than [`ABOVE`] above the tip, what the tool merely stands on, or
/// rests against at the move's start, left out. Each triangle's `g`, the
/// drop onto it less the tip's height, is concave along the move, so where it stands above
/// `ABOVE` is an interval, its near end bracketed between the move's start
/// and a point found in it, and closed in on by halving. The share given is
/// the near end of the bracket, the last place found not in: where the drop
/// leaps, at the edge of the tool's reach, the tool there touches and is not
/// in. Every triangle the index offers is asked, at any height, and
/// triangles are taken in a fixed order.
pub(super) fn first_entry(faces: &[Faces<'_>], (a, b): (DVec3, DVec3)) -> First {
    thread_local! {
        static SCRATCH: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }
    SCRATCH.with(|s| match s.try_borrow_mut() {
        Ok(mut scratch) => entry_with(faces, (a, b), ABOVE, &mut scratch),
        Err(_) => entry_with(faces, (a, b), ABOVE, &mut Vec::new()),
    })
}

/// [`first_entry`], a drop more than `hair` above the tip counted in.
fn entry_with(
    faces: &[Faces<'_>],
    (a, b): (DVec3, DVec3),
    hair: f64,
    scratch: &mut Vec<u32>,
) -> First {
    let mut found = Found::default();
    let mut first: Option<(f64, Vec<(usize, u32)>)> = None;
    let flat = (a.truncate(), b.truncate());
    let lowest = a.z.min(b.z);
    for (face, f) in faces.iter().enumerate() {
        let lift = f.tool.above_contact() - f.lower;
        let r = f.tool.max_radius();
        let reach = r + ROUNDING;
        // Those it is certainly nowhere in along the whole move left out.
        let least = (reach, lowest - lift - ROUNDING, lowest + hair + f.lower);
        f.cutter.candidates_over(&f.tool, flat, least, scratch);
        for &i in scratch.iter() {
            let Some(tri) = f.cutter.triangle(i) else {
                continue;
            };
            // As far as a first entry found already: nothing past it is first.
            let hi = first.as_ref().map_or(1.0, |(t, _)| (t + TIE).min(1.0));
            let end = a.lerp(b, hi);
            let low = a.z.min(end.z);
            // Certainly nowhere in on the way there, its start included: out
            // of the triangle's reach, or too low under it ([`ceiling`]).
            let (p, q) = (flat.0, end.truncate());
            if ceiling(&f.tool, (p.min(q), p.max(q)), &tri)
                .is_none_or(|most| most - f.lower <= low + hair)
            {
                continue;
            }
            // A ball's drop is asked of the ball held over the triangle: the
            // same heights, what the triangle makes of them worked out once.
            let ball = f.tool.ball_over(&tri);
            let g = |t: f64| {
                let p = a.lerp(b, t);
                match &ball {
                    Some(ball) => ball.drop(p.x, p.y),
                    None => f.tool.drop_triangle(p.x, p.y, &tri),
                }
                .map_or(f64::NEG_INFINITY, |z| z - f.lower - p.z)
            };
            let last = Cell::new(0);
            let is_in = |t: f64| match &ball {
                Some(ball) => {
                    let p = a.lerp(b, t);
                    ball.over((p.x, p.y), |z| z - f.lower - p.z > hair, &last)
                }
                None => g(t) > hair,
            };
            // In at the start: inside the triangle's reach and below where it
            // would rest on it. Only touching it with its side there, at the
            // edge of its reach, it goes in, if anywhere, at once.
            let g0 = g(0.0);
            found.tests += 1;
            if g0 > hair {
                if nearest((flat.0, flat.0), &tri, reach).is_some_and(|(_, d)| d < r - ROUNDING) {
                    return First::StartsIn { face, triangle: i };
                }
                enter(&mut first, 0.0, (face, i));
                continue;
            }
            if hi <= 0.0 {
                continue;
            }
            let top = tri[0].z.max(tri[1].z).max(tri[2].z);
            if top + lift - low <= hair {
                continue;
            }
            let Some((near, apart)) = nearest((flat.0, end.truncate()), &tri, reach) else {
                continue;
            };
            let rim_of = |apart: f64, low: f64| top + lift - rise(&f.tool, apart, r) - low;
            if rim_of(apart, low) <= hair {
                continue;
            }
            let rim = |s0: f64, s1: f64| {
                let (p, q) = (a.lerp(b, s0 * hi), a.lerp(b, s1 * hi));
                nearest((p.truncate(), q.truncate()), &tri, reach)
                    .map_or(f64::NEG_INFINITY, |(_, apart)| rim_of(apart, p.z.min(q.z)))
            };
            let gs = |s: f64| g(s * hi);
            let Some((_, s1)) = greatest((&gs, &rim), (near, hair), true, &mut found) else {
                continue;
            };
            let place = ROUNDING_PLACE / flat.0.distance(end.truncate());
            let zones = ball
                .as_ref()
                .and_then(|_| Zones::new(f.tool.max_radius(), &tri, (a, end)));
            let lo = entered(
                (&gs, &|s| is_in(s * hi)),
                (g0, s1),
                (hair, place),
                zones.as_ref(),
            );
            enter(&mut first, lo * hi, (face, i));
        }
    }
    match first {
        Some((t, by)) => First::At { t, by },
        None => First::Never,
    }
}

/// `at` gone into a share `t` along: kept where it is the first so far, or
/// as first to rounding.
fn enter(first: &mut Option<(f64, Vec<(usize, u32)>)>, t: f64, at: (usize, u32)) {
    match first {
        Some((best, by)) if (t - *best).abs() <= TIE => {
            by.push(at);
            *best = best.min(t);
        }
        Some((best, _)) if t > *best => {}
        _ => *first = Some((t, vec![at])),
    }
}

/// The most halvings closing in on where a touch starts: past rounding on
/// any move.
const HALVES: u32 = 64;

/// How far past the height it is asked against a drop must stand, either way,
/// for the drops on one side of it to be told without being made
/// ([`entered`]), in millimetres.
const SURE: f64 = 1e-9;

/// How far along a move, in millimetres, a drop may be from the one its
/// arithmetic makes exactly ([`entered`]).
const ROUNDING_PLACE: f64 = 1e-10;

/// The most drops made to find where a tool goes in before the halving
/// ([`entered`]).
const PROBES: u32 = 8;

/// Where a tool goes into one triangle along a move: the last place found not
/// in by halving between the move's start, `g0` there and not in, and `s1`, in,
/// `g` the drop onto the triangle less the tip's height, in where that is above
/// `hair`, which is what `is_in` says. Exactly what halving with a drop at every
/// place gives, but places whose answer is certain are told without one.
///
/// # What is certain
///
/// Along a straight move, `g` is concave wherever the tool reaches the triangle,
/// and what it reaches it from is one stretch. The tool, with its shank carried
/// up from its rim, is convex, and so is the triangle with everything under it;
/// the tip's places at or under where it rests on the triangle are the triangle
/// and all under it, spread by the tool turned about: the sum of two convex
/// shapes, so convex. Its upper side, the height the tool rests at, is so
/// concave over the stretch where there is one, and stays so with the tip's
/// height, straight along the move, taken away. That holds of every convex tool
/// dropped exactly. A drop as worked out comes near enough to the exact one for
/// this only of a ball, over a triangle not too steep ([`Zones`]); for the rest
/// there are no `zones`, and every place is dropped at.
///
/// So with `p` found below `hair` and `s1` above it, the line through the two
/// carried back is above `g` everywhere before `p`, and is itself below `g(p)`:
/// the tool is not in anywhere before `p`. And with `q` found above it, `g` is
/// nowhere between `q` and `s1` under the line between them, so in.
///
/// # What rounding can do to it
///
/// A drop as worked out is the exact one at a place, and over a triangle, a
/// little off, some units in the last place of their coordinates, and then
/// rounded itself. Where the height changes fast, as near the edge of a ball's
/// reach, the first is what counts; so both are allowed for. A place is told
/// only where it is [`ROUNDING_PLACE`] or more beyond `p` or `q` (`place` is
/// that as a share of the move) and `g` there is [`SURE`] or more past `hair`.
/// Two drops and the one told are then each off by three eighths of [`SURE`] at
/// the most: a quarter for the drop's arithmetic and an eighth for its place
/// ([`Zones`]). As a halving goes on to about 1e-16 of the move, the
/// last half of it falls within the margins and is dropped at as ever.
///
/// All that is said of drops well within the tool's reach of the triangle. At
/// the edge of it whether a drop finds anything turns on a rounding: along a wall
/// the tool's radius off it, it does at one place and not at the next. So a place
/// is told by the line only where it and both places the line is drawn through lie
/// well within the reach, and told nothing where it lies surely out of it; between
/// the two it is dropped at, always ([`Zones`]). A drop that found nothing says
/// nothing of any other place. Where the height leaps, at the edge of the reach,
/// the halving is so done by drops alone.
fn entered(
    (g, is_in): (&impl Fn(f64) -> f64, &impl Fn(f64) -> bool),
    (g0, s1): (f64, f64),
    (hair, place): (f64, f64),
    zones: Option<&Zones<'_>>,
) -> f64 {
    let (mut lo, mut up) = (0.0, s1);
    // Every place well within reach up to `out` is not in, and every one from
    // `past` on is, all of them within reach as the places either side are.
    let (mut out, mut past) = (f64::NEG_INFINITY, f64::INFINITY);
    if let Some(zones) = zones
        && place.is_finite()
    {
        (out, past) = known(g, (g0, s1), (hair, place), zones);
    }
    // The first place seen to lie well within reach. The ball's reach is one
    // stretch, so all from there to the place `out` was told from ([`known`]) lie
    // well within it, `out` among them. Until one is seen, none is taken to be.
    let mut within = f64::INFINITY;
    for _ in 0..HALVES {
        let m = 0.5 * (lo + up);
        if m <= lo || m >= up {
            break;
        }
        let inside = if m >= past {
            true
        } else if m > out {
            is_in(m)
        } else if m >= within {
            false
        } else {
            match zones.map(|z| z.at(m)) {
                Some(Zone::Within) => {
                    within = m;
                    false
                }
                Some(Zone::Beyond) => false,
                _ => is_in(m),
            }
        };
        if inside {
            up = m;
        } else {
            lo = m;
        }
    }
    lo
}

/// Where a place of a move lies to the edge of the tool's reach of a triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Zone {
    /// Surely out of it: a drop there finds nothing.
    Beyond,
    /// At its edge, to rounding: only a drop there says.
    Edge,
    /// Well within it: a drop there finds the triangle, at a height the drops
    /// either side bound ([`entered`]).
    Within,
}

/// What the arithmetic of one drop onto one triangle can lose: no height or
/// distance in it is the outcome of more than 64 roundings, each half of
/// [`f64::EPSILON`] of what it rounds.
const LOST: f64 = 32.0 * f64::EPSILON;

/// A ball moved straight over one triangle: what a drop onto it, as worked out,
/// can be trusted to say of drops at other places.
///
/// How far off the ball's axis is, is measured to the triangle itself seen from
/// above, not to its box: over a corner of its box a ball can be a radius and more
/// from the triangle, and find nothing.
///
/// # Why only a ball
///
/// A point as far as [`IN_TRI_EPS`] of the triangle's size outside its edge is
/// taken for one on its face. A ball held there stands too high by the square of
/// that over its radius, which is nothing. A sharp tip or rim stands too high by
/// that times the slope of the tool's side or of the face: more than [`SURE`] on a
/// triangle a millimetre across. So of any tool but a ball no drop tells
/// another, and every place is dropped at.
///
/// # What a drop as worked out can be off by
///
/// `r` is the ball's radius, `size` the largest coordinate, `long` the size of
/// the triangle, `up` the upright part of its normal of length one, `steep` the
/// most an edge is longer than it is seen from above, and a needle's `thin` its
/// two sides' lengths multiplied over twice its area. A drop as worked out is
/// then the exact one at a place `aside` to the side, which is the place's own
/// rounding and an edge's `LOST * (long + r)^2 / r`, off by no more than the sum of
///
/// - the face's: `LOST * size / up` for its height off the plane, and
///   `LOST * thin * (long + r) / up^2` for the plane's lean;
/// - an edge's: `LOST * steep^3 * (long + r)^2 / r`, its height being what is left
///   of far larger numbers;
/// - `past^2 / (r * up)` for a point `past` outside the triangle taken for on it.
///
/// That grows without end with how steep the triangle is. One it comes to more than
/// a quarter of [`SURE`] on is not told by, but dropped onto at every place.
struct Zones<'t> {
    tri: &'t [DVec3; 3],
    /// The move seen from above.
    flat: (DVec2, DVec2),
    /// Farther off than this a drop finds nothing: what holds the ball is on the
    /// triangle to `past`, and within the radius to `aside`.
    beyond: f64,
    /// Nearer than this a drop finds the triangle, by the same, and `aside` moves
    /// its height by no more than an eighth of [`SURE`]. For a ball within its reach
    /// by `d`, with some point of the triangle that near its axis, touches nothing
    /// it stands steeper on than the triangle's own slope times the root of
    /// `2 * r / d`: past that, going along the triangle to the nearer point would
    /// lift it.
    within: f64,
}

impl<'t> Zones<'t> {
    /// A `ball` of radius `r` moved from `a` to `b` over `tri`; `None` where its
    /// drops cannot be trusted to tell one another.
    fn new(r: f64, tri: &'t [DVec3; 3], (a, b): (DVec3, DVec3)) -> Option<Self> {
        let [p, q, s] = *tri;
        let (lo, hi) = (p.min(q).min(s), p.max(q).max(s));
        let size = [lo, hi, a, b]
            .iter()
            .map(|v| v.abs().max_element())
            .fold(r, f64::max);
        let long = lo.distance(hi);
        let steep = [q - p, s - q, p - s]
            .iter()
            .filter(|e| e.truncate() != DVec2::ZERO)
            .map(|e| e.length() / e.truncate().length())
            .fold(1.0, f64::max);
        let n = (q - p).cross(s - p);
        let thin = (q - p).length() * (s - p).length() / n.length();
        // An upright face holds nothing: only its edges do.
        let lean = if n.z == 0.0 {
            steep
        } else {
            steep.max(n.length() / n.z.abs())
        };
        let past = 4.0 * IN_TRI_EPS * long;
        let span = (long + r) * (long + r) / r;
        let off = LOST
            * (4.0 * size * lean + thin * (long + r) * lean * lean + span * steep * steep * steep)
            + past * past * lean / r;
        // Not so of a triangle with no area, whose `thin` is no number.
        if !(off <= 0.25 * SURE && 2.0 * past * lean <= r) {
            return None;
        }
        let aside = LOST * (4.0 * size + span);
        let edge = room(size).max(past + aside);
        let calm = 8.0 * aside * lean / SURE;
        Some(Self {
            tri,
            flat: (a.truncate(), b.truncate()),
            beyond: r + edge,
            within: r - edge.max(4.0 * r * calm * calm),
        })
    }

    /// Where the place a share `s` along lies.
    fn at(&self, s: f64) -> Zone {
        let p = self.flat.0.lerp(self.flat.1, s);
        match nearest((p, p), self.tri, self.beyond) {
            None => Zone::Beyond,
            Some((_, off)) if off < self.within => Zone::Within,
            Some(_) => Zone::Edge,
        }
    }
}

/// The places [`entered`] need not drop at: up to the first, not in; from the
/// second on, in, of those well within the tool's reach ([`Zones`]).
/// Found by looking for where `g` comes to `hair` with a few drops, by the line
/// through the two nearest it so far, and then a little either side of it.
fn known(
    g: &impl Fn(f64) -> f64,
    (g0, s1): (f64, f64),
    (hair, place): (f64, f64),
    zones: &Zones<'_>,
) -> (f64, f64) {
    let none = (f64::NEG_INFINITY, f64::INFINITY);
    let within = |t: f64| zones.at(t) == Zone::Within;
    let over = |t: f64| g(t) - hair;
    let at_s1 = over(s1);
    if !(at_s1.is_finite() && at_s1 >= SURE && within(s1)) {
        return none;
    }
    let (mut p, mut q) = ((0.0, g0 - hair), (s1, at_s1));
    // The last two places looked at: the line through them finds the next.
    let (mut before, mut last) = (p, q);
    for _ in 0..PROBES {
        // Near enough: a little either side of it.
        let slope = (last.1 - before.1) / (last.0 - before.0);
        let next = last.0 - last.1 / slope;
        let t = if slope.is_finite() && slope > 0.0 && next > p.0 && next < q.0 {
            next
        } else {
            0.5 * (p.0 + q.0)
        };
        let v = over(t);
        (before, last) = (last, (t, v));
        if v > 0.0 {
            q = last;
        } else {
            p = last;
        }
        if v.abs() < SURE {
            break;
        }
    }
    let slope = (last.1 - before.1) / (last.0 - before.0);
    if !(slope.is_finite() && slope > 0.0) {
        return none;
    }
    let root = last.0 - last.1 / slope;
    let off = (2.0 * SURE / slope).max(3.0 * place);
    let (a, b) = (root - off, root + off);
    let out = if a > 0.0 && over(a) <= -SURE && within(a) {
        a - 2.0 * place
    } else {
        none.0
    };
    let inside = if b < s1 && over(b) >= SURE && within(b) {
        b + 2.0 * place
    } else {
        none.1
    };
    (out, inside)
}

/// The greatest of `g`, concave where it is finite, on 0 to 1, where it is
/// above `level`, and where; `None` where it is not. `near` is a point where
/// `g` is finite if anywhere, and on a stretch from `t0` to `t1` it is
/// nowhere above `rim(t0, t1)`. Given `first`, any point above `level`.
fn greatest(
    (g, rim): (&impl Fn(f64) -> f64, &impl Fn(f64, f64) -> f64),
    (near, level): (f64, f64),
    first: bool,
    found: &mut Found,
) -> Option<(f64, f64)> {
    let three = [0.0, 0.5, 1.0].map(|t| (t, g(t)));
    found.tests += 3;
    let above = three
        .iter()
        .filter(|&&(_, v)| v > level)
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if first && let Some(&(t, v)) = above {
        return Some((v, t));
    }
    // Finite at both ends and the middle: on each half it is no higher than
    // the line through the other two carried on.
    if let [(_, ga), (_, gm), (_, gb)] = three
        && ga.is_finite()
        && gm.is_finite()
        && gb.is_finite()
        && gm + (gm - ga).max(gm - gb).max(0.0) <= level
    {
        return None;
    }
    let mut s = Samples {
        points: three
            .iter()
            .copied()
            .filter(|(_, v)| v.is_finite())
            .collect(),
        lo: 0.0,
        hi: 1.0,
        best: above.map(|&(t, v)| (v, t)),
        ceilings: Vec::new(),
        level,
    };
    if s.points.is_empty() && !s.look(g, near, found) {
        // Touched nowhere but at rounding.
        return None;
    }
    for _ in 0..MOST {
        let (bound, (lo, hi), side) = s.bound();
        if bound <= level {
            return s.best;
        }
        if let Some((over, _)) = s.best
            && (first || bound - over <= CLOSE)
        {
            return s.best;
        }
        let t = 0.5 * (lo + hi);
        if !s.look(g, t, found) {
            match side {
                Side::Before => s.lo = t,
                Side::After => s.hi = t,
                // Not finite between two points where it is: its edge, at
                // rounding, where it cannot be narrowed. Held there to how
                // high the triangle can hold the tool, once.
                Side::Between => {
                    if s.ceiling(lo, hi).is_some() {
                        break;
                    }
                    s.ceilings.push((lo, hi, rim(lo, hi)));
                }
            }
        }
    }
    let (bound, (lo, hi), _) = s.bound();
    let bound = bound.min(rim(0.0, 1.0));
    match s.best {
        Some((over, t)) if over >= bound => Some((over, t)),
        _ if bound > level => Some((bound, 0.5 * (lo + hi))),
        _ => None,
    }
}

/// Which stretch a bound is of: before the first point where it is finite,
/// between two, or after the last.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Before,
    Between,
    After,
}

/// Where a function is known: the points where it is finite, in order, and
/// how far either way it may be finite.
struct Samples {
    points: Vec<(f64, f64)>,
    lo: f64,
    hi: f64,
    best: Option<(f64, f64)>,
    /// Stretches between two points where it is finite, held no higher
    /// than a bound of their own.
    ceilings: Vec<(f64, f64, f64)>,
    /// What a point must be above to count.
    level: f64,
}

impl Samples {
    /// `g` at `t`, kept where finite: whether it was.
    fn look(&mut self, g: &impl Fn(f64) -> f64, t: f64, found: &mut Found) -> bool {
        found.tests += 1;
        let v = g(t);
        if !v.is_finite() {
            return false;
        }
        let at = self.points.partition_point(|&(u, _)| u < t);
        self.points.insert(at, (t, v));
        if v > self.level && self.best.is_none_or(|(b, _)| v > b) {
            self.best = Some((v, t));
        }
        true
    }

    /// The bound a stretch from `t0` to `t1` is held to of its own.
    fn ceiling(&self, t0: f64, t1: f64) -> Option<f64> {
        self.ceilings
            .iter()
            .find(|&&(a, b, _)| a.total_cmp(&t0).is_eq() && b.total_cmp(&t1).is_eq())
            .map(|&(_, _, c)| c)
    }

    /// The line through points `i` and `i + 1`, as a value and a slope at
    /// point `i`, where they are apart.
    fn line(&self, i: usize) -> Option<(f64, f64, f64)> {
        let (&(t0, g0), &(t1, g1)) = (self.points.get(i)?, self.points.get(i + 1)?);
        (t1 - t0 > NARROWEST).then(|| (t0, g0, (g1 - g0) / (t1 - t0)))
    }

    /// The most the function can be anywhere it may be finite, from its
    /// being concave, and the stretch where that is, and which side.
    fn bound(&self) -> (f64, (f64, f64), Side) {
        let at = |(t0, g0, k): (f64, f64, f64), t: f64| g0 + k * (t - t0);
        let mut worst = (f64::NEG_INFINITY, (self.lo, self.hi), Side::Between);
        let mut take = |b: f64, span: (f64, f64), side: Side| {
            // The higher bound; of two that are not finite, the wider.
            let wider = span.1 - span.0 > worst.1.1 - worst.1.0;
            if b > worst.0 || (b.total_cmp(&worst.0).is_eq() && wider) {
                worst = (b, span, side);
            }
        };
        let n = self.points.len();
        let (Some(&(first, g_first)), Some(&(last, g_last))) =
            (self.points.first(), self.points.last())
        else {
            return (f64::INFINITY, (self.lo, self.hi), Side::Before);
        };
        if first - self.lo > NARROWEST {
            let b = self
                .line(0)
                .map_or(f64::INFINITY, |l| g_first.max(at(l, self.lo)));
            take(b, (self.lo, first), Side::Before);
        } else {
            take(g_first, (self.lo, first), Side::Before);
        }
        if self.hi - last > NARROWEST {
            let b = n
                .checked_sub(2)
                .and_then(|i| self.line(i))
                .map_or(f64::INFINITY, |l| g_last.max(at(l, self.hi)));
            take(b, (last, self.hi), Side::After);
        } else {
            take(g_last, (last, self.hi), Side::After);
        }
        for k in 0..n.saturating_sub(1) {
            let (Some(&(t0, g0)), Some(&(t1, g1))) = (self.points.get(k), self.points.get(k + 1))
            else {
                continue;
            };
            let ends = g0.max(g1);
            if t1 - t0 <= NARROWEST {
                take(ends, (t0, t1), Side::Between);
                continue;
            }
            let left = k.checked_sub(1).and_then(|i| self.line(i));
            let right = self.line(k + 1).filter(|_| k + 2 < n);
            let b = match (left, right) {
                (None, None) => f64::INFINITY,
                (Some(l), None) => at(l, t0).max(at(l, t1)),
                (None, Some(r)) => at(r, t0).max(at(r, t1)),
                (Some(l), Some(r)) => {
                    let low = |t: f64| at(l, t).min(at(r, t));
                    let mut b = low(t0).max(low(t1));
                    // Where the two lines cross, if between.
                    let dk = l.2 - r.2;
                    if dk.abs() > 0.0 {
                        let t = (at(r, 0.0) - at(l, 0.0)) / dk;
                        if t > t0 && t < t1 {
                            b = b.max(low(t));
                        }
                    }
                    b
                }
            };
            let b = b.max(ends);
            take(
                self.ceiling(t0, t1).map_or(b, |c| b.min(c.max(ends))),
                (t0, t1),
                Side::Between,
            );
        }
        worst
    }
}

/// How far along the line from `a` to `b` seen from above a point nearest
/// the triangle `tri` seen from above is, and how far apart they are, where
/// that is within `reach`; where the line crosses it, a point inside it.
fn nearest((a, b): (DVec2, DVec2), tri: &[DVec3; 3], reach: f64) -> Option<(f64, f64)> {
    let v = tri.map(|p| p.truncate());
    let [v0, v1, v2] = v;
    let edges = [(v0, v1), (v1, v2), (v2, v0)];
    let d = b - a;
    let area = (v1 - v0).perp_dot(v2 - v0);
    if area.abs() > 1e-18 {
        // The line clipped to the triangle, each side a half plane.
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        for (p, q) in edges {
            let e = (q - p) * area.signum();
            let (fa, fd) = (e.perp_dot(a - p), e.perp_dot(d));
            if fd.abs() <= f64::MIN_POSITIVE {
                if fa < 0.0 {
                    t0 = 1.0;
                    t1 = 0.0;
                }
            } else if fd > 0.0 {
                t0 = t0.max(-fa / fd);
            } else {
                t1 = t1.min(-fa / fd);
            }
        }
        if t0 <= t1 {
            return Some((0.5 * (t0 + t1), 0.0));
        }
    } else {
        // A triangle that is a line seen from above: where the two cross.
        for (p, q) in edges {
            if let Some(t) = crossing((a, b), (p, q)) {
                return Some((t, 0.0));
            }
        }
    }
    // Apart, the nearest two points have an end of the line or a corner of
    // the triangle among them.
    let mut best = (f64::INFINITY, 0.0);
    for (t, p) in [(0.0, a), (1.0, b)] {
        let far = edges
            .iter()
            .map(|&e| to_segment(p, e).0)
            .fold(f64::INFINITY, f64::min);
        if far < best.0 {
            best = (far, t);
        }
    }
    for c in v {
        let (far, t) = to_segment(c, (a, b));
        if far < best.0 {
            best = (far, t);
        }
    }
    (best.0 <= reach).then_some((best.1, best.0))
}

/// How far above its tip `tool`, its widest radius `r`, has risen where it
/// touches anything no nearer its axis than `apart`: its profile there, and
/// at its rim where `apart` is past `r`, which `nearest` lets through by
/// rounding, since nothing of the tool is further out. Where the profile is
/// not one height for each radius, nothing.
fn rise(tool: &impl ToolProfile, apart: f64, r: f64) -> f64 {
    tool.height_at(apart.min(r)).unwrap_or(0.0)
}

/// How far `p` is from the segment from `a` to `b`, and how far along it the
/// nearest point is.
fn to_segment(p: DVec2, (a, b): (DVec2, DVec2)) -> (f64, f64) {
    let d = b - a;
    let len2 = d.length_squared();
    let t = if len2 > 0.0 {
        ((p - a).dot(d) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((a + d * t).distance(p), t)
}

/// How far along the segment from `a` to `b` it crosses the one from `p` to
/// `q`, if it does.
fn crossing((a, b): (DVec2, DVec2), (p, q): (DVec2, DVec2)) -> Option<f64> {
    let (d, e) = (b - a, q - p);
    let den = d.perp_dot(e);
    if den.abs() <= f64::MIN_POSITIVE {
        return None;
    }
    let t = (p - a).perp_dot(e) / den;
    let u = (p - a).perp_dot(d) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

#[cfg(any(test, feature = "testing"))]
pub(super) mod as_it_was;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod same;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found::default()
    }

    /// A concave function's greatest is found to rounding, however narrow
    /// the stretch where it is finite, and wherever in it the peak is.
    #[test]
    fn the_greatest_of_a_concave_function_is_found() {
        // Finite only between 0.3 and 0.3001, peaking at 2e-9 above nothing.
        let narrow = |t: f64| {
            if (0.3..=0.3001).contains(&t) {
                2e-9 - (t - 0.30005).abs()
            } else {
                f64::NEG_INFINITY
            }
        };
        let got = greatest(
            (&narrow, &|_, _| 1.0),
            (0.30005, ROUNDING),
            false,
            &mut found(),
        );
        assert!(got.is_some_and(|(o, _)| o > ROUNDING), "{got:?}");
        // The same, its peak below rounding: clear.
        let under = |t: f64| narrow(t) - 3e-9;
        assert_eq!(
            greatest(
                (&under, &|_, _| 1.0),
                (0.30005, ROUNDING),
                false,
                &mut found()
            ),
            None
        );
        // A square root's edge, steep where it starts.
        let root = |t: f64| {
            if t >= 0.6 {
                (t - 0.6).sqrt() - 0.5
            } else {
                f64::NEG_INFINITY
            }
        };
        let (o, _) = greatest((&root, &|_, _| 1.0), (0.8, ROUNDING), false, &mut found()).unwrap();
        assert!((o - ((0.4_f64).sqrt() - 0.5)).abs() < 1e-6, "{o}");
        let below = |t: f64| root(t) - 0.2;
        assert_eq!(
            greatest((&below, &|_, _| 1.0), (0.8, ROUNDING), false, &mut found()),
            None
        );
    }

    /// A floor of many triangles at a level that is no round number, a
    /// plateau three higher beyond a wall at x = 0.
    fn floor_and_wall(z0: f64) -> camcraft_geom::mesh::TriMesh {
        let (mut v, mut t) = (Vec::new(), Vec::new());
        let n = 9;
        let at = |i: u32, j: u32| {
            let dx = if i > 0 && i < n {
                0.137 * f64::from(j % 3) / 7.0
            } else {
                0.0
            };
            let dy = if j > 0 && j < n {
                0.091 * f64::from(i % 4) / 3.0
            } else {
                0.0
            };
            DVec3::new(
                10.0 * f64::from(i) / f64::from(n) + dx,
                -10.0 + 20.0 * f64::from(j) / f64::from(n) + dy,
                z0,
            )
        };
        for j in 0..=n {
            for i in 0..=n {
                v.push(at(i, j));
            }
        }
        let id = |i: u32, j: u32| j * (n + 1) + i;
        for j in 0..n {
            for i in 0..n {
                t.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
                t.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
            }
        }
        let o = u32::try_from(v.len()).unwrap();
        for (x, y) in [(-10.0, -10.0), (0.0, -10.0), (0.0, 10.0), (-10.0, 10.0)] {
            v.push(DVec3::new(x, y, z0 + 3.0));
        }
        for (x, y) in [(0.0, -10.0), (0.0, 10.0)] {
            v.push(DVec3::new(x, y, z0));
        }
        t.extend([
            [o, o + 1, o + 2],
            [o, o + 2, o + 3],
            [o + 1, o + 4, o + 5],
            [o + 1, o + 5, o + 2],
        ]);
        camcraft_geom::mesh::TriMesh::new(v, t).unwrap()
    }

    /// A ball's drop onto a level face at the level rounds to a few parts in
    /// 1e15 above it: counting any drop above the tip as in, a level move
    /// along the floor starts in it; past the hair it goes in at the wall,
    /// where looking along the move finds it, and so it does at a hair of
    /// 1e-12. Each hair asked over forty moves along the floor to the wall:
    /// only nought goes wrong.
    #[test]
    fn a_hair_of_nought_goes_into_a_floor_at_the_level() {
        use camcraft_job::tool_shape::{Ball, Cutter};

        use crate::cutter::allowance::{Allowance, EffectiveTool};
        let z0 = 0.731;
        let mesh = floor_and_wall(z0);
        let ball: Cutter = Ball::new(3.0).unwrap().into();
        let tool = EffectiveTool::of(&ball, Allowance::none()).unwrap();
        let dc = DropCutter::new(&mesh);
        let faces = [Faces {
            cutter: DropCutter::new(&mesh),
            tool,
            lower: 0.0,
        }];
        let mut wrong = [0u32; 3];
        for k in 0..40 {
            let y0 = -7.0 + 14.0 * f64::from(k) / 40.0 + 0.0123;
            let y1 = y0 + 0.3 * (f64::from(k % 5) - 2.0);
            let (a, b) = (DVec3::new(9.5, y0, z0), DVec3::new(-4.0, y1, z0));
            // Looking along the move, a ten-thousandth of it apart.
            let into = |t: f64| {
                let p = a.lerp(b, t);
                dc.drop_at(&tool, p.x, p.y).is_some_and(|z| z - z0 > ABOVE)
            };
            let looked = (0..=10_000)
                .map(|s| f64::from(s) / 1e4)
                .find(|&t| into(t))
                .unwrap();
            for (h, hair) in [0.0, 1e-12, ABOVE].into_iter().enumerate() {
                match entry_with(&faces, (a, b), hair, &mut Vec::new()) {
                    First::At { t, .. } if t <= looked && looked - t <= 1e-4 => {}
                    _ => {
                        if let Some(w) = wrong.get_mut(h) {
                            *w += 1;
                        }
                    }
                }
            }
        }
        let [nought, small, above] = wrong;
        assert!(nought > 0 && small == 0 && above == 0, "{wrong:?}");
        let (a, b) = (DVec3::new(9.5, 0.3623, z0), DVec3::new(-4.0, 0.0623, z0));
        assert!(matches!(
            entry_with(&faces, (a, b), 0.0, &mut Vec::new()),
            First::StartsIn { .. }
        ));
    }

    /// The nearest point of a line to a triangle, seen from above.
    #[test]
    fn the_nearest_point_of_a_line_to_a_triangle() {
        let tri = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
        ];
        let through = nearest((DVec2::new(-1.0, 0.25), DVec2::new(2.0, 0.25)), &tri, 0.0).unwrap();
        assert!((0.0..=1.0).contains(&(-1.0 + 3.0 * through.0)));
        let beside = (DVec2::new(-1.0, 2.0), DVec2::new(-1.0, 3.0));
        assert_eq!(nearest(beside, &tri, 0.5), None);
        let (t, apart) = nearest(beside, &tri, 2.5).unwrap();
        assert!(t == 0.0 && (apart - 2.0_f64.sqrt()).abs() < 1e-12);
        let wall = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 1.0),
        ];
        let across = nearest((DVec2::new(0.5, -1.0), DVec2::new(0.5, 1.0)), &wall, 0.0);
        assert_eq!(across, Some((0.5, 0.0)));
    }
}
