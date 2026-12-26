//! The 3D finishing strategies' paths, each from its own settings and where the
//! tool may go.

use super::*;
use crate::job::{Centre, Reaching};

/// Raster finishing, with the tool's centre kept to `limit` as well as the
/// sweep, and off the steep ground, which rings round the walls finish
/// ([`steep_band_of`]).
pub(super) fn parallel_paths(
    work: &Work<'_>,
    angle: f64,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    let (sweep_lo, sweep_hi) = work.sweep();
    let (_, slope_to) = work.slopes();
    let band = steep_band_of(work, limit, slope_to)?;
    // Blocks apart, the sweep is the box round each group of them, so no
    // line runs over the air between.
    let apart = (work.groups().len() > 1)
        .then(|| work.sweep_area())
        .transpose()?;
    let limit = match (limit, &apart) {
        (Some(l), Some(a)) => Some(l.intersection(a).map_err(in_op(name))?),
        (Some(l), None) => Some(l.clone()),
        (None, a) => a.clone(),
    };
    let limit = limit.as_ref();
    let kept = match &band {
        Some(band) => Some(
            limit
                .cloned()
                .unwrap_or_else(|| Region::rectangle(sweep_lo, sweep_hi))
                .difference(band)
                .map_err(in_op(name))?,
        ),
        None => limit.cloned(),
    };
    let params = ParallelParams {
        angle: angle.to_radians(),
        lay: LayParams {
            seed: work.resolved.passes.stepover,
            tolerance: job.tolerance,
            max_cut_step: work.resolved.passes.max_cut_step,
        },
        watch: work.watch.part(BAND_SHARE, PASSES_SHARE),
    };
    let (mut path, mut report) =
        parallel_finish_within(&work.seat()?, sweep_lo, sweep_hi, kept.as_ref(), &params)
            .map_err(in_op(name))?;
    report.walls = with_walls(work, limit, band.as_ref(), slope_to, &mut path)?;
    report.passes += report.walls;
    sampling_warnings(&report, warnings);
    Ok((path, report.passes, StrategyDetail::Parallel(report)))
}

/// How much of a finish over the part finding its steep ground is, as it says
/// how far it has got; then its passes, to [`PASSES_SHARE`]; then the rings
/// round its walls.
const BAND_SHARE: f64 = 0.15;

/// See [`BAND_SHARE`].
const PASSES_SHARE: f64 = 0.75;

/// The ground passes laid over the part leave to rings round the walls
/// ([`steep_walls`]): where the surface the tool's centre
/// rides is steeper than a plunge, over where it touches the part
/// ([`steep_ground`]). A pass cut down such ground touches a wall only where
/// it crosses it, so a wall along the passes is left in steps a stepover deep;
/// rings round it, a stepover apart down it, finish it all. `None` where the
/// slope range asked for stops short of a plunge's: the passes keep to it, and
/// there are no walls.
fn steep_band_of(
    work: &Work<'_>,
    limit: Option<&Region>,
    slope_to: f64,
) -> Result<Option<Region>, RunError> {
    if slope_to <= PLUNGE_RATIO.atan() {
        return Ok(None);
    }
    let area = finish_area(work, limit, true)?;
    steep_ground(
        &work.seat()?,
        &area,
        work.resolved.passes.stepover,
        ScallopParams::default().max_nodes,
        &work.watch.part(0.0, BAND_SHARE),
    )
    .map(Some)
    .map_err(in_op(work.name))
}

/// Rings round the walls of `band` ([`steep_walls`]) after `path`, up to
/// `slope_to`; how many. None without a band.
fn with_walls(
    work: &Work<'_>,
    limit: Option<&Region>,
    band: Option<&Region>,
    slope_to: f64,
    path: &mut RatedPath,
) -> Result<u64, RunError> {
    let Some(band) = band else {
        return Ok(0);
    };
    let (walls, rings) = steep_walls(work, limit, band, (CutDirection::Climb, slope_to))?;
    path.append_path(&walls).map_err(in_op(work.name))?;
    Ok(rings)
}

/// What sampling passes on the part found that the path should say.
pub(super) fn sampling_warnings(report: &LayReport, warnings: &mut Vec<String>) {
    if !report.is_clean() {
        warnings.push(format!(
            "In {}, the toolpath could not follow the model as closely as the tolerance asks.",
            many(report.refinement_limited, "place", "places")
        ));
    }
}

/// What went wrong building the ground that the path should say.
fn ground_warnings(faults: &crate::strategy::GroundFaults, warnings: &mut Vec<String>) {
    if let Some((summary, detail)) = faults.left_out() {
        warnings.push(format!("{summary} {detail}"));
    }
}

/// Where a 3D finishing strategy may put the tool's centre: the sweep, kept to
/// `limit`, and, with `contact`, to where the tool touches the part.
pub(super) fn finish_area(
    work: &Work<'_>,
    limit: Option<&Region>,
    contact: bool,
) -> Result<Region, RunError> {
    let name = work.name;
    let mut area = work.sweep_area()?;
    if contact {
        area = area.intersection(&work.contact()?).map_err(in_op(name))?;
    }
    if let Some(l) = limit {
        area = area.intersection(l).map_err(in_op(name))?;
    }
    Ok(area)
}

/// Where a finish whose ground ends where the boundary crosses the surface,
/// and at the Bottom, may put the tool's centre (the 3D spiral's, and the
/// grain finish's): the sweep, kept to `limit`, up to a tolerance past where
/// the tool leaves the part, the sweep itself a tolerance wider.
///
/// Where the stock's side is the part's, as a stock round the model with no
/// margin, and the part's side is upright, the sweep's edge is exactly where
/// the tool, beside the part, last touches it: the flank of the ground. On
/// that line every measurement is decided by rounding, whether a place is in
/// the area and whether the tool dropped there touches the part, and the
/// ground was cut into slivers up the flank that the spiral's blend could not
/// be solved on. A tolerance wider, the boundary is off the part, as it is
/// past where the tool leaves the part everywhere else; nothing past the
/// sweep is ground but where the part reaches past it, and there no more than
/// the tolerance.
fn past_contact_area(work: &Work<'_>, limit: Option<&Region>) -> Result<Region, RunError> {
    let (job, name) = (work.job, work.name);
    let shadow = work.prepared.shadow().map_err(in_op(name))?;
    let past = work
        .surfaces
        .past_contact(shadow, work.tool, job.tolerance)
        .map_err(in_op(name))?;
    let mut area = work.sweep_area_past(job.tolerance)?;
    if let Some(l) = limit {
        area = area.intersection(l).map_err(in_op(name))?;
    }
    area.intersection(&past).map_err(in_op(name))
}

/// Scallop finishing within the sweep, `limit` and where the tool touches the
/// part.
pub(super) fn scallop_paths(
    work: &Work<'_>,
    (direction, order): (CutDirection, PassOrder),
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    // Up to a tolerance past where the tool leaves the part: its field finds
    // that line itself.
    let shadow = work.prepared.shadow().map_err(in_op(name))?;
    let past = work
        .surfaces
        .past_contact(shadow, work.tool, job.tolerance)
        .map_err(in_op(name))?;
    let area = finish_area(work, limit, false)?
        .intersection(&past)
        .map_err(in_op(name))?;
    let (slope_from, slope_to) = work.slopes();
    let (_, bottom) = work.resolved.heights.levels_3d(work.heights);
    let params = ScallopParams {
        watch: work.watch.part(0.0, 1.0),
        // The linking's default, as contour finishing ramps from level to
        // level: a scallop takes no ramp setting (decision 0034).
        ramp: crate::job::Linking::default().ramp_angle.to_radians(),
        stepover: work.resolved.passes.stepover,
        tolerance: job.tolerance,
        max_cut_step: work.resolved.passes.max_cut_step,
        order,
        direction,
        climb_right: work.clockwise(),
        slope_from,
        slope_to,
        bottom,
        stock_top: work.heights.stock_top,
        ..Default::default()
    };
    // Its passes go up and down walls as they go over the rest: on steep
    // ground each point is found round the wall at the height the field puts
    // it at. Below where the tool last touches the part from above, the
    // surface the field runs over goes on down the flank beside the part to
    // the Bottom, where it is cut, so its rings go on down there too.
    let seat = work.seat()?;
    let (path, report) = scallop_finish(&seat, &area, &params).map_err(in_op(name))?;
    if report.passes == 0 {
        warnings.push(
            "This operation found nothing to finish. No part of the model lies within the \
             boundary and the slopes set."
                .into(),
        );
    }
    sampling_warnings(&report.sweep, warnings);
    ground_warnings(&report.faults, warnings);
    if report.unreached > 0 {
        warnings.push(format!(
            "{} of the area could not be reached from its edge, so {} not finished.",
            many(report.unreached, "point", "points"),
            if report.unreached == 1 {
                "it is"
            } else {
                "they are"
            }
        ));
    }
    Ok((path, report.passes, StrategyDetail::Scallop(report)))
}

/// 3D spiral finishing within the sweep, `limit` and where the tool touches
/// the part, in `order`, turning as the operation's direction asks of an
/// inside wall.
pub(super) fn spiral_3d_paths(
    work: &Work<'_>,
    order: PassOrder,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    // Up to a tolerance past where the tool leaves the part, as Scallop's:
    // the surface's own edge, cut at the Bottom, is found exactly.
    let area = past_contact_area(work, limit)?;
    let r = work.resolved;
    let (_, bottom) = r.heights.levels_3d(work.heights);
    let params = Spiral3dParams {
        watch: work.watch.part(0.0, 1.0),
        stepover: r.passes.stepover,
        tolerance: job.tolerance,
        max_cut_step: r.passes.max_cut_step,
        outward: order == PassOrder::InsideOut,
        // Round an inside wall the wall is outside the tool: on its right,
        // to climb with a clockwise spindle, going anticlockwise.
        anticlockwise: r.kept_on_right,
        bottom,
        ..Default::default()
    };
    let seat = work.seat()?;
    let (path, report) = spiral_3d_finish(&seat, &area, &params).map_err(in_op(name))?;
    if report.passes == 0 {
        warnings.push(
            "This operation found nothing to finish. No part of the model lies within the \
             boundary."
                .into(),
        );
    }
    for (name, spiral) in report.named() {
        for said in spiral.said(report.stepover, crate::say::Lengths(work.job.unit)) {
            let named = name.as_ref().map_or(String::new(), |n| format!("{n}: "));
            warnings.push(format!("{named}{} {}", said.summary, said.detail));
        }
    }
    sampling_warnings(&report.sweep, warnings);
    ground_warnings(&report.faults, warnings);
    Ok((path, report.passes, StrategyDetail::Spiral3d(report)))
}

/// Grain finishing over the 3D spiral's area, its split `split` degrees: or,
/// where the stock gives no grain, nothing, the report saying so for the
/// checks to refuse it.
pub(super) fn grain_paths(
    work: &Work<'_>,
    split: f64,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    let grain = match work.grain() {
        Level::One(Some(grain)) => grain,
        other => {
            let refused = if other == Level::Differs {
                Refused::GrainDiffers
            } else {
                Refused::NoGrain
            };
            let report = crate::strategy::grain_finish::GrainFinishReport {
                refused: Some(refused),
                ..Default::default()
            };
            return Ok((RatedPath::new(), 0, StrategyDetail::GrainFinish(report)));
        }
    };
    // As the 3D spiral's, whose rings it cuts.
    let area = past_contact_area(work, limit)?;
    let r = work.resolved;
    let (_, bottom) = r.heights.levels_3d(work.heights);
    let params = GrainFinishParams {
        watch: work.watch.part(0.0, 1.0),
        stepover: r.passes.stepover,
        tolerance: job.tolerance,
        max_cut_step: r.passes.max_cut_step,
        split: split.to_radians(),
        grain,
        // Round an inside wall the wall is outside the tool, as a 3D
        // spiral's.
        anticlockwise: r.kept_on_right,
        bottom,
        ..Default::default()
    };
    let seat = work.seat()?;
    let (path, report) = grain_finish(&seat, &area, &params).map_err(in_op(name))?;
    if report.passes == 0 && report.refused.is_none() {
        warnings.push(
            "This operation found nothing to finish. No part of the model lies within the \
             boundary."
                .into(),
        );
    }
    sampling_warnings(&report.lines, warnings);
    for (k, ring) in report.rings.iter().enumerate() {
        for (name, spiral) in ring.named() {
            for said in spiral.said(ring.stepover, crate::say::Lengths(work.job.unit)) {
                let named = name.as_ref().map_or(String::new(), |n| format!("{n}: "));
                warnings.push(format!(
                    "Steep ring {}: {named}{} {}",
                    k + 1,
                    said.summary,
                    said.detail
                ));
            }
        }
        sampling_warnings(&ring.sweep, warnings);
        ground_warnings(&ring.faults, warnings);
    }
    Ok((path, report.passes, StrategyDetail::GrainFinish(report)))
}

/// Rings round the walls passes laid over the part leave out, up to `slope_to`: a
/// level each stepover down them, times the sine of that slope, so the rings
/// are no further apart along the surface than the passes, from the top to the
/// bottom. Over `band`, where the surface the tool's centre rides is steeper
/// than a plunge, grown by the tool's radius so they overlap the passes either
/// side, and along where the part ends below an edge, at every slope there:
/// the band is the passes' own judgement of what they leave, gaps it closed
/// included, so the rings cut all of that and the passes none of it. Kept to the sweep and
/// `limit` as contour finishing is, not to where the tool touches the part,
/// whose edge a ring beside a wall runs right along. The rings, and how many.
fn steep_walls(
    work: &Work<'_>,
    limit: Option<&Region>,
    band: &Region,
    (direction, slope_to): (CutDirection, f64),
) -> Result<(RatedPath, u64), RunError> {
    let (job, name) = (work.job, work.name);
    let steep = PLUNGE_RATIO.atan();
    if slope_to <= steep {
        return Ok((RatedPath::new(), 0));
    }
    // As contour finishing finds its walls: coarser bands are enough to find
    // them, since every point of a ring is pulled onto the part exactly.
    let coarse = (10.0 * job.tolerance)
        .min(work.tool.max_radius() / 4.0)
        .max(job.tolerance);
    let mut reach = work.reach(coarse)?;
    // The band the passes leave, grown to overlap them; and where the part
    // ends below an edge, which the passes stop at: within the tool's width
    // inside where it stops touching the part, and a little past, where the
    // lowest rings run. `touched` is drawn a tolerance short of that, its arcs
    // as chords inside them, so it is grown by two to be past it all along.
    let radius = work.widest();
    let overlap = band.offset(radius, job.tolerance);
    let touched = work.contact()?;
    let edge = touched
        .offset(2.0 * job.tolerance, 0.1 * job.tolerance)
        .difference(&touched.offset(-2.0 * radius, job.tolerance))
        .map_err(in_op(name))?;
    let area = finish_area(work, limit, false)?
        .intersection(&overlap.union(&edge).map_err(in_op(name))?)
        .map_err(in_op(name))?;
    let (top, bottom) = work.resolved.heights.levels_3d(work.heights);
    let params = WaterlineParams {
        watch: work.watch.part(PASSES_SHARE, 1.0),
        stepdown: work.resolved.passes.stepover * steep.sin(),
        top,
        bottom,
        // A ring at each flat face as well, as contour finishing has: the
        // floor beside a wall is the rings' where the band takes it in, as in
        // a channel narrower than the tool's width twice over, and a ring a
        // level above it leaves a step on it.
        flats: work.flat_levels(Flats::All),
        tolerance: job.tolerance,
        direction,
        climb_right: work.clockwise(),
        order: ContourOrder::ByDepth,
        slope_from: 0.0,
        slope_to,
        ramp: None,
        walls: None,
    };
    let (path, report) =
        waterline(&mut reach, &work.seat()?, &area, &params).map_err(in_op(name))?;
    Ok((path, report.passes))
}

/// Contour finishing: a waterline round the part at each level, within the
/// sweep and `limit`.
pub(super) fn contour_paths(
    work: &Work<'_>,
    (direction, order): (CutDirection, ContourOrder),
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    // The region need only find the walls: every point of a pass is pulled onto
    // the part exactly. Coarser bands, ten tolerances or a quarter of the tool,
    // make it an order of magnitude cheaper, and miss only gaps narrower than
    // that the tool would have squeezed into.
    let coarse = (10.0 * job.tolerance)
        .min(work.tool.max_radius() / 4.0)
        .max(job.tolerance);
    let mut reach = work.round_fixtures(work.reach(coarse)?)?;
    let area = finish_area(work, limit, false)?;
    let r = work.resolved;
    let (top, bottom) = r.heights.levels_3d(work.heights);
    let [slope_from, slope_to] = r.slopes;
    let params = WaterlineParams {
        watch: work.watch.clone(),
        // Checked with the job: it always has one.
        stepdown: r.passes.stepdown.unwrap_or(f64::NAN),
        top,
        bottom,
        flats: work.flat_levels(Flats::All),
        tolerance: job.tolerance,
        direction,
        climb_right: r.tool.clockwise,
        order,
        slope_from: slope_from.to_radians(),
        slope_to: slope_to.to_radians(),
        // Down the wall from level to level, a smooth transition, where it may
        // stay down at all.
        ramp: (r.linking.stay_down > 0.0).then(|| r.linking.ramp_angle.to_radians()),
        walls: work.walls(),
    };
    // Finishing passes, where asked: each a stepover further off the walls,
    // the tool grown by as much to find it.
    let finishing = match r.passes.finishing {
        Some(f) => {
            let off = (1..=f.passes)
                .rev()
                .map(|k| {
                    let d = f64::from(k) * f.stepover;
                    let grown = EffectiveTool::of(
                        work.tool.base(),
                        *work.tool.allowance() + Allowance::new(d, 0.0)?,
                    )?;
                    Ok((d, work.seat_of(&grown)?))
                })
                .collect::<Result<Vec<_>, RunError>>()?;
            Some(WallFinishing {
                off,
                repeat: f.repeat,
            })
        }
        None => None,
    };
    let (path, report) = finished_waterline(
        &mut reach,
        &work.seat()?,
        &area,
        &params,
        finishing.as_ref(),
    )
    .map_err(in_op(name))?;
    if report.passes == 0 {
        warnings.push(
            "This operation found nothing to finish. No wall lies within the boundary, the \
             heights and the slopes set."
                .into(),
        );
    }
    Ok((path, report.passes, StrategyDetail::Contour(report)))
}

/// Ramp finishing: each wall gone down without stopping, a stepdown each time
/// round, within the sweep and `limit`, from contour finishing's rings
/// ([decision 0027]).
///
/// [decision 0027]: ../../../../../docs/decisions/0027-ramp.md
pub(super) fn ramp_paths(
    work: &Work<'_>,
    (direction, flat_areas): (CutDirection, bool),
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    // Drawn at three tolerances, not contour finishing's ten: every point of
    // a ring is pulled onto the part either way, but which rings there are
    // says where a wall goes on down, and the coarser region closes gaps the
    // tool fits through, joining walls that are apart: on `ops_3d`, the
    // 0.11 mm between the dome's foot and the pocket's fillets at Z10
    // (decision 0027). At three, a ball's region has a third of the bands it
    // would at one, and overstates by about three tolerances.
    let fine = (3.0 * job.tolerance)
        .min(work.tool.max_radius() / 4.0)
        .max(job.tolerance);
    let mut reach = work.round_fixtures(work.reach(fine)?)?;
    let area = finish_area(work, limit, false)?;
    let (top, bottom) = work.resolved.heights.levels_3d(work.heights);
    let (slope_from, slope_to) = work.slopes();
    let params = RampParams {
        watch: work.watch.clone(),
        // Checked with the job: it always has one.
        stepdown: work.resolved.passes.stepdown.unwrap_or(f64::NAN),
        top,
        bottom,
        flats: work.flat_levels(Flats::all_if(flat_areas)),
        tolerance: job.tolerance,
        direction,
        climb_right: work.clockwise(),
        slope_from,
        slope_to,
        // The linking's ramp angle: the steepest the tool
        // goes down a wall, where a stepdown each time round would be
        // steeper.
        ramp: work.resolved.linking.ramp_angle.to_radians(),
        walls: work.walls(),
    };
    let (path, report) = ramp(&mut reach, &work.seat()?, &area, &params).map_err(in_op(name))?;
    if report.passes == 0 {
        warnings.push(
            "This operation found nothing to finish. No wall lies within the boundary, the \
             heights and the slopes set."
                .into(),
        );
    }
    Ok((path, report.passes, StrategyDetail::Ramp(report)))
}

/// What a pencil is asked: which way its lines cut, its bitangency angle in
/// degrees, its overthickness and how many stepovers beside its lines.
pub(super) struct PencilAsked {
    pub(super) direction: CutDirection,
    pub(super) bitangency_angle: f64,
    pub(super) overthickness: f64,
    pub(super) stepovers: u32,
}

/// Pencil finishing: the tool run along where it touches the part in two
/// places at once, within the sweep, `limit` and where it touches the part
/// ([decision 0028]).
///
/// [decision 0028]: ../../../../../docs/decisions/0028-pencil.md
pub(super) fn pencil_paths(
    work: &Work<'_>,
    asked: &PencilAsked,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    let area = finish_area(work, limit, true)?;
    // The lines are found for the tool grown all round by the overthickness,
    // on top of its stock to leave, and cut with the tool as it cuts.
    let stock = work.tool.allowance();
    let finder = EffectiveTool::of(
        work.tool.base(),
        Allowance::new(
            stock.radial() + asked.overthickness,
            stock.axial() + asked.overthickness,
        )?,
    )?;
    let finder = work.seat_of(&finder)?;
    let params = PencilParams {
        watch: work.watch.clone(),
        tolerance: job.tolerance,
        bitangency: asked.bitangency_angle.to_radians(),
        direction: asked.direction,
        climb_right: work.clockwise(),
        stepovers: asked.stepovers,
        stepover: work.resolved.passes.stepover,
        max_cut_step: work.resolved.passes.max_cut_step,
        ..Default::default()
    };
    let (path, report) = pencil(&work.seat()?, &finder, &area, &params).map_err(in_op(name))?;
    if report.passes == 0 {
        warnings.push(
            "This operation found nothing to finish. There is no inside corner within the \
             boundary at the angle set."
                .into(),
        );
    }
    sampling_warnings(&report.sweep, warnings);
    Ok((path, report.passes, StrategyDetail::Pencil(report)))
}

/// Flat finishing: each flat face it machines between the top and bottom
/// cleared at its height, within the sweep and `limit`.
pub(super) fn flat_paths(
    work: &Work<'_>,
    order: PassOrder,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    let mut reach = work.round_fixtures(work.reach(job.tolerance)?)?;
    let area = finish_area(work, limit, false)?;
    let (top, bottom) = work.resolved.heights.levels_3d(work.heights);
    let slack = job.tolerance;
    let params = FlatParams {
        watch: work.watch.clone(),
        stepover: work.resolved.passes.stepover,
        tolerance: job.tolerance,
        flats: work
            .flat_levels(Flats::Machined)
            .into_iter()
            .filter(|z| (bottom - slack..=top + slack).contains(z))
            .collect(),
        kept_on_right: work.kept_on_right(),
        order,
        min_ring_length: 2.0 * job.tolerance,
    };
    let (path, report) = flat_finish(&mut reach, &area, &params).map_err(in_op(name))?;
    if report.passes == 0 {
        warnings.push(if report.flats == 0 {
            "This operation found nothing to finish. The model has no flat face between the \
             Top and the Bottom."
                .into()
        } else {
            "This operation found nothing to finish. No flat face within the boundary has room \
             for the tool."
                .into()
        });
    }
    Ok((path, report.passes, StrategyDetail::Flat(report)))
}

/// A pattern about a centre's centre, and its inner and outer radii, as they
/// resolve: as given, or the middle of `area` and out to all of it.
pub(super) fn centred(
    area: &Region,
    (centre, inner, outer): (Centre, f64, Reaching),
) -> Option<Centred> {
    let bounds = area.bounds()?;
    let centre = match centre {
        Centre::Given([x, y]) => dvec2(x, y),
        Centre::AreasMiddle | Centre::FurthestInside => (bounds.0 + bounds.1) / 2.0,
    };
    let outer = match outer {
        Reaching::Given(outer) => outer,
        Reaching::WholeArea => reaching(centre, bounds),
    };
    (outer > inner).then_some(Centred {
        centre,
        inner,
        outer,
    })
}

/// What differs between the strategies that lay their passes out as curves
/// seen from above and drop them onto the part ([`dropped`]).
struct Dropping {
    /// Distance between neighbouring passes, or, of curves that have none,
    /// between the places each is first asked at.
    stepover: f64,
    /// How far above where the tool rests on the part they are cut.
    raise: f64,
    /// Whether they leave the steep ground to rings round the walls
    /// ([`steep_band_of`]), as a pattern laid over the whole area does; curves
    /// picked, and passes between them, go where they were picked to go.
    walls: bool,
    /// What there is none of, said where nothing was cut.
    nothing: &'static str,
}

impl Dropping {
    /// A pattern laid over the area for `work`'s operation.
    fn pattern(work: &Work<'_>) -> Self {
        Self {
            stepover: work.resolved.passes.stepover,
            raise: 0.0,
            walls: true,
            nothing: "No part of the model lies within the boundary and the slopes set.",
        }
    }
}

/// `curves`, laid out seen from above, dropped onto the part and cut along
/// where the tool rests there, within `area` and the slopes set; `limit` is
/// what the rings round the walls are kept to, where there are any. What that
/// found to say is added to `warnings`.
fn dropped(
    work: &Work<'_>,
    (area, limit): (&Region, Option<&Region>),
    curves: &[Curve],
    how: &Dropping,
    warnings: &mut Vec<String>,
) -> Result<(RatedPath, ProjectReport), RunError> {
    let name = work.name;
    let (slope_from, slope_to) = work.slopes();
    let (band, watch) = if how.walls {
        let band = steep_band_of(work, limit, slope_to)?;
        (band, work.watch.part(BAND_SHARE, PASSES_SHARE))
    } else {
        (None, work.watch.clone())
    };
    let kept = match &band {
        Some(band) => area.difference(band).map_err(in_op(name))?,
        None => area.clone(),
    };
    let params = ProjectParams {
        watch,
        stepover: how.stepover,
        tolerance: work.job.tolerance,
        max_cut_step: work.resolved.passes.max_cut_step,
        slope_from,
        slope_to,
        raise: how.raise,
    };
    let (mut path, mut report) =
        project(&work.seat()?, &kept, curves, &params).map_err(in_op(name))?;
    report.walls = with_walls(work, limit, band.as_ref(), slope_to, &mut path)?;
    report.passes += report.walls;
    if report.passes == 0 {
        warnings.push(format!(
            "This operation found nothing to finish. {}",
            how.nothing
        ));
    }
    sampling_warnings(&report.sweep, warnings);
    Ok((path, report))
}

/// Project finishing: `curves`, picked on the part, each dropped onto it and
/// cut along where the tool rests there, raised by `axial_offset`, within the
/// sweep, `limit` and where the tool touches the part ([decision 0029]).
///
/// [decision 0029]: ../../../../../docs/decisions/0029-project.md
pub(super) fn project_paths(
    work: &Work<'_>,
    (direction, axial_offset): (ProjectDirection, f64),
    (limit, curves): (Option<&Region>, &[Picked]),
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let area = finish_area(work, limit, true)?;
    let laid = picked_lines(curves, work.job.tolerance, direction);
    let how = Dropping {
        // A curve has no stepover: each is seeded every quarter of the
        // tool's width, as a link over the part is, so nothing that narrow
        // is passed over, and refined from there to the tolerance.
        stepover: (0.5 * work.tool.max_radius()).max(work.job.tolerance),
        raise: axial_offset,
        walls: false,
        nothing: "None of the picked curves passes over the model within the boundary and the \
                  slopes set.",
    };
    let (path, report) = dropped(work, (&area, limit), &laid, &how, warnings)?;
    Ok((path, report.passes, StrategyDetail::Project(report)))
}

/// Morph finishing: passes between the two `curves` picked on the part, each
/// a step of the way from the one to the other, dropped onto the part within
/// the sweep, `limit` and where the tool touches the part ([decision 0030]).
///
/// [decision 0030]: ../../../../../docs/decisions/0030-morph.md
pub(super) fn morph_paths(
    work: &Work<'_>,
    direction: ProjectDirection,
    (limit, curves): (Option<&Region>, &[Picked]),
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let area = finish_area(work, limit, true)?;
    let how = Dropping {
        walls: false,
        nothing: "No pass between the picked curves passes over the model within the boundary \
                  and the slopes set.",
        ..Dropping::pattern(work)
    };
    let (laid, widest) = passes_between(curves, work.job.tolerance, how.stepover, direction)
        .map_err(in_op(work.name))?;
    let (path, cut) = dropped(work, (&area, limit), &laid, &how, warnings)?;
    let report = MorphCurvesReport {
        laid: laid.len() as u64,
        widest,
        cut,
    };
    Ok((path, cut.passes, StrategyDetail::Morph(report)))
}

/// Spiral finishing within the sweep, `limit` and where the tool touches the
/// part.
pub(super) fn spiral_paths(
    work: &Work<'_>,
    circle: (Centre, f64, Reaching),
    order: PassOrder,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let area = finish_area(work, limit, true)?;
    let curves = match centred(&area, circle) {
        Some(on) => {
            let (outward, ccw) = work.turning(order);
            spiral(
                &on,
                work.resolved.passes.stepover,
                work.job.tolerance,
                outward,
                ccw,
            )
            .map_err(in_op(name))?
        }
        None => Vec::new(),
    };
    let how = Dropping::pattern(work);
    let (path, report) = dropped(work, (&area, limit), &curves, &how, warnings)?;
    Ok((path, report.passes, StrategyDetail::Spiral(report)))
}

/// Radial finishing within the sweep, `limit` and where the tool touches the
/// part.
pub(super) fn radial_paths(
    work: &Work<'_>,
    circle: (Centre, f64, Reaching),
    (angle_from, angle_to, direction): (f64, f64, RadialDirection),
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let area = finish_area(work, limit, true)?;
    let curves = match centred(&area, circle) {
        Some(on) => radial(
            &on,
            work.resolved.passes.stepover,
            (angle_from.to_radians(), angle_to.to_radians()),
            direction,
        )
        .map_err(in_op(name))?,
        None => Vec::new(),
    };
    let how = Dropping::pattern(work);
    let (path, report) = dropped(work, (&area, limit), &curves, &how, warnings)?;
    Ok((path, report.passes, StrategyDetail::Radial(report)))
}

/// Morphed spiral finishing within the sweep, `limit` and where the tool
/// touches the part.
pub(super) fn morphed_spiral_paths(
    work: &Work<'_>,
    centre: Centre,
    order: PassOrder,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let area = finish_area(work, limit, true)?;
    let (outward, ccw) = work.turning(order);
    let params = MorphParams {
        stepover: work.resolved.passes.stepover,
        centre: match centre {
            Centre::Given([x, y]) => Some(dvec2(x, y)),
            Centre::AreasMiddle | Centre::FurthestInside => None,
        },
        outward,
        ccw,
        ..Default::default()
    };
    let (curves, pattern) = morphed_spiral(&area, &params).map_err(in_op(name))?;
    if pattern.uneven() {
        warnings.push(format!(
            "The spiral's turns are up to {} apart, more than the stepover. The boundary is too \
             far from its centre in places for one spiral to cover evenly.",
            crate::say::Lengths(work.job.unit).len(pattern.widest, 3)
        ));
    }
    let how = Dropping::pattern(work);
    let (path, cut) = dropped(work, (&area, limit), &curves, &how, warnings)?;
    Ok((
        path,
        cut.passes,
        StrategyDetail::MorphedSpiral(MorphedSpiralReport { pattern, cut }),
    ))
}
