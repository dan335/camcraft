//! Contour finishing: passes round the part at levels a stepdown apart, each
//! where the tool touches the walls at its height: a waterline.
//!
//! # Where the passes run
//!
//! At each level the tool's tip may not be inside [`LevelReach::forbidden`]: the
//! part's shadow above the level, grown by the tool, band by band. Its boundary
//! is where the tool at that height meets the part, so the passes are its rings,
//! kept to the area. The region is conservative, a little larger than the true
//! one, so each point of a ring is then pulled in towards the part, by exact
//! drop-cutter queries, to within a small fraction of the tolerance of where the
//! tool first touches. It is never pulled past: every point is one where the
//! tool's tip at that height is clear. Between each two, the chord's middle is
//! pulled onto the part too, and kept where the chord would stray more than a
//! quarter of the tolerance into the part or off it. So the region need only
//! find the walls: it may be drawn far coarser than the tolerance.
//!
//! Every point of a pass is at its level: the part is followed by going round,
//! not over it, so a pass never runs down a wall and needs no breaking there.
//!
//! # Levels
//!
//! From the top down a stepdown apart, the last at the bottom, and one at each
//! flat face's height, so a pass runs round the foot of every wall that stands on
//! one.
//!
//! # Slopes
//!
//! Where the part is shallow, levels a stepdown apart are far apart along it. The
//! slope range keeps the passes to where the surface is at least so steep,
//! for a scallop or parallel pass to finish the rest.
//!
//! # Between levels
//!
//! Where a level's last ring is closed, and the next level down's starts beside
//! where it ended, the tool goes down to it along the wall rather than off and
//! down: along the lower ring, from the height it left, at no more than the ramp
//! angle, then once round that ring from where the ramp reaches it. That is
//! the default, a smooth transition, with no sudden drop in Z. A lower ring is
//! clear of the part
//! at every height above it, as the part's shadow only grows going down, so the
//! ramp cannot reach the part.
//!
//! # Order and direction
//!
//! Each ring has the part on its left. Climbing with a clockwise spindle has the
//! part on the tool's right, so a ring is cut against the way it runs. By depth,
//! each level is cut before the next down; by area, each piece of the part's
//! footprint is cut all the way down before the next. Within a level the nearest
//! pass is cut next, each started nearest where the tool is.

use camcraft_geom::contour::{Region, polyline_length};
use camcraft_geom::mesh::distance_to_segment;
use glam::DVec2;
use rayon::prelude::*;

use crate::control::{Watch, share};
use crate::cutter::keep_out::KeepOut;
use crate::cutter::surfaces::Seat;
use crate::cutter::tool::ToolProfile;
use crate::job::{ContourOrder, CutDirection};
use crate::path::toolpath::{Facts, Hand, Lay, Toolpath};
use crate::strategy::emit::{Emit, Run, start_distance};
use crate::strategy::levels::{slabs, sort_levels};
use crate::strategy::nesting::nearest;
use crate::strategy::reach::LevelReach;
use crate::strategy::slope::{self, SlopeCounts};
use crate::strategy::{StrategyError, check, with_edge};
use camcraft_geom::contour::simplify;

/// How many times a chord is halved at most, to put it on the part.
const MAX_SPLITS: u32 = 16;

/// The most levels: far past any real part.
const MAX_LEVELS: usize = 100_000;

/// How far a point is pulled onto the part each time it is refined: the most
/// it is left short by is this fraction of the tolerance.
pub(crate) const PULL_TO: f64 = 0.02;

/// How to lay out the passes.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterlineParams {
    /// Distance between levels, in millimetres.
    pub stepdown: f64,
    /// Where the levels start: the first is a stepdown below it.
    pub top: f64,
    /// Lowest level.
    pub bottom: f64,
    /// Heights of flat faces, a level at each.
    pub flats: Vec<f64>,
    /// Chordal tolerance, in millimetres.
    pub tolerance: f64,
    /// Cutting feed, in mm/min.
    pub feed: f64,
    /// Which way each pass cuts.
    pub direction: CutDirection,
    /// Whether climbing puts the part on the tool's right, as it does with a
    /// clockwise spindle.
    pub climb_right: bool,
    /// Which order the levels are cut in.
    pub order: ContourOrder,
    /// Where the surface is at least this steep, in radians from level.
    pub slope_from: f64,
    /// And at most this steep.
    pub slope_to: f64,
    /// How steeply, in radians from level, the tool ramps down along the wall
    /// from a level's last ring onto the next: `None` leaves it to the linker.
    pub ramp: Option<f64>,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for WaterlineParams {
    fn default() -> Self {
        Self {
            stepdown: 1.0,
            top: 0.0,
            bottom: 0.0,
            flats: Vec::new(),
            tolerance: 0.01,
            feed: 1000.0,
            direction: CutDirection::Climb,
            climb_right: true,
            order: ContourOrder::ByDepth,
            slope_from: 0.0,
            slope_to: std::f64::consts::FRAC_PI_2,
            ramp: None,
            watch: Watch::default(),
        }
    }
}

/// What happened while laying out the passes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WaterlineReport {
    /// Passes cut.
    pub passes: u64,
    /// Levels.
    pub levels: u64,
    /// Rings the part has at them, within the area.
    pub rings: u64,
    /// Points pulled onto the part.
    pub pulled: u64,
    /// Points that could not be, where the part was not where the region said;
    /// left where the region put them, clear of it.
    pub unpulled: u64,
    /// Stretches left out for being outside the slope range asked for.
    pub outside_slope: u64,
    /// Stretches too short to be worth cutting.
    pub fragments: u64,
}

/// Contour passes over `area`, where the tool's centre may go.
///
/// The path holds [`crate::path::toolpath::MoveRole::Cut`] passes separated by
/// [`crate::path::toolpath::MoveRole::Link`] moves, in the order they are cut. The
/// linker resolves them.
pub fn waterline(
    reach: &mut LevelReach<'_>,
    seat: &Seat<'_>,
    area: &Region,
    params: &WaterlineParams,
) -> Result<(Toolpath, WaterlineReport), StrategyError> {
    check("stepdown", params.stepdown)?;
    check("tolerance", params.tolerance)?;
    check("feed", params.feed)?;
    if let Some(angle) = params.ramp
        && !(angle > 0.0 && angle < std::f64::consts::FRAC_PI_2)
    {
        return Err(StrategyError::BadParameter {
            name: "ramp",
            value: angle,
        });
    }
    slope::check_range(params.slope_from, params.slope_to)?;
    if !(params.top.is_finite() && params.bottom.is_finite()) {
        return Err(StrategyError::BadParameter {
            name: "top",
            value: params.top,
        });
    }
    let mut report = WaterlineReport::default();
    let Found {
        levels,
        passes: worked,
    } = passes_at_levels(reach, seat, area, params)?;
    report.levels = levels.len() as u64;

    // Each level's passes, each with the piece of the footprint it is in.
    let mut by_level: Vec<Vec<(usize, Run)>> = Vec::with_capacity(worked.len());
    for level in worked {
        report.rings += level.rings;
        report.pulled += level.pulled;
        report.unpulled += level.unpulled;
        report.outside_slope += level.slopes.outside_slope + level.slopes.too_steep;
        report.fragments += level.fragments;
        by_level.push(level.runs);
    }

    let mut emit = Emit::new(params.feed);
    // Onto a ring that starts within half the tool of where the last ended.
    emit.ramp = params
        .ramp
        .map(|angle| (angle, 0.5 * seat.tool().max_radius()));
    let both_ways = params.direction == CutDirection::BothWays;
    let runs = |passes: Vec<(usize, Run)>| passes.into_iter().map(|(_, run)| run).collect();
    // Each ring round the part at its level. Every ring has the part on its
    // left as laid, and is turned to cut against that where asked, so the part
    // it cuts is on its right; both ways, an open one is taken from its nearer
    // end, and which side its part is on is not told.
    let hand = (!both_ways).then_some(if cut_against(params) {
        Hand::Right
    } else {
        Hand::Left
    });
    let at = |z: f64| Facts {
        lay: Some(Lay::AtLevel(z)),
        hand,
        ..Facts::none()
    };
    match params.order {
        ContourOrder::ByDepth => {
            for (passes, &z) in by_level.into_iter().zip(&levels) {
                emit.told = at(z);
                emit.nearest_first(runs(passes), both_ways)?;
            }
        }
        ContourOrder::ByArea => {
            while let Some(island) = nearest_island(&by_level, emit.at, both_ways) {
                for (passes, &z) in by_level.iter_mut().zip(&levels) {
                    let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(passes)
                        .into_iter()
                        .partition(|p| p.0 == island);
                    *passes = rest;
                    emit.told = at(z);
                    emit.nearest_first(runs(mine), both_ways)?;
                }
            }
        }
    }
    report.passes = emit.passes;
    Ok((emit.path, report))
}

/// Whether a ring, which has the part on its left as laid, is turned to cut
/// the other way, so the part is on its right: climbing where climbing puts
/// the part on the right, or conventional where it does not.
fn cut_against(params: &WaterlineParams) -> bool {
    params.climb_right != (params.direction == CutDirection::Conventional)
}

/// The levels a waterline has, from the top down, and each one's passes.
pub(crate) struct Found {
    /// The levels.
    pub(crate) levels: Vec<f64>,
    /// Each level's passes, and what was found on the way.
    pub(crate) passes: Vec<Level>,
}

/// The levels `params` asks for, and the passes round the part at each: each
/// ring of where the tool may not be, kept to `area`, pulled onto the part,
/// kept to the slope range and turned to cut the way asked. What contour
/// finishing cuts, and what ramp finishing ramps down.
pub(crate) fn passes_at_levels(
    reach: &mut LevelReach<'_>,
    seat: &Seat<'_>,
    area: &Region,
    params: &WaterlineParams,
) -> Result<Found, StrategyError> {
    let levels = levels(params);
    if levels.is_empty() || area.is_empty() {
        return Ok(Found {
            levels,
            passes: Vec::new(),
        });
    }

    // Where the tool may not be at each, all at once: the shadows are built
    // once, from the top down.
    let forbidden = reach.forbidden_all(&levels)?;
    // The pieces of the footprint at the lowest level, which every ring above
    // lies in, to cut by area.
    let footprint = match params.order {
        ContourOrder::ByArea => forbidden.last().map(Region::pieces).unwrap_or_default(),
        ContourOrder::ByDepth => Vec::new(),
    };

    let pitch = (seat.tool().max_radius() / 2.0).max(params.tolerance);
    // The region overstates by its bands and the arcs it is drawn to: twice
    // both, and at least a tolerance, is well past them.
    let reach_by = params.tolerance.max(2.0 * reach.overstates());
    // A wall is what contour finishing is for: nothing is too steep.
    let range = (params.slope_from, params.slope_to, params.slope_to);
    let thin = 0.25 * params.tolerance;
    let cut_against = cut_against(params);
    // A region's ring lies up to `reach_by` off where it is pulled to, so it is
    // kept to the area grown that far before it is pulled, and to the area,
    // its edge counted in, after: a ring that belongs on the edge, as one round
    // a wall where the tool stops touching the part does, is not lost for being
    // found just past it.
    let near = area.offset(reach_by + params.tolerance, params.tolerance);
    let within = with_edge(area, params.tolerance);
    // Where the setup's fixtures keep the tool out at each level: no wall to
    // follow, only stretches of the part's walls to leave out, each pass
    // ending where its tool's edge meets a clearance.
    let fixtures = reach.fixtures_all(&levels)?;

    // Each level's passes, in parallel.
    let share = share(1, levels.len());
    let worked: Vec<Result<Level, StrategyError>> = levels
        .par_iter()
        .zip(&forbidden)
        .enumerate()
        .map(|(i, (&z, region))| {
            params.watch.check()?;
            let kept_out;
            let within = match fixtures.as_ref().and_then(|f| f.get(i)) {
                Some(kept) if !kept.is_empty() => {
                    kept_out = crate::strategy::reach::outside(&within, kept)?;
                    &kept_out
                }
                _ => &within,
            };
            let mut level = Level::default();
            for ring in region.rings() {
                let island = island_of(ring.points(), &footprint);
                let mut stretches = Vec::new();
                for (points, closed) in near.clip_lines(&[(ring.points().to_vec(), true)])? {
                    // Thinned first: the region's rings carry every facet of
                    // the part's shadow, and each point costs a dozen drops.
                    // Pulling puts back what the part needs between.
                    let points = simplify(&points, closed, thin);
                    let pulled = pull(seat, (&points, closed), z, reach_by, params.tolerance);
                    level.pulled += pulled.pulled;
                    level.unpulled += pulled.unpulled;
                    let points = simplify(&pulled.points, closed, thin);
                    stretches.extend(within.clip_lines(&[(points, closed)])?);
                }
                if !stretches.is_empty() {
                    level.rings += 1;
                }
                for (points, closed) in stretches {
                    let kept = slope::keep(seat, (points, closed), pitch, range, &mut level.slopes);
                    for (mut points, closed) in kept {
                        let length = polyline_length(&points)
                            + if closed {
                                points
                                    .first()
                                    .zip(points.last())
                                    .map_or(0.0, |(a, b)| a.distance(*b))
                            } else {
                                0.0
                            };
                        if length < 2.0 * pitch {
                            level.fragments += 1;
                            continue;
                        }
                        if cut_against {
                            points.reverse();
                        }
                        level.runs.push((
                            island,
                            Run {
                                points: points.iter().map(|p| p.extend(z)).collect(),
                                closed,
                            },
                        ));
                    }
                }
            }
            if params.watch.showing() {
                params
                    .watch
                    .show(level.runs.iter().map(|(_, run)| run.shown()));
            }
            params.watch.add(share);
            Ok(level)
        })
        .collect();
    let passes = worked.into_iter().collect::<Result<Vec<_>, _>>()?;
    Ok(Found { levels, passes })
}

/// The piece of the footprint whose highest pass starts nearest `at`, an open
/// one only from its first point unless `both_ways`: `None` once every pass is
/// cut.
fn nearest_island(
    by_level: &[Vec<(usize, Run)>],
    at: Option<DVec2>,
    both_ways: bool,
) -> Option<usize> {
    let top = by_level.iter().find(|passes| !passes.is_empty())?;
    let first = nearest(top, |(_, run)| {
        at.map_or(0.0, |a| start_distance(run, a, both_ways))
    });
    top.get(first).map(|p| p.0)
}

/// The levels, from the top down: a stepdown apart, the last at the bottom, and
/// one at each flat face between.
pub(crate) fn levels(params: &WaterlineParams) -> Vec<f64> {
    if params.top < params.bottom {
        return Vec::new();
    }
    let mut out: Vec<f64> = slabs(params.top, params.bottom, params.stepdown, &params.flats)
        .into_iter()
        .flat_map(|(z, flats)| std::iter::once(z).chain(flats))
        .collect();
    sort_levels(&mut out, true);
    out.truncate(MAX_LEVELS);
    out
}

/// One level's passes, each with the piece of the footprint it is in; and what
/// was found on the way.
#[derive(Default)]
pub(crate) struct Level {
    /// The passes, each with the piece of the footprint it is in, or one past
    /// the last where the levels are not cut by area.
    pub(crate) runs: Vec<(usize, Run)>,
    /// Rings the part has at it, within the area.
    pub(crate) rings: u64,
    /// Points pulled onto the part.
    pub(crate) pulled: u64,
    /// Points that could not be.
    pub(crate) unpulled: u64,
    /// Stretches left out for their slope.
    pub(crate) slopes: SlopeCounts,
    /// Stretches too short to cut.
    pub(crate) fragments: u64,
}

/// Which of `footprint` the ring `points` lies in, by a point just to its left,
/// in the part: its index, or one past the last if none.
fn island_of(points: &[DVec2], footprint: &[Region]) -> usize {
    let probe = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .find(|(a, b)| a.distance(**b) > 1e-6)
        .map(|(a, b)| a.midpoint(*b) + (*b - *a).normalize().perp() * 1e-4);
    probe
        .and_then(|p| footprint.iter().position(|piece| piece.contains(p)))
        .unwrap_or(footprint.len())
}

/// A ring's points, each pulled onto the part at level `z`.
struct Pulled {
    points: Vec<DVec2>,
    pulled: u64,
    unpulled: u64,
}

/// Moves points onto the part at level `z`: towards it until the tool's tip is
/// within [`PULL_TO`] of the tolerance of first touching it, looking no further
/// than `reach_by`; and never past.
pub(crate) struct Puller<'a, 'm> {
    pub(crate) seat: &'a Seat<'m>,
    /// The level: where the tool's tip is.
    pub(crate) z: f64,
    /// How far it looks for the part either way.
    pub(crate) reach_by: f64,
    pub(crate) tolerance: f64,
    pub(crate) scratch: Vec<u32>,
}

impl Puller<'_, '_> {
    /// Whether the tool's tip at the level over `p` is in the part.
    pub(crate) fn touches(&mut self, p: DVec2) -> bool {
        self.seat
            .drop_at_in(p.x, p.y, &mut self.scratch)
            .is_some_and(|h| h > self.z)
    }

    /// `p` moved along `inward`, towards the part, onto it: `None` if it is not
    /// within reach either way.
    pub(crate) fn onto(&mut self, p: DVec2, inward: DVec2) -> Option<DVec2> {
        // Between a point clear of the part and one in it: in from `p`, or,
        // where it is already in it, out.
        let (mut clear, mut into) = if self.touches(p) {
            if self.touches(p - inward * self.reach_by) {
                return None;
            }
            (-self.reach_by, 0.0)
        } else {
            if !self.touches(p + inward * self.reach_by) {
                return None;
            }
            (0.0, self.reach_by)
        };
        let close = PULL_TO * self.tolerance;
        while into - clear > close {
            let mid = 0.5 * (clear + into);
            if self.touches(p + inward * mid) {
                into = mid;
            } else {
                clear = mid;
            }
        }
        Some(p + inward * clear)
    }

    /// Points on the part between `a` and `b`, both on it, so that no chord
    /// between them strays more than a quarter of the tolerance into the part
    /// or off it: each chord's middle pulled onto the part, and kept where it is
    /// further, the halves then looked at the same way.
    fn between(
        &mut self,
        a: DVec2,
        b: DVec2,
        depth: u32,
        (keep, out): (&KeepOut<'_>, &mut Vec<DVec2>),
    ) {
        let Some(inward) = (b - a).try_normalize().map(DVec2::perp) else {
            return;
        };
        if depth > MAX_SPLITS || a.distance(b) < 4.0 * PULL_TO * self.tolerance {
            return;
        }
        // A chord into a convex wall has its middle's point on the part outside
        // it, as one off a concave wall inside: either way it is how far off
        // the chord strays.
        let Some(on) = self.onto(a.midpoint(b), inward) else {
            return;
        };
        // Near the chord at its middle, the chord may still go into the part
        // elsewhere: what is not shown to keep out of it is split there too.
        let (za, zb) = (a.extend(self.z), b.extend(self.z));
        if distance_to_segment(on, a, b) > 0.25 * self.tolerance
            || !keep.clear_between(za, zb, None)
        {
            self.between(a, on, depth + 1, (keep, out));
            out.push(on);
            self.between(on, b, depth + 1, (keep, out));
        }
    }
}

/// The stretch of a ring `points`, closed if `closed`, the part on its left,
/// each point pulled onto the part, and points added between where a chord
/// would stray into the part or off it: the points, and the chords, each in
/// parallel and in their order.
///
/// The region the ring comes from need only be near the part, and never inside
/// what the tool may reach: every point of the pass is placed by the part
/// itself.
fn pull(
    seat: &Seat<'_>,
    (points, closed): (&[DVec2], bool),
    z: f64,
    reach_by: f64,
    tolerance: f64,
) -> Pulled {
    let n = points.len();
    let keep = KeepOut::new(seat, tolerance);
    let puller = || Puller {
        seat,
        z,
        reach_by,
        tolerance,
        scratch: Vec::new(),
    };
    // Each point on the part, or where it was if it could not be put there.
    let placed: Vec<(DVec2, bool)> = (0..n)
        .into_par_iter()
        .map_init(puller, |on, i| {
            let Some(&p) = points.get(i) else {
                return (DVec2::ZERO, false);
            };
            // Towards the part: the left of the ring, across the neighbours
            // either side far enough off to give it a direction, as the
            // clipper's points can be a tick apart. An open stretch's ends lean
            // on one side.
            let apart = 0.5 * tolerance;
            let neighbour = |forward: bool| {
                let mut j = i;
                for _ in 1..n {
                    j = match (closed, forward) {
                        (true, true) => (j + 1) % n,
                        (true, false) => (j + n - 1) % n,
                        (false, true) => (j + 1).min(n - 1),
                        (false, false) => j.saturating_sub(1),
                    };
                    match points.get(j) {
                        Some(&q) if q.distance(p) > apart => return q,
                        _ if !closed && (j == 0 || j == n - 1) => break,
                        _ => {}
                    }
                }
                points.get(j).copied().unwrap_or(p)
            };
            let (prev, next) = (neighbour(false), neighbour(true));
            (next - prev)
                .try_normalize()
                .map(DVec2::perp)
                .and_then(|inward| on.onto(p, inward))
                .map_or((p, false), |q| (q, true))
        })
        .collect();
    let pulled = placed.iter().filter(|p| p.1).count() as u64;
    // Between each two on the part.
    let ends = if closed { n } else { n.saturating_sub(1) };
    let between: Vec<Vec<DVec2>> = (0..ends)
        .into_par_iter()
        .map_init(puller, |on, i| {
            let mut added = Vec::new();
            if let (Some(&(a, true)), Some(&(b, true))) = (placed.get(i), placed.get((i + 1) % n)) {
                on.between(a, b, 0, (&keep, &mut added));
            }
            added
        })
        .collect();
    let mut out = Vec::with_capacity(n + between.iter().map(Vec::len).sum::<usize>());
    for (i, added) in between.into_iter().enumerate() {
        if let Some(&(a, _)) = placed.get(i) {
            out.push(a);
        }
        out.extend(added);
    }
    if !closed && let Some(&(last, _)) = placed.last() {
        out.push(last);
    }
    Pulled {
        points: out,
        pulled,
        unpulled: n as u64 - pulled,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
