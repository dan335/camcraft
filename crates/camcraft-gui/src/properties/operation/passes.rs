//! An operation's Passes tab: how its strategy lays its passes out, how far
//! apart they are, the levels it cuts in, the stock it leaves and its tabs.

use camcraft_core::job::entries::{self, Entry};
use camcraft_core::job::{
    Compensation, ContourOrder, CutDirection, Depths, FINISHING_PASSES, FaceDirection,
    HolderClearance, HolderMode, Leave, LengthUnit, Links, Operation, Own, PassOrder, Passes,
    ProjectDirection, RadialDirection, Resolved, SpindleDirection, StandIn, StockToLeave,
    StrategySpec, TabShape, Tabs, ThreadHand, Uses, starting,
};
use eframe::egui;

use crate::browser::strategy_label;
use crate::help::topics::passes as pass;
use crate::help::{Help, Topic};
use crate::ui::field;
use crate::ui::field::choice;
use crate::ui::form::Form;
use crate::ui::measure::{Measure, follow_radial};
use crate::ui::theme;
use crate::ui::typed;

use super::left_out;
use crate::ui::widgets::{self, form, hint};

/// What `entry`'s setting left out is, in its entry's words ([`entries`]),
/// the same for every operation: the panel says these, and what they come
/// to after.
fn words_of(entry: &entries::Entry) -> &'static str {
    entry.words().unwrap_or_default()
}

/// How the operation's passes are laid out. A value left out says what it
/// comes to for the tool chosen, `diameter` across, as the run would use it,
/// `r`. *Use grain direction* is offered only where `grained`: the setup's
/// stock gives a grain and is not a metal.
pub(super) fn passes(
    ui: &mut egui::Ui,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    d: &mut Form<Operation>,
    (least, diameter, spindle, stand_in): (StockToLeave, Option<f64>, SpindleDirection, StandIn),
    grained: bool,
) {
    let uses = op.strategy.uses();
    form(ui, "passes", |ui| {
        strategy_rows(ui, d, m, (op, r), (spindle, diameter));
        stepover_rows(ui, d, m, (op, uses), diameter);
    });
    if uses.depths != Depths::None {
        widgets::section(ui, "Multiple depths");
        multiple_depths(ui, d, m, op, stand_in);
    }
    if uses.stock_to_leave != Leave::None {
        widgets::section(ui, "Stock to leave");
        stock_to_leave(ui, d, m, (op, r), least);
    }
    if uses.tabs {
        widgets::section(ui, "Tabs");
        tabs(ui, d, m, &mut op.passes.tabs);
    }
    if uses.finishing {
        widgets::section(ui, "Finishing passes");
        // A bore's is one pass, at the cutting feed, its last pass repeated
        // by its own Repeat Passes, above: it has only a stepover.
        let bore = matches!(op.strategy, StrategySpec::Bore { .. });
        finishing(ui, d, m, (&mut op.passes, r), diameter, bore);
    }
    if let Some(modes) = holder_modes(&op.strategy) {
        widgets::section(ui, "Shaft and holder");
        holder(ui, d, m, &mut op.passes.holder, modes);
    }
    if uses.smoothing {
        widgets::section(ui, "Smoothing");
        smoothing(ui, d, m, &mut op.passes);
    }
    if uses.feed_optimization {
        widgets::section(ui, "Feed optimization");
        feed_optimization(ui, d, m, (&mut op.passes, r), diameter);
    }
    if uses.grain && grained {
        widgets::section(ui, "Grain");
        grain(ui, d, m, &mut op.passes);
    }
}

/// *Use grain direction*: ticked to cut for less tear-out by the stock's
/// grain, slower against it, a finish cut both ways turned to climb there,
/// and walls started on long grain; then the feed on the worst stretch.
fn grain(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, passes: &mut Passes) {
    form(ui, "grain", |ui| {
        d.row(ui, &pass::USE_GRAIN, "passes.use_grain", |ui| {
            choice::toggle(ui, &mut passes.use_grain, "for less tear-out");
        });
        widgets::dependent(ui, passes.use_grain, |ui| {
            d.row(
                ui,
                &pass::AGAINST_GRAIN_FEED,
                "passes.against_grain_feed",
                |ui| {
                    ui.add(
                        m.entry(&mut passes.against_grain_feed, &entries::AGAINST_GRAIN_FEED)
                            .step(5.0),
                    );
                    ui.label("of the feed, at worst");
                },
            );
        });
    });
}

/// The rows of `op`'s strategy's own settings, at the top of the tab, in the
/// order each strategy has them. An arm that only lists rows lists them here;
/// one that works something out between them is a function of its own.
fn strategy_rows(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    (spindle, diameter): (SpindleDirection, Option<f64>),
) {
    // A drilling's peck left out, which depends on how it pecks.
    let peck = super::said(&entries::PECK, op);
    match &mut op.strategy {
        StrategySpec::Parallel { angle } => angle_row(ui, d, m, angle),
        // One way round, never both: climbing or not on a wall round a
        // hollow, the other way on one round a boss.
        StrategySpec::Spiral3d { direction, order } => {
            spiral_3d_direction(ui, d, spindle, direction);
            order_row(
                ui,
                d,
                &pass::SPIRAL_3D_ORDER,
                order,
                MIDDLE_OUT_OR_OUTSIDE_IN,
            );
        }
        // Its turns go round one way, as a 3D spiral's.
        StrategySpec::GrainFinish { direction, split } => {
            spiral_3d_direction(ui, d, spindle, direction);
            d.row(ui, &pass::GRAIN_SPLIT, "split", |ui| {
                ui.add(m.entry(split, &entries::SPLIT));
            });
        }
        StrategySpec::Scallop {
            direction,
            order,
            slope_from,
            slope_to,
        } => {
            direction_row(
                ui,
                d,
                &pass::DIRECTION_SCALLOP,
                direction,
                BOTH_WAYS_OR_CLIMB,
            );
            order_row(ui, d, &pass::SCALLOP_ORDER, order, OUTSIDE_IN_OR_INSIDE_OUT);
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::Contour {
            direction,
            order,
            slope_from,
            slope_to,
        } => {
            direction_row(
                ui,
                d,
                &pass::DIRECTION_SCALLOP,
                direction,
                BOTH_WAYS_OR_CLIMB,
            );
            order_row(ui, d, &pass::CONTOUR_ORDER, order, BY_DEPTH_OR_AREA);
            slopes(ui, d, m, slope_from, slope_to);
        }
        // A ramp's direction is climb or conventional only.
        StrategySpec::Ramp {
            direction,
            flat_areas,
            slope_from,
            slope_to,
        } => {
            climb_direction(ui, d, &pass::DIRECTION_2D, direction);
            d.row(ui, &pass::RAMP_FLAT_AREAS, "flat_areas", |ui| {
                choice::toggle(ui, flat_areas, "a level on each flat face");
            });
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::Pencil {
            direction,
            bitangency_angle,
            overthickness,
            stepovers,
        } => {
            direction_row(ui, d, &pass::DIRECTION_PENCIL, direction, BOTH_WAYS_OR_ONE);
            d.row(ui, &pass::BITANGENCY_ANGLE, "bitangency_angle", |ui| {
                ui.add(m.entry(bitangency_angle, &entries::BITANGENCY_ANGLE));
            });
            d.row(ui, &pass::OVERTHICKNESS, "overthickness", |ui| {
                ui.add(m.entry(overthickness, &entries::OVERTHICKNESS));
            });
            d.row(ui, &pass::PENCIL_STEPOVERS, "stepovers", |ui| {
                ui.add(m.entry(stepovers, &entries::PENCIL_STEPOVERS));
            });
        }
        StrategySpec::Project {
            direction,
            axial_offset,
            slope_from,
            slope_to,
        } => {
            direction_row(ui, d, &pass::DIRECTION_PROJECT, direction, PROJECTED_WAYS);
            d.row(ui, &pass::PROJECT_AXIAL_OFFSET, "axial_offset", |ui| {
                ui.add(m.entry(axial_offset, &entries::PROJECT_AXIAL_OFFSET));
            });
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::Morph {
            direction,
            slope_from,
            slope_to,
        } => {
            direction_row(ui, d, &pass::DIRECTION_MORPH, direction, PROJECTED_WAYS);
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::Flat { direction, order } => {
            climb_direction(ui, d, &pass::DIRECTION_2D, direction);
            order_row(ui, d, &pass::SCALLOP_ORDER, order, OUTSIDE_IN_OR_INSIDE_OUT);
        }
        StrategySpec::Spiral {
            centre,
            inner_radius,
            outer_radius,
            direction,
            order,
            slope_from,
            slope_to,
        } => {
            centred(ui, d, m, centre, inner_radius, outer_radius);
            direction_row(
                ui,
                d,
                &pass::DIRECTION_SPIRAL,
                direction,
                BOTH_WAYS_OR_CLIMB,
            );
            order_row(ui, d, &pass::SPIRAL_ORDER, order, OUTSIDE_IN_OR_INSIDE_OUT);
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::Radial {
            centre,
            inner_radius,
            outer_radius,
            angle_from,
            angle_to,
            direction,
            slope_from,
            slope_to,
        } => {
            centred(ui, d, m, centre, inner_radius, outer_radius);
            radial_angles(ui, d, m, angle_from, angle_to);
            direction_row(ui, d, &pass::RADIAL_DIRECTION, direction, RADIAL_WAYS);
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::MorphedSpiral {
            centre,
            direction,
            order,
            slope_from,
            slope_to,
        } => {
            d.row(ui, &pass::MORPH_CENTRE, "centre", |ui| {
                centre_field(ui, m, centre, &entries::MORPH_CENTRE);
            });
            direction_row(
                ui,
                d,
                &pass::DIRECTION_SPIRAL,
                direction,
                BOTH_WAYS_OR_CLIMB,
            );
            order_row(ui, d, &pass::SPIRAL_ORDER, order, OUTSIDE_IN_OR_INSIDE_OUT);
            slopes(ui, d, m, slope_from, slope_to);
        }
        StrategySpec::PocketClearing {
            min_ring_length,
            conventional,
            flat_areas,
        } => {
            climb_or_conventional(ui, d, (&pass::DIRECTION_2D, "conventional"), conventional);
            flat_areas_row(ui, d, flat_areas);
            d.row(ui, &pass::SHORTEST_RING, "min_ring_length", |ui| {
                ui.add(m.entry(min_ring_length, &entries::MIN_RING_LENGTH));
            });
        }
        StrategySpec::Adaptive {
            direction,
            flat_areas,
            machine_cavities,
            min_cutting_radius,
            order,
            slot_clearing,
            min_flat_stepdown,
            ..
        } => {
            min_cutting_radius_row(ui, d, m, min_cutting_radius);
            d.row(ui, &pass::MACHINE_CAVITIES, "machine_cavities", |ui| {
                choice::toggle(ui, machine_cavities, "go down into closed pockets");
            });
            widgets::dependent(ui, *machine_cavities, |ui| {
                slot_clearing_row(ui, d, slot_clearing);
            });
            adaptive_direction_and_order(ui, d, direction, order);
            flat_areas_row(ui, d, flat_areas);
            widgets::dependent(ui, *flat_areas, |ui| {
                d.row(ui, &pass::MIN_FLAT_STEPDOWN, "min_flat_stepdown", |ui| {
                    choice::optional_positive(
                        ui,
                        min_flat_stepdown,
                        0.5,
                        words_of(&entries::MIN_FLAT_STEPDOWN),
                        |ui, v| {
                            ui.add(m.entry(v, &entries::MIN_FLAT_STEPDOWN));
                        },
                    );
                });
            });
        }
        // 2D adaptive: no flats or cavities to choose, a pocket is always
        // gone down into.
        StrategySpec::Adaptive2d {
            direction,
            min_cutting_radius,
            order,
            slot_clearing,
            ..
        } => {
            min_cutting_radius_row(ui, d, m, min_cutting_radius);
            slot_clearing_row(ui, d, slot_clearing);
            adaptive_direction_and_order(ui, d, direction, order);
        }
        StrategySpec::Chamfer2d {
            width,
            tip_offset,
            clearance,
            finishing_overlap,
            preserve_order,
        } => {
            d.row(ui, &pass::CHAMFER_WIDTH, "width", |ui| {
                ui.add(m.entry(width, &entries::CHAMFER_WIDTH));
            });
            d.row(ui, &pass::CHAMFER_TIP_OFFSET, "tip_offset", |ui| {
                ui.add(m.entry(tip_offset, &entries::TIP_OFFSET));
            });
            d.row(ui, &pass::CHAMFER_CLEARANCE, "clearance", |ui| {
                ui.add(m.entry(clearance, &entries::CHAMFER_CLEARANCE));
            });
            d.row(ui, &pass::FINISHING_OVERLAP, "finishing_overlap", |ui| {
                ui.add(m.entry(finishing_overlap, &entries::FINISHING_OVERLAP));
            });
            preserve_order_row(ui, d, preserve_order);
        }
        StrategySpec::Engrave {
            depth,
            sharp_corner_angle,
        } => {
            d.row(ui, &pass::ENGRAVE_DEPTH, "depth", |ui| {
                // As the run would go: none with a tool that is no cone,
                // which it refuses.
                let start = match r.own {
                    Own::Engrave { depth, .. } => depth.unwrap_or_default(),
                    _ => 0.0,
                };
                choice::optional(ui, depth, start, words_of(&entries::DEPTH), |ui, v| {
                    ui.add(m.entry(v, &entries::DEPTH));
                });
            });
            d.row(ui, &pass::SHARP_CORNER_ANGLE, "sharp_corner_angle", |ui| {
                ui.add(m.entry(sharp_corner_angle, &entries::SHARP_CORNER_ANGLE));
            });
        }
        StrategySpec::Profile { conventional, .. } | StrategySpec::Pocket { conventional } => {
            climb_or_conventional(ui, d, (&pass::DIRECTION_2D, "conventional"), conventional);
        }
        StrategySpec::Face {
            angle,
            direction,
            pass_extension,
            ..
        } => {
            angle_row(ui, d, m, angle);
            direction_row(ui, d, &pass::DIRECTION_FACE, direction, FACING_WAYS);
            d.row(ui, &pass::PASS_EXTENSION, "pass_extension", |ui| {
                // As the run would go: the tool's radius.
                let start = match r.own {
                    Own::Face { pass_extension, .. } => pass_extension,
                    _ => 0.0,
                };
                choice::optional(
                    ui,
                    pass_extension,
                    start,
                    words_of(&entries::FACE_PASS_EXTENSION),
                    |ui, e| {
                        ui.add(m.entry(e, &entries::FACE_PASS_EXTENSION));
                    },
                );
            });
        }
        StrategySpec::Bore {
            use_ramp_angle,
            ramp_angle,
            pitch,
            multiple_passes,
            stepovers,
            conventional,
            repeat,
            ..
        } => {
            helix(ui, d, m, use_ramp_angle, ramp_angle, pitch);
            climb_or_conventional(
                ui,
                d,
                (&pass::DIRECTION_ROUND, "conventional"),
                conventional,
            );
            round_passes(
                ui,
                d,
                m,
                (multiple_passes, stepovers, repeat),
                (&mut op.passes.stepover, diameter),
            );
        }
        StrategySpec::Circular {
            multiple_passes,
            stepovers,
            conventional,
            repeat,
            ..
        } => {
            climb_or_conventional(
                ui,
                d,
                (&pass::DIRECTION_ROUND, "conventional"),
                conventional,
            );
            round_passes(
                ui,
                d,
                m,
                (multiple_passes, stepovers, repeat),
                (&mut op.passes.stepover, diameter),
            );
        }
        thread @ StrategySpec::Thread { .. } => {
            thread_rows(ui, d, m, thread, (&mut op.passes.stepover, diameter));
        }
        StrategySpec::Slot {
            backoff_distance,
            repeat,
            preserve_order,
            ..
        } => {
            d.row(ui, &pass::BACKOFF, "backoff_distance", |ui| {
                ui.add(m.entry(backoff_distance, &entries::BACKOFF_DISTANCE));
            });
            d.row(ui, &pass::SLOT_REPEAT, "repeat", |ui| {
                choice::toggle(ui, repeat, "along the floor a second time");
            });
            preserve_order_row(ui, d, preserve_order);
        }
        trace @ StrategySpec::Trace { .. } => trace_rows(ui, d, m, trace),
        drill @ StrategySpec::Drill { .. } => {
            drill_rows(ui, d, m, drill, (r.tool.diameter, &peck));
        }
    }
}

/// A thread's own rows, `strategy` being one: its pitch, hand and passes,
/// the last with the operation's `stepover` between them.
fn thread_rows(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    strategy: &mut StrategySpec,
    stepover: (&mut f64, Option<f64>),
) {
    let StrategySpec::Thread {
        pitch,
        pitch_diameter_offset,
        hand,
        conventional,
        multiple_passes,
        stepovers,
        ..
    } = strategy
    else {
        return;
    };
    d.row(ui, &pass::THREAD_PITCH, "pitch", |ui| {
        ui.add(m.entry(pitch, &entries::THREAD_PITCH));
    });
    d.row(
        ui,
        &pass::PITCH_DIAMETER_OFFSET,
        "pitch_diameter_offset",
        |ui| {
            ui.add(m.entry(pitch_diameter_offset, &entries::PITCH_DIAMETER_OFFSET));
        },
    );
    d.row(ui, &pass::THREAD_HAND, "hand", |ui| {
        choice::segmented(
            ui,
            hand,
            &[(ThreadHand::Right, "right"), (ThreadHand::Left, "left")],
        );
    });
    climb_or_conventional(
        ui,
        d,
        (&pass::DIRECTION_THREAD, "conventional"),
        conventional,
    );
    passes_out(
        ui,
        d,
        m,
        (&pass::THREAD_PASSES, &pass::THREAD_STEPOVERS, "thread"),
        (multiple_passes, stepovers, &entries::THREAD_STEPOVERS),
        stepover,
    );
}

/// A trace's own rows, `strategy` being one: which side of the curve, how
/// far off it and past its ends, and how its passes go.
fn trace_rows(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, strategy: &mut StrategySpec) {
    let StrategySpec::Trace {
        compensation,
        axial_offset,
        pass_extension,
        max_angle,
        repeat,
        preserve_order,
        ..
    } = strategy
    else {
        return;
    };
    d.row(ui, &pass::COMPENSATION, "compensation", |ui| {
        choice::segmented(
            ui,
            compensation,
            &[
                (Compensation::Center, "on the curve"),
                (Compensation::Left, "left"),
                (Compensation::Right, "right"),
            ],
        );
    });
    d.row(ui, &pass::AXIAL_OFFSET, "axial_offset", |ui| {
        ui.add(m.entry(axial_offset, &entries::TRACE_AXIAL_OFFSET));
    });
    d.row(ui, &pass::TRACE_EXTENSION, "pass_extension", |ui| {
        ui.add(m.entry(pass_extension, &entries::TRACE_PASS_EXTENSION));
    });
    d.row(ui, &pass::MAX_ANGLE, "max_angle", |ui| {
        ui.add(m.entry(max_angle, &entries::MAX_ANGLE));
    });
    d.row(ui, &pass::TRACE_REPEAT, "repeat", |ui| {
        choice::toggle(ui, repeat, "cut the last pass twice");
    });
    preserve_order_row(ui, d, preserve_order);
}

/// A drilling's own rows, `strategy` being one: its pecks, `peck` saying
/// what one left out is, how far through a hole is drilled, a spot in place
/// of a hole, from half the tool's `diameter` (or its stand-in's), and a
/// dwell at the bottom.
fn drill_rows(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    strategy: &mut StrategySpec,
    (diameter, peck_said): (f64, &str),
) {
    let StrategySpec::Drill {
        peck,
        dwell,
        peck_by_depth,
        break_through,
        spot,
    } = strategy
    else {
        return;
    };
    d.row(ui, &pass::PECK_BY_DEPTH, "peck_by_depth", |ui| {
        choice::toggle(ui, peck_by_depth, "by each hole's depth");
    });
    // By depth, the peck is how deep each goes: a diameter unless set.
    let topic = if *peck_by_depth {
        &pass::PECK_DEPTH
    } else {
        &pass::PECK
    };
    d.row(ui, topic, "peck", |ui| {
        let start = starting::PECK.of(m.length_unit());
        choice::optional(ui, peck, start, peck_said, |ui, p| {
            ui.add(m.entry(p, &entries::PECK));
        });
    });
    // A spot goes down only as far as its width: no hole is drilled
    // through, so none breaks through.
    let spotting = spot.is_some();
    d.row(ui, &pass::BREAK_THROUGH, "break_through", |ui| {
        ui.add_enabled_ui(!spotting, |ui| {
            choice::optional(
                ui,
                break_through,
                starting::BREAK_THROUGH.of(m.length_unit()),
                words_of(&entries::BREAK_THROUGH),
                |ui, b| {
                    ui.add(m.entry(b, &entries::BREAK_THROUGH).prefix("point +"));
                },
            );
        })
        .response
        .on_disabled_hover_text("Spotting goes down only as far as the spot's width.");
    });
    d.row(ui, &pass::SPOT, "spot", |ui| {
        let start = (diameter / 2.0).max(0.1);
        choice::optional(ui, spot, start, words_of(&entries::SPOT), |ui, s| {
            ui.add(m.entry(s, &entries::SPOT).prefix("Ø"));
        });
    });
    d.row(ui, &pass::DWELL, "dwell", |ui| {
        choice::optional(ui, dwell, 0.5, words_of(&entries::DWELL), |ui, d| {
            ui.add(m.entry(d, &entries::DWELL));
            ui.label(widgets::hint_text("at the bottom"));
        });
    });
}

/// The stepover, under the strategy's own rows, as the strategy names it, and
/// the largest drop between passes. A hole's passes have their stepover with
/// them, above.
fn stepover_rows(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, uses): (&mut Operation, Uses),
    diameter: Option<f64>,
) {
    if uses.stepover && uses.holes.is_none() {
        // Adaptive clearing's stepover is the width of cut it holds.
        if uses.load {
            d.row(ui, &pass::OPTIMAL_LOAD, "passes.stepover", |ui| {
                ui.add(stepover_field(
                    m,
                    &mut op.passes.stepover,
                    &entries::OPTIMAL_LOAD,
                    diameter,
                ));
            });
        } else if matches!(
            op.strategy,
            StrategySpec::Spiral3d { .. } | StrategySpec::GrainFinish { .. }
        ) {
            // A 3D spiral's turns close up where edges come together:
            // its stepover is the most they are apart.
            d.row(ui, &pass::MAXIMUM_STEPOVER, "passes.stepover", |ui| {
                ui.add(stepover_field(
                    m,
                    &mut op.passes.stepover,
                    &entries::MAXIMUM_STEPOVER,
                    diameter,
                ));
            });
        } else {
            d.row(ui, &pass::STEPOVER, "passes.stepover", |ui| {
                ui.add(stepover_field(
                    m,
                    &mut op.passes.stepover,
                    &entries::STEPOVER,
                    diameter,
                ));
            });
        }
    }
    if uses.cut_step {
        d.row(ui, &pass::LARGEST_DROP, "passes.max_cut_step", |ui| {
            ui.add(m.entry(&mut op.passes.max_cut_step, &entries::MAX_CUT_STEP));
        });
    }
}

/// A stepover's field, `entry` saying which: with a tool `diameter` across,
/// no wider than it, which core's check refuses as leaving ridges between
/// passes.
fn stepover_field<'a>(
    m: Measure,
    stepover: &'a mut f64,
    entry: &Entry,
    diameter: Option<f64>,
) -> field::Number<'a> {
    let f = m.entry(stepover, entry);
    match diameter {
        Some(d) => f.at_most(d),
        None => f,
    }
}

/// A bore's helix: set by its angle, or by its pitch, whichever is ticked.
fn helix(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    use_ramp_angle: &mut bool,
    ramp_angle: &mut f64,
    pitch: &mut f64,
) {
    d.row(ui, &pass::USE_RAMP_ANGLE, "use_ramp_angle", |ui| {
        choice::toggle(ui, use_ramp_angle, "set the helix by its angle");
    });
    widgets::dependent(ui, *use_ramp_angle, |ui| {
        d.row(ui, &pass::BORE_RAMP_ANGLE, "ramp_angle", |ui| {
            ui.add(m.entry(ramp_angle, &entries::BORE_RAMP_ANGLE));
        });
    });
    widgets::dependent(ui, !*use_ramp_angle, |ui| {
        d.row(ui, &pass::PITCH, "pitch", |ui| {
            ui.add(m.entry(pitch, &entries::BORE_PITCH));
        });
    });
}

/// The angles a radial pattern's spokes run between: the end past the start
/// by no more than a turn, as the job's check has them. Each is held to the
/// other as it is typed, and one typed past the other is refused with why.
fn radial_angles(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    angle_from: &mut f64,
    angle_to: &mut f64,
) {
    let (from, to) = (*angle_from, *angle_to);
    d.row(ui, &pass::RADIAL_ANGLES, "angle_from,angle_to", |ui| {
        field::narrow(ui, |ui| {
            ui.add(
                m.entry(angle_from, &entries::ANGLE_FROM)
                    .less_than(to)
                    .at_least(to - TURN)
                    .prefix("from")
                    .setting("angle_from"),
            );
            ui.add(
                m.entry(angle_to, &entries::ANGLE_TO)
                    .more_than(from)
                    .at_most(from + TURN)
                    .prefix("to")
                    .setting("angle_to"),
            );
        });
    });
}

/// Feed optimisation: ticked to slow the cuts at their corners,
/// then where and to what. A value left out is camcraft's default, and says
/// what it comes to.
fn feed_optimization(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (passes, r): (&mut Passes, &Resolved),
    diameter: Option<f64>,
) {
    d.optional_group(
        ui,
        &pass::FEED_OPTIMIZATION,
        "passes.feed_optimization",
        "Slow down in corners",
        &mut passes.feed_optimization,
    );
    let Some(f) = passes.feed_optimization.as_mut() else {
        return;
    };
    // What each value left out comes to, as the run would use it: none just
    // ticked, which the next frame has.
    let Some(given) = r.passes.feed_optimization else {
        ui.ctx().request_repaint();
        return;
    };
    let shown = diameter.is_some();
    let twentieth = left_out(
        m,
        shown,
        given.radius,
        words_of(&entries::REDUCED_FEED_RADIUS),
    );
    let fifth = left_out(
        m,
        shown,
        given.distance,
        words_of(&entries::REDUCED_FEED_DISTANCE),
    );
    widgets::sub_form(ui, "feed_optimization", |ui| {
        d.row(
            ui,
            &pass::MAX_DIRECTIONAL_CHANGE,
            "passes.feed_optimization.max_directional_change",
            |ui| {
                ui.add(m.entry(
                    &mut f.max_directional_change,
                    &entries::MAX_DIRECTIONAL_CHANGE,
                ));
            },
        );
        d.row(
            ui,
            &pass::REDUCED_FEED_RADIUS,
            "passes.feed_optimization.reduced_feed_radius",
            |ui| {
                choice::optional(
                    ui,
                    &mut f.reduced_feed_radius,
                    given.radius,
                    &twentieth,
                    |ui, v| {
                        ui.add(m.entry(v, &entries::REDUCED_FEED_RADIUS));
                    },
                );
            },
        );
        d.row(
            ui,
            &pass::REDUCED_FEED_DISTANCE,
            "passes.feed_optimization.reduced_feed_distance",
            |ui| {
                choice::optional(
                    ui,
                    &mut f.reduced_feed_distance,
                    given.distance,
                    &fifth,
                    |ui, v| {
                        ui.add(m.entry(v, &entries::REDUCED_FEED_DISTANCE));
                    },
                );
            },
        );
        d.row(
            ui,
            &pass::REDUCED_FEED,
            "passes.feed_optimization.reduced_feed",
            |ui| {
                let half = format!(
                    "{}: {} {}",
                    words_of(&entries::REDUCED_FEED),
                    m.feed_number(given.feed),
                    m.feed_unit()
                );
                choice::optional(ui, &mut f.reduced_feed, given.feed, &half, |ui, v| {
                    ui.add(m.entry(v, &entries::REDUCED_FEED));
                });
            },
        );
        d.row(
            ui,
            &pass::ONLY_INNER_CORNERS,
            "passes.feed_optimization.only_inner_corners",
            |ui| {
                choice::toggle(
                    ui,
                    &mut f.only_inner_corners,
                    "those turning into the stock",
                );
            },
        );
    });
}

/// How a strategy may keep its shank and holder clear, each way named as it
/// is for it: `None` for one that does not (facing, 2D cutting).
fn holder_modes(strategy: &StrategySpec) -> Option<&'static [(HolderMode, &'static str)]> {
    const OVER_PART: &[(HolderMode, &str)] = &[
        (HolderMode::Off, "off"),
        (HolderMode::PullAway, "pull away"),
        (HolderMode::Trim, "trim"),
        (HolderMode::Fail, "fail"),
    ];
    // At a fixed height there is nothing to lift to: trimming is all.
    const LEVELS: &[(HolderMode, &str)] = &[
        (HolderMode::Off, "off"),
        (HolderMode::Trim, "trim"),
        (HolderMode::Fail, "fail"),
    ];
    const HOLES: &[(HolderMode, &str)] = &[
        (HolderMode::Off, "off"),
        (HolderMode::Trim, "skip holes"),
        (HolderMode::Fail, "fail"),
    ];
    match strategy {
        // A trace has no shaft and holder settings, though it follows its
        // curves as a finish follows the part; nor have 2D adaptive, engrave
        // and thread.
        StrategySpec::Trace { .. }
        | StrategySpec::Adaptive2d { .. }
        | StrategySpec::Engrave { .. }
        | StrategySpec::Thread { .. } => None,
        // Its 2D Chamfer has one, over the part, as a finish's.
        _ if strategy.uses().links == Links::OverPart => Some(OVER_PART),
        StrategySpec::Contour { .. }
        | StrategySpec::Ramp { .. }
        | StrategySpec::Flat { .. }
        | StrategySpec::Adaptive { .. }
        | StrategySpec::PocketClearing { .. } => Some(LEVELS),
        StrategySpec::Drill { .. } => Some(HOLES),
        _ => None,
    }
}

/// Shaft and holder: what generating does where the rest of the
/// tool would meet the material, and how near each part of it may come.
fn holder(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    h: &mut HolderClearance,
    modes: &[(HolderMode, &str)],
) {
    form(ui, "holder", |ui| {
        d.row(ui, &pass::HOLDER_MODE, "passes.holder.mode", |ui| {
            // A mode this strategy has no use for, from another it was, is
            // trimming, as the run takes it; shown so, and kept until changed.
            let known = modes.iter().any(|(mode, _)| *mode == h.mode);
            let mut shown = if known { h.mode } else { HolderMode::Trim };
            choice::segmented(ui, &mut shown, modes);
            if shown != h.mode && (known || shown != HolderMode::Trim) {
                h.mode = shown;
            }
        });
        widgets::dependent(ui, h.mode != HolderMode::Off, |ui| {
            d.row(
                ui,
                &pass::SHANK_CLEARANCE,
                "passes.holder.shank_clearance",
                |ui| {
                    ui.add(m.entry(&mut h.shank_clearance, &entries::SHANK_CLEARANCE));
                },
            );
            d.row(
                ui,
                &pass::HOLDER_CLEARANCE,
                "passes.holder.holder_clearance",
                |ui| {
                    ui.add(m.entry(&mut h.holder_clearance, &entries::HOLDER_CLEARANCE));
                },
            );
        });
    });
}

/// Smoothing: ticked to fit the passes with arcs and longer lines,
/// then how far they may stray, the job's tolerance unless given.
fn smoothing(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, passes: &mut Passes) {
    form(ui, "smoothing", |ui| {
        d.row(ui, &pass::SMOOTHING, "passes.smoothing", |ui| {
            choice::toggle(ui, &mut passes.smoothing, "fit arcs and longer lines");
        });
        widgets::dependent(ui, passes.smoothing, |ui| {
            d.row(
                ui,
                &pass::SMOOTHING_TOLERANCE,
                "passes.smoothing_tolerance",
                |ui| {
                    choice::optional(
                        ui,
                        &mut passes.smoothing_tolerance,
                        0.01,
                        words_of(&entries::SMOOTHING_TOLERANCE),
                        |ui, t| {
                            // A tolerance is in thousandths: a length's step
                            // would be a hundred of it.
                            ui.add(m.entry(t, &entries::SMOOTHING_TOLERANCE).step(0.001));
                        },
                    );
                },
            );
        });
    });
}

/// Finishing passes along the walls, a pocket's, a profile's or contour's,
/// off until asked for: how many,
/// how far apart, how fast the last goes, and whether it goes twice; a
/// `bore`'s, how far in from the wall its one is. A value left out is the
/// default, and says what it comes to.
fn finishing(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (passes, r): (&mut Passes, &Resolved),
    diameter: Option<f64>,
    bore: bool,
) {
    d.optional_group(
        ui,
        &pass::FINISHING,
        "passes.finishing",
        "Finish the walls with the side of the tool",
        &mut passes.finishing,
    );
    let Some(f) = passes.finishing.as_mut() else {
        return;
    };
    // What each value left out comes to, as the run would use it: none just
    // ticked, which the next frame has.
    let Some(given) = r.passes.finishing else {
        ui.ctx().request_repaint();
        return;
    };
    let tenth = left_out(
        m,
        diameter.is_some(),
        given.stepover,
        words_of(&entries::FINISHING_STEPOVER),
    );
    widgets::sub_form(ui, "finishing", |ui| {
        if !bore {
            d.row(
                ui,
                &pass::FINISHING_PASSES,
                "passes.finishing.passes",
                |ui| {
                    let mut n = given.passes;
                    ui.add(m.entry(&mut n, &entries::FINISHING_PASSES));
                    f.passes = (n != FINISHING_PASSES).then_some(n);
                },
            );
        }
        d.row(
            ui,
            &pass::FINISHING_STEPOVER,
            "passes.finishing.stepover",
            |ui| {
                choice::optional(ui, &mut f.stepover, given.stepover, &tenth, |ui, v| {
                    ui.add(m.entry(v, &entries::FINISHING_STEPOVER));
                });
            },
        );
        if bore {
            return;
        }
        d.row(ui, &pass::FINISHING_FEED, "passes.finishing.feed", |ui| {
            choice::optional(
                ui,
                &mut f.feed,
                given.feed,
                words_of(&entries::FINISHING_FEED),
                |ui, v| {
                    ui.add(m.entry(v, &entries::FINISHING_FEED));
                },
            );
        });
        d.row(
            ui,
            &pass::FINISHING_REPEAT,
            "passes.finishing.repeat",
            |ui| {
                choice::toggle(ui, &mut f.repeat, "cut the last one twice");
            },
        );
    });
}

/// A bore's or a circular's passes out to the wall ([`passes_out`]), and
/// whether the last is cut twice.
fn round_passes(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (multiple, stepovers, repeat): (&mut bool, &mut u32, &mut bool),
    stepover: (&mut f64, Option<f64>),
) {
    passes_out(
        ui,
        d,
        m,
        (&pass::MULTIPLE_PASSES, &pass::STEPOVERS, "wall"),
        (multiple, stepovers, &entries::STEPOVERS),
        stepover,
    );
    d.row(ui, &pass::REPEAT_PASS, "repeat", |ui| {
        choice::toggle(ui, repeat, "cut the last one twice");
    });
}

/// Passes out to a hole's wall or its thread, `to`, as Multiple passes:
/// ticked, how many, the last at it, and how far apart, each row with
/// its help, `topics`.
fn passes_out(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (multiple_topic, stepovers_topic, to): (&Topic, &Topic, &str),
    (multiple, stepovers, stepovers_entry): (&mut bool, &mut u32, &Entry),
    (stepover, diameter): (&mut f64, Option<f64>),
) {
    d.row(ui, multiple_topic, "multiple_passes", |ui| {
        choice::toggle(ui, multiple, format!("more than one out to the {to}"));
    });
    widgets::dependent(ui, *multiple, |ui| {
        d.row(ui, stepovers_topic, "stepovers", |ui| {
            ui.add(m.entry(stepovers, stepovers_entry));
        });
        d.row(ui, &pass::STEPOVER, "passes.stepover", |ui| {
            ui.add(stepover_field(m, stepover, &entries::STEPOVER, diameter));
        });
    });
}

/// Adaptive clearing's tightest turn into an inside corner, 3D or 2D: none, or
/// a radius.
fn min_cutting_radius_row(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, r: &mut f64) {
    d.row(ui, &pass::MIN_CUTTING_RADIUS, "min_cutting_radius", |ui| {
        choice::optional_positive(
            ui,
            r,
            1.0,
            words_of(&entries::MIN_CUTTING_RADIUS),
            |ui, r| {
                ui.add(m.entry(r, &entries::MIN_CUTTING_RADIUS));
            },
        );
    });
}

/// Adaptive clearing's slot down a closed area's middle, 3D or 2D. Its
/// width, once a setting, is the tool's: a saved `slot_width` is kept and
/// not shown.
fn slot_clearing_row(ui: &mut egui::Ui, d: &mut Form<Operation>, slot_clearing: &mut bool) {
    d.row(ui, &pass::SLOT_CLEARING, "slot_clearing", |ui| {
        choice::toggle(ui, slot_clearing, "open each area along its middle first");
    });
}

/// Which way adaptive clearing's passes cut, 3D or 2D, and whether it clears
/// level by level or area by area.
fn adaptive_direction_and_order(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    direction: &mut CutDirection,
    order: &mut ContourOrder,
) {
    direction_row(ui, d, &pass::DIRECTION_ADAPTIVE, direction, CLIMB_FIRST);
    order_row(ui, d, &pass::ADAPTIVE_ORDER, order, BY_DEPTH_OR_AREA);
}

/// The direction passes run, in degrees from X.
fn angle_row(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, angle: &mut f64) {
    d.row(ui, &pass::PASS_ANGLE, "angle", |ui| {
        ui.add(m.entry(angle, &entries::ANGLE));
    });
}

/// Degrees in a turn: how far a radial pattern's end may be past its start.
const TURN: f64 = 360.0;

/// Whether a level is added on each flat face and peak.
fn flat_areas_row(ui: &mut egui::Ui, d: &mut Form<Operation>, flat_areas: &mut bool) {
    d.row(ui, &pass::FLAT_AREAS, "flat_areas", |ui| {
        choice::toggle(ui, flat_areas, "a level on each flat face and peak");
    });
}

/// Whether the picks are cut in the order they were picked.
fn preserve_order_row(ui: &mut egui::Ui, d: &mut Form<Operation>, preserve_order: &mut bool) {
    d.row(ui, &pass::PRESERVE_ORDER, "preserve_order", |ui| {
        choice::toggle(ui, preserve_order, "in the order picked");
    });
}

/// The stepdown a box ticked to step down in levels starts at in a job in
/// `unit`: the strategy's own, or a millimetre for a slot, a trace and an
/// engraving, or 2 mm, each a round inch value in a job in inches
/// ([`starting::FINE_LEVELS`], [`starting::LEVELS`]).
pub(super) fn starting_stepdown(op: &Operation, unit: LengthUnit) -> f64 {
    let otherwise = match op.strategy {
        StrategySpec::Slot { .. } | StrategySpec::Trace { .. } | StrategySpec::Engrave { .. } => {
            starting::FINE_LEVELS
        }
        _ => starting::LEVELS,
    };
    let mut stepdown = op.strategy.default_stepdown().unwrap_or(otherwise.mm);
    starting::FINE_LEVELS.fit(&mut stepdown, unit);
    starting::LEVELS.fit(&mut stepdown, unit);
    stepdown
}

/// Multiple depths, on the Passes tab: ticked to cut in levels,
/// then the deepest each may be. Unticked is the bottom in one pass. A strategy
/// that always cuts in levels, as roughing does, cannot be unticked.
fn multiple_depths(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    op: &mut Operation,
    stand_in: StandIn,
) {
    let required = op.strategy.uses().depths == Depths::Required;
    let mut on = op.passes.stepdown.is_some();
    let r = ui
        .horizontal(|ui| {
            let r = ui
                .add_enabled_ui(!(required && on), |ui| {
                    typed::named("passes.stepdown", || {
                        choice::toggle(ui, &mut on, "Step down in levels")
                    })
                })
                .inner
                .help(&pass::MULTIPLE_DEPTHS)
                .on_disabled_hover_text(format!(
                    "{} always cuts in levels",
                    strategy_label(&op.strategy)
                ));
            // Where it always does, the stepdown's own row has the ↺.
            if !required {
                d.reset_group(ui, "passes.stepdown");
            }
            r
        })
        .inner;
    if r.changed() {
        op.passes.stepdown = on.then(|| starting_stepdown(op, m.length_unit()));
        // Its stepdown's expression comes and goes with the levels: left on,
        // it would put them back.
        let worked_out = op
            .strategy
            .default_expressions(stand_in)
            .into_iter()
            .find(|(setting, _)| *setting == "passes.stepdown");
        match worked_out.filter(|_| on) {
            Some((setting, text)) => {
                op.expressions.insert(setting.into(), text);
            }
            None => {
                op.expressions.remove("passes.stepdown");
            }
        }
    }
    let fine = op.strategy.uses().fine_stepdown;
    // More than its fine stepdown, where one is given.
    let finer = op.passes.fine_stepdown.filter(|_| fine);
    let Some(stepdown) = &mut op.passes.stepdown else {
        return;
    };
    ui.add_space(theme::SPACE_2);
    widgets::sub_form(ui, "multiple-depths", |ui| {
        d.row(ui, &pass::STEPDOWN, "passes.stepdown", |ui| {
            let f = m.entry(stepdown, &entries::STEPDOWN);
            ui.add(match finer {
                Some(least) => f.more_than(least),
                None => f,
            });
        });
        if let StrategySpec::Circular { even_stepdowns, .. }
        | StrategySpec::Adaptive2d { even_stepdowns, .. } = &mut op.strategy
        {
            d.row(ui, &pass::EVEN_STEPDOWNS, "even_stepdowns", |ui| {
                choice::toggle(ui, even_stepdowns, "all the same depth");
            });
        }
        // A trace's levels are above its curves, so many of them.
        if let StrategySpec::Trace {
            stepdowns,
            order,
            both_ways,
            ..
        } = &mut op.strategy
        {
            d.row(ui, &pass::STEPDOWNS, "stepdowns", |ui| {
                ui.add(m.entry(stepdowns, &entries::STEPDOWNS));
            });
            order_row(ui, d, &pass::TRACE_ORDER, order, BY_DEPTH_OR_CURVE);
            d.row(ui, &pass::BOTH_WAYS, "both_ways", |ui| {
                choice::toggle(ui, both_ways, "back and forth along open curves");
            });
        }
        // Ticked, it starts at a quarter of the stepdown.
        if fine {
            let start = *stepdown / 4.0;
            let most = *stepdown;
            d.row(ui, &pass::FINE_STEPDOWN, "passes.fine_stepdown", |ui| {
                choice::optional(
                    ui,
                    &mut op.passes.fine_stepdown,
                    start,
                    words_of(&entries::FINE_STEPDOWN),
                    |ui, f| {
                        // Less than the stepdown, or it adds no level.
                        ui.add(m.entry(f, &entries::FINE_STEPDOWN).less_than(most));
                    },
                );
            });
        }
        if let StrategySpec::Adaptive {
            shallow_areas,
            min_shallow_stepdown,
            max_shallow_stepover,
            min_axial_engagement,
            ..
        } = &mut op.strategy
        {
            shallow(
                ui,
                d,
                m,
                (shallow_areas, min_shallow_stepdown, max_shallow_stepover),
            );
            d.row(
                ui,
                &pass::MIN_AXIAL_ENGAGEMENT,
                "min_axial_engagement",
                |ui| {
                    choice::optional_positive(
                        ui,
                        min_axial_engagement,
                        0.5,
                        words_of(&entries::MIN_AXIAL_ENGAGEMENT),
                        |ui, v| {
                            ui.add(m.entry(v, &entries::MIN_AXIAL_ENGAGEMENT));
                        },
                    );
                },
            );
        }
    });
}

/// Adaptive clearing's shallow areas, on the Passes tab: ticked
/// to add levels where the terraces are wide, then the closest they come and
/// the widest a terrace may be.
fn shallow(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (on, min_stepdown, max_stepover): (&mut bool, &mut f64, &mut f64),
) {
    d.row(ui, &pass::SHALLOW_AREAS, "shallow_areas", |ui| {
        choice::toggle(ui, on, "levels between where the slope is shallow");
    });
    widgets::dependent(ui, *on, |ui| {
        d.row(
            ui,
            &pass::MIN_SHALLOW_STEPDOWN,
            "min_shallow_stepdown",
            |ui| {
                ui.add(m.entry(min_stepdown, &entries::MIN_SHALLOW_STEPDOWN));
            },
        );
        d.row(
            ui,
            &pass::MAX_SHALLOW_STEPOVER,
            "max_shallow_stepover",
            |ui| {
                ui.add(m.entry(max_stepover, &entries::MAX_SHALLOW_STEPOVER));
            },
        );
    });
}

/// Whether an operation the run would use as `r` leaves any stock: of what
/// its strategy cuts with, so a wall's that it has no walls to leave on is
/// none.
fn leaves_stock(r: &Resolved) -> bool {
    r.passes.stock_to_leave != StockToLeave::default()
}

/// The stock to leave ticking "Leave stock" starts `op` at: roughing's half a
/// millimetre on what its strategy leaves stock on, and nothing on the rest.
fn stock_to_start(op: &Operation) -> StockToLeave {
    let half = 0.5;
    match op.strategy.uses().stock_to_leave {
        Leave::Both => StockToLeave {
            radial: half,
            axial: half,
        },
        Leave::Axial => StockToLeave {
            radial: 0.0,
            axial: half,
        },
        Leave::None => StockToLeave::default(),
    }
}

/// Stock to leave, on the Passes tab: ticked to leave any, then how
/// much on the walls and floors, as far as the strategy leaves any on either.
/// Unticked is none, and ticked starts at roughing's half a millimetre; set back
/// to none, it unticks.
fn stock_to_leave(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    least: StockToLeave,
) {
    let leave = op.strategy.uses().stock_to_leave;
    let mut on = leaves_stock(r);
    let ticked = ui
        .horizontal(|ui| {
            let r = typed::named("passes.stock_to_leave", || {
                choice::toggle(ui, &mut on, "Leave stock for a finishing pass")
            })
            .help(&pass::STOCK_TO_LEAVE)
            .changed();
            d.reset(ui, "passes.stock_to_leave");
            r
        })
        .inner;
    if ticked {
        op.passes.stock_to_leave = if on {
            stock_to_start(op)
        } else {
            StockToLeave::default()
        };
    }
    if !on {
        return;
    }
    ui.add_space(theme::SPACE_2);
    let stock = &mut op.passes.stock_to_leave;
    let before = *stock;
    widgets::sub_form(ui, "stock-to-leave", |ui| {
        if leave == Leave::Both {
            d.row(ui, &pass::WALLS, "passes.stock_to_leave.radial", |ui| {
                // Beside, more than minus the tool's radius, which it would
                // shrink to nothing.
                ui.add(
                    m.entry(&mut stock.radial, &entries::STOCK_TO_LEAVE_RADIAL)
                        .more_than(least.radial),
                );
            });
        }
        d.row(ui, &pass::FLOORS, "passes.stock_to_leave.axial", |ui| {
            // Down, no lower than minus a round end's corner, where it is one.
            let floor = m.entry(&mut stock.axial, &entries::STOCK_TO_LEAVE_AXIAL);
            ui.add(if least.axial.is_finite() {
                floor.at_least(least.axial)
            } else {
                floor
            });
        });
    });
    follow_radial(stock, before);
}

/// Tabs left across the deepest cut to hold what it frees, and their size.
fn tabs(ui: &mut egui::Ui, d: &mut Form<Operation>, m: Measure, tabs: &mut Option<Tabs>) {
    d.optional_group_from(
        ui,
        &pass::TABS,
        ("passes.tabs", "Leave tabs to hold the part"),
        tabs,
        || Tabs::starting(m.length_unit()),
    );
    let Some(t) = tabs else {
        return;
    };
    widgets::sub_form(ui, "tabs", |ui| {
        d.row(ui, &pass::TAB_SHAPE, "passes.tabs.shape", |ui| {
            choice::select(
                ui,
                "tab-shape",
                &mut t.shape,
                &[TabShape::Rectangular, TabShape::Triangular],
                |s| match s {
                    TabShape::Rectangular => "rectangular",
                    TabShape::Triangular => "triangular: ramped, no plunge",
                },
            );
        });
        d.row(ui, &pass::TAB_WIDTH, "passes.tabs.width", |ui| {
            ui.add(m.entry(&mut t.width, &entries::TAB_WIDTH));
        });
        d.row(ui, &pass::TAB_HEIGHT, "passes.tabs.height", |ui| {
            ui.add(m.entry(&mut t.height, &entries::TAB_HEIGHT));
        });
        d.row(ui, &pass::TAB_SPACING, "passes.tabs.spacing", |ui| {
            ui.add(
                m.entry(&mut t.spacing, &entries::TAB_SPACING)
                    .prefix("about"),
            );
        });
    });
    hint(
        ui,
        "Tabs are spaced evenly round each loop cut at the deepest level. Every cut \
         that crosses a tab goes over its top.",
    );
}

/// Which way a pass cuts, as one of `ways`, `topic` saying what each means for
/// it.
fn direction_row<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    topic: &Topic,
    direction: &mut T,
    ways: &[(T, &str)],
) {
    d.row(ui, topic, "direction", |ui| {
        choice::segmented(ui, direction, ways);
    });
}

/// A finishing pass's ways: both ways among them.
const BOTH_WAYS_OR_CLIMB: &[(CutDirection, &str)] = &[
    (CutDirection::BothWays, "both ways"),
    (CutDirection::Climb, "climb"),
    (CutDirection::Conventional, "conventional"),
];

/// Facing's ways, as a finishing pass's.
const FACING_WAYS: &[(FaceDirection, &str)] = &[
    (FaceDirection::BothWays, "both ways"),
    (FaceDirection::Climb, "climb"),
    (FaceDirection::Conventional, "conventional"),
];

/// Adaptive clearing's ways, climb first.
const CLIMB_FIRST: &[(CutDirection, &str)] = &[
    (CutDirection::Climb, "climb"),
    (CutDirection::Conventional, "conventional"),
    (CutDirection::BothWays, "both ways"),
];

/// A pencil's ways: both, one or the other.
const BOTH_WAYS_OR_ONE: &[(CutDirection, &str)] = &[
    (CutDirection::BothWays, "both ways"),
    (CutDirection::Climb, "one way"),
    (CutDirection::Conventional, "other way"),
];

/// A projected or morphed pattern's ways: both, one or the other.
const PROJECTED_WAYS: &[(ProjectDirection, &str)] = &[
    (ProjectDirection::BothWays, "both ways"),
    (ProjectDirection::OneWay, "one way"),
    (ProjectDirection::OtherWay, "other way"),
];

/// A radial pattern's ways: both, out from its centre or in to it.
const RADIAL_WAYS: &[(RadialDirection, &str)] = &[
    (RadialDirection::BothWays, "both ways"),
    (RadialDirection::Outward, "outward"),
    (RadialDirection::Inward, "inward"),
];

/// Whether a pass cuts conventional rather than climb.
fn climb_or_conventional(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    (topic, path): (&Topic, &str),
    conventional: &mut bool,
) {
    d.row(ui, topic, path, |ui| {
        choice::segmented(
            ui,
            conventional,
            &[(false, "climb"), (true, "conventional")],
        );
    });
}

/// Which way a pass cuts, climb or conventional: both ways, which has no
/// meaning for it, reads as climb.
fn climb_direction(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    topic: &Topic,
    direction: &mut CutDirection,
) {
    let was = *direction == CutDirection::Conventional;
    let mut conventional = was;
    climb_or_conventional(ui, d, (topic, "direction"), &mut conventional);
    // Left as it was unless changed, so a job's both ways is kept.
    if conventional != was {
        *direction = if conventional {
            CutDirection::Conventional
        } else {
            CutDirection::Climb
        };
    }
}

/// Which way round a 3D spiral goes, seen from above, shown as that and kept
/// as how it cuts a wall round a hollow, climb or conventional, which with
/// `spindle` is that way round ([`SpindleDirection::keeps_on_right`]); each
/// choice says on hover which walls it climbs.
fn spiral_3d_direction(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    spindle: SpindleDirection,
    direction: &mut CutDirection,
) {
    let was = spiral_3d_shown(spindle, *direction);
    let mut anticlockwise = was;
    d.row(ui, &pass::DIRECTION_SPIRAL_3D, "direction", |ui| {
        choice::segmented_said(
            ui,
            &mut anticlockwise,
            &[false, true].map(|way| (way, spiral_3d_way(way))),
            |way| spiral_3d_walls(spindle, *way).to_string(),
        )
    });
    // Left as it was unless changed.
    if anticlockwise != was {
        *direction = spiral_3d_stored(spindle, anticlockwise);
    }
}

/// Whether a 3D spiral cutting a wall round a hollow `direction` goes round
/// anticlockwise, seen from above, with `spindle`.
fn spiral_3d_shown(spindle: SpindleDirection, direction: CutDirection) -> bool {
    spindle.keeps_on_right(direction == CutDirection::Conventional)
}

/// How a 3D spiral going round `anticlockwise` or not cuts a wall round a
/// hollow with `spindle`, as its job keeps it.
fn spiral_3d_stored(spindle: SpindleDirection, anticlockwise: bool) -> CutDirection {
    if spindle.keeps_on_right(false) == anticlockwise {
        CutDirection::Climb
    } else {
        CutDirection::Conventional
    }
}

/// A 3D spiral's way round as its Direction shows it: counter-clockwise or
/// clockwise, seen from above.
fn spiral_3d_way(anticlockwise: bool) -> &'static str {
    if anticlockwise {
        "counter-clockwise"
    } else {
        "clockwise"
    }
}

/// What a 3D spiral going round `anticlockwise` or not climbs with `spindle`:
/// a wall round a hollow is on its right going anticlockwise.
fn spiral_3d_walls(spindle: SpindleDirection, anticlockwise: bool) -> &'static str {
    if spiral_3d_stored(spindle, anticlockwise) == CutDirection::Climb {
        "Climbs on walls round a hollow, and cuts walls round a boss conventional."
    } else {
        "Climbs on walls round a boss, and cuts walls round a hollow conventional."
    }
}

/// The order passes or levels are cut in, as one of `orders`, `topic` saying
/// what each means for it.
fn order_row<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    topic: &Topic,
    order: &mut T,
    orders: &[(T, &str)],
) {
    d.row(ui, topic, "order", |ui| {
        choice::segmented(ui, order, orders);
    });
}

/// Outside in or inside out.
const OUTSIDE_IN_OR_INSIDE_OUT: &[(PassOrder, &str)] = &[
    (PassOrder::OutsideIn, "outside in"),
    (PassOrder::InsideOut, "inside out"),
];

/// A 3D spiral's: from the middle out, or outside in.
const MIDDLE_OUT_OR_OUTSIDE_IN: &[(PassOrder, &str)] = &[
    (PassOrder::InsideOut, "middle out"),
    (PassOrder::OutsideIn, "outside in"),
];

/// Level by level, or area by area.
const BY_DEPTH_OR_AREA: &[(ContourOrder, &str)] = &[
    (ContourOrder::ByDepth, "by depth"),
    (ContourOrder::ByArea, "by area"),
];

/// A trace's: level by level, or curve by curve.
const BY_DEPTH_OR_CURVE: &[(ContourOrder, &str)] = &[
    (ContourOrder::ByDepth, "by depth"),
    (ContourOrder::ByArea, "by curve"),
];

/// The range of slopes a finishing pass keeps to: from at least level to
/// less than the end, which is at most upright, as the job's check has
/// them. Each is held to the other as it is typed, and one typed past the
/// other is refused with why.
fn slopes(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    slope_from: &mut f64,
    slope_to: &mut f64,
) {
    let (from, to) = (*slope_from, *slope_to);
    d.row(ui, &pass::SLOPES, "slope_from,slope_to", |ui| {
        field::narrow(ui, |ui| {
            ui.add(
                m.entry(slope_from, &entries::SLOPE_FROM)
                    .less_than(to)
                    .prefix("from")
                    .setting("slope_from"),
            );
            ui.add(
                m.entry(slope_to, &entries::SLOPE_TO)
                    .more_than(from)
                    .prefix("to")
                    .setting("slope_to"),
            );
        });
    });
}

/// A pattern's centre, given or `absent`, as X and Y from the work zero.
fn centre_field(ui: &mut egui::Ui, m: Measure, centre: &mut Option<[f64; 2]>, entry: &Entry) {
    let absent = words_of(entry);
    choice::optional(ui, centre, [0.0, 0.0], absent, |ui, c| {
        let [x, y] = c;
        for (k, (axis, v)) in [("X", x), ("Y", y)].into_iter().enumerate() {
            ui.label(axis);
            ui.add(m.entry(v, entry).setting(format!("centre.{k}")));
        }
    });
}

/// A pattern about a centre's centre and radii, the inner inside the outer,
/// as the job's check has them: each held to the other as it is typed.
fn centred(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    centre: &mut Option<[f64; 2]>,
    inner: &mut f64,
    outer: &mut f64,
) {
    d.row(ui, &pass::CENTRE, "centre", |ui| {
        centre_field(ui, m, centre, &entries::CENTRE);
    });
    // Zero is none given.
    let mut given = (*outer > 0.0).then_some(*outer);
    let (least_outer, most_inner) = (*inner, given);
    d.row(ui, &pass::INNER_RADIUS, "inner_radius", |ui| {
        let f = m.entry(inner, &entries::INNER_RADIUS);
        ui.add(match most_inner {
            Some(outer) => f.less_than(outer),
            None => f,
        });
    });
    d.row(ui, &pass::OUTER_RADIUS, "outer_radius", |ui| {
        choice::optional(
            ui,
            &mut given,
            least_outer + 10.0,
            words_of(&entries::OUTER_RADIUS),
            |ui, r| {
                ui.add(m.entry(r, &entries::OUTER_RADIUS).more_than(least_outer));
            },
        );
    });
    *outer = given.unwrap_or(0.0);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// How many times `path`'s cutting moves go round `c` seen from above,
    /// anticlockwise positive.
    fn turns(path: &camcraft_core::path::toolpath::Toolpath, c: glam::DVec2) -> f64 {
        let mut at = path.moves()[0].to;
        let mut sum = 0.0;
        for m in path.moves() {
            if m.role.at_cutting_feed() {
                let (a, b) = (at.truncate() - c, m.to.truncate() - c);
                sum += a.perp_dot(b).atan2(a.dot(b));
            }
            at = m.to;
        }
        sum / std::f64::consts::TAU
    }

    /// The way round the 3D spiral's Direction shows is the way its path
    /// goes round, seen from above, with either spindle: each way chosen is
    /// shown again as itself, and the dish run as the choice stores it, the
    /// spiral's cuts wind round the dish's middle that way.
    #[test]
    #[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
    fn the_way_round_shown_is_the_way_the_spiral_goes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jobs");
        let mut job = camcraft_session::read_job(&dir.join("dish.camcraft")).unwrap();
        job.setups[0].operations.retain(|o| o.name == "spiral");
        job.setups[0].operations[0].passes.stepover = 2.0;
        for spindle in [
            SpindleDirection::Clockwise,
            SpindleDirection::CounterClockwise,
        ] {
            for anticlockwise in [false, true] {
                let shown = spiral_3d_way(anticlockwise);
                let stored = spiral_3d_stored(spindle, anticlockwise);
                assert_eq!(spiral_3d_shown(spindle, stored), anticlockwise, "{shown}");
                let mut run = job.clone();
                run.setups[0].operations[0].strategy = StrategySpec::Spiral3d {
                    direction: stored,
                    order: PassOrder::InsideOut,
                };
                run.tools.get_mut("ball-4").unwrap().spindle = spindle;
                let ran = crate::test_jobs::run_setup_zero(&run, &dir);
                let path = &ran.result.operations[0].path;
                let (lo, hi) = path
                    .moves()
                    .iter()
                    .fold((glam::DVec2::MAX, glam::DVec2::MIN), |(lo, hi), m| {
                        (lo.min(m.to.truncate()), hi.max(m.to.truncate()))
                    });
                let n = turns(path, 0.5 * (lo + hi));
                assert!(
                    if anticlockwise { n > 5.0 } else { n < -5.0 },
                    "{spindle:?} spindle, shown {shown}, stored {stored:?}: {n:.1} turns \
                     anticlockwise"
                );
            }
        }
    }

    fn op(strategy: &str) -> Operation {
        let text = format!("name = \"op\"\nstrategy = \"{strategy}\"\n");
        toml::from_str(&text).unwrap()
    }

    /// What `op` resolves to before a tool is chosen, as the panel has it.
    fn resolved(op: &Operation) -> Resolved {
        op.resolve(
            &super::super::stand_in_tool(op),
            &camcraft_core::job::Job::default(),
            None,
        )
    }

    /// A strategy that leaves stock only on the floor is ticked by its floor
    /// alone, and ticking it starts only the floor: a wall's left over from
    /// another strategy, which it neither shows nor cuts with, does not count,
    /// and none is written that it cannot show.
    #[test]
    fn leaving_stock_is_what_the_strategy_leaves() {
        let mut face = op("face");
        face.passes.stock_to_leave = StockToLeave {
            radial: 0.5,
            axial: 0.0,
        };
        assert!(
            !leaves_stock(&resolved(&face)),
            "a wall it has none of is no stock"
        );
        assert_eq!(
            stock_to_start(&face),
            StockToLeave {
                radial: 0.0,
                axial: 0.5
            }
        );
        let rough = op("pocket-clearing");
        assert_eq!(
            stock_to_start(&rough),
            StockToLeave {
                radial: 0.5,
                axial: 0.5
            }
        );
        assert_eq!(stock_to_start(&op("drill")), StockToLeave::default());
    }
}

#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod field_tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    /// The fine stepdown, typed into a key at a time, keeps the keyboard from
    /// key to key, and takes what was typed on Enter.
    #[test]
    fn the_fine_stepdown_keeps_the_keyboard_while_typed_into() {
        let mut op = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
        op.passes.stepdown = Some(12.7);
        op.passes.fine_stepdown = Some(3.175);
        let def = op.clone();
        let mut h = Harness::new_ui_state(
            move |ui, op: &mut Operation| {
                let mut d = Form::of(&*op, &def);
                multiple_depths(ui, &mut d, Measure::Metric, op, StandIn::WOOD);
                d.apply(op);
            },
            op,
        );
        h.run();
        let fields = h.get_all_by_role(egui::accesskit::Role::SpinButton).count();
        assert_eq!(fields, 2, "the stepdown and the fine stepdown");
        h.get_all_by_role(egui::accesskit::Role::SpinButton)
            .nth(1)
            .unwrap()
            .click();
        h.run();
        for c in "2.54".chars() {
            let focused = h
                .get_all_by_role(egui::accesskit::Role::SpinButton)
                .filter(|n| n.is_focused())
                .count();
            assert_eq!(focused, 1, "focus lost before typing {c:?}");
            h.get_all_by_role(egui::accesskit::Role::SpinButton)
                .find(|n| n.is_focused())
                .unwrap()
                .type_text(&c.to_string());
            h.run();
        }
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state().passes.fine_stepdown, Some(2.54));
    }

    /// A drilling's break-through is dimmed while it spots, which drills no
    /// hole through, and given while it drills.
    #[test]
    fn break_through_is_dimmed_while_spotting() {
        for spot in [None, Some(3.0)] {
            let mut op = Operation::new("drill", StrategySpec::named("drill").unwrap());
            if let StrategySpec::Drill { spot: s, .. } = &mut op.strategy {
                *s = spot;
            }
            let def = op.clone();
            let mut h = Harness::new_ui_state(
                move |ui, op: &mut Operation| {
                    let mut d = Form::of(&*op, &def);
                    let r = op.resolve(
                        &super::super::stand_in_tool(op),
                        &camcraft_core::job::Job::default(),
                        None,
                    );
                    strategy_rows(
                        ui,
                        &mut d,
                        Measure::Metric,
                        (op, &r),
                        (SpindleDirection::Clockwise, None),
                    );
                    d.apply(op);
                },
                op,
            );
            h.run();
            // A new drilling breaks through: its field and the × that
            // clears it.
            let clear = h.get_by_label("clear: to the far face");
            let field = h.get_by_value("point + 1 mm");
            for n in [clear, field] {
                assert_eq!(
                    n.accesskit_node().is_disabled(),
                    spot.is_some(),
                    "spot {spot:?}"
                );
            }
        }
    }
}
