//! An operation's Linking tab: how it moves between cuts, and into and out of
//! them.

use camcraft_core::job::entries;
use camcraft_core::job::{
    Entry, LeadSizes, Leads, Operation, Own, Reach, Resolved, Retraction, SLOT_RAMP_STEPDOWN,
    StrategySpec,
};

use super::{left_out, said};

use crate::ui::defaults::Defaults;
use eframe::egui;

use crate::help::topics::linking as link;
use crate::ui::measure::Measure;
use crate::ui::widgets::{self, form};

/// How the operation moves between cuts. A value left out is the strategy's own,
/// and says what that comes to for the tool chosen, `diameter` across, as
/// the run would use it, `r`.
pub(super) fn linking(
    ui: &mut egui::Ui,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    d: &mut Defaults<Operation>,
    diameter: Option<f64>,
) {
    let uses = op.strategy.uses();
    form(ui, "linking", |ui| {
        d.row(ui, &link::RETRACT_FEED, "linking.retract_feed", |ui| {
            m.feed_field(ui, &mut op.linking.retract_feed, 50_000.0);
        });
        if uses.stay_down {
            d.row(ui, &link::RETRACTION, "linking.retraction", |ui| {
                widgets::select(
                    ui,
                    "retraction",
                    &mut op.linking.retraction,
                    &[Retraction::Minimum, Retraction::Full],
                    |r| match r {
                        Retraction::Minimum => "minimum, clear of the material",
                        Retraction::Full => "full, to the retract height",
                    },
                );
            });
        }
        d.row(ui, &link::SAFE_DISTANCE, "linking.safe_distance", |ui| {
            m.length_field(ui, &mut op.linking.safe_distance, 0.1, 1_000.0, "");
        });
        stay_down(ui, d, m, (op, r), diameter);
        adaptive_stay_down(ui, d, m, &mut op.strategy);
        lead_radius(ui, d, m, (op, r), diameter);
        if uses.ramp {
            ramp(ui, d, m, (op, r), diameter);
        }
        entry(ui, d, m, (op, r), diameter);
        leads(ui, d, m, (op, r), diameter);
        if uses.reorder {
            reorder(ui, d, op);
        }
    });
}

/// How far the tool may go between cuts without lifting: a trace's only when
/// it keeps the tool down.
fn stay_down(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    // A trace stays down only when it keeps the tool down.
    let mut kept_down = true;
    // What it was resolved with, before this frame's click.
    let mut as_resolved = true;
    if let StrategySpec::Trace { keep_tool_down, .. } = &mut op.strategy {
        as_resolved = *keep_tool_down;
        d.row(ui, &link::KEEP_TOOL_DOWN, "keep_tool_down", |ui| {
            ui.checkbox(keep_tool_down, "between passes, where they are near");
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
    widgets::dependent(ui, kept_down, |ui| {
        d.row(ui, &link::STAY_DOWN, "linking.stay_down", |ui| {
            widgets::optional(ui, &mut op.linking.stay_down, start, &absent, |ui, v| {
                m.length_field(ui, v, 0.5, 10_000.0, "up to ");
            });
        });
    });
}

/// Adaptive clearing's own, 3D or 2D: how keen it is to stay down, how far
/// clear of the material it goes when it does, and how high it lifts.
fn adaptive_stay_down(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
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
    d.row(ui, &link::STAY_DOWN_LEVEL, "stay_down_level", |ui| {
        ui.add(
            egui::Slider::new(stay_down_level, 0.0..=100.0)
                .step_by(10.0)
                .suffix("%")
                // Arithmetic typed into its number is worked out, and a
                // formula kept, as in every number field.
                .custom_parser(crate::ui::typed::or_formula(
                    crate::ui::typed::field_made(),
                    crate::ui::typed::plain,
                ))
                .custom_formatter(|v, _| match v {
                    v if v <= 0.0 => "least".into(),
                    v if v >= 100.0 => "most".into(),
                    v => format!("{v:.0}"),
                }),
        );
    });
    d.row(
        ui,
        &link::STAY_DOWN_CLEARANCE,
        "stay_down_clearance",
        |ui| {
            m.length_field(ui, stay_down_clearance, 0.05, 100.0, "");
        },
    );
    d.row(ui, &link::LIFT_HEIGHT, "lift_height", |ui| {
        m.length_field(ui, lift_height, 0.05, 100.0, "");
    });
}

/// The radius of the arcs onto and off each pass: a trace's vertical leads
/// each on or off first, the radius the same for both.
fn lead_radius(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    // A trace's vertical leads are each on or off, the radius the same.
    let mut leads_on = true;
    // What it was resolved with, before this frame's click.
    let mut as_resolved = true;
    if let StrategySpec::Trace {
        lead_in, lead_out, ..
    } = &mut op.strategy
    {
        let was = (*lead_in, *lead_out);
        d.row(ui, &link::LEAD_IN, "lead_in", |ui| {
            ui.checkbox(lead_in, "down onto each pass along an arc");
        });
        d.row(ui, &link::LEAD_OUT, "lead_out", |ui| {
            ui.checkbox(lead_out, "up off each pass along an arc");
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
    widgets::dependent(ui, leads_on, |ui| {
        d.row(ui, &link::LEAD_RADIUS, "linking.lead_radius", |ui| {
            widgets::optional(ui, &mut op.linking.lead_radius, start, &absent, |ui, v| {
                m.length_field(ui, v, 0.05, 100.0, "");
            });
        });
    });
}

/// How it ramps down into the material: the angle, the feed, the most it goes
/// down on a lap (a slot's, on a leg), and a slot's height to start from.
fn ramp(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    d.row(ui, &link::RAMP_ANGLE, "linking.ramp_angle", |ui| {
        ui.add(
            widgets::number(&mut op.linking.ramp_angle)
                .speed(0.1)
                .range(0.1..=45.0)
                .suffix("°"),
        );
    });
    let start = r.feeds.ramp;
    let absent = format!(
        "{}: {} {}",
        said(&entries::RAMP_FEED, op),
        m.feed_number(start),
        m.feed_unit()
    );
    d.row(ui, &link::RAMP_FEED, "linking.ramp_feed", |ui| {
        widgets::optional(ui, &mut op.linking.ramp_feed, start, &absent, |ui, v| {
            m.feed_field(ui, v, 50_000.0);
        });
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
        &link::MOST_PER_LEG
    } else {
        &link::MOST_PER_LAP
    };
    d.row(ui, topic, "linking.ramp_stepdown", |ui| {
        widgets::optional(
            ui,
            &mut op.linking.ramp_stepdown,
            start,
            &absent,
            |ui, v| {
                m.length_field(ui, v, 0.1, 1000.0, "");
            },
        );
    });
    if let StrategySpec::Slot {
        ramp_clearance_height,
        ..
    } = &mut op.strategy
    {
        d.row(ui, &link::RAMP_CLEARANCE, "ramp_clearance_height", |ui| {
            m.length_field(ui, ramp_clearance_height, 0.1, 100.0, "");
        });
    }
}

/// How it goes down into the material, for a strategy that offers a choice,
/// and a helix's diameter.
fn entry(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    let (Some(mut entry), Some(&first)) = (r.linking.entry, uses.entries.first()) else {
        return;
    };
    d.row(ui, &link::ENTRY, "linking.entry", |ui| {
        // A profile goes down beside its lead; a pocket where its
        // first ring starts.
        widgets::select(ui, "entry", &mut entry, uses.entries, |e| {
            match (e, uses.leads) {
                (Entry::Helix, true) => "helix beside the lead",
                (Entry::Plunge, true) => "plunge beside the lead",
                (Entry::Helix, false) => "helix",
                (Entry::Plunge, false) => "plunge",
                (Entry::Ramp, _) => "ramp along the ring",
            }
        });
    });
    // The strategy's own, the first it offers, is written only when
    // changed.
    op.linking.entry = (entry != first).then_some(entry);
    widgets::dependent(ui, entry == Entry::Helix, |ui| {
        let start = r.linking.helix_diameter;
        let absent = left_out(
            m,
            diameter.is_some(),
            start,
            &said(&entries::HELIX_DIAMETER, op),
        );
        d.row(ui, &link::HELIX_DIAMETER, "linking.helix_diameter", |ui| {
            widgets::optional(
                ui,
                &mut op.linking.helix_diameter,
                start,
                &absent,
                |ui, v| {
                    m.length_field(ui, v, 0.1, 1000.0, "");
                },
            );
        });
    });
}

/// The leads onto and off each ring, a pocket's finishing passes or a thread,
/// their sizes, and a hole's or a thread's way to its centre.
fn leads(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    diameter: Option<f64>,
) {
    let uses = r.uses;
    // A pocket's leads take the tool onto its finishing passes and off: a
    // pocket's alone, a contour's and a bore's finishing passes having none.
    let pocket_leads = matches!(op.strategy, StrategySpec::Pocket { .. })
        && uses.finishing
        && op.passes.finishing.is_some();
    // A thread comes straight down its hole's centre and up from it: its
    // leads have no vertical arc.
    let threading = matches!(op.strategy, StrategySpec::Thread { .. });
    if !(uses.leads || pocket_leads) {
        return;
    }
    let mut on = op.linking.leads.is_some();
    d.group_row(ui, &link::LEADS, "linking.leads", |ui| {
        let what = if threading {
            "on and off the thread"
        } else if uses.leads {
            "on and off each ring"
        } else {
            "onto the finishing passes and off"
        };
        ui.checkbox(&mut on, what);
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
                &link::LEAD_VERTICAL,
                &entries::LEAD_VERTICAL,
                &mut l.vertical,
                upright,
            ));
            for (topic, entry, v, start) in vertical.into_iter().chain([
                (
                    &link::LEAD_STRAIGHT,
                    &entries::LEAD_STRAIGHT,
                    &mut l.straight,
                    straight,
                ),
                (&link::LEAD_ARC, &entries::LEAD_ARC, &mut l.radius, radius),
            ]) {
                // A rule of the tool's alone, the same whatever the
                // operation.
                let rule = entry.rule_words().unwrap_or_default();
                let tenth = left_out(m, diameter.is_some(), start, rule);
                d.row(ui, topic, entry.path, |ui| {
                    widgets::optional(ui, v, start, &tenth, |ui, v| {
                        m.length_field(ui, v, 0.05, 1000.0, "");
                    });
                });
            }
            d.row(ui, &link::LEAD_SWEEP, "linking.leads.sweep", |ui| {
                ui.add(
                    widgets::number(&mut l.sweep)
                        .speed(1.0)
                        .range(1.0..=180.0)
                        .suffix("°"),
                );
            });
        });
    }
    // A hole's leads may go to its centre instead.
    let leads_on = op.linking.leads.is_some();
    if let StrategySpec::Bore { lead_to_center, .. }
    | StrategySpec::Circular { lead_to_center, .. } = &mut op.strategy
    {
        widgets::dependent(ui, leads_on, |ui| {
            d.row(ui, &link::LEAD_TO_CENTER, "lead_to_center", |ui| {
                ui.checkbox(lead_to_center, "from the hole's centre and back");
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
            d.row(ui, &link::HELICAL_LEADS, "helical_leads", |ui| {
                ui.checkbox(helical_leads, "rising with the thread, at its pitch");
            });
        });
        d.row(ui, &link::THREAD_TO_CENTER, "lead_to_center", |ui| {
            ui.checkbox(lead_to_center, "from the hole's centre and back");
        });
    }
}

/// Whether the cuts are put in another order to shorten travel, and turned
/// round to do it.
fn reorder(ui: &mut egui::Ui, d: &mut Defaults<Operation>, op: &mut Operation) {
    d.row(ui, &link::REORDER, "linking.reorder", |ui| {
        ui.checkbox(&mut op.linking.reorder, "to shorten travel");
    });
    // One that cuts both ways turns a pass round wherever that is
    // nearer, asked or not.
    let one_way = !op.strategy.cuts_both_ways();
    widgets::dependent(ui, op.linking.reorder && one_way, |ui| {
        d.row(ui, &link::REVERSE, "linking.allow_reverse", |ui| {
            ui.checkbox(&mut op.linking.allow_reverse, "allow (changes climb)");
        });
    });
}
