//! The dock across the foot of the window, under the tree, the view and the
//! panel ([decision 0093], stages 2 and 3): one piece, drawn by [`show`] from
//! the job, in three states.
//!
//! - Simulate off: one thin line: the switch, what the setup shown is
//!   (generated, out of date, generating and how far, not generated), a
//!   Generate button where it is not generated or out of date and nothing is
//!   generating, and which machine's run it shows.
//! - Simulate on: the line, then the transport and the timeline.
//! - On and opened (stage 3): the timeline along what the analysis reads,
//!   the graphs directly under it on its time axis, and beside them what the
//!   tool does at the playhead, what is read, the figures, the time by chip
//!   and the flags; or tabs where the dock is too narrow for both. Opened by
//!   a control on the line or a double click on the timeline; as tall as its
//!   top edge is dragged, at most two thirds of the window, which is kept,
//!   as whether it is opened, per computer.
//!
//! A model or a layout shown, the line says it has no program.
//!
//! [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md

use eframe::egui;

use crate::analyze;
use crate::document::{Document, SetupState, Showing, Status};
use crate::help::Help;
use crate::help::topics::app;
use crate::playback::transport::{self, Along, RunOn};
use crate::playback::{self, GoneTo, playing_back};
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant};

/// The least an opened dock is, in points: the line, the transport and a
/// few rows of what is under them.
const OPENED_LEAST: f32 = 220.0;

/// The most of the window's height an opened dock takes.
const OPENED_MOST: f32 = 2.0 / 3.0;

/// How wide the column beside the graphs is, in a dock `width` wide: what is
/// at the playhead, what is read, the figures, the time by chip and the
/// flags. A third of the dock, wide enough for its rows whole, and no wider.
fn side_width(width: f32) -> f32 {
    (width * 0.34).clamp(SIDE_LEAST, SIDE_MOST)
}

/// The least and the most the column beside the graphs is.
const SIDE_LEAST: f32 = 340.0;
const SIDE_MOST: f32 = 460.0;

/// The least width the graphs are given beside it; narrower, tabs.
const GRAPHS_LEAST: f32 = 480.0;

/// The gap between the graphs and the column beside them, a rule down it.
const GAP: f32 = 17.0;

/// What opens the dock says, and what closes it.
pub const OPEN: &str =
    "Open the dock: what is at the playhead, and the analysis (or double-click the timeline)";
pub const CLOSE: &str = "Close the dock (or double-click the timeline)";

/// Where whether the dock is opened is kept.
fn opened_id() -> egui::Id {
    egui::Id::new("dock-opened")
}

/// Where which tab of a narrow dock is shown is kept.
fn tab_id() -> egui::Id {
    egui::Id::new("dock-tab")
}

/// What the dock asks of the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// Generate setup the named setup.
    Generate(String),
    /// Show the run on this machine.
    RunOn(String),
    /// A "go there", in the named setup.
    GoneTo(String, GoneTo),
}

/// Whether the dock is opened, as last left on this computer.
pub fn opened(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(opened_id()))
        .unwrap_or(false)
}

/// Open the dock, or close it.
pub fn set_opened(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_persisted(opened_id(), open));
}

/// The dock, across the foot of `ui`, the window, before the panels at its
/// sides are, for job `doc`, with `run_on` the machines its setup shown is
/// run on where more than one. What it asks.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    run_on: Option<&RunOn>,
    m: Measure,
) -> Vec<Asked> {
    let ctx = ui.ctx().clone();
    let view = ui.available_height();
    let on = doc.simulating();
    let setup = doc.shown_setup().map(str::to_string);
    let back = setup
        .as_ref()
        .and_then(|s| doc.setups.get(s))
        .is_some_and(|s| playing_back(s, on));
    let open = back && opened(&ctx);
    let frame = egui::Frame::new()
        .fill(theme::egui_color(theme::surface_1()))
        .inner_margin(egui::Margin::symmetric(8, 6));
    let mut asked = Vec::new();
    let body = |ui: &mut egui::Ui| {
        // What is drawn in it, for a picture to tell it from what is
        // clipped beside it.
        #[cfg(all(test, feature = "ui-snapshots"))]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("dock-ui"), ui.unique_id()));
        line(ui, doc, (setup.as_deref(), run_on), back, m, &mut asked);
        let Some(name) = setup.as_deref() else {
            return;
        };
        if !back {
            return;
        }
        let Some(state) = doc.setups.get_mut(name) else {
            return;
        };
        ui.add_space(theme::SPACE_2);
        transport::controls(ui, state, m);
        ui.add_space(theme::SPACE_2);
        if !open {
            if transport::timeline(ui, state, None) {
                set_opened(ui.ctx(), true);
            }
            return;
        }
        if let Some(gone) = opened_dock(ui, doc, name, m) {
            asked.push(Asked::GoneTo(name.to_string(), gone));
        }
    };
    let _drawn = if open {
        egui::Panel::bottom("dock-opened")
            .frame(frame)
            .resizable(true)
            .default_size(view * 0.4)
            .size_range(OPENED_LEAST.min(view * OPENED_MOST)..=view * OPENED_MOST)
            .show(ui, body)
    } else {
        egui::Panel::bottom("dock")
            .frame(frame)
            .resizable(false)
            .show(ui, body)
    };
    // Where it is, for a picture to find what is drawn in it.
    #[cfg(all(test, feature = "ui-snapshots"))]
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("dock-rect"), _drawn.response.rect));
    asked
}

/// The dock's line: the switch, and what is shown: a setup's state with
/// Generate where it wants it, or that a model or a layout has no program;
/// at the right, opening the dock where it can be, and which machine's run
/// is shown.
fn line(
    ui: &mut egui::Ui,
    doc: &mut Document,
    (setup, run_on): (Option<&str>, Option<&RunOn>),
    back: bool,
    m: Measure,
    asked: &mut Vec<Asked>,
) {
    let ctx = ui.ctx().clone();
    let (generate, chose) = egui::Sides::new().shrink_left().truncate().show(
        ui,
        |ui| {
            let mut on = doc.simulating();
            if crate::ui::field::choice::toggle(ui, &mut on, "Simulate")
                .help(&app::SIMULATE)
                .changed()
            {
                doc.simulate(on);
            }
            ui.add_space(theme::SPACE_3);
            match (setup, doc.showing()) {
                (Some(name), _) => return state_said(ui, doc, name, m),
                (None, Some(Showing::Model(_))) => alone(ui, "A model"),
                (None, Some(Showing::Layout(_))) => alone(ui, "A layout"),
                _ => {}
            }
            None
        },
        |ui| {
            if back {
                let open = opened(&ctx);
                let (icon, tip) = if open {
                    (widgets::Icon::ChevronDown, CLOSE)
                } else {
                    (widgets::Icon::ChevronUp, OPEN)
                };
                if widgets::icon_button(ui, icon, tip).clicked() {
                    set_opened(&ctx, !open);
                }
            }
            run_on.and_then(|r| transport::run_on(ui, r))
        },
    );
    asked.extend(generate.map(Asked::Generate));
    asked.extend(chose.map(Asked::RunOn));
}

/// That `what`, a model or a layout, has no program.
fn alone(ui: &mut egui::Ui, what: &str) {
    ui.label(widgets::hint_text(format!(
        "{what} has no program of its own. Select a setup, or one of its operations, to see it cut."
    )));
}

/// What setup `name` is, said: generated, out of date, generating, not
/// generated; and a Generate button where it is not generated or out of
/// date, and nothing is generating. The setup to generate, where it was
/// clicked.
fn state_said(ui: &mut egui::Ui, doc: &Document, name: &str, m: Measure) -> Option<String> {
    let status = doc.status(name);
    let state = doc.setups.get(name);
    let unfit = state.is_some_and(playback::out_of_date);
    let (text, hover) = match status {
        Status::Running => {
            ui.spinner();
            let text = match doc.generated_share(name) {
                Some(share) => format!("Generating: {:.0}%.", share * 100.0),
                None => "Generating: laying out the part and stock.".into(),
            };
            (text, None)
        }
        Status::NotRun => ("Not generated.".into(), None),
        Status::Stopped => (
            "Stopped: what shows is as far as it got.".into(),
            Some("It generates again once it changes."),
        ),
        Status::Failed => (
            "Generating it failed: see the log.".into(),
            Some("What shows is as far as it got."),
        ),
        Status::Stale if unfit => (
            "Out of date: shown as designed until it is generated again.".into(),
            Some("The part, the stock or the layout changed since it was generated."),
        ),
        Status::Stale => (
            "Out of date: what shows was made before the setup changed.".into(),
            Some(
                "It generates again as soon as editing settles, where Generate is on in Settings.",
            ),
        ),
        Status::Verified | Status::Warnings | Status::Refused => ("Generated.".into(), None),
    };
    let level = match status {
        Status::Failed => Some(widgets::Level::Err),
        Status::Stale | Status::Stopped => Some(widgets::Level::Warn),
        _ => None,
    };
    let text = match level {
        Some(level) => egui::RichText::new(text).color(level.color()),
        None => widgets::hint_text(text),
    };
    let said = ui.label(text);
    if let Some(hover) = hover {
        said.on_hover_text(hover);
    }
    if matches!(
        status,
        Status::Verified | Status::Warnings | Status::Refused
    ) && let Some(state) = state
    {
        run_result(ui, state, m);
    }
    let wants = matches!(
        status,
        Status::NotRun | Status::Stale | Status::Stopped | Status::Failed
    );
    let generating = doc
        .job
        .setups
        .iter()
        .any(|s| doc.status(&s.name) == Status::Running);
    if !wants || generating {
        return None;
    }
    let why_not = doc.cannot_generate(name, None);
    let clicked = ui
        .add_enabled_ui(why_not.is_none(), |ui| {
            widgets::button(ui, Variant::Secondary, Size::Sm, None, "Generate")
        })
        .inner
        .on_hover_text(format!("generates setup '{name}' now"))
        .on_disabled_hover_text(why_not.unwrap_or_default())
        .clicked();
    clicked.then(|| name.to_string())
}

/// What the last run of `state` found, beside *Generated.*: verified, or
/// what is wrong, and the rapid moves through the stock, by operation on
/// hover. Each operation's time is in the tree, and every check in its
/// window.
fn run_result(ui: &mut egui::Ui, state: &SetupState, m: Measure) {
    let Some(ran) = &state.ran else {
        return;
    };
    let result = &ran.ran.result;
    let v = &result.verify;
    if result.is_clean() {
        ui.colored_label(widgets::Level::Ok.color(), "Verified: no gouges.");
    } else {
        ui.colored_label(
            widgets::Level::Err.color(),
            format!(
                "NOT verified: {} gouged column(s), deepest {}.",
                camcraft_session::checks::thousands(v.gouged),
                m.length(v.deepest_gouge_mm, 3)
            ),
        );
    }
    let rapids: Vec<String> = result
        .operations
        .iter()
        .filter(|o| o.sim.rapid_contacts > 0)
        .map(|o| format!("{}: {}", o.name, o.sim.rapid_contacts))
        .collect();
    let n: u64 = result.operations.iter().map(|o| o.sim.rapid_contacts).sum();
    if n > 0 {
        ui.colored_label(
            widgets::Level::Err.color(),
            format!(
                "{} rapid move(s) through the stock.",
                camcraft_session::checks::thousands(n)
            ),
        )
        .on_hover_text(rapids.join("\n"));
    }
}

/// Opened, under the transport: the timeline along what the analysis
/// reads, inset by the graphs' gutter, and the graphs directly under it on
/// its time axis, so the playhead is one line through them all; beside
/// them, what is at the playhead, what is read, the figures, the time by
/// chip and the flags. Too narrow for both, tabs over the timeline. Where a
/// "go there" in them went.
fn opened_dock(ui: &mut egui::Ui, doc: &mut Document, name: &str, m: Measure) -> Option<GoneTo> {
    let on = doc.simulating();
    let tree = playback::selected_operation(&doc.selection, name);
    let state = doc.setups.get_mut(name)?;
    let kept = &mut doc.kept;
    let width = ui.available_width();
    let beside = side_width(width);
    let wide = width >= GRAPHS_LEAST + GAP + beside;
    let main = if wide { width - GAP - beside } else { width };
    analyze::prepare(state, kept.as_ref(), tree, main - analyze::GUTTER, m);
    let along = analyze::along(state).map(|(axis, length)| Along {
        axis: axis.clone(),
        length,
        inset: analyze::GUTTER,
    });
    let ctx = ui.ctx().clone();
    let timeline = |ui: &mut egui::Ui, state: &mut SetupState| {
        if transport::timeline(ui, state, along.as_ref()) {
            set_opened(&ctx, false);
        }
    };
    if wide {
        let height = ui.available_height();
        let spacing = ui.spacing().item_spacing;
        return ui
            .horizontal_top(|ui| {
                // The columns side by side exactly, a gap with a rule down
                // it between; inside each, the spacing as everywhere.
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(main, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing = spacing;
                        ui.set_min_size(egui::vec2(main, height));
                        timeline(ui, state);
                        graphs(ui, state, m);
                    },
                );
                let (gap, _) =
                    ui.allocate_exact_size(egui::vec2(GAP, height), egui::Sense::hover());
                ui.painter().vline(
                    gap.center().x,
                    gap.y_range(),
                    egui::Stroke::new(1.0, theme::egui_color(theme::border())),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(beside, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing = spacing;
                        ui.set_min_size(egui::vec2(beside, height));
                        side(ui, state, (kept, name), m, on, true)
                    },
                )
                .inner
            })
            .inner;
    }
    let mut tab = ui
        .data_mut(|d| d.get_persisted::<usize>(tab_id()))
        .unwrap_or(0);
    let tabs = [
        widgets::Tab::new("Over time"),
        widgets::Tab::new("At the playhead"),
        widgets::Tab::new("Figures"),
    ];
    if widgets::tabs(ui, &mut tab, &tabs) {
        ui.data_mut(|d| d.insert_persisted(tab_id(), tab));
    }
    ui.add_space(theme::SPACE_2);
    timeline(ui, state);
    match tab {
        1 => {
            at_playhead(ui, state, m, on);
            None
        }
        2 => side(ui, state, (kept, name), m, on, false),
        _ => {
            graphs(ui, state, m);
            None
        }
    }
}

/// The graphs over time, scrolled, under the timeline.
fn graphs(ui: &mut egui::Ui, state: &mut SetupState, m: Measure) {
    #[allow(unused_mut)]
    let mut area = egui::ScrollArea::vertical()
        .id_salt("analyze")
        .auto_shrink([false, false]);
    // A picture asks for the graphs scrolled down.
    #[cfg(all(test, feature = "ui-snapshots"))]
    if let Some(y) = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<f32>(egui::Id::new("analyze-scroll")))
    {
        area = area.vertical_scroll_offset(y);
    }
    area.show(ui, |ui| {
        // What of them is in sight, and where their top is, for a picture
        // to scroll a graph into view before it points at it.
        #[cfg(all(test, feature = "ui-snapshots"))]
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("analyze-view"),
                (ui.clip_rect(), ui.max_rect().top()),
            );
        });
        analyze::over_time(ui, state, m);
    });
}

/// What is at the playhead, where `playhead`, then what is read and keeping
/// a reading to compare, the figures, the time by chip and the flags,
/// scrolled. Where a flag's *show me* went.
fn side(
    ui: &mut egui::Ui,
    state: &mut SetupState,
    (kept, name): (&mut Option<crate::analyze::Kept>, &str),
    m: Measure,
    on: bool,
    playhead: bool,
) -> Option<GoneTo> {
    #[allow(unused_mut)]
    let mut area = egui::ScrollArea::vertical()
        .id_salt("dock-side")
        .auto_shrink([false, false]);
    // A picture asks for it scrolled down.
    #[cfg(all(test, feature = "ui-snapshots"))]
    if let Some(y) = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<f32>(egui::Id::new("analyze-side-scroll")))
    {
        area = area.vertical_scroll_offset(y);
    }
    area.show(ui, |ui| {
        // What of it is in sight, and where its top is, for a picture to
        // scroll a button into view before it clicks it.
        #[cfg(all(test, feature = "ui-snapshots"))]
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("analyze-side-view"),
                (ui.clip_rect(), ui.max_rect().top()),
            );
        });
        ui.add_space(theme::SPACE_1);
        if playhead {
            ui.label(widgets::section_label("At the playhead"));
            playback::info(ui, state, m, on);
            ui.add_space(theme::SPACE_3);
        }
        analyze::reading(ui, state, (kept, name));
        analyze::figures(ui, state, kept.as_ref());
        analyze::chips_and_flags(ui, state, m, on)
    })
    .inner
}

/// What the tool does at the playhead, under its heading, scrolled.
fn at_playhead(ui: &mut egui::Ui, state: &SetupState, m: Measure, on: bool) {
    egui::ScrollArea::vertical()
        .id_salt("dock-at-playhead")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(widgets::section_label("At the playhead"));
            playback::info(ui, state, m, on);
        });
}
