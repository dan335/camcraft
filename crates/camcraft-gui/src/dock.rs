//! The dock under the view ([decision 0093], stage 2): one piece, drawn by
//! [`show`] from the job, in three states.
//!
//! - Simulate off: one thin line: the switch, what the setup shown is
//!   (generated, out of date, generating and how far, not generated), a
//!   Generate button where it is not generated or out of date and nothing is
//!   generating, and which machine's run it shows.
//! - Simulate on: the line, then the timeline and the transport.
//! - On and opened: under the timeline, what the tool does at the playhead
//!   and the analysis of what is read, side by side, or tabs where the dock
//!   is too narrow for both. Opened by a control on the line or a double
//!   click on the timeline; as tall as its top edge is dragged, at most two
//!   thirds of the view, which is kept, as whether it is opened, per
//!   computer.
//!
//! A model or a layout shown, the line says it has no program.
//!
//! [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md

use eframe::egui;

use crate::document::{Document, Showing, Status};
use crate::help::Help;
use crate::help::topics::app;
use crate::playback::transport::{self, RunOn};
use crate::playback::{self, GoneTo, playing_back};
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant};

/// The least an opened dock is, in points: the line, the transport and a
/// few rows of what is under them.
const OPENED_LEAST: f32 = 220.0;

/// The most of the view's height an opened dock takes.
const OPENED_MOST: f32 = 2.0 / 3.0;

/// How wide the column of what is at the playhead is, side by side.
const AT_PLAYHEAD: f32 = 300.0;

/// The least width the analysis is given beside it; narrower, tabs.
const ANALYSIS_LEAST: f32 = 380.0;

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

/// The dock, at the bottom of `ui`, the middle of the window, for job `doc`,
/// with `run_on` the machines its setup shown is run on where more than one.
/// What it asks.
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
        line(ui, doc, setup.as_deref(), run_on, back, &mut asked);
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
        if transport::transport(ui, state, m) {
            set_opened(ui.ctx(), !open);
        }
        if open {
            ui.add_space(theme::SPACE_2);
            if let Some(gone) = sections(ui, doc, name, m) {
                asked.push(Asked::GoneTo(name.to_string(), gone));
            }
        }
    };
    let _drawn = if open {
        egui::Panel::bottom("dock-opened")
            .frame(frame)
            .resizable(true)
            .default_size(view * 0.45)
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
    setup: Option<&str>,
    run_on: Option<&RunOn>,
    back: bool,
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
                (Some(name), _) => return state_said(ui, doc, name),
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
fn state_said(ui: &mut egui::Ui, doc: &Document, name: &str) -> Option<String> {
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

/// Opened, under the timeline: what the tool does at the playhead, and the
/// analysis of what is read, side by side where there is room, else tabs.
/// Where a "go there" in them went.
fn sections(ui: &mut egui::Ui, doc: &mut Document, name: &str, m: Measure) -> Option<GoneTo> {
    let on = doc.simulating();
    let tree = playback::selected_operation(&doc.selection, name);
    let state = doc.setups.get_mut(name)?;
    let kept = &mut doc.kept;
    let width = ui.available_width();
    if width >= AT_PLAYHEAD + ANALYSIS_LEAST {
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(AT_PLAYHEAD, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(AT_PLAYHEAD, height));
                    at_playhead(ui, state, m, on);
                },
            );
            ui.separator();
            ui.vertical(|ui| analysis(ui, state, (kept, name), tree, m))
                .inner
        })
        .inner
    } else {
        let mut tab = ui
            .data_mut(|d| d.get_persisted::<usize>(tab_id()))
            .unwrap_or(0);
        let tabs = [
            widgets::Tab::new("At the playhead"),
            widgets::Tab::new("Analysis"),
        ];
        if widgets::tabs(ui, &mut tab, &tabs) {
            ui.data_mut(|d| d.insert_persisted(tab_id(), tab));
        }
        ui.add_space(theme::SPACE_2);
        if tab == 0 {
            at_playhead(ui, state, m, on);
            None
        } else {
            analysis(ui, state, (kept, name), tree, m)
        }
    }
}

/// What the tool does at the playhead, under its heading, scrolled.
fn at_playhead(ui: &mut egui::Ui, state: &crate::document::SetupState, m: Measure, on: bool) {
    ui.label(widgets::section_label("At the playhead"));
    egui::ScrollArea::vertical()
        .id_salt("dock-at-playhead")
        .auto_shrink([false, false])
        .show(ui, |ui| playback::info(ui, state, m, on));
}

/// The analysis of what is read, scrolled.
fn analysis(
    ui: &mut egui::Ui,
    state: &mut crate::document::SetupState,
    (kept, name): (&mut Option<crate::analyze::Kept>, &str),
    tree: Option<usize>,
    m: Measure,
) -> Option<GoneTo> {
    #[allow(unused_mut)]
    let mut area = egui::ScrollArea::vertical()
        .id_salt("analyze")
        .auto_shrink([false, false]);
    // A picture asks for the analysis scrolled down.
    #[cfg(all(test, feature = "ui-snapshots"))]
    if let Some(y) = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<f32>(egui::Id::new("analyze-scroll")))
    {
        area = area.vertical_scroll_offset(y);
    }
    area.show(ui, |ui| {
        // What of it is in sight, and where its top is, for a picture to
        // scroll a graph into view before it points at it.
        #[cfg(all(test, feature = "ui-snapshots"))]
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("analyze-view"),
                (ui.clip_rect(), ui.max_rect().top()),
            );
        });
        crate::analyze::show(ui, state, (kept, name), tree, m)
    })
    .inner
}
