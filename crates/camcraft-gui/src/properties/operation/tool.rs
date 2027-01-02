//! An operation's Tool tab: the tool it cuts with and its preset, where the
//! tool follows the tool library, then the speeds and feeds it cuts at, where
//! it slows down, and how its shaft and holder are kept clear.

use camcraft_job::entries::{self, RPM};
use camcraft_job::{
    HolderClearance, HolderMode, Links, Operation, Passes, Preset, Resolved, StrategySpec,
};
use camcraft_session::library::follow::{Libraries, Standing};
use camcraft_session::library::presets;
use eframe::egui;

use super::{left_out, said, words_of};
use crate::document::Document;
use crate::properties::program_tools::REPLACE_SAID;
use crate::properties::{PropAction, number_said};
use crate::tools::drawing::paint_tool;
use crate::tools::editor::{chip_load_row, feed_per_rev_row, surface_speed_row};
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::help::topics::feeds;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Size, Variant, error, form, hint};

/// The tool of operation `index` of `setup`, `tool_name`, and its preset,
/// where it stands against `libraries`, then the speeds and feeds it cuts at,
/// as the run would use them, `r`. The tool itself is edited in the tool
/// library, which the job's copy follows.
pub(super) fn tool(
    ui: &mut egui::Ui,
    doc: &mut Document,
    (m, libraries): (Measure, &Libraries<'_>),
    (setup, index): (&str, usize),
    (tool_name, r, started): (Option<&str>, &Resolved, &Operation),
    actions: &mut Vec<PropAction>,
) {
    let on = doc.shown_machine_of(setup);
    form(ui, "op-tool", |ui| {
        widgets::row(ui, &feeds::TOOL, |ui| {
            if let Some(t) = tool_name {
                if let Some(n) = doc.tool_number(setup, t) {
                    widgets::tag(ui, &format!("T{}", n.number))
                        .on_hover_text(number_said(on.as_deref()));
                }
                ui.add(egui::Label::new(egui::RichText::new(t).strong()).truncate())
                    .on_hover_text(t);
            } else {
                select_tool(ui, (setup, index), actions);
            }
        });
        // Under it, the ways to change it: here, or wherever it is used.
        if let Some(t) = tool_name {
            ui.label("");
            ui.horizontal(|ui| {
                select_tool(ui, (setup, index), actions);
                if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Replace tool…")
                    .on_hover_text(REPLACE_SAID)
                    .clicked()
                {
                    actions.push(PropAction::ReplaceTool {
                        tool: t.to_string(),
                        machine: on.clone(),
                        with: None,
                    });
                }
            });
            ui.end_row();
        }
        let Some(t) = tool_name else { return };
        let standing = doc
            .job
            .tools
            .get(t)
            .map(|spec| libraries.tool_standing(spec));
        if let Some(standing) = &standing {
            widgets::under_fields(ui, |ui| library_line(ui, t, standing, actions));
        }
        preset_row(ui, doc, setup, index, t);
        if let Some(line) = preset_line(doc, (setup, index), (t, r)) {
            widgets::under_fields(ui, |ui| hint(ui, &line));
        }
    });
    let Some(t) = tool_name else {
        ui.add_space(theme::SPACE_3);
        widgets::diagnostic(ui, widgets::Level::Warn, "no tool yet", |_| {});
        return;
    };
    if let Some(machine) = &on
        && let Some((clash, number)) = doc.number_clash(machine, t)
    {
        let said = format!(
            "'{clash}' is also T{number} on {machine}. Give one of them another number \
             on the machine, under Tools."
        );
        widgets::diagnostic(ui, widgets::Level::Err, &said, |_| {});
    }
    ui.add_space(theme::SPACE_3);
    let Some(spec) = doc.job.tools.get(t) else {
        error(ui, &format!("'{t}' is not among the job's tools"));
        return;
    };
    paint_tool(ui, spec, None, m);
    let cutter = (spec.diameter, spec.flutes);
    widgets::section(ui, "Feed and speed");
    // What the preset, or a fresh operation, gives each: what it shows as
    // changed from, and goes back to.
    let Some(def) = doc.operation_defaults(setup, index) else {
        return;
    };
    let of = camcraft_job::ExpressionOf::Operation {
        setup: setup.to_string(),
        index,
    };
    let Some(formulas) = doc.operation(setup, index).map(|op| {
        camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), op, doc.job.tool_for(op), m)
    }) else {
        return;
    };
    if let Some(op) = doc.operation_mut(setup, index) {
        let mut d = Form::of(&*op, &def).started(started).formulas(formulas);
        form(ui, "feed-speed", |ui| {
            feed_speed(ui, &mut d, m, (op, r), cutter);
        });
        let uses = op.strategy.uses();
        if uses.feed_optimization {
            widgets::section(ui, "Corners");
            corner_feeds(ui, &mut d, m, (&mut op.passes, r));
        }
        if let Some(modes) = holder_modes(&op.strategy) {
            widgets::section(ui, "Shaft and holder");
            holder(ui, &mut d, m, &mut op.passes.holder, modes);
        }
        d.apply(op);
    }
}

/// The button that picks a tool for operation `index` of `setup` alone.
fn select_tool(ui: &mut egui::Ui, (setup, index): (&str, usize), actions: &mut Vec<PropAction>) {
    if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Select tool…")
        .on_hover_text("Choose the tool for this operation only.")
        .clicked()
    {
        actions.push(PropAction::PickTool(setup.to_string(), index));
    }
}

/// Where tool `tool`, `standing`, stands against the tool library, in a
/// line, with a way to it where it follows a tool there.
fn library_line(ui: &mut egui::Ui, tool: &str, standing: &Standing, actions: &mut Vec<PropAction>) {
    match standing {
        Standing::Follows(place) => {
            let whose = if place.is_system() {
                "the System library"
            } else {
                "the tool library"
            };
            hint(
                ui,
                &format!("This tool is linked to '{}' in {whose}.", place.name()),
            )
            .on_hover_text(place.label());
            let shown = egui::RichText::new("Show in tool library").size(theme::TEXT_SM);
            if ui
                .link(shown)
                .on_hover_text("change it there, and the change applies to every job that uses it")
                .clicked()
            {
                actions.push(PropAction::ShowTool(tool.to_string()));
            }
        }
        Standing::NotInLibrary => {
            hint(
                ui,
                "This tool is no longer in the tool library. The job keeps its copy as it is.",
            );
        }
        Standing::NotLinked => {
            hint(
                ui,
                "This tool is not from the tool library. It belongs to this job, and changes to the library don't touch it.",
            );
        }
        Standing::NotRead => {
            hint(
                ui,
                "The tool library could not be read, so this tool is not linked to it for now.",
            );
        }
    }
}

/// The spindle speed and the feeds the operation cuts at, with the surface speed
/// and chip load they come to, which set them when edited: those left out as the
/// run would use them, `r`.
fn feed_speed(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (op, r): (&mut Operation, &Resolved),
    (diameter, flutes): (f64, Option<u32>),
) {
    let turning = r.feeds.rpm;
    let absent = format!("{}, {turning} rev/min", RPM.words().unwrap_or_default());
    d.row(ui, &feeds::SPINDLE, "passes.rpm", |ui| {
        choice::optional(ui, &mut op.passes.rpm, turning, &absent, |ui, rpm| {
            ui.add(m.entry(rpm, &RPM));
        });
    });
    // What the spindle turns at, the operation's own or the tool's.
    let turning = Some(turning);
    let mut rpm = turning;
    surface_speed_row(ui, (d, "passes.rpm"), &mut rpm, diameter, m);
    if rpm != turning {
        op.passes.rpm = rpm;
    }
    // Drilling feeds its holes at the plunge feed: it has no cutting feed.
    if op.strategy.uses().feed {
        d.row(ui, &feeds::CUTTING_FEED, "passes.feed", |ui| {
            ui.add(m.entry(&mut op.passes.feed, &entries::FEED));
        });
        let mut feed = Some(op.passes.feed);
        chip_load_row(ui, (d, "passes.feed"), &mut feed, turning, flutes, m);
        if let Some(f) = feed {
            op.passes.feed = f;
        }
    }
    d.row(ui, &feeds::PLUNGE_FEED, "linking.plunge_feed", |ui| {
        ui.add(m.entry(&mut op.linking.plunge_feed, &entries::PLUNGE_FEED));
    });
    // A drilling's holes are fed down at it: by the revolution, as a drill is
    // charted.
    if matches!(op.strategy, StrategySpec::Drill { .. }) {
        let mut feed = Some(op.linking.plunge_feed);
        feed_per_rev_row(ui, (d, "linking.plunge_feed"), &mut feed, turning, m);
        if let Some(f) = feed {
            op.linking.plunge_feed = f;
        }
    }
    if r.uses.ramp {
        let start = r.feeds.ramp;
        let absent = format!(
            "{}: {} {}",
            said(&entries::RAMP_FEED, op),
            m.feed_number(start),
            m.feed_unit()
        );
        d.row(ui, &feeds::RAMP_FEED, "linking.ramp_feed", |ui| {
            choice::optional(ui, &mut op.linking.ramp_feed, start, &absent, |ui, v| {
                ui.add(m.entry(v, &entries::RAMP_FEED));
            });
        });
    }
    d.row(ui, &feeds::RETRACT_FEED, "linking.retract_feed", |ui| {
        ui.add(m.entry(&mut op.linking.retract_feed, &entries::RETRACT_FEED));
    });
}

/// Slower corners: ticked to slow the cuts at their corners,
/// then where and to what. A value left out is camcraft's default, and says
/// what it comes to.
fn corner_feeds(
    ui: &mut egui::Ui,
    d: &mut Form<Operation>,
    m: Measure,
    (passes, r): (&mut Passes, &Resolved),
) {
    d.optional_group(
        ui,
        &feeds::FEED_OPTIMIZATION,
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
    let twentieth = left_out(
        m,
        true,
        given.radius,
        words_of(&entries::REDUCED_FEED_RADIUS),
    );
    let fifth = left_out(
        m,
        true,
        given.distance,
        words_of(&entries::REDUCED_FEED_DISTANCE),
    );
    widgets::sub_form(ui, "feed_optimization", |ui| {
        d.row(
            ui,
            &feeds::MAX_DIRECTIONAL_CHANGE,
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
            &feeds::REDUCED_FEED_RADIUS,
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
            &feeds::REDUCED_FEED_DISTANCE,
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
            &feeds::REDUCED_FEED,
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
            &feeds::ONLY_INNER_CORNERS,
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
        d.row(ui, &feeds::HOLDER_MODE, "passes.holder.mode", |ui| {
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
                &feeds::SHANK_CLEARANCE,
                "passes.holder.shank_clearance",
                |ui| {
                    ui.add(m.entry(&mut h.shank_clearance, &entries::SHANK_CLEARANCE));
                },
            );
            d.row(
                ui,
                &feeds::HOLDER_CLEARANCE,
                "passes.holder.holder_clearance",
                |ui| {
                    ui.add(m.entry(&mut h.holder_clearance, &entries::HOLDER_CLEARANCE));
                },
            );
        });
    });
}

/// Which preset the operation's values came from, and why it was that one,
/// in a line: the tool's for the stock's material, its first, or one worked
/// out for the stock's metal, as it works out now ([`presets::took_line`]),
/// against its feeds as the run would use them, `r`'s.
fn preset_line(
    doc: &Document,
    (setup, index): (&str, usize),
    (tool, r): (&str, &Resolved),
) -> Option<String> {
    let (spec, op) = (doc.job.tools.get(tool)?, doc.operation(setup, index)?);
    let (material, machine) = doc.made_in(setup);
    let took = (op.preset.as_deref(), &r.feeds);
    presets::took_line(spec, took, material, machine)
}

/// Which of the tool's presets the operation's values came from: a row of the
/// tool form. Its own, and in a metal it has none for, the one worked out.
fn preset_row(ui: &mut egui::Ui, doc: &mut Document, setup: &str, index: usize, tool: &str) {
    let (material, machine) = doc.made_in(setup);
    let presets: Vec<Preset> = doc
        .job
        .tools
        .get(tool)
        .map(|t| {
            presets::offered(t, material, machine)
                .into_iter()
                .map(std::borrow::Cow::into_owned)
                .collect()
        })
        .unwrap_or_default();
    let Some(op) = doc.operation_mut(setup, index) else {
        return;
    };
    let none = "none";
    widgets::row(ui, &feeds::PRESET, |ui| {
        let shown = op.preset.as_deref().unwrap_or(none).to_string();
        let select = choice::Select::new(("op-preset", setup, index), shown);
        typed::named("preset", || {
            select.show(ui, |list| {
                for p in &presets {
                    if list.option(op.preset.as_deref() == Some(p.name.as_str()), &p.name) {
                        op.apply_preset(p);
                    }
                }
                if list.option(op.preset.is_none(), none) {
                    op.preset = None;
                }
            })
        });
    });
}
