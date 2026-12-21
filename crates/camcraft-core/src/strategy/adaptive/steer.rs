//! Each step of a pass: which way to turn to hold the load, and what is
//! clear to go.

use camcraft_geom::engagement::Engaged;

use super::stock::LevelStock;
use super::*;

/// What a step reads: the stock, and where the tool may be, both exactly.
pub(super) struct Sight<'a> {
    pub(super) stock: &'a LevelStock,
    pub(super) allowed: &'a Indexed,
    /// Each heading tried is timed in it (decision 0126).
    pub(super) tries: &'a std::cell::Cell<camcraft_geom::timer::Clock>,
}

// Where no reason is given, the value was set by trial when the steering
// was written, and none is recorded.

/// How much more of a step's engagement, in radians, may be on the side
/// away from the material than on its own before the step is cutting the
/// wrong way, but where it is gone into leniently: a full slot's halves are
/// even.
const WRONG_WAY: f64 = 0.1;

/// The turns away from the material tried, in radians, where even the most
/// a step turns ([`MAX_TURN`]) takes too much: further, back the way it
/// came if need be.
const HARDER_AWAY: [f64; 3] = [-1.5 * MAX_TURN, -2.0 * MAX_TURN, -3.0 * MAX_TURN];

/// The share of the way between its ends that a step of the regula falsi
/// is kept within: off the ends.
const KEPT_WITHIN: (f64, f64) = (0.2, 0.8);

/// Whether every point of the segment `a`–`b` is further than `distance` from
/// `region`, its edges indexed, and outside it: only the edges near the
/// segment are asked, the same answer as asking them all.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn clear_of(region: &Indexed, a: DVec2, b: DVec2, distance: f64) -> bool {
    !region.contains(a) && !region.contains(b) && apart(region, a, b, distance)
}

/// Whether every point of the segment `a`–`b` is inside `region`, its edges
/// indexed, and further than `distance` from its edges.
pub(super) fn inside_by(region: &Indexed, a: DVec2, b: DVec2, distance: f64) -> bool {
    region.contains(a) && region.contains(b) && apart(region, a, b, distance)
}

/// Whether the segment `a`–`b` crosses no edge of `region` and comes no
/// nearer one than `distance`: only the edges near the segment are asked.
fn apart(region: &Indexed, a: DVec2, b: DVec2, distance: f64) -> bool {
    // An edge whose box, grown by the distance and a little more, misses the
    // segment's is too far to cross or come near it.
    let reach = DVec2::splat(distance.max(0.0) + 1e-6);
    let (lo, hi) = (a.min(b) - reach, a.max(b) + reach);
    let mut clear = true;
    region.edges_in(lo, hi, &mut |c, d| {
        if clear && near((a, b), (c, d), distance) {
            clear = false;
        }
    });
    clear
}

/// Whether the segments `a`–`b` and `c`–`d` cross or come nearer each other
/// than `distance`.
pub(super) fn near((a, b): (DVec2, DVec2), (c, d): (DVec2, DVec2), distance: f64) -> bool {
    use camcraft_geom::engagement::segment_distance2;
    let reach = DVec2::splat(distance.max(0.0) + 1e-6);
    let (lo, hi) = (a.min(b) - reach, a.max(b) + reach);
    if c.max(d).cmplt(lo).any() || c.min(d).cmpgt(hi).any() {
        return false;
    }
    let d2 = distance * distance;
    let cross = |o: DVec2, p: DVec2, q: DVec2| (p - o).perp_dot(q - o);
    // Crossing, or nearer than the distance at an end of either.
    let crosses = (cross(a, b, c) > 0.0) != (cross(a, b, d) > 0.0)
        && (cross(c, d, a) > 0.0) != (cross(c, d, b) > 0.0);
    crosses
        || segment_distance2(c, a, b) < d2
        || segment_distance2(d, a, b) < d2
        || segment_distance2(a, c, d) < d2
        || segment_distance2(b, c, d) < d2
}

/// A step decided on: where it ends, which way it goes, how far it turned,
/// the arcs of the tool's edge in stock where it ends, the whole angle of
/// them, its load, what it is steered by (decision 0073), and the most it
/// takes, the width of the cut square to the way it goes where it ends or
/// to the way it goes on from there.
#[derive(Debug, Clone)]
pub(super) struct Step {
    pub(super) at: DVec2,
    pub(super) heading: DVec2,
    pub(super) turn: f64,
    pub(super) engagement: f64,
    pub(super) load: f64,
    pub(super) most: f64,
    pub(super) engaged: Engaged,
}

/// What one choice of a step ran into, counted as it goes (decision 0066):
/// it changes nothing that is chosen.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Tried {
    /// Headings refused as cutting mostly the wrong way.
    pub(super) wrong_way: u64,
    /// Whether a heading would have left where the tool may be.
    pub(super) left_room: bool,
    /// Whether a heading took more than the limit.
    pub(super) over_limit: bool,
    /// Whether the step taken was turned further away than the most a step
    /// turns.
    pub(super) harder_away: bool,
    /// Whether the step taken was the most a step turns toward the
    /// material, under the target.
    pub(super) turned_most: bool,
    /// Whether the step taken was over the target, as even turned hard away
    /// it took more.
    pub(super) over_target: bool,
    /// Whether the search for the heading ran out, the last under taken.
    pub(super) spent: bool,
}

/// The step from `at`, heading along `heading`, `length` long, turned toward or
/// away from the material on `side` until its engagement is as asked; `None`
/// where every way would overload the tool or leave where it may be. Each
/// way tried is asked once, where it would end, which arcs of the tool's
/// edge stand in stock ([`LevelStock::arcs`]), the stock cut as far as `at`. What
/// it ran into is said in `tried`, afresh.
#[allow(clippy::too_many_arguments)]
pub(super) fn choose(
    w: &Sight<'_>,
    at: DVec2,
    heading: DVec2,
    side: Side,
    length: f64,
    lenient: bool,
    p: &LevelParams,
    tried: &mut Tried,
) -> Option<Step> {
    *tried = Tried::default();
    let seen = std::cell::Cell::new(Tried::default());
    let chosen = choose_seen(
        w,
        at,
        heading,
        side,
        length,
        lenient,
        p,
        &seen,
    );
    *tried = seen.get();
    chosen
}

/// [`choose`], what it ran into said in `seen` as it goes.
#[allow(clippy::too_many_arguments)]
fn choose_seen(
    w: &Sight<'_>,
    at: DVec2,
    heading: DVec2,
    side: Side,
    length: f64,
    lenient: bool,
    p: &LevelParams,
    seen: &std::cell::Cell<Tried>,
) -> Option<Step> {
    let note = |f: &dyn Fn(&mut Tried)| {
        let mut t = seen.get();
        f(&mut t);
        seen.set(t);
    };
    // Turned `t` toward the material: the step, and its engagement, or `None`
    // where it would leave where the tool may be, or cut mostly the wrong way.
    let try_heading = |t: f64| -> Option<Step> {
        let dir = DVec2::from_angle(side.toward() * t).rotate(heading);
        let next = at + dir * length;
        if !w.allowed.contains_segment(at, next) {
            note(&|t| t.left_room = true);
            return None;
        }
        // The half of the tool's edge ahead of it going that way: the half
        // behind is in what the step itself sweeps.
        let e = w.stock.arcs(next, p.radius, Some(dir));
        let total = e.angle();
        // The width of the cut where the step ends, square to the way it
        // goes: the most it takes.
        let ends = e.width(dir, p.radius);
        // What it is steered by is the width of the cut through the corner
        // the step ends at: half the width coming to it, and half the width
        // going on from it turned as far again, as a pass that is turning
        // goes on turning. A step is a chord of the way the pass goes: the
        // side of the tool that cuts is square to the chord, a half turn
        // further round the tool's edge where the chord ends than where it
        // starts, so a pass turning away from the stock takes more where
        // each chord ends than along it, and one turning into it less. Held
        // to the target where the chord ends, a pass turning five degrees a
        // step at a light load took two thirds of it along the move.
        let on = e.width(DVec2::from_angle(side.toward() * t).rotate(dir), p.radius);
        // Never so that either is over the limit: by as much as the more of
        // them is, the step reads over the target.
        let most = ends.max(on);
        let wide = (0.5 * (ends + on)).max(p.band().2 + most - p.wide(p.limit));
        let (right, left) = e.sides(dir);
        let (with, against) = match side {
            Side::Right => (right, left),
            Side::Left => (left, right),
        };
        // Cutting mostly the wrong way is no way to go on, but a full slot's
        // halves are even.
        if against > with + WRONG_WAY && against > p.air && !lenient {
            note(&|t| t.wrong_way += 1);
            return None;
        }
        if most > p.wide(p.limit) {
            note(&|t| t.over_limit = true);
        }
        Some(Step {
            at: next,
            heading: dir,
            turn: t,
            engagement: total,
            load: wide,
            most,
            engaged: e,
        })
    };
    // Each heading tried, timed.
    let mut eval = |t: f64| -> Option<Step> {
        let began = std::time::Instant::now();
        let step = try_heading(t);
        let mut clock = w.tries.get();
        clock.since(began);
        w.tries.set(clock);
        step
    };
    let load = |s: &Option<Step>| s.as_ref().map_or(f64::INFINITY, |s| s.load);
    let most = |s: &Option<Step>| s.as_ref().map_or(f64::INFINITY, |s| s.most);
    // Each arc the steering held, carried over as the width a side cut that
    // arc deep takes: a plain side cut is steered as it was.
    let band = p.band();
    let (target, under, over) = band;
    let limit = p.wide(p.limit);
    let straight = eval(0.0);
    let g0 = load(&straight);
    if g0 >= under && g0 <= over {
        return straight;
    }
    // The bracket: `lo` under the target, `hi` over it.
    let (lo, hi) = if g0 < target {
        let most = eval(MAX_TURN);
        if load(&most) <= over {
            // Not enough even turned hard in: take what there is.
            note(&|t| t.turned_most = most.is_some());
            return most;
        }
        ((0.0, straight), (MAX_TURN, most))
    } else {
        let away = eval(-MAX_TURN);
        let ga = load(&away);
        if ga >= under {
            // Too much even turned hard away: further, back the way it came if
            // need be, to anything the tool can take.
            if most(&away) <= limit || (lenient && ga.is_finite()) {
                note(&|t| t.over_target = ga > over);
                return away;
            }
            for t in HARDER_AWAY {
                let s = eval(t);
                let g = load(&s);
                if g < under {
                    note(&|t| t.harder_away = true);
                    return bisect((t, s), (-MAX_TURN, away), &mut eval, band, seen);
                }
                if most(&s) <= limit || (lenient && g.is_finite()) {
                    note(&|t| {
                        t.harder_away = true;
                        t.over_target = g > over;
                    });
                    return s;
                }
            }
            return None;
        }
        ((-MAX_TURN, away), (0.0, straight))
    };
    lo.1.as_ref()?;
    bisect(lo, hi, &mut eval, band, seen)
}

/// Refine between `lo`, under the target, and `hi`, over it (or not a way at
/// all), to a step whose engagement is within reach of the target: the last one
/// found under it if none is, said in `seen`.
fn bisect(
    lo: (f64, Option<Step>),
    hi: (f64, Option<Step>),
    eval: &mut impl FnMut(f64) -> Option<Step>,
    (target, under, over): (f64, f64, f64),
    seen: &std::cell::Cell<Tried>,
) -> Option<Step> {
    let load = |s: &Option<Step>| s.as_ref().map_or(f64::INFINITY, |s| s.load);
    let (mut lo, mut hi) = (lo, hi);
    for _ in 0..SEARCH_ITERATIONS {
        let (gl, gh) = (load(&lo.1), load(&hi.1));
        // Regula falsi where both ends are ways, kept off the ends; halving
        // where one is not.
        let f = if gh.is_finite() && gh > gl {
            ((target - gl) / (gh - gl)).clamp(KEPT_WITHIN.0, KEPT_WITHIN.1)
        } else {
            0.5
        };
        let t = lo.0 + (hi.0 - lo.0) * f;
        let s = eval(t);
        let g = load(&s);
        if g >= under && g <= over {
            return s;
        }
        if g < target {
            lo = (t, s);
        } else {
            hi = (t, s);
        }
    }
    let mut t = seen.get();
    t.spent = lo.1.is_some();
    seen.set(t);
    lo.1
}
