//! Scallop finishing: passes a constant distance apart along the surface, offset
//! in from the boundary.
//!
//! Parallel finishing lays its passes a stepover apart seen from above, so on a
//! slope they are further apart along the surface, and the cusps between them
//! taller, the steeper it is. Scallop's are a stepover apart along the surface
//! everywhere, so the cusp is the same everywhere.
//!
//! # How the pieces fit, in the order they happen
//!
//! - **The ground and its strips** ([`ground`](crate::strategy::ground)). Where the tool sits over the
//!   part (its cutter location) is sampled on a lattice by exact drops, and the
//!   surface of places its tip can be built over them, walls and the flank
//!   beside the part faces of it, cut at the Bottom; each vertex is classed by
//!   whether a face it machines holds the tool there. The ground is where one
//!   does; the surface is cut where it ends, found exactly, so it runs right
//!   to its edges: where a face avoided begins, and where the
//!   tool leaves the part (decision 0037). Inside out, where the tool rolls
//!   over a sharp convex edge along a strip that runs right round a hole with
//!   ground either side, as over a bowl's rim, the strip is a break in the
//!   ground too, its two borders edges of it (decision 0039). The grid decides
//!   where a pass runs, seen from above, and nothing else: decision 0009, a
//!   narrow exception to 0003.
//! - **Zones and their fields** ([`distance`]). The distance along that
//!   surface from the edges the rings start from, by fast marching: outside
//!   in, the boundary and every edge of the ground; inside out, its inner
//!   edges alone, where it has any, the rest its far end. Where strips break
//!   the ground, each piece of it is a zone with a field of its own, cut one
//!   after the next from the innermost.
//! - **The rings** ([`rings`]). The lines where a field is a whole number of
//!   stepovers, and the edges, in a tree of the regions they bound. A region
//!   rising more than half a stepover past its last ring gets one more,
//!   halfway up to its crest.
//! - **The spine** ([`spine`]). Inside out, going in down a chain of the
//!   regions, inside the last ring with no corner the rings go out from a
//!   line midway between its sides and blend into it, where offsets in to the
//!   middle of an oval came to points at its ends (decision 0040).
//! - **The blend** ([`blend`]). Where another closed edge of the ground lies
//!   at a slant to the rings, as where the tool leaves a bulging bowl's
//!   outside, lower on some sides than others, or the near border of a strip,
//!   the ground between the last ring that goes all the way round and that
//!   edge is filled with closed rings that turn gradually from the one into
//!   the other, rather than being cut into arcs by it (decision 0038).
//! - **Laid on the part** ([`lay`], [`guided`](crate::strategy::ground::guided)). Every point of every pass is
//!   an exact cutter location, refined along the pass until it is within
//!   tolerance of the part, as a parallel pass is. Where a line crosses an
//!   edge of the surface its height is as well known as its place along it,
//!   so where a triangle beside a point is steeper than 45°, a wall or the
//!   flank beside the part, the point is found by a level move at that
//!   height, rather than dropped where it falls seen from above: the passes
//!   cut every slope themselves, walls included (decisions 0035, 0050). Nothing is
//!   smoothed; a line is only thinned where a point is within a quarter of the
//!   tolerance, and a twentieth of the grid's pitch, of the line through its
//!   neighbours. The slope limits leave out what is outside the range asked
//!   for.
//! - **Cut in order** ([`order`]): zone by zone, and in each region by region,
//!   from the boundary in or from the inner edges out, along one straight
//!   seam.
//!
//! # On the ground, and seen from above
//!
//! The ground is a mesh of its own
//! ([`SurfaceMesh`](camcraft_geom::surface::SurfaceMesh)), the surface of places
//! the tool's tip can be cut where it ends: the fields are measured on it,
//! their lines drawn across it and their regions nested on it, and the strips,
//! zones, bands and spine are found on it, by its nodes, triangles and their
//! neighbours, with nothing of where a node is in the lattice. Seen over the
//! lattice it stays what is under a place seen from above
//! ([`Ground::overhead`](crate::strategy::ground::Ground)), and the lattice's drops where each
//! node was sampled.
//!
//! A line of the field lies on the ground from where it is drawn to where it
//! is laid: each point knows the edge of the mesh it crosses and how far
//! along, its height there, and the triangle the line runs through to the
//! next ([`Mark`](camcraft_geom::isoline::Mark)). So do the ground's edges,
//! each point a cut, and the spine. A point put between two, where a line is
//! split to judge its slopes or clipped to the area, is on the piece between
//! them, in its triangle, at its height. A height, a piece's slope and a
//! field's value at a point are asked of what it lies on, never found again from where it is seen from above (decision 0042).
//!
//! The way down where a point is laid round a wall is the triangle's the line
//! runs through there, by its own plane; a ring's point seeds a spine's field
//! from the triangle the ring runs through from it.
//!
//! What is seen from above by nature keeps a lookup from above, and only it:
//!
//! - the area's own rings, drawn from above: split and judged under each
//!   piece ([`rings`]), and dropped onto the part along them ([`lay`]);
//! - the feet of the area's boundary, where a field measured from it starts:
//!   each node beside it measured to its nearest point seen from above,
//!   dropped onto the part ([`distance`]), and which zone each ring of the
//!   area is cut with;
//! - the area itself: which piece of it a ground's edge or a region lies in,
//!   which nodes are inside it, and a line clipped to it;
//! - the nodes sampled beside a spine, found by where they were sampled, as
//!   the area's feet are ([`spine`]);
//! - the ground round a strip, two nodes deep seen from above, for ground
//!   narrow seen from above ([`ground`](crate::strategy::ground)).
//!
//! Where a line is only read seen from above, as which way a closed one
//! turns, its seam, how smooth it is, and its slope range, the places are its
//! own points'.
//!
//! Below where the tool leaves the part from above, down its outside, the
//! surface the field runs over goes on down the flank beside it to the
//! Bottom, where it is cut: the field's rings go on down there as they go
//! over the rest.

use camcraft_geom::contour::Region;
use camcraft_geom::geodesic::Unfolding;
use glam::DVec3;
use rayon::prelude::*;

use crate::control::{Watch, share};
use crate::cutter::surfaces::Seat;
use crate::cutter::tool::ToolProfile;
use crate::job::{CutDirection, PassOrder};
use crate::path::toolpath::Toolpath;
use crate::strategy::ground::{self, Ground};
use crate::strategy::lay::{LayParams, LayReport};
use crate::strategy::{StrategyError, check, slope, with_edge};

use blend::Band;
use distance::{Field, Fields};
use lay::{Layer, Worked};
use rings::{Levels, Planned};

/// How to lay out the passes.
#[derive(Debug, Clone, PartialEq)]
pub struct ScallopParams {
    /// Distance between neighbouring passes along the surface, in millimetres.
    pub stepover: f64,
    /// Chordal tolerance along each pass, in millimetres.
    pub tolerance: f64,
    /// Cutting feed, in mm/min.
    pub feed: f64,
    /// Largest Z drop, in millimetres, that may be cut rather than linked.
    pub max_cut_step: f64,
    /// Which way round.
    pub order: PassOrder,
    /// Which way each pass cuts: climbing, the surface its cutter makes on
    /// the side climbing puts it, the slope's side wherever the ball touches
    /// further than half a stepover from its axis (decision 0096).
    pub direction: CutDirection,
    /// Whether climbing puts the material on the tool's right, as it does
    /// with a clockwise spindle.
    pub climb_right: bool,
    /// Where the surface is at least this steep, in radians from level.
    pub slope_from: f64,
    /// And at most this steep.
    pub slope_to: f64,
    /// The most grid nodes the field may have; past it the grid is coarsened.
    pub max_nodes: u32,
    /// How steeply, in radians from level, the tool goes down along a ring
    /// onto it where going straight down onto it from the ring above would
    /// plunge further than `max_cut_step`, as down a wall.
    pub ramp: f64,
    /// The lowest the rings below where the tool leaves the part go: the
    /// operation's Bottom, where the surface they run over is cut.
    pub bottom: f64,
    /// The top of the stock: a ring's length where the tool rests there or
    /// above makes no surface, and has no say in which way it climbs.
    pub stock_top: f64,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for ScallopParams {
    fn default() -> Self {
        Self {
            stepover: 0.5,
            tolerance: 0.01,
            feed: 1000.0,
            max_cut_step: 0.5,
            order: PassOrder::OutsideIn,
            direction: CutDirection::Climb,
            climb_right: true,
            slope_from: 0.0,
            slope_to: std::f64::consts::FRAC_PI_2,
            max_nodes: 1 << 23,
            ramp: 2f64.to_radians(),
            bottom: f64::NEG_INFINITY,
            stock_top: f64::INFINITY,
            watch: Watch::default(),
        }
    }
}

/// What happened while laying out the passes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScallopReport {
    /// Passes cut.
    pub passes: u64,
    /// Lines of equal distance found, the boundary's included.
    pub lines: u64,
    /// Levels of passes in from the boundary.
    pub levels: u64,
    /// Regions given a pass halfway up to their crest.
    pub top_ups: u64,
    /// Lattice nodes the tool was dropped at: what the node budget counts.
    pub nodes: u64,
    /// Vertices of the surface of places the tool's tip can be, built over
    /// those nodes: the nodes, and where a lattice edge crosses a level up a
    /// wall or a steep slope.
    pub vertices: u64,
    /// Their spacing, in millimetres.
    pub pitch: f64,
    /// Whether the grid was coarsened to stay within its budget.
    pub coarsened: bool,
    /// Stretches left out for being outside the slope range asked for.
    pub outside_slope: u64,
    /// Stretches too short to be worth cutting.
    pub fragments: u64,
    /// Nodes inside the boundary the field never reached.
    pub unreached: u64,
    /// Rings blended into an edge the field's rings meet at a slant (decision
    /// 0038).
    pub blended: u64,
    /// What became of the obtuse corners of the ground's triangles, which
    /// the field is measured across: how many were split, and why the rest
    /// were not.
    pub unfolding: Unfolding,
    /// What went wrong building the surface and cutting the ground the
    /// passes are laid on from it.
    pub faults: crate::strategy::GroundFaults,
    /// What laying the passes on the part found.
    pub sweep: LayReport,
}

impl ScallopReport {
    /// Whether anything needs the caller's attention.
    pub fn is_clean(&self) -> bool {
        self.sweep.is_clean() && self.unreached == 0
    }
}

/// Scallop passes over `area`, where the tool's centre may go and touches the part.
///
/// The path holds [`MoveRole::Cut`] passes separated by [`MoveRole::Link`] moves, in
/// the order they are cut. The linker resolves them.
///
/// [`MoveRole::Cut`]: crate::path::toolpath::MoveRole::Cut
/// [`MoveRole::Link`]: crate::path::toolpath::MoveRole::Link
pub fn scallop_finish(
    seat: &Seat<'_>,
    area: &Region,
    params: &ScallopParams,
) -> Result<(Toolpath, ScallopReport), StrategyError> {
    let (zones, mut report) = laid_out(seat, area, params)?;
    // Timed as the stage `order` (decision 0126).
    let (path, passes) = params
        .watch
        .timer()
        .time("order", || order::cut(seat, zones, params))?;
    report.passes = passes;
    Ok((path, report))
}

/// Scallop's rings over `area`, each zone's tree laid on the part, yet to be
/// cut into a path; with what was found laying them out.
fn laid_out(
    seat: &Seat<'_>,
    area: &Region,
    params: &ScallopParams,
) -> Result<(Vec<Zone>, ScallopReport), StrategyError> {
    check("stepover", params.stepover)?;
    check("tolerance", params.tolerance)?;
    check("feed", params.feed)?;
    check("max_cut_step", params.max_cut_step)?;
    slope::check_range(params.slope_from, params.slope_to)?;
    let mut report = ScallopReport::default();
    let Some(bounds) = area.bounds() else {
        return Ok((Vec::new(), report));
    };
    // Timed as the stages `ground`, `zones`, `rings` and `lay` (decision
    // 0126).
    let timer = params.watch.timer();
    let sampled = sampled(seat, area, bounds, params, &mut report)?;
    let zoning = timer.start("zones");
    // Strips break the ground into zones so that every ring closes. Where a
    // zone's rings cannot close, no band into its far edge that can be placed,
    // the zones are not doing their job, and the ground is cut as one, its
    // strips ground again (decision 0039). The levels and bands found go on
    // to the plan, so what passes is what is planned.
    let fields = Field::zones(seat, &sampled, area, params, &mut report);
    let levelled = level_zones(seat, &sampled, &fields, params);
    let unstripped;
    let (ground, Fields { zones, beyond }, levelled) =
        if !sampled.has_strips() || every_zone_closes(&levelled) {
            (&sampled, fields, levelled)
        } else {
            unstripped = sampled.without_strips(seat, area, &asked(params))?;
            let fields = Field::zones(seat, &unstripped, area, params, &mut report);
            let levelled = level_zones(seat, &unstripped, &fields, params);
            (&unstripped, fields, levelled)
        };
    zoning.end();
    report.unfolding = ground.unfolding();
    report.faults = ground.faults();
    let mesh = &ground.mesh;
    let ringing = timer.start("rings");
    let mut planned: Vec<Planned> = zones
        .iter()
        .zip(levelled)
        .map(|(field, levelled)| {
            rings::plan(seat, mesh, (field, area), levelled, params, &mut report)
        })
        .collect();
    ringing.end();

    // The field and its lines are done: what is left is laying each node's
    // lines on the part, an equal share of the rest each.
    params.watch.check()?;
    let laying = timer.start("lay");
    params.watch.report(0.4);
    let layer = Layer {
        seat,
        ground,
        within: with_edge(area, params.tolerance),
        beyond,
        sweep: LayParams {
            seed: params.stepover,
            tolerance: params.tolerance,
            max_cut_step: params.max_cut_step,
        },
        thin: (0.25 * params.tolerance).min(0.05 * mesh.spacing()),
        slopes: (params.slope_from, params.slope_to),
    };
    let each = params.watch.part(0.4, 1.0);
    let share = share(1, planned.iter().map(|p| p.plans.len()).sum());
    let mut worked = Vec::with_capacity(planned.len());
    for zone in &mut planned {
        let laid: Vec<Result<Worked, StrategyError>> = zone
            .plans
            .par_iter_mut()
            .map(|plan| {
                params.watch.check()?;
                let w = laying.busy(|| layer.lay(plan, zone.side))?;
                if params.watch.showing() {
                    params.watch.show(
                        w.outer
                            .iter()
                            .chain(&w.holes)
                            .chain(w.sequence.iter().flatten())
                            .map(|l| l.run.shown()),
                    );
                }
                each.add(share);
                Ok(w)
            })
            .collect();
        let laid: Vec<Worked> = laid.into_iter().collect::<Result<_, _>>()?;
        for w in &laid {
            report.outside_slope += w.slopes.outside_slope;
            report.fragments += w.fragments;
            report.sweep += w.sweep;
        }
        worked.push(laid);
    }
    Ok((planned.into_iter().zip(worked).collect(), report))
}

/// What the ground is sampled for, of `params`.
fn asked(params: &ScallopParams) -> ground::Asked<'_> {
    ground::Asked {
        stepover: params.stepover,
        tolerance: params.tolerance,
        bottom: params.bottom,
        max_nodes: params.max_nodes,
        watch: &params.watch,
        // Scallop's fields read the area's boundary themselves, from the
        // nodes beside it.
        to_boundary: false,
        coarse: None,
    }
}

/// The ground over `area`, whose bounds are `bounds`, for `params`
/// ([`Ground::sampled`]), with how it was sampled in `report`.
fn sampled(
    seat: &Seat<'_>,
    area: &Region,
    bounds: (glam::DVec2, glam::DVec2),
    params: &ScallopParams,
    report: &mut ScallopReport,
) -> Result<Ground, StrategyError> {
    let ground = Ground::sampled(seat, area, bounds, &asked(params))?;
    let s = ground.sampling;
    report.nodes = s.nodes;
    report.vertices = s.vertices;
    report.pitch = s.pitch;
    report.coarsened = s.coarsened;
    Ok(ground)
}

/// A zone's tree, laid on the part, node by node.
type Zone = (Planned, Vec<Worked>);

/// A zone's levels, and its band into each of its far edges with the band's
/// home, where its rings blend into that edge.
type Levelled = (Levels, Vec<Option<(Band, usize)>>);

/// Each zone of `fields` over `ground`, levelled: a band only where it can be
/// placed, its home found ([`blend::band`], [`Levels::home`]).
fn level_zones(
    seat: &Seat<'_>,
    ground: &Ground,
    fields: &Fields<'_>,
    params: &ScallopParams,
) -> Vec<Levelled> {
    let grid = &ground.mesh;
    let diameter = 2.0 * seat.tool().max_radius();
    fields
        .zones
        .iter()
        .map(|zone| {
            let levels = Levels::of(grid, zone, params.stepover);
            let bands = zone
                .far_edges
                .iter()
                .map(|far| {
                    let band = blend::band(grid, zone, far, params.stepover, diameter)?;
                    let home = levels.home(&band)?;
                    Some((band, home))
                })
                .collect();
            (levels, bands)
        })
        .collect()
}

/// Whether every zone closes its rings, `levelled`: it has no far edge, or
/// blends into one.
fn every_zone_closes(levelled: &[Levelled]) -> bool {
    levelled
        .iter()
        .all(|(_, bands)| bands.is_empty() || bands.iter().any(Option::is_some))
}

/// The length of a polyline.
fn length(points: &[DVec3]) -> f64 {
    points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .sum()
}

/// Whether closed `points` turn left round what they bound, seen from above.
fn turns_left(points: &[impl slope::Point]) -> bool {
    let n = points.len();
    let twice: f64 = (0..n)
        .filter_map(|i| Some(points.get(i)?.xy().perp_dot(points.get((i + 1) % n)?.xy())))
        .sum();
    twice > 0.0
}

mod blend;
mod distance;
mod lay;
mod order;
mod rings;
mod spine;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests;
