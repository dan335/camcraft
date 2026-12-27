//! One row for each strategy: the function that makes its paths, and what it
//! reports having made none.
//!
//! What else is said of a strategy is in its row of
//! [`Uses`](camcraft_job::Uses) ([`StrategySpec::uses`]); this is the part of
//! the row that needs the run's own types. An operation's paths are made by
//! the function its strategy's row names, and nowhere else does the run go
//! over the strategies one by one: adding one is adding its row here, its row
//! of `Uses`, and its function ([decision 0127]).
//!
//! [decision 0127]: ../../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use camcraft_sim::stock::Stock;

use super::*;

/// What makes a strategy's paths: operation `work`'s, to `target`, before
/// they are kept to its heights and faces, ordered and linked; over `stock`,
/// the material as it stands, read only by a strategy that clears what was
/// left; what is worth a person's attention added to `warnings`.
pub(in crate::run) type PathsOf =
    fn(&Work<'_>, &Target, &Stock, &mut Vec<String>) -> Result<Paths, RunError>;

/// One strategy's row.
#[derive(Clone, Copy)]
pub(in crate::run) struct Recipe {
    /// What makes its paths.
    pub(in crate::run) paths: PathsOf,
    /// What it reports having made no paths, as its run would have resolved
    /// it where it names a tool the job has.
    pub(in crate::run) nothing: fn(Option<&Resolved>) -> StrategyDetail,
}

/// The row of `strategy`. Every strategy has one: the match names them all,
/// so a new one is not built until it is given its row.
pub(in crate::run) fn recipe(strategy: &StrategySpec) -> Recipe {
    let row = |paths: PathsOf, nothing: fn(Option<&Resolved>) -> StrategyDetail| Recipe {
        paths,
        nothing,
    };
    match strategy {
        StrategySpec::Parallel { .. } => {
            row(parallel, |_| StrategyDetail::Parallel(Default::default()))
        }
        StrategySpec::Scallop { .. } => {
            row(scallop, |_| StrategyDetail::Scallop(Default::default()))
        }
        StrategySpec::Spiral3d { .. } => {
            row(spiral_3d, |_| StrategyDetail::Spiral3d(Default::default()))
        }
        StrategySpec::GrainFinish { .. } => {
            row(grain, |_| StrategyDetail::GrainFinish(Default::default()))
        }
        StrategySpec::Contour { .. } => {
            row(contour, |_| StrategyDetail::Contour(Default::default()))
        }
        StrategySpec::Ramp { .. } => row(ramp, |_| StrategyDetail::Ramp(Default::default())),
        StrategySpec::Pencil { .. } => {
            row(pencil_lines, |_| StrategyDetail::Pencil(Default::default()))
        }
        StrategySpec::Project { .. } => row(project_along, |_| {
            StrategyDetail::Project(Default::default())
        }),
        StrategySpec::Morph { .. } => row(morph, |_| StrategyDetail::Morph(Default::default())),
        StrategySpec::Flat { .. } => row(flat, |_| StrategyDetail::Flat(Default::default())),
        StrategySpec::Spiral { .. } => row(spiral_pattern, |_| {
            StrategyDetail::Spiral(Default::default())
        }),
        StrategySpec::Radial { .. } => row(radial_pattern, |_| {
            StrategyDetail::Radial(Default::default())
        }),
        StrategySpec::MorphedSpiral { .. } => row(morphed_spiral_pattern, |_| {
            StrategyDetail::MorphedSpiral(Default::default())
        }),
        StrategySpec::PocketClearing { .. } => row(pocket_clearing_levels, |_| {
            StrategyDetail::PocketClearing(Default::default())
        }),
        StrategySpec::Adaptive { .. } => {
            row(adaptive, |_| StrategyDetail::Adaptive(Default::default()))
        }
        StrategySpec::Profile { .. } => {
            row(planar, |_| StrategyDetail::Profile(Default::default()))
        }
        StrategySpec::Pocket { .. } => row(planar, |_| StrategyDetail::Pocket(Default::default())),
        StrategySpec::Face { .. } => row(facing, |_| StrategyDetail::Face(Default::default())),
        StrategySpec::Drill { .. } => row(drill, |r| StrategyDetail::Drill(no_holes(r))),
        StrategySpec::Bore { .. } => row(bore, |_| StrategyDetail::Bore(RoundReport::default())),
        StrategySpec::Circular { .. } => row(circular, |_| {
            StrategyDetail::Circular(RoundReport::default())
        }),
        StrategySpec::Thread { .. } => row(thread, |_| StrategyDetail::Thread(Default::default())),
        StrategySpec::Slot { .. } => row(slot, |_| StrategyDetail::Slot(SlotReport::default())),
        StrategySpec::Trace { .. } => row(trace, |_| StrategyDetail::Trace(TraceReport::default())),
        StrategySpec::Chamfer2d { .. } => {
            row(chamfer, |_| StrategyDetail::Chamfer2d(Default::default()))
        }
        StrategySpec::Engrave { .. } => {
            row(engrave, |_| StrategyDetail::Engrave(Default::default()))
        }
        StrategySpec::Adaptive2d { .. } => row(adaptive_2d, |_| {
            StrategyDetail::Adaptive2d(Default::default())
        }),
    }
}

/// What a row's function says of an operation that resolved to another
/// strategy's settings than its own: a fault in camcraft, said rather than
/// left to make paths from settings that are not its own. Never, while
/// [`Operation::resolve`](camcraft_job::Operation::resolve) gives each strategy
/// its own, which the table's test holds.
fn not_its_own(work: &Work<'_>) -> RunError {
    RunError::NotItsOwn {
        op: work.name.to_owned(),
        strategy: work.strategy,
    }
}

fn adaptive(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Adaptive {
        direction,
        flat_areas,
        machine_cavities,
        min_cutting_radius,
        order,
        rest_machining,
        ignore_stock_less_than,
        min_flat_stepdown,
        min_axial_engagement,
        shallow_areas,
        min_shallow_stepdown,
        max_shallow_stepover,
        slot_clearing,
        stay_down_level,
        stay_down_clearance,
        lift_height,
        feed_from_cut,
        machine,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    adaptive_paths(
        work,
        AdaptiveAsked {
            shared: AdaptiveShared {
                direction,
                min_cutting_radius,
                slot_clearing,
                stay_down_level,
                stay_down_clearance,
                lift_height,
                feed_from_cut,
                machine,
            },
            flat_areas,
            machine_cavities,
            order,
            rest_machining,
            ignore_stock_less_than,
            min_flat_stepdown,
            min_axial_engagement,
            shallow_areas,
            min_shallow_stepdown,
            max_shallow_stepover,
        },
        limit,
        warnings,
    )
}

fn adaptive_2d(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Adaptive2d {
        direction,
        min_cutting_radius,
        even_stepdowns,
        order,
        slot_clearing,
        stay_down_level,
        stay_down_clearance,
        lift_height,
        feed_from_cut,
        machine,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    adaptive_2d_paths(
        work,
        Adaptive2dAsked {
            shared: AdaptiveShared {
                direction,
                min_cutting_radius,
                slot_clearing,
                stay_down_level,
                stay_down_clearance,
                lift_height,
                feed_from_cut,
                machine,
            },
            even_stepdowns,
            order,
        },
        target.areas(),
        warnings,
    )
}

fn spiral_3d(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Spiral3d { order, .. } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    spiral_3d_paths(work, order, limit, warnings)
}

fn grain(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::GrainFinish { split, .. } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    grain_paths(work, split, limit, warnings)
}

fn contour(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Contour { direction, order } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    contour_paths(work, (direction, order), limit, warnings)
}

fn facing(
    work: &Work<'_>,
    _target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Face {
        angle,
        direction,
        pass_extension,
        stock_offset,
        padding_left,
        padding_right,
        padding_front,
        padding_back,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    face_paths(
        work,
        (angle, direction),
        (
            pass_extension,
            stock_offset,
            Padding {
                left: padding_left,
                right: padding_right,
                front: padding_front,
                back: padding_back,
            },
        ),
        warnings,
    )
}

fn drill(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Drill { .. } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    drill_paths(work, target.holes(), warnings)
}

fn parallel(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Parallel { angle } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    parallel_paths(work, angle, limit, warnings)
}

fn scallop(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Scallop { direction, order } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    scallop_paths(work, (direction, order), limit, warnings)
}

fn ramp(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Ramp {
        direction,
        flat_areas,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    ramp_paths(work, (direction, flat_areas), limit, warnings)
}

fn pencil_lines(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Pencil {
        direction,
        bitangency_angle,
        overthickness,
        stepovers,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    pencil_paths(
        work,
        &PencilAsked {
            direction,
            bitangency_angle,
            overthickness,
            stepovers,
        },
        limit,
        warnings,
    )
}

fn project_along(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Project {
        direction,
        axial_offset,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    project_paths(
        work,
        (direction, axial_offset),
        (limit, target.curves()),
        warnings,
    )
}

fn morph(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Morph { direction } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    morph_paths(work, direction, (limit, target.curves()), warnings)
}

fn flat(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Flat { order, .. } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    flat_paths(work, order, limit, warnings)
}

fn spiral_pattern(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Spiral {
        centre,
        inner_radius,
        outer_radius,
        order,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    spiral_paths(
        work,
        (centre, inner_radius, outer_radius),
        order,
        limit,
        warnings,
    )
}

fn radial_pattern(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Radial {
        centre,
        inner_radius,
        outer_radius,
        angle_from,
        angle_to,
        direction,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    radial_paths(
        work,
        (centre, inner_radius, outer_radius),
        (angle_from, angle_to, direction),
        limit,
        warnings,
    )
}

fn morphed_spiral_pattern(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::MorphedSpiral { centre, order, .. } = work.resolved.own else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    morphed_spiral_paths(work, centre, order, limit, warnings)
}

fn pocket_clearing_levels(
    work: &Work<'_>,
    target: &Target,
    stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::PocketClearing {
        min_ring_length,
        flat_areas,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    let limit = target.limit();
    pocket_clearing_paths(work, min_ring_length, flat_areas, limit, stock, warnings)
}

fn planar(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (Own::Profile { .. } | Own::Pocket { .. }) = work.resolved.own else {
        return Err(not_its_own(work));
    };
    planar_paths(work, target.areas(), warnings)
}

fn bore(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Bore {
        down,
        stepovers,
        repeat,
        lead_to_center,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    bore_paths(
        work,
        down,
        RoundAsked {
            stepovers,
            repeat,
            lead_to_center,
        },
        target.rounds(),
        warnings,
    )
}

fn circular(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Circular {
        stepovers,
        repeat,
        even_stepdowns,
        lead_to_center,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    circular_paths(
        work,
        RoundAsked {
            stepovers,
            repeat,
            lead_to_center,
        },
        even_stepdowns,
        target.rounds(),
        warnings,
    )
}

fn thread(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Thread {
        pitch,
        pitch_diameter_offset,
        hand,
        stepovers,
        helical_leads,
        lead_to_center,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    thread_paths(
        work,
        ThreadAsked {
            pitch,
            offset: pitch_diameter_offset,
            hand,
            stepovers,
            helical: helical_leads,
            lead_to_center,
        },
        target.rounds(),
        warnings,
    )
}

fn slot(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    _warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Slot {
        backoff_distance,
        ramp_clearance_height,
        repeat,
        ramp_stepdown,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    slot_paths(
        work,
        (backoff_distance, ramp_clearance_height, repeat),
        ramp_stepdown,
        target.slots(),
    )
}

fn trace(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Trace {
        compensation,
        axial_offset,
        pass_extension,
        max_angle,
        stepdowns,
        order,
        both_ways,
        repeat,
        preserve_order,
        ..
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    trace_paths(
        work,
        TraceAsked {
            beside: match compensation {
                Compensation::Center => Beside::On,
                Compensation::Left => Beside::Left,
                Compensation::Right => Beside::Right,
            },
            axial_offset,
            pass_extension,
            max_angle,
            stepdowns,
            by_depth: order == ContourOrder::ByDepth,
            both_ways,
            repeat,
            preserve_order,
        },
        target.curves(),
        warnings,
    )
}

fn chamfer(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Chamfer2d {
        width,
        tip_offset,
        clearance,
        finishing_overlap,
        preserve_order,
        lead,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    chamfer_paths(
        work,
        ChamferAsked {
            width,
            tip_offset,
            clearance,
            finishing_overlap,
            preserve_order,
            lead,
        },
        target.chamfers().ok_or_else(|| {
            in_op(work.name)(camcraft_strategy::chamfer::ChamferError::NothingPicked)
        })?,
        warnings,
    )
}

fn engrave(
    work: &Work<'_>,
    target: &Target,
    _stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let Own::Engrave {
        depth,
        sharp_corner_angle,
    } = work.resolved.own
    else {
        return Err(not_its_own(work));
    };
    engrave_paths(
        work,
        EngraveAsked {
            depth,
            sharp_corner_angle,
        },
        target.engravings().ok_or_else(|| {
            in_op(work.name)(camcraft_strategy::engrave::EngraveError::NothingPicked)
        })?,
        warnings,
    )
}
