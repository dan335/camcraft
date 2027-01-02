//! An operation's Entry & travel tab: how the tool goes into the stock, onto
//! and off its passes, and between them. The job file keeps most of it under
//! `linking`.

use camcraft_job::entries;
use camcraft_job::{
    Entry, LeadSizes, Leads, Operation, Own, Reach, Resolved, Retraction, SLOT_RAMP_STEPDOWN,
    StrategySpec,
};

use super::{left_out, said};

use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use eframe::egui;

use camcraft_ui::help::topics::entry_travel as travel;
use camcraft_ui::measure::Measure;
use camcraft_ui::widgets::{self, form};

/// How the operation moves between cuts. A value left out is the strategy's own,
/// and says what that comes to for the tool chosen, `diameter` across, as
/// the run would use it, `r`.
pub(super) fn entry_travel(
    ui: &mut egui::Ui,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    d: &mut Form<Operation>,
    diameter: Option<f64>,
) {
    let uses = op.strategy.uses();
    let adaptive = matches!(
        op.strategy,
        StrategySpec::Adaptive { .. } | StrategySpec::Adaptive2d { .. }
    );
    if adaptive || uses.ramp || !uses.entries.is_empty() {
        widgets::section(ui, "Entry");
        form(ui, "entry", |ui| {
            closed_pockets(ui, d, &mut op.strategy);
            entry(ui, d, m, (op, r), diameter);
            if uses.ramp {
                ramp(ui, d, m, (op, r), diameter);
            }
        });
    }
    let traced = matches!(op.strategy, StrategySpec::Trace { .. });
    if traced || uses.lead_radius || offers_leads(op, r) {
        widgets::section(ui, "Leads");
        form(ui, "leads", |ui| {
            lead_radius(ui, d, m, (op, r), diameter);
            leads(ui, d, m, (op, r), diameter);
        });
    }
    widgets::section(ui, "Between cuts");
    form(ui, "between-cuts", |ui| {
        if uses.stay_down {
            d.row(ui, &travel::RETRACTION, "linking.retraction", |ui| {
                choice::select(
                    ui,
                    "retraction",
                    &mut op.linking.retraction,
                    &[Retraction::Minimum, Retraction::Full],
                    |r| match r {
                        Retraction::Minimum => "just clear of the stock",
                        Retraction::Full => "the Retract height",
                    },
                );
            });
        }
        d.row(ui, &travel::SAFE_DISTANCE, "linking.safe_distance", |ui| {
            ui.add(m.entry(&mut op.linking.safe_distance, &entries::SAFE_DISTANCE));
        });
        stay_down(ui, d, m, (op, r), diameter);
        adaptive_stay_down(ui, d, m, &mut op.strategy);
    });
}

/// Adaptive clearing's closed pockets, which it cannot reach from the side:
/// whether it goes down into them, which 2D always does, and whether by a slot
/// along the middle. The slot's width, once a setting, is the tool's: a saved
/// `slot_width` is kept and not shown.
fn closed_pockets(ui: &mut egui::Ui, d: &mut Form<Operation>, strategy: &mut StrategySpec) {
    let (enters, slot_clearing) = match strategy {
        StrategySpec::Adaptive {
            machine_cavities,
            slot_clearing,
            ..
        } => {
            d.row(ui, &travel::MACHINE_CAVITIES, "machine_cavities", |ui| {
                choice::toggle(ui, machine_cavities, "go down into them from above");
            });
            (*machine_cavities, slot_clearing)
        }
        StrategySpec::Adaptive2d { slot_clearing, .. } => (true, slot_clearing),
        _ => return,
    };
    widgets::dependent(ui, enters, |ui| {
        d.row(ui, &travel::SLOT_CLEARING, "slot_clearing", |ui| {
            choice::toggle(ui, slot_clearing, "open each area along its middle first");
        });
    });
}

/// Rows under a switch of a trace's, which has it just above them, off while
/// `on` is not; of any other strategy, which has no such switch, rows as any.
fn under(ui: &mut egui::Ui, traced: bool, on: bool, rows: impl FnOnce(&mut egui::Ui)) {
    if traced {
        widgets::dependent(ui, on, rows);
    } else {
        rows(ui);
    }
}

/// How far the tool may go between cuts without lifting: a trace's only when
/// it keeps the tool down.
fn stay_down(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    let traced = matches!(op.strategy, StrategySpec::Trace { .. });
    // A trace stays down only when it keeps the tool down.
    let mut kept_down = true;
    // What it was resolved with, before this frame's click.
    let mut as_resolved = true;
    if let StrategySpec::Trace { keep_tool_down, .. } = &mut op.strategy {
        as_resolved = *keep_tool_down;
        d.row(ui, &travel::KEEP_TOOL_DOWN, "keep_tool_down", |ui| {
            choice::toggle(ui, keep_tool_down, "between passes, where they are near");
        });
        kept_down = *keep_tool_down;
    }
    if kept_down != as_resolved {
        ui.ctx().request_repaint();
    }
    if !uses.stay_down {
        return;
    }
    // The strategy's own: a length, or a multiple of the tool, as the run
    // would use it: none, always lifting, for a trace that does not keep the
    // tool down, so its number is said only where it does.
    let start = r.linking.stay_down;
    let words = said(&entries::STAY_DOWN, op);
    let absent = match uses.reach {
        // A length, the same for every tool, said as it is whether the tool
        // is kept down or not.
        Reach::Mm(mm) => format!("{words} {}", m.length(f64::from(mm), 0)),
        Reach::Tools(_) => left_out(
            m,
            diameter.is_some() && kept_down && as_resolved,
            start,
            &words,
        ),
    };
    under(ui, traced, kept_down, |ui| {
        d.row(ui, &travel::STAY_DOWN, "linking.stay_down", |ui| {
            choice::optional(ui, &mut op.linking.stay_down, start, &absent, |ui, v| {
                ui.add(m.entry(v, &entries::STAY_DOWN).prefix("up to"));
            });
        });
    });
}

/// Adaptive clearing's own, 3D or 2D: how keen it is to stay down, how far
/// clear of the material it goes when it does, and how high it lifts.
fn adaptive_stay_down(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    strategy: &mut StrategySpec,
) {
    let (StrategySpec::Adaptive {
        stay_down_level,
        stay_down_clearance,
        lift_height,
        ..
    }
    | StrategySpec::Adaptive2d {
        stay_down_level,
        stay_down_clearance,
        lift_height,
        ..
    }) = strategy
    else {
        return;
    };
    d.row(ui, &travel::STAY_DOWN_LEVEL, "stay_down_level", |ui| {
        // A level is a rough choice between the least and the most: a
        // percent a press would take a hundred to cross it.
        ui.add(
            m.entry(stay_down_level, &entries::ADAPTIVE_STAY_DOWN_LEVEL)
                .step(10.0),
        );
        // What the ends mean, beside the number.
        let end = match *stay_down_level {
            v if v <= 0.0 => "the least",
            v if v >= 100.0 => "the most",
            _ => "",
        };
        if !end.is_empty() {
            ui.label(widgets::hint_text(end));
        }
    });
    d.row(
        ui,
        &travel::STAY_DOWN_CLEARANCE,
        "stay_down_clearance",
        |ui| {
            ui.add(m.entry(stay_down_clearance, &entries::STAY_DOWN_CLEARANCE));
        },
    );
    d.row(ui, &travel::LIFT_HEIGHT, "lift_height", |ui| {
        ui.add(m.entry(lift_height, &entries::LIFT_HEIGHT));
    });
}

/// The radius of the arcs onto and off each pass: a trace's vertical leads
/// each on or off first, the radius the same for both.
fn lead_radius(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    let traced = matches!(op.strategy, StrategySpec::Trace { .. });
    // A trace's vertical leads are each on or off, the radius the same.
    let mut leads_on = true;
    // What it was resolved with, before this frame's click.
    let mut as_resolved = true;
    if let StrategySpec::Trace {
        lead_in, lead_out, ..
    } = &mut op.strategy
    {
        let was = (*lead_in, *lead_out);
        d.row(ui, &travel::LEAD_IN, "lead_in", |ui| {
            choice::toggle(ui, lead_in, "down onto each pass along an arc");
        });
        d.row(ui, &travel::LEAD_OUT, "lead_out", |ui| {
            choice::toggle(ui, lead_out, "up off each pass along an arc");
        });
        leads_on = *lead_in || *lead_out;
        as_resolved = was == (*lead_in, *lead_out);
    }
    if !as_resolved {
        ui.ctx().request_repaint();
    }
    if !uses.lead_radius {
        return;
    }
    // The same in as out, as the run would use it: none for one turned off,
    // so its number is said only where one is on.
    let start = r.linking.lead_in.max(r.linking.lead_out);
    let absent = left_out(
        m,
        diameter.is_some() && leads_on && as_resolved,
        start,
        &said(&entries::LEAD_RADIUS, op),
    );
    under(ui, traced, leads_on, |ui| {
        d.row(ui, &travel::LEAD_RADIUS, "linking.lead_radius", |ui| {
            choice::optional(ui, &mut op.linking.lead_radius, start, &absent, |ui, v| {
                ui.add(m.entry(v, &entries::LEAD_RADIUS));
            });
        });
    });
}

/// How it ramps down into the material: the angle, the most it goes
/// down on a lap (a slot's, on a leg), and a slot's height to start from.
fn ramp(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    d.row(ui, &travel::RAMP_ANGLE, "linking.ramp_angle", |ui| {
        ui.add(m.entry(&mut op.linking.ramp_angle, &entries::RAMP_ANGLE));
    });
    // A slot's ramp goes back and forth along it: its most is there
    // and back, half of it each leg, by its own rule.
    let (slot, start) = match r.own {
        Own::Slot { ramp_stepdown, .. } => (true, ramp_stepdown),
        _ => (false, r.linking.ramp_stepdown),
    };
    // The stepdown is the same whatever the tool, so it is said without
    // one.
    let shown = diameter.is_some() || r.passes.stepdown.is_some();
    let entry = if slot {
        &entries::MOST_PER_LEG
    } else {
        &entries::RAMP_STEPDOWN
    };
    let mut absent = left_out(m, shown, start, &said(entry, op));
    // Adaptive clearing's slot down an area's middle goes by a rule of its
    // own.
    if let Own::Adaptive {
        slot_clearing: true,
        ..
    }
    | Own::Adaptive2d {
        slot_clearing: true,
        ..
    } = r.own
    {
        let down_a_slot = left_out(
            m,
            diameter.is_some(),
            r.linking.slot_ramp_stepdown,
            SLOT_RAMP_STEPDOWN,
        );
        absent = format!("{absent}; {down_a_slot}");
    }
    let topic = if slot {
        &travel::MOST_PER_LEG
    } else {
        &travel::MOST_PER_LAP
    };
    d.row(ui, topic, "linking.ramp_stepdown", |ui| {
        choice::optional(
            ui,
            &mut op.linking.ramp_stepdown,
            start,
            &absent,
            |ui, v| {
                ui.add(m.entry(v, entry));
            },
        );
    });
    if let StrategySpec::Slot {
        ramp_clearance_height,
        ..
    } = &mut op.strategy
    {
        d.row(ui, &travel::RAMP_CLEARANCE, "ramp_clearance_height", |ui| {
            ui.add(m.entry(ramp_clearance_height, &entries::RAMP_CLEARANCE_HEIGHT));
        });
    }
}

/// How it goes down into the material, for a strategy that offers a choice,
/// and a helix's diameter.
fn entry(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    let (Some(was), Some(&first)) = (r.linking.entry, uses.entries.first()) else {
        return;
    };
    let mut entry = was;
    d.row(ui, &travel::ENTRY, "linking.entry", |ui| {
        // A profile goes down beside its lead; a pocket where its
        // first ring starts.
        choice::select(ui, "entry", &mut entry, uses.entries, |e| {
            match (e, uses.leads) {
                (Entry::Helix, true) => "helix beside the lead",
                (Entry::Plunge, true) => "plunge beside the lead",
                (Entry::Helix, false) => "helix",
                (Entry::Plunge, false) => "plunge",
                (Entry::Ramp, _) => "ramp along the ring",
            }
        });
    });
    // Left as it was unless changed, so a job that gives the strategy's own,
    // the first it offers, keeps it. Chosen, that one is left out.
    if entry != was {
        op.linking.entry = (entry != first).then_some(entry);
    }
    widgets::dependent(ui, entry == Entry::Helix, |ui| {
        let start = r.linking.helix_diameter;
        let absent = left_out(
            m,
            diameter.is_some(),
            start,
            &said(&entries::HELIX_DIAMETER, op),
        );
        d.row(
            ui,
            &travel::HELIX_DIAMETER,
            "linking.helix_diameter",
            |ui| {
                choice::optional(
                    ui,
                    &mut op.linking.helix_diameter,
                    start,
                    &absent,
                    |ui, v| {
                        ui.add(m.entry(v, &entries::HELIX_DIAMETER));
                    },
                );
            },
        );
    });
}

/// Whether `op` has leads to set. A pocket's take the tool onto its finishing
/// passes and off: a pocket's alone, a contour's and a bore's finishing passes
/// having none.
fn offers_leads(op: &Operation, r: &Resolved) -> bool {
    let pocket = matches!(op.strategy, StrategySpec::Pocket { .. })
        && r.uses.finishing
        && op.passes.finishing.is_some();
    r.uses.leads || pocket
}

/// The leads onto and off each ring, a pocket's finishing passes or a thread,
/// their sizes, and a hole's or a thread's way to its centre.
fn leads(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    // A thread comes straight down its hole's centre and up from it: its
    // leads have no vertical arc.
    let threading = matches!(op.strategy, StrategySpec::Thread { .. });
    if !offers_leads(op, r) {
        return;
    }
    let mut on = op.linking.leads.is_some();
    d.group_row(ui, &travel::LEADS, "linking.leads", |ui| {
        let what = if threading {
            "on and off the thread"
        } else if uses.leads {
            "on and off each ring"
        } else {
            "onto the finishing passes and off"
        };
        choice::toggle(ui, &mut on, what);
    });
    match (on, op.linking.leads.is_some()) {
        (true, false) => op.linking.leads = Some(Leads::default()),
        (false, true) => op.linking.leads = None,
        _ => {}
    }
    // What each size left out comes to, as the run would use it: none for
    // leads just turned on, which the next frame has.
    let sizes = r.linking.leads.or(match r.own {
        Own::Pocket { leads, .. } => leads,
        _ => None,
    });
    if op.linking.leads.is_some() && sizes.is_none() {
        ui.ctx().request_repaint();
    }
    if let (Some(l), Some(sizes)) = (&mut op.linking.leads, sizes) {
        widgets::dependent(ui, true, |ui| {
            // A pocket's finishing passes are entered level, beside the
            // wall: their leads have no vertical arc, nor a thread's.
            let LeadSizes {
                radius,
                straight,
                vertical: upright,
                ..
            } = sizes;
            let vertical = (uses.leads && !threading).then_some((
                &travel::LEAD_VERTICAL,
                &entries::LEAD_VERTICAL,
                &mut l.vertical,
                upright,
            ));
            for (topic, entry, v, start) in vertical.into_iter().chain([
                (
                    &travel::LEAD_STRAIGHT,
                    &entries::LEAD_STRAIGHT,
                    &mut l.straight,
                    straight,
                ),
                (&travel::LEAD_ARC, &entries::LEAD_ARC, &mut l.radius, radius),
            ]) {
                // A rule of the tool's alone, the same whatever the
                // operation.
                let rule = entry.rule_words().unwrap_or_default();
                let tenth = left_out(m, diameter.is_some(), start, rule);
                d.row(ui, topic, entry.path, |ui| {
                    choice::optional(ui, v, start, &tenth, |ui, v| {
                        ui.add(m.entry(v, entry));
                    });
                });
            }
            d.row(ui, &travel::LEAD_SWEEP, "linking.leads.sweep", |ui| {
                ui.add(m.entry(&mut l.sweep, &entries::LEAD_SWEEP));
            });
        });
    }
    // A hole's leads may go to its centre instead.
    let leads_on = op.linking.leads.is_some();
    if let StrategySpec::Bore { lead_to_center, .. }
    | StrategySpec::Circular { lead_to_center, .. } = &mut op.strategy
    {
        widgets::dependent(ui, leads_on, |ui| {
            d.row(ui, &travel::LEAD_TO_CENTER, "lead_to_center", |ui| {
                choice::toggle(ui, lead_to_center, "from the hole's center and back");
            });
        });
    }
    // A thread's leads rise with its helix, and it comes from the
    // hole's centre with or without them.
    if let StrategySpec::Thread {
        helical_leads,
        lead_to_center,
        ..
    } = &mut op.strategy
    {
        widgets::dependent(ui, leads_on, |ui| {
            d.row(ui, &travel::HELICAL_LEADS, "helical_leads", |ui| {
                choice::toggle(ui, helical_leads, "rising with the thread, at its pitch");
            });
        });
        d.row(ui, &travel::THREAD_TO_CENTER, "lead_to_center", |ui| {
            choice::toggle(ui, lead_to_center, "from the hole's center and back");
        });
    }
}
