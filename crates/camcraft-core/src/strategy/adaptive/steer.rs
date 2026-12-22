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

/// Why a heading is no way to go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum No {
    /// It would leave where the tool may be.
    LeftRoom,
    /// It would cut mostly the wrong way.
    WrongWay,
}

/// The step from `at`, heading along `heading`, `length` long, turned toward or
/// away from the material on `side` until its engagement is as asked; `None`
/// where every way would overload the tool or leave where it may be, which
/// are not the same: a heading that leaves says nothing of the load to
/// either side of it. Each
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
    let chosen = choose_seen(w, at, heading, side, length, lenient, p, &seen);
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
    // Turned `t` toward the stock: the step, and its engagement, or why it
    // is no way to go on.
    let try_heading = |t: f64| -> Result<Step, No> {
        let dir = DVec2::from_angle(side.toward() * t).rotate(heading);
        let next = at + dir * length;
        if !w.allowed.contains_segment(at, next) {
            note(&|t| t.left_room = true);
            return Err(No::LeftRoom);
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
            return Err(No::WrongWay);
        }
        if most > p.wide(p.limit) {
            note(&|t| t.over_limit = true);
        }
        Ok(Step {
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
    let mut eval = |t: f64| -> Result<Step, No> {
        let began = std::time::Instant::now();
        let step = try_heading(t);
        let mut clock = w.tries.get();
        clock.since(began);
        w.tries.set(clock);
        step
    };
    // Each arc the steering held, carried over as the width a side cut that
    // arc deep takes: a plain side cut is steered as it was.
    let band = p.band();
    let (target, under, over) = band;
    let limit = p.wide(p.limit);
    let can_take = |s: &Step| s.most <= limit || lenient;
    let straight = match eval(0.0) {
        Err(No::LeftRoom) => {
            // Straight on leaves where the tool may be, which says nothing of
            // how much it would take: a way on may be to either side. Of the
            // best to each, the one whose load is nearest the target.
            let away = turned_away(None, &mut eval, band, &can_take, &note, seen);
            let toward = turned_toward(None, &mut eval, band, &can_take, &note, seen);
            let off = |s: &Step| (s.load - target).abs();
            return match (away, toward) {
                (Some(a), Some(b)) => Some(if off(&b) < off(&a) { b } else { a }),
                (a, b) => a.or(b),
            };
        }
        found => found.ok(),
    };
    let g0 = straight.as_ref().map_or(f64::INFINITY, |s| s.load);
    if g0 >= under && g0 <= over {
        return straight;
    }
    if g0 < target {
        turned_toward(straight, &mut eval, band, &can_take, &note, seen)
    } else {
        turned_away(straight, &mut eval, band, &can_take, &note, seen)
    }
}

/// The best of the headings turned toward the stock, up to the most a
/// step turns: `straight` the step straight on, under the target, or none
/// where that leaves where the tool may be.
fn turned_toward(
    straight: Option<Step>,
    eval: &mut impl FnMut(f64) -> Result<Step, No>,
    band: (f64, f64, f64),
    can_take: &impl Fn(&Step) -> bool,
    note: &impl Fn(&dyn Fn(&mut Tried)),
    seen: &std::cell::Cell<Tried>,
) -> Option<Step> {
    let over = band.2;
    let most = eval(MAX_TURN).ok();
    if most.as_ref().is_some_and(|s| s.load <= over) {
        // Not enough even turned hard in: take what there is.
        note(&|t| t.turned_most = true);
        return most;
    }
    if straight.is_some() {
        return bisect((0.0, straight), (MAX_TURN, most), eval, band, seen);
    }
    // Too much turned hard in, or no way to go on, and out of the room
    // straight on: a way on may be between.
    inward((MAX_TURN, most), 0.0, eval, band, seen).filter(|s| can_take(s))
}

/// The best of the headings turned away from the stock: `straight` the
/// step straight on, over the target, or none where that is no way to go on.
fn turned_away(
    straight: Option<Step>,
    eval: &mut impl FnMut(f64) -> Result<Step, No>,
    band: (f64, f64, f64),
    can_take: &impl Fn(&Step) -> bool,
    note: &impl Fn(&dyn Fn(&mut Tried)),
    seen: &std::cell::Cell<Tried>,
) -> Option<Step> {
    let (_, under, over) = band;
    let away = match eval(-MAX_TURN) {
        Ok(s) if s.load < under => {
            return bisect((-MAX_TURN, Some(s)), (0.0, straight), eval, band, seen);
        }
        // Too much even turned hard away: further, back the way it came if
        // need be, to anything the tool can take.
        Ok(s) if can_take(&s) => {
            note(&|t| t.over_target = s.load > over);
            return Some(s);
        }
        Ok(s) => Some(s),
        // The way there is less far round than that, if there is one.
        Err(No::LeftRoom) => {
            if let Some(s) = straight
                && let Some(found) = inward((0.0, Some(s)), -MAX_TURN, eval, band, seen)
                && can_take(&found)
            {
                note(&|t| t.over_target = found.load > over);
                return Some(found);
            }
            None
        }
        Err(No::WrongWay) => None,
    };
    for t in HARDER_AWAY {
        let Ok(s) = eval(t) else { continue };
        if s.load < under {
            note(&|t| t.harder_away = true);
            return bisect((t, Some(s)), (-MAX_TURN, away), eval, band, seen);
        }
        if can_take(&s) {
            note(&|t| {
                t.harder_away = true;
                t.over_target = s.load > over;
            });
            return Some(s);
        }
    }
    None
}

/// Between `hi`, a heading over the target, or none where it cuts mostly the
/// wrong way, and `out`, one that leaves where the tool may be: a step whose engagement is within
/// reach of the target where there is one, else the nearest to `out` found
/// that stays, which takes the least.
fn inward(
    hi: (f64, Option<Step>),
    out: f64,
    eval: &mut impl FnMut(f64) -> Result<Step, No>,
    band: (f64, f64, f64),
    seen: &std::cell::Cell<Tried>,
) -> Option<Step> {
    let (_, under, over) = band;
    let (mut hi, mut out) = (hi, out);
    for _ in 0..SEARCH_ITERATIONS {
        let t = 0.5 * (hi.0 + out);
        match eval(t) {
            // Cutting the wrong way is being turned too far in, until a way
            // is found.
            Err(No::WrongWay) if hi.1.is_none() => hi.0 = t,
            Err(_) => out = t,
            Ok(s) if s.load > over => hi = (t, Some(s)),
            Ok(s) if s.load >= under => return Some(s),
            Ok(s) => return bisect((t, Some(s)), hi, eval, band, seen),
        }
    }
    hi.1
}

/// Refine between `lo`, under the target, and `hi`, over it (or not a way at
/// all), to a step whose engagement is within reach of the target: the last one
/// found under it if none is, said in `seen`.
fn bisect(
    lo: (f64, Option<Step>),
    hi: (f64, Option<Step>),
    eval: &mut impl FnMut(f64) -> Result<Step, No>,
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
        let s = eval(t).ok();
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// What [`turned_toward`] finds where straight on, and any turn under
    /// `out`, leaves the room, a turn over `wrong` cuts mostly the wrong
    /// way, and one between takes `least` more by three a radian.
    fn found(out: f64, wrong: f64, least: f64, limit: f64) -> Option<Step> {
        let mut eval = |t: f64| {
            if t < out {
                return Err(No::LeftRoom);
            }
            if t > wrong {
                return Err(No::WrongWay);
            }
            let load = 3.0f64.mul_add(t - out, least);
            Ok(Step {
                at: DVec2::ZERO,
                heading: DVec2::X,
                turn: t,
                engagement: 1.0,
                load,
                most: load,
                engaged: Engaged::default(),
            })
        };
        let can_take = |s: &Step| s.most <= limit;
        let seen = std::cell::Cell::new(Tried::default());
        turned_toward(None, &mut eval, (1.2, 1.1, 1.3), &can_take, &|_| {}, &seen)
    }

    /// Where straight on leaves the room and the hardest turn toward the
    /// stock cuts mostly the wrong way, a way between them is found: at the
    /// load where one is, else the one that takes least, within the limit or
    /// not at all.
    #[test]
    fn a_way_on_is_looked_for_between_the_rooms_edge_and_the_wrong_way() {
        let at_the_load = found(0.2, 0.5, 0.9, 2.4).unwrap();
        assert!((1.1..=1.3).contains(&at_the_load.load), "{at_the_load:?}");
        let over_it = found(0.2, 0.5, 1.6, 2.4).unwrap();
        assert!(
            over_it.turn >= 0.2 && over_it.load < 1.61,
            "not the least: {over_it:?}"
        );
        assert!(found(0.2, 0.5, 2.5, 2.4).is_none(), "over the limit");
    }
}
