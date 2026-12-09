//! An operation's Tool tab: the tool it cuts with and its preset, where the
//! tool follows the tool library, then the speeds and feeds it cuts at.

use camcraft_core::job::entries::RPM;
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{Operation, Preset, Resolved, StrategySpec};
use camcraft_session::library::follow::{Libraries, Standing};
use camcraft_session::presets;
use eframe::egui;

use crate::document::Document;
use crate::help::topics::feeds;
use crate::properties::PropAction;
use crate::tools::drawing::paint_tool;
use crate::tools::editor::{FASTEST_RPM, chip_load_row, feed_per_rev_row, surface_speed_row};
use crate::ui::defaults::Defaults;
use crate::ui::field;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant, error, form, hint};

/// The tool of operation `index` of `setup`, `tool_name`, and its preset,
/// where it stands against `libraries`, then the speeds and feeds it cuts at,
/// as the run would use them, `r`. The tool itself is edited in the tool
/// library, which the job's copy follows.
pub(super) fn tool(
    ui: &mut egui::Ui,
    doc: &mut Document,
    (m, libraries): (Measure, &Libraries<'_>),
    (setup, index): (&str, usize),
    (tool_name, r): (Option<&str>, &Resolved),
    actions: &mut Vec<PropAction>,
) {
    form(ui, "op-tool", |ui| {
        widgets::row(ui, &feeds::TOOL, |ui| {
            if let Some(t) = tool_name {
                ui.strong(t);
                if let Some(spec) = doc.job.tools.get(t) {
                    widgets::tag(ui, &format!("T{}", spec.number)).on_hover_text("its tool number");
                }
            }
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Select tool…").clicked() {
                actions.push(PropAction::PickTool(setup.to_string(), index));
            }
        });
        if let Some(t) = tool_name {
            preset_row(ui, doc, setup, index, t);
        }
    });
    if let Some(t) = tool_name {
        preset_line(ui, doc, (setup, index), (t, r));
    }
    let Some(t) = tool_name else {
        ui.add_space(theme::SPACE_3);
        widgets::diagnostic(ui, widgets::Level::Warn, "no tool yet", |_| {});
        return;
    };
    let standing = doc
        .job
        .tools
        .get(t)
        .map(|spec| libraries.tool_standing(spec));
    if let Some(standing) = &standing {
        library_line(ui, t, standing, actions);
    }
    if let Some(clash) = doc.number_clash(t) {
        let number = doc.job.tools.get(t).map_or(0, |x| x.number);
        // A System library bit's number is the System library's.
        let system = matches!(&standing, Some(Standing::Follows(p)) if p.is_system());
        widgets::diagnostic(
            ui,
            widgets::Level::Err,
            &format!("'{clash}' is also T{number}"),
            |ui| {
                let r = ui
                    .add_enabled_ui(!system, |ui| {
                        widgets::button(ui, Variant::Secondary, Size::Sm, None, "Renumber")
                    })
                    .inner
                    .on_disabled_hover_text(
                        "A System library bit's number can't be changed: copy it to your \
                         library, or renumber the other tool",
                    );
                if r.clicked() {
                    actions.push(PropAction::Renumber(t.to_string()));
                }
            },
        );
    }
    ui.add_space(theme::SPACE_3);
    let Some(spec) = doc.job.tools.get(t) else {
        error(ui, &format!("'{t}' is not among the job's tools"));
        return;
    };
    paint_tool(ui, spec, None, m);
    let cutter = (spec.diameter, spec.flutes);
    let turning = r.feeds.rpm;
    widgets::section(ui, "Feed and speed");
    // What the preset, or a fresh operation, gives each: what it shows as
    // changed from, and goes back to.
    let Some(def) = doc.operation_defaults(setup, index) else {
        return;
    };
    let of = camcraft_core::job::ExpressionOf::Operation {
        setup: setup.to_string(),
        index,
    };
    let Some(formulas) = doc
        .operation(setup, index)
        .map(|op| crate::ui::formulas::of(doc, &of, op, doc.job.tool_for(op), m))
    else {
        return;
    };
    if let Some(op) = doc.operation_mut(setup, index) {
        let mut d = Defaults::of(&*op, &def).formulas(formulas);
        form(ui, "feed-speed", |ui| {
            feed_speed(ui, &mut d, m, (op, turning), cutter);
        });
        d.apply(op);
    }
}

/// Where tool `tool`, `standing`, stands against the tool library, in a
/// line, with a way to it where it follows a tool there.
fn library_line(ui: &mut egui::Ui, tool: &str, standing: &Standing, actions: &mut Vec<PropAction>) {
    ui.add_space(theme::SPACE_2);
    ui.horizontal_wrapped(|ui| match standing {
        Standing::Follows(place) => {
            let whose = if place.is_system() {
                "the System library's"
            } else {
                "the tool library's"
            };
            hint(ui, &format!("Follows {whose} '{}'.", place.name())).on_hover_text(place.label());
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Show in tool library")
                .on_hover_text("edit it there: every job that has it follows")
                .clicked()
            {
                actions.push(PropAction::ShowTool(tool.to_string()));
            }
        }
        Standing::NotInLibrary => {
            hint(
                ui,
                "Not in the tool library any more: the job keeps its copy as it is.",
            );
        }
        Standing::NotLinked => {
            hint(
                ui,
                "Not from the tool library: the job's own, which nothing there changes.",
            );
        }
        Standing::NotRead => {
            hint(
                ui,
                "The tool library could not be read, so this tool does not follow it now.",
            );
        }
    });
}

/// The spindle speed and the feeds the operation cuts at, with the surface speed
/// and chip load they come to, which set them when edited: the spindle
/// `turning` as the run would turn it.
fn feed_speed(
    ui: &mut egui::Ui,
    d: &mut Defaults<Operation>,
    m: Measure,
    (op, turning): (&mut Operation, u32),
    (diameter, flutes): (f64, Option<u32>),
) {
    let absent = format!("{}, {turning} rev/min", RPM.words().unwrap_or_default());
    d.row(ui, &feeds::SPINDLE, "passes.rpm", |ui| {
        widgets::optional(ui, &mut op.passes.rpm, turning, &absent, |ui, rpm| {
            ui.add(
                field::number(rpm)
                    .range(1..=FASTEST_RPM)
                    .step(50.0)
                    .of(Quantity::Speed),
            );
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
            m.feed_field(ui, &mut op.passes.feed, 50_000.0);
        });
        let mut feed = Some(op.passes.feed);
        chip_load_row(ui, (d, "passes.feed"), &mut feed, turning, flutes, m);
        if let Some(f) = feed {
            op.passes.feed = f;
        }
    }
    d.row(ui, &feeds::PLUNGE_FEED, "linking.plunge_feed", |ui| {
        m.feed_field(ui, &mut op.linking.plunge_feed, 50_000.0);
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
}

/// Which preset the operation's values came from, and why it was that one,
/// in a line: the tool's for the stock's material, its first, or one worked
/// out for the stock's metal, as it works out now ([`presets::took_line`]),
/// against its feeds as the run would use them, `r`'s.
fn preset_line(
    ui: &mut egui::Ui,
    doc: &Document,
    (setup, index): (&str, usize),
    (tool, r): (&str, &Resolved),
) {
    let (Some(spec), Some(op)) = (doc.job.tools.get(tool), doc.operation(setup, index)) else {
        return;
    };
    let (material, machine) = doc.made_in(setup);
    let took = (op.preset.as_deref(), &r.feeds);
    if let Some(line) = presets::took_line(spec, took, material, machine) {
        ui.add_space(theme::SPACE_2);
        hint(ui, &line);
    }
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
        egui::ComboBox::from_id_salt(("op-preset", setup, index))
            .selected_text(op.preset.as_deref().unwrap_or(none))
            .show_ui(ui, |ui| {
                for p in &presets {
                    if ui
                        .selectable_label(op.preset.as_deref() == Some(p.name.as_str()), &p.name)
                        .clicked()
                    {
                        op.apply_preset(p);
                    }
                }
                if ui.selectable_label(op.preset.is_none(), none).clicked() {
                    op.preset = None;
                }
            });
    });
}
