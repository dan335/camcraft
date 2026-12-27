//! A line of the field laid on the part: dropped onto it where the ground is
//! gentle, and found round a wall at a height where it is steep.
//!
//! A point found by dropping the tool at a place seen from above is ill
//! placed on a wall: a hundredth of a millimetre sideways is tenths in
//! height, and on an upright wall the drop goes from its top to its foot at
//! once, so passes laid that way bunch and wobble there. The surface the
//! field is measured on knows the height of every vertex, each a place the
//! tool's tip can be, so where a line crosses an edge of it its height is as
//! well known as its place along the edge: the field's own
//! interpolation gives both, and the line's point carries them, with the
//! edge and the triangle the line runs through from it, so neither is found
//! again from where the point is seen from above. On steep ground the height
//! is taken as given, and the place found across the slope where the tool,
//! dropped, rests at that height: a step found across the slope where the
//! drop goes from above that height to below it, and within it where a level
//! move at that height first goes into the part, exactly
//! ([`Sweep::first_entry`]). On an upright wall that is the wall, the tool
//! beside it at that height, touching it. Between two such points a
//! line is refined as a curve round the wall, its height between theirs, not
//! by dropping at the middle.

use camcraft_geom::isoline::Mark;
use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::trigrid::TriSurface;
use camcraft_toolpath::cutter::keep_out::{KeepOut, Sweep};
use camcraft_toolpath::cutter::placed::Placed;
use camcraft_toolpath::cutter::surfaces::Seat;
use glam::{DVec2, DVec3};

use crate::strategy::emit::Run;
use crate::strategy::lay::{LayParams, LayReport, Line, runs_of};

use super::Ground;

/// The most halvings a search along a line makes, for a point round a wall:
/// far past any tolerance.
const MAX_HALVINGS: u32 = 48;

/// Steeper than this, as a rise over a run, a point is found at its height
/// round the wall, not dropped: 45°, where a millimetre sideways is more than
/// a millimetre up.
const STEEP: f64 = 1.0;

/// How many steps either way across the slope a point's height is looked for
/// in, before the search gives up and drops it where it is.
const SEARCH: u32 = 6;

/// Whether triangle `t` of `mesh` is steep, steeper than [`STEEP`], and its
/// way down by its own plane where it has one; `None` where it is gentle, or
/// no triangle. The surface the tool rides never overhangs, so a triangle
/// that faces down stands upright to a rounding and falls the way it faces,
/// and one with no plane has no way down: both are steep, never gentle.
pub(crate) fn steep_at(mesh: &impl TriSurface, t: u32) -> Option<Option<DVec2>> {
    let [a, b, c] = mesh.triangle(t)?.map(|n| mesh.point(n));
    match mesh.fall(t) {
        Some((way, steep)) => (steep > STEEP).then_some(Some(way)),
        None => Some((b? - a?).cross(c? - a?).truncate().try_normalize()),
    }
}

/// A point of a line of the field: where it is, at the surface's height there,
/// whether the ground under it is steep, and there the way down, seen from
/// above, where a triangle beside it has one.
#[derive(Debug, Clone, Copy)]
struct Guide {
    at: DVec3,
    steep: bool,
    fall: Option<DVec2>,
}

/// The tool's tip on the part along `points`, a line of the field over
/// `ground`'s mesh, closed back to its first if `closed`: thinned to
/// `thin` of the line through its neighbours, then sampled and refined to the
/// tolerance as a parallel pass is, and broken where one is. On ground
/// steeper than [`STEEP`] each point is found at the surface's height there,
/// round the wall across the slope ([`beside`]).
pub(crate) fn sweep(
    seat: &Seat<'_>,
    ground: &Ground,
    (points, closed): (&[Mark], bool),
    thin: f64,
    params: &LayParams,
    report: &mut LayReport,
) -> Vec<Run> {
    let mut scratch = Vec::new();
    let entry = Sweep::new(seat);
    let places: Vec<DVec3> = points.iter().map(|p| p.at).collect();
    let mesh = &ground.mesh;
    let down = |t: u32| steep_at(mesh, t);
    // The mean of two ways down, either where only one is known.
    let mean = |c: Option<DVec2>, l: Option<DVec2>| match (c, l) {
        (Some(c), Some(l)) => Some((c + l).try_normalize().unwrap_or(l)),
        (c, l) => c.or(l),
    };
    // A point on an edge has a triangle either side, the one the line comes
    // to it through and the one it leaves it through. It is on steep ground
    // where either is steep: there the ground under it turns steep, and
    // placing it round the wall at its height is the better conditioned;
    // dropped at its place, it would land at the top or the foot of the turn
    // as the place falls. Its way down is the mean of the steep ones'.
    let n = points.len();
    let guides: Vec<Guide> = thinned(&places, closed, thin)
        .into_iter()
        .filter_map(|i| {
            let at = *places.get(i)?;
            // The point before `i`, whose triangle the line comes to `i`
            // through; to the first of an open line, none.
            let before = match i {
                0 if closed => n.checked_sub(1),
                0 => None,
                _ => Some(i - 1),
            };
            let on = at.z.is_finite();
            let leaving = points.get(i).filter(|_| on).and_then(|m| down(m.onward));
            let coming = before
                .and_then(|j| points.get(j))
                .filter(|_| on)
                .and_then(|m| down(m.onward));
            let steep = coming.is_some() || leaving.is_some();
            let fall = mean(coming.flatten(), leaving.flatten());
            Some(Guide { at, steep, fall })
        })
        .collect();
    // Far enough across the slope to reach past the cell the line crosses.
    let reach = 1.5 * ground.mesh.spacing();
    // What every span is asked: whether the tool along it keeps out of the
    // part, as the check of the program asks it.
    let keep = KeepOut::new(seat, params.tolerance);
    let mut samples: Vec<Option<Placed>> = Vec::new();
    let ends = guides.iter().zip(
        guides
            .iter()
            .skip(1)
            .chain(guides.first().filter(|_| closed)),
    );
    for (a, b) in ends {
        // Round a wall where both ends are on steep ground, along its length
        // as it rises and falls; dropped along the line seen from above
        // otherwise, as every point is where the ground is gentle.
        let round = if a.steep && b.steep {
            mean(a.fall, b.fall)
        } else {
            None
        };
        let length = match round {
            Some(_) => a.at.distance(b.at),
            None => a.at.truncate().distance(b.at.truncate()),
        };
        if length < 1e-12 {
            continue;
        }
        let start = samples.last().copied();
        let tolerance = params.tolerance;
        let mut line = Line {
            probe: |u: f64| {
                let q = a.at.lerp(b.at, u / length);
                let p = q.truncate();
                match round {
                    Some(fall) => beside(
                        (seat, &entry),
                        (p, q.z),
                        fall,
                        (reach, tolerance),
                        &mut scratch,
                    ),
                    None => seat.place_in(p.x, p.y, &mut scratch),
                }
            },
            params,
            out: &mut samples,
            report,
            keep: Some(&keep),
        };
        match start {
            Some(first) => line.sweep_on(first, 0.0, length),
            None => line.sweep(0.0, length),
        }
    }
    runs_of(samples, closed, params.max_cut_step, report)
}

/// Where the tool rests at height `z`, looked for from `p` along `fall`, the
/// way down, as far as `reach` either way: the place, nearest `p`, where
/// dropped it comes to rest at or above `z` and a step further down below
/// it, and between the two where a level move at `z` from the lower towards
/// the higher first goes into the part ([`Sweep::first_entry`]): exactly, the
/// tool there clear and a hair on in, beside an upright wall or on a slope.
/// The tip there at `z`, so never below where the tool rests. Where the move
/// finds nothing past the hair, the drop at the step's ends within it of
/// `z`, the two are closed in on by halving until the drop is within a
/// hundredth of `tolerance` of `z` or they are a thousandth of it apart.
/// Where nothing across the slope is found, as where the ground turns, the
/// tool is dropped at `p`.
fn beside(
    (seat, sweep): (&Seat<'_>, &Sweep<'_>),
    (p, z): (DVec2, f64),
    fall: DVec2,
    (reach, tolerance): (f64, f64),
    scratch: &mut Vec<u32>,
) -> Option<Placed> {
    // How far above `z` the tool rests at `u` along the way down; as far below
    // as can be where nothing is under it, as past a part's edge.
    let mut above = |u: f64| {
        let q = p + fall * u;
        seat.drop_at_in(q.x, q.y, scratch)
            .map_or(f64::NEG_INFINITY, |h| h - z)
    };
    let step = reach / f64::from(SEARCH);
    let at = |k: i64| f64::from(i32::try_from(k).unwrap_or(0)) * step;
    let mut known: Vec<(i64, f64)> = Vec::new();
    let mut ask = |k: i64, above: &mut dyn FnMut(f64) -> f64| {
        if let Some(&(_, v)) = known.iter().find(|(j, _)| *j == k) {
            return v;
        }
        let v = above(at(k));
        known.push((k, v));
        v
    };
    // Outward from `p`, either way, the first step that goes from at or
    // above `z` to below it.
    let mut bracket = None;
    'out: for k in 0..i64::from(SEARCH) {
        for (lo, hi) in [(k, k + 1), (-k - 1, -k)] {
            let (fl, fh) = (ask(lo, &mut above), ask(hi, &mut above));
            if fl >= 0.0 && fh < 0.0 {
                bracket = Some((at(lo), at(hi), fh));
                break 'out;
            }
        }
    }
    let Some((mut lo, mut hi, mut below)) = bracket else {
        return seat.place_in(p.x, p.y, scratch);
    };
    if let Some(placed) = sweep
        .first_entry((p + fall * hi).extend(z), (p + fall * lo).extend(z))
        .placed()
    {
        return Some(placed);
    }
    for _ in 0..MAX_HALVINGS {
        if -below <= 0.01 * tolerance || hi - lo <= 1e-3 * tolerance {
            break;
        }
        let mid = 0.5 * (lo + hi);
        let v = above(mid);
        if v >= 0.0 {
            lo = mid;
        } else {
            (hi, below) = (mid, v);
        }
    }
    // The lower end, where the tool rests below `z`: over the drop there.
    let q = p + fall * hi;
    seat.place_over(q.x, q.y, z, scratch)
}

/// Which of `points` are kept, thinned: each dropped that is within `within`
/// of the line through the points kept either side, in space where both have
/// a height and seen from above where one has none. Douglas and Peucker's: a
/// closed line is first split at the point furthest from its start.
fn thinned(points: &[DVec3], closed: bool, within: f64) -> Vec<usize> {
    let mut line = points.to_vec();
    if closed && let Some(&first) = points.first() {
        line.push(first);
    }
    let n = line.len();
    if n < 3 {
        return (0..points.len()).collect();
    }
    let off = |p: DVec3, a: DVec3, b: DVec3| {
        if p.z.is_finite() && a.z.is_finite() && b.z.is_finite() {
            p.distance(closest_point_on_segment(p, a, b))
        } else {
            // Seen from above; a point with no height is always kept.
            let flat = |q: DVec3| q.truncate().extend(0.0);
            if p.z.is_finite() {
                flat(p).distance(closest_point_on_segment(flat(p), flat(a), flat(b)))
            } else {
                f64::INFINITY
            }
        }
    };
    let mut keep = vec![false; n];
    if let Some(k) = keep.first_mut() {
        *k = true;
    }
    if let Some(k) = keep.last_mut() {
        *k = true;
    }
    let mut spans = vec![(0usize, n - 1)];
    if closed && let Some(&start) = line.first() {
        let far = line
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.distance(start).total_cmp(&b.1.distance(start)))
            .map_or(0, |(i, _)| i);
        if far > 0 && far < n - 1 {
            if let Some(k) = keep.get_mut(far) {
                *k = true;
            }
            spans = vec![(0, far), (far, n - 1)];
        }
    }
    while let Some((a, b)) = spans.pop() {
        let (Some(&pa), Some(&pb)) = (line.get(a), line.get(b)) else {
            continue;
        };
        let mut worst = (0usize, 0.0f64);
        for i in a + 1..b {
            let Some(&p) = line.get(i) else { continue };
            let d = off(p, pa, pb);
            if d > worst.1 {
                worst = (i, d);
            }
        }
        if worst.1 > within {
            if let Some(k) = keep.get_mut(worst.0) {
                *k = true;
            }
            spans.push((a, worst.0));
            spans.push((worst.0, b));
        }
    }
    if closed {
        keep.pop();
    }
    keep.into_iter()
        .enumerate()
        .filter_map(|(i, k)| k.then_some(i))
        .collect()
}
