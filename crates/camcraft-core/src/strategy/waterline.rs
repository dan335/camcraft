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
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use crate::control::{Watch, share};
use crate::cutter::keep_out::KeepOut;
use crate::cutter::surfaces::Seat;
use crate::cutter::tool::ToolProfile;
use crate::job::{ContourOrder, CutDirection};
use crate::path::toolpath::{Facts, Hand, Lay, Toolpath};
use crate::path::walls::{Wall, WallCount, WallGrain, started_at};
use crate::strategy::emit::{Emit, Run, start_distance};
use crate::strategy::levels::{slabs, sort_levels};
use crate::strategy::nesting::{nearest, take_nearest};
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
    /// Its closed passes read against the stock's grain, where *Use grain
    /// direction* is on: each started on long grain, and the faces it
    /// leaves end grain from at its weak corners cut first
    /// ([`crate::path::walls`]). `None` reads nothing.
    pub walls: Option<WallGrain>,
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
            walls: None,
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
    /// What reading its closed passes against the grain came to.
    pub walls: WallCount,
}

/// Contour finishing's finishing passes round the walls
/// ([`Passes::finishing`](crate::job::Passes::finishing)): at each level,
/// passes a stepover apart off each wall, the outermost first, each cut with
/// the tool as it is held grown by how far off the wall it is, at the cutting
/// feed; then the pass at the wall at `feed`, twice where `repeat`.
///
/// A tool grown wider all round meets the part where the tool would a
/// distance off, so each pass is where the tool grown by it touches the
/// part: the region the tool may not be in, grown by as much, its rings
/// pulled onto the part as the grown tool meets it.
pub struct WallFinishing<'s> {
    /// How far off the walls each pass before the last is, in millimetres,
    /// and the tool held grown by that: the outermost first.
    pub off: Vec<(f64, Seat<'s>)>,
    /// The feed along the last, at the walls, in mm/min.
    pub feed: f64,
    /// Whether the last is cut twice.
    pub repeat: bool,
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
    finished_waterline(reach, seat, area, params, None)
}

/// Contour passes over `area`, as [`waterline`] lays them, and at each level,
/// where there are `finishing` passes, those off the walls before the passes
/// at them ([`WallFinishing`]).
pub fn finished_waterline(
    reach: &mut LevelReach<'_>,
    seat: &Seat<'_>,
    area: &Region,
    params: &WaterlineParams,
    finishing: Option<&WallFinishing<'_>>,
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
    // The tool off the walls by each finishing pass's distance, the
    // outermost first, and last at them.
    let mut widths: Vec<(f64, &Seat<'_>)> = finishing
        .map(|f| f.off.iter().map(|(d, s)| (*d, s)).collect())
        .unwrap_or_default();
    widths.push((0.0, seat));
    let (levels, worked) = found_at(reach, &widths, area, params)?;
    report.levels = levels.len() as u64;
    let _writing = params.watch.timer().start("write");

    // Each level's passes, off the walls and at them, each with the piece of
    // the footprint it is in. The rings counted are the walls'.
    let mut by_level: Vec<Vec<Vec<(usize, Run)>>> = Vec::with_capacity(worked.len());
    for groups in worked {
        let walls = groups.len().saturating_sub(1);
        let mut runs = Vec::with_capacity(groups.len());
        for (w, level) in groups.into_iter().enumerate() {
            if w == walls {
                report.rings += level.rings;
            }
            report.pulled += level.pulled;
            report.unpulled += level.unpulled;
            report.outside_slope += level.slopes.outside_slope + level.slopes.too_steep;
            report.fragments += level.fragments;
            report.walls += level.walls;
            runs.push(level.runs);
        }
        by_level.push(runs);
    }

    // Without passes off the walls, each corner's faces cut first at every
    // level one after another, the linker going down between them where the
    // stock as cut lets it; with them, each level's are cut after its passes
    // off the walls, which take the stock first.
    if finishing.is_none() && params.walls.is_some() {
        group_first(&mut by_level, 4.0 * seat.tool().max_radius());
    }
    let mut emit = Emit::new(params.feed);
    emit.keep_starts = params.walls.is_some();
    // Onto a ring that starts within half the tool of where the last ended.
    emit.ramp = params
        .ramp
        .map(|angle| (angle, 0.5 * seat.tool().max_radius()));
    let both_ways = params.direction == CutDirection::BothWays;
    let runs = |passes: Vec<(usize, Run)>| passes.into_iter().map(|(_, run)| run).collect();
    // One level's passes. With finishing passes, each wall's are cut
    // together, the nearest wall's first: those off it, the outermost first,
    // then the one at it at the finishing feed, and twice where asked; so the
    // tool goes from one wall to the next once a level, as it does without.
    let cut = |emit: &mut Emit, mut groups: Vec<Vec<Run>>| -> Result<(), StrategyError> {
        let Some(f) = finishing else {
            for passes in groups {
                emit.nearest_first(passes, both_ways)?;
            }
            return Ok(());
        };
        let walls = groups.pop().unwrap_or_default();
        let mut bundles = by_wall(groups, walls);
        // A wall's bundle taken each time round, until there are none.
        while let Some((off, wall)) = take_nearest(&mut bundles, |(off, wall)| {
            let first = off.iter().flatten().next().or(wall.as_ref());
            match (emit.at, first) {
                (Some(a), Some(run)) => start_distance(run, a, both_ways),
                _ => 0.0,
            }
        }) {
            for passes in off {
                emit.nearest_first(passes, both_ways)?;
            }
            if let Some(wall) = wall {
                emit.feed = f.feed;
                // Round again, where asked, without cutting first again
                // what it cut first.
                let again = f.repeat.then(|| Run {
                    first: Vec::new(),
                    ..wall.clone()
                });
                emit.nearest_first(vec![wall], both_ways)?;
                if let Some(again) = again {
                    emit.nearest_first(vec![again], both_ways)?;
                }
                emit.feed = params.feed;
            }
        }
        Ok(())
    };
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
            for (groups, &z) in by_level.into_iter().zip(&levels) {
                emit.told = at(z);
                cut(&mut emit, groups.into_iter().map(runs).collect())?;
            }
        }
        ContourOrder::ByArea => {
            while let Some(island) = nearest_island(&by_level, emit.at, both_ways) {
                for (groups, &z) in by_level.iter_mut().zip(&levels) {
                    let mine = groups
                        .iter_mut()
                        .map(|passes| {
                            let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(passes)
                                .into_iter()
                                .partition(|p| p.0 == island);
                            *passes = rest;
                            runs(mine)
                        })
                        .collect();
                    emit.told = at(z);
                    cut(&mut emit, mine)?;
                }
            }
        }
    }
    report.passes = emit.passes;
    Ok((emit.path, report))
}

/// Each corner's faces cut first, at every level, gone down to one after
/// another before the passes go round: each level's taken, from the top
/// down, to the corner nearest it within `near`, seen from above, in the
/// same piece of the footprint, that has none at its level yet; all of a
/// corner's cut first with the highest pass it is at.
fn group_first(by_level: &mut [Vec<Vec<(usize, Run)>>], near: f64) {
    struct Chain {
        island: usize,
        at: DVec2,
        level: usize,
        home: (usize, usize, usize),
        cuts: Vec<Run>,
    }
    let mut chains: Vec<Chain> = Vec::new();
    for (l, groups) in by_level.iter_mut().enumerate() {
        for (g, passes) in groups.iter_mut().enumerate() {
            for (r, (island, run)) in passes.iter_mut().enumerate() {
                for cut in std::mem::take(&mut run.first) {
                    let Some(start) = cut.points.first().map(|p| p.truncate()) else {
                        continue;
                    };
                    let chain = chains
                        .iter_mut()
                        .filter(|c| {
                            c.island == *island && c.level < l && c.at.distance(start) <= near
                        })
                        .min_by(|a, b| a.at.distance(start).total_cmp(&b.at.distance(start)));
                    match chain {
                        Some(c) => {
                            c.at = start;
                            c.level = l;
                            c.cuts.push(cut);
                        }
                        None => chains.push(Chain {
                            island: *island,
                            at: start,
                            level: l,
                            home: (l, g, r),
                            cuts: vec![cut],
                        }),
                    }
                }
            }
        }
    }
    for c in chains {
        let (l, g, r) = c.home;
        if let Some((_, run)) = by_level
            .get_mut(l)
            .and_then(|groups| groups.get_mut(g))
            .and_then(|passes| passes.get_mut(r))
        {
            run.first.extend(c.cuts);
        }
    }
}

/// One level's passes off the walls, `off`, a group for each distance, the
/// outermost first, given each to the pass at a wall, of `walls`, it starts
/// nearest: for each wall its passes off it, by distance, and the wall's
/// own. Passes off a wall with none at it at this level are one bundle of
/// their own each.
fn by_wall(off: Vec<Vec<Run>>, walls: Vec<Run>) -> Vec<(Vec<Vec<Run>>, Option<Run>)> {
    let groups = off.len();
    let mut bundles: Vec<(Vec<Vec<Run>>, Option<Run>)> = walls
        .into_iter()
        .map(|w| (vec![Vec::new(); groups], Some(w)))
        .collect();
    let walled = bundles.len();
    for (g, passes) in off.into_iter().enumerate() {
        for run in passes {
            let start = run.points.first().map(|p| p.truncate());
            let nearest = start.and_then(|s| {
                bundles
                    .iter()
                    .take(walled)
                    .enumerate()
                    .filter_map(|(i, (_, w))| w.as_ref().map(|w| (i, run_distance(w, s))))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i)
            });
            match nearest.and_then(|i| bundles.get_mut(i)) {
                Some((mine, _)) => {
                    if let Some(group) = mine.get_mut(g) {
                        group.push(run);
                    }
                }
                None => {
                    let mut own = vec![Vec::new(); groups];
                    if let Some(group) = own.get_mut(g) {
                        group.push(run);
                    }
                    bundles.push((own, None));
                }
            }
        }
    }
    bundles
}

/// How far `p` is from `run`, seen from above: from the nearest point of
/// its stretches, the closing one too where it is closed.
fn run_distance(run: &Run, p: DVec2) -> f64 {
    let points: Vec<DVec2> = run.points.iter().map(|q| q.truncate()).collect();
    let closing = run
        .closed
        .then(|| points.last().copied().zip(points.first().copied()))
        .flatten();
    points
        .windows(2)
        .filter_map(|w| w.first().copied().zip(w.get(1).copied()))
        .chain(closing)
        .map(|(a, b)| {
            let ab = b - a;
            let t = if ab.length_squared() > 0.0 {
                ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            p.distance(a + ab * t)
        })
        .fold(
            points.first().map_or(f64::INFINITY, |q| q.distance(p)),
            f64::min,
        )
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
    let (levels, worked) = found_at(reach, &[(0.0, seat)], area, params)?;
    let passes = worked
        .into_iter()
        .map(|mut groups| groups.pop().unwrap_or_default())
        .collect();
    Ok(Found { levels, passes })
}

/// The levels `params` asks for, and at each the passes round the part, as
/// [`passes_at_levels`] finds them, for each of `widths`: a distance off the
/// walls and the tool held grown by it, the passes where it touches the
/// part. Each level's, a group for each width, in their order.
fn found_at(
    reach: &mut LevelReach<'_>,
    widths: &[(f64, &Seat<'_>)],
    area: &Region,
    params: &WaterlineParams,
) -> Result<(Vec<f64>, Vec<Vec<Level>>), StrategyError> {
    let levels = levels(params);
    if levels.is_empty() || area.is_empty() {
        return Ok((levels, Vec::new()));
    }

    // Timed as the stages `reach` and `levels` (decision 0126).
    let timer = params.watch.timer();
    let reaching = timer.start("reach");
    // Where the tool may not be at each, all at once: the shadows are built
    // once, from the top down.
    let forbidden = reach.forbidden_all(&levels)?;
    // The pieces of the footprint at the lowest level, which every ring above
    // lies in, to cut by area.
    let footprint = match params.order {
        ContourOrder::ByArea => forbidden.last().map(Region::pieces).unwrap_or_default(),
        ContourOrder::ByDepth => Vec::new(),
    };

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
    reaching.end();

    // Each level's passes, in parallel.
    let share = share(1, levels.len());
    let levelling = timer.start("levels");
    let worked: Vec<Result<Vec<Level>, StrategyError>> = levels
        .par_iter()
        .zip(&forbidden)
        .enumerate()
        .map(|(i, (&z, region))| {
            levelling.busy(|| {
                params.watch.check()?;
                let kept_out;
                let within = match fixtures.as_ref().and_then(|f| f.get(i)) {
                    Some(kept) if !kept.region().is_empty() => {
                        kept_out = kept.outside(&within)?;
                        &kept_out
                    }
                    _ => &within,
                };
                let mut groups = Vec::with_capacity(widths.len());
                for &(off, seat) in widths {
                    // Off the walls, the region grown by as much, which the tool grown
                    // by it may not be in.
                    let grown;
                    let region = if off > 0.0 {
                        grown = region.offset(off, params.tolerance);
                        &grown
                    } else {
                        region
                    };
                    let pitch = (seat.tool().max_radius() / 2.0).max(params.tolerance);
                    let mut level = Level::default();
                    for ring in region.rings() {
                        let island = island_of(ring.points(), &footprint, off);
                        let mut stretches = Vec::new();
                        for (points, closed) in
                            near.clip_lines(&[(ring.points().to_vec(), true)])?
                        {
                            // Thinned first: the region's rings carry every facet of
                            // the part's shadow, and each point costs a dozen drops.
                            // Pulling puts back what the part needs between.
                            let points = simplify(&points, closed, thin);
                            let pulled =
                                pull(seat, (&points, closed), z, reach_by, params.tolerance);
                            level.pulled += pulled.pulled;
                            level.unpulled += pulled.unpulled;
                            let points = simplify(&pulled.points, closed, thin);
                            stretches.extend(within.clip_lines(&[(points, closed)])?);
                        }
                        if !stretches.is_empty() {
                            level.rings += 1;
                        }
                        for (points, closed) in stretches {
                            let kept = slope::keep(
                                seat,
                                (points, closed),
                                pitch,
                                range,
                                &mut level.slopes,
                            );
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
                                let run = Run {
                                    points: points.iter().map(|p| p.extend(z)).collect(),
                                    closed,
                                    first: Vec::new(),
                                };
                                let run = match params.walls.as_ref().filter(|_| closed) {
                                    Some(walls) => {
                                        // Clear of the part as the tool is held,
                                        // and within the area, as a pass is.
                                        let clear = |p: DVec2| {
                                            within.contains(p)
                                                && seat
                                                    .drop_at(p.x, p.y)
                                                    .is_none_or(|h| h <= z + params.tolerance)
                                        };
                                        let at_wall = off <= 0.0;
                                        read_wall(
                                            run,
                                            &points,
                                            !cut_against,
                                            seat,
                                            walls,
                                            at_wall,
                                            clear,
                                            &mut level.walls,
                                        )
                                    }
                                    None => run,
                                };
                                level.runs.push((island, run));
                            }
                        }
                    }
                    groups.push(level);
                }
                if params.watch.showing() {
                    params.watch.show(
                        groups
                            .iter()
                            .flat_map(|level| level.runs.iter().map(|(_, run)| run.shown())),
                    );
                }
                params.watch.add(share);
                Ok(groups)
            })
        })
        .collect();
    levelling.end();
    let passes = worked.into_iter().collect::<Result<Vec<_>, _>>()?;
    Ok((levels, passes))
}

/// The piece of the footprint whose highest pass, the first cut at its
/// level, starts nearest `at`, an open one only from its first point unless
/// `both_ways`: `None` once every pass is cut.
fn nearest_island(
    by_level: &[Vec<Vec<(usize, Run)>>],
    at: Option<DVec2>,
    both_ways: bool,
) -> Option<usize> {
    let top = by_level
        .iter()
        .find_map(|groups| groups.iter().find(|passes| !passes.is_empty()))?;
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
    /// What reading its closed passes against the grain came to.
    pub(crate) walls: WallCount,
}

/// Closed `run`, its points `points` seen from above, the part on their left
/// where `part_left`, read against the grain as `walls` says, for the tool
/// held as `seat` holds it: started on long grain, and where it is the pass
/// at the wall, `at_wall`, the faces it leaves end grain from at its weak
/// corners cut first, each from past its corner where every point on the
/// way is `clear` ([`Wall::first_cuts`]). A pass off the wall is only
/// started: the pass at the wall after it takes what it splits off, and
/// cutting its ends first too doubled what the order cost (decision 0097).
/// What it came to is added to `count`.
#[allow(clippy::too_many_arguments)]
fn read_wall(
    run: Run,
    points: &[DVec2],
    part_left: bool,
    seat: &Seat<'_>,
    walls: &WallGrain,
    at_wall: bool,
    clear: impl Fn(DVec2) -> bool,
    count: &mut WallCount,
) -> Run {
    let Some(wall) = Wall::read(points, part_left, seat.tool().max_radius(), walls) else {
        return run;
    };
    let z = run.points.first().map_or(0.0, |p| p.z);
    let (i, t) = wall.start();
    let points = started_at(&run.points, i, t, DVec3::lerp);
    let first = if at_wall {
        let open = |line: Vec<DVec2>| Run {
            points: line.into_iter().map(|p| p.extend(z)).collect(),
            closed: false,
            first: Vec::new(),
        };
        wall.first_cuts(clear, count)
            .into_iter()
            .map(open)
            .collect()
    } else {
        Vec::new()
    };
    Run {
        points,
        first,
        ..run
    }
}

/// Which of `footprint` the ring `points` lies in, by a point just to its left,
/// in the part, `off` further where the ring is that far off the walls: its
/// index, or one past the last if none.
fn island_of(points: &[DVec2], footprint: &[Region], off: f64) -> usize {
    let probe = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .find(|(a, b)| a.distance(**b) > 1e-6)
        .map(|(a, b)| a.midpoint(*b) + (*b - *a).normalize().perp() * (1e-4 + off));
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
                // Out across a neck narrower than the reach, the part's far
                // side: the nearest way out of it short of that, if any.
                self.nearest_out(p, inward)?
            } else {
                (-self.reach_by, 0.0)
            }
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

    /// From `p`, in the part, out against `inward` in steps of a quarter of
    /// the tolerance, short of the reach: the first step clear of the part
    /// and the one before it, each as how far along `inward`, where a step
    /// is. In a slot or a neck as wide as the tool, or a hair wider, the part
    /// is on both sides within the reach, and the way out of the near side is
    /// between them.
    ///
    /// Steps of a quarter of the tolerance find any way out at least that
    /// wide. A chord between two points on the part sags into it at its
    /// middle by its sagitta, and the way out of a convex corner there is
    /// wider than that, about twice it beside a second corner as far away as
    /// the tool is wide: so a chord that sags more than the quarter
    /// [`between`](Self::between) holds it to finds the wall it is split to.
    fn nearest_out(&mut self, p: DVec2, inward: DVec2) -> Option<(f64, f64)> {
        let step = 0.25 * self.tolerance;
        let mut into = 0.0;
        while into + step < self.reach_by {
            let out = into + step;
            if !self.touches(p - inward * out) {
                return Some((-out, -into));
            }
            into = out;
        }
        None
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
