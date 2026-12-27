//! The dock across the foot of the window, under the tree, the view and the
//! panel ([decision 0093], stages 2 and 3): one piece, drawn by [`show`] from
//! the job, in three states.
//!
//! - Simulate off: one thin line: the switch, what the setup shown is
//!   (generated, out of date, generating, not generated, failed and why),
//!   which machine's run it shows, and at its right end one place for
//!   Generate, where the setup is not generated or out of date and nothing
//!   is generating, and for Stop while anything generates.
//! - Simulate on: the line, then the transport and the timeline.
//!
//! Generating never changes the dock's size or arrangement ([decision
//! 0103]): its bars are laid over the foot of the view
//! ([`crate::progress::overlay`]), and Stop takes Generate's place.
//! - On and opened (stage 3): the timeline along what the analysis reads,
//!   the graphs directly under it on its time axis, and beside them what the
//!   tool does at the playhead, what is read, the figures, the time by chip
//!   and the flags; or tabs where the dock is too narrow for both. Over the
//!   timeline, a tab for the graphs and one for the setup's program as
//!   posted ([`crate::playback::program`], [decision 0121]). Opened by
//!   a control on the line or a double click on the timeline; as tall as its
//!   top edge is dragged, at most two thirds of the window, which is kept,
//!   as whether it is opened, per computer.
//!
//! A model or a layout shown, the line says it has no program.
//!
//! [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md
//! [decision 0103]: ../../../docs/decisions/0103-generating-over-the-view.md
//! [decision 0121]: ../../../docs/decisions/0121-the-program-in-the-app.md

use eframe::egui;

use crate::analyze;
use crate::document::{Document, Halt, SetupState, Showing, Status, out_of_date, playing_back};
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app;
use crate::playback::program::{self, Program};
use crate::playback::transport::{self, Along, RunOn};
use crate::playback::{self, GoneTo};
use crate::progress;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant};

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

/// The width of the place at the line's right end that holds Generate or
/// Stop: the widest of them, so neither moves what is beside it.
const SLOT: f32 = 92.0;

/// The gap between the graphs and the column beside them, a rule down it.
const GAP: f32 = 17.0;

/// What opens the dock says, and what closes it.
pub const OPEN: &str = "Open the dock, with what is at the playhead and the analysis. Double-clicking the timeline also opens it.";
pub const CLOSE: &str = "Close the dock. Double-clicking the timeline also closes it.";

/// Where whether the dock is opened is kept.
fn opened_id() -> egui::Id {
    egui::Id::new("dock-opened")
}

/// Where which tab of the dock is shown is kept: in a narrow dock, any of
/// the four; in a wide one, the graphs for any but the program, whose
/// column beside them holds the other two.
fn tab_id() -> egui::Id {
    egui::Id::new("dock-tab")
}

/// The tabs, by what is kept: the graphs over time, what is at the
/// playhead, the figures, the program.
const OVER_TIME: usize = 0;
pub const PROGRAM: usize = 3;

/// Which tab of the dock is shown, as last left on this computer.
fn tab(ctx: &egui::Context) -> usize {
    ctx.data_mut(|d| d.get_persisted::<usize>(tab_id()))
        .unwrap_or(OVER_TIME)
}

/// Show tab `tab` of the dock from now on.
pub fn set_tab(ctx: &egui::Context, tab: usize) {
    ctx.data_mut(|d| d.insert_persisted(tab_id(), tab));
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
    /// Stop generating the named setup.
    Stop(String),
    /// Stop everything generating, and every run waiting its turn.
    StopAll,
    /// Open Checks, for the setup shown.
    Checks,
    /// Post the named setup's run to show its program, from the job its
    /// Program tab asked it posted from ([`Program::asked`]).
    Program(String),
    /// Write a program that resumes the named setup here
    /// ([`Program::take_resume`]).
    Resume(String, camcraft_session::ResumeAt),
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
/// run on where more than one, and `auto` whether setups are generated by
/// themselves. What it asks, and the generating to lay over the view
/// ([`progress::overlay`]), where any shows.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    run_on: Option<&RunOn>,
    m: Measure,
    auto: bool,
) -> (Vec<Asked>, Option<progress::Strip>) {
    let ctx = ui.ctx().clone();
    let view = ui.available_height();
    let strip = progress::shown(&ctx, doc.id, doc.bars(auto), |n| doc.status(n));
    let on = doc.simulating();
    let setup = doc.shown_setup().map(str::to_string);
    let back = setup
        .as_ref()
        .and_then(|s| doc.setups.get(s))
        .is_some_and(|s| playing_back(s, on));
    let open = back && opened(&ctx);
    let mut asked = Vec::new();
    if let Some(name) = setup.as_deref() {
        let shown = open && tab(&ctx) == PROGRAM;
        // Posted from the job as it is, unless the run shown is out of date:
        // then as it stood when it ran, which is what is shown.
        let stale = doc.status(name) == Status::Stale;
        let job = doc.setups.get(name).and_then(|state| {
            let job = if stale {
                &state.ran.as_ref()?.job
            } else {
                &doc.job
            };
            (shown && Program::wanted(state, job)).then(|| job.clone())
        });
        if let Some(state) = doc.setups.get_mut(name) {
            state.program.set_shown(shown);
            if let Some(job) = job {
                Program::ask(state, job);
                asked.push(Asked::Program(name.to_string()));
            }
        }
    }
    let frame = egui::Frame::new()
        .fill(theme::egui_color(theme::surface_1()))
        .inner_margin(egui::Margin::symmetric(8, 6));
    let body = |ui: &mut egui::Ui| {
        // What is drawn in it, for a picture to tell it from what is
        // clipped beside it.
        #[cfg(all(test, feature = "ui-snapshots"))]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("dock-ui"), ui.unique_id()));
        line(
            ui,
            doc,
            (setup.as_deref(), run_on, strip.as_ref()),
            back,
            &mut asked,
        );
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
    if let Some(name) = setup.as_deref()
        && let Some(at) = doc
            .setups
            .get_mut(name)
            .and_then(|s| s.program.take_resume())
    {
        asked.push(Asked::Resume(name.to_string(), at));
    }
    (asked, strip)
}

/// The dock's line: the switch, and what is shown: a setup's state, or that
/// a model or a layout has no program; at the right end, one place for
/// Stop while generating shows in `strip` and for Generate where the setup
/// shown wants it; beside it, opening the dock where it can be, and which
/// machine's run is shown.
fn line(
    ui: &mut egui::Ui,
    doc: &mut Document,
    (setup, run_on, strip): (Option<&str>, Option<&RunOn>, Option<&progress::Strip>),
    back: bool,
    asked: &mut Vec<Asked>,
) {
    let ctx = ui.ctx().clone();
    let stopping = strip.filter(|s| !s.lingering);
    let offer = setup.and_then(|name| generate_offer(doc, name));
    let (checks, (pressed, chose)) = egui::Sides::new().shrink_left().truncate().show(
        ui,
        |ui| {
            // A button that stays lit while it is on, as Display's is: it
            // is what the view shows, not a setting of the job.
            // It takes a click only where it would change the view: on, or
            // with a generated run of the setup shown to play.
            let on = doc.simulating();
            let ground = theme::egui_color(theme::surface_1());
            let clicked = ui
                .add_enabled_ui(doc.can_simulate(), |ui| {
                    widgets::lit_button(ui, on, "Simulate", theme::TEXT_BASE, Some(ground))
                        .help(&app::SIMULATE)
                        .clicked()
                })
                .inner;
            if clicked {
                doc.simulate(!on);
            }
            ui.add_space(theme::SPACE_3);
            match (setup, doc.showing()) {
                (Some(name), _) => return state_said(ui, doc, name),
                (None, Some(Showing::Model(_))) => alone(ui, "A model"),
                (None, Some(Showing::Layout(_))) => alone(ui, "A layout"),
                _ => {}
            }
            false
        },
        |ui| {
            let pressed = slot(ui, stopping, offer.as_ref());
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
            (pressed, run_on.and_then(|r| transport::run_on(ui, r)))
        },
    );
    asked.extend(pressed);
    asked.extend(chose.map(Asked::RunOn));
    asked.extend(checks.then_some(Asked::Checks));
}

/// Setup `name`'s Generate, where it is not generated, out of date, stopped
/// or failed, and nothing is generating: the setup, and why it cannot be
/// generated now, where it cannot.
fn generate_offer(doc: &Document, name: &str) -> Option<(String, Option<String>)> {
    let wants = matches!(
        doc.status(name),
        Status::NotRun | Status::Stale | Status::Stopped | Status::Failed
    );
    let generating = doc
        .job
        .setups
        .iter()
        .any(|s| doc.status(&s.name) == Status::Running);
    (wants && !generating).then(|| (name.to_string(), doc.cannot_generate(name, None)))
}

/// The one place at the line's right end, [`SLOT`] wide whatever it holds:
/// Stop, or Stop all, while generating shows in `stopping`; else Generate,
/// greyed with why where it cannot, where `offer` has it; else nothing.
/// What was pressed.
fn slot(
    ui: &mut egui::Ui,
    stopping: Option<&progress::Strip>,
    offer: Option<&(String, Option<String>)>,
) -> Option<Asked> {
    ui.allocate_ui_with_layout(
        egui::vec2(SLOT, theme::CONTROL_SM),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.set_min_width(SLOT);
            // Where it is, for a test that it never moves.
            #[cfg(all(test, feature = "ui-snapshots"))]
            ui.data_mut(|d| d.insert_temp(egui::Id::new("dock-slot"), ui.max_rect()));
            if let Some(s) = stopping {
                return stop_button(ui, s);
            }
            let (name, why_not) = offer?;
            ui.add_enabled_ui(why_not.is_none(), |ui| {
                widgets::button(ui, Variant::Secondary, Size::Sm, None, "Generate")
            })
            .inner
            .on_hover_text(format!("Generates setup '{name}' now."))
            .on_disabled_hover_text(why_not.clone().unwrap_or_default())
            .clicked()
            .then(|| Asked::Generate(name.clone()))
        },
    )
    .inner
}

/// Stop, or Stop all where more than one run shows in `strip`: what it
/// asks, pressed.
fn stop_button(ui: &mut egui::Ui, strip: &progress::Strip) -> Option<Asked> {
    let (label, hover, asks) = match strip.bars.as_slice() {
        [one] => (
            "Stop",
            format!("Stops generating setup '{}'.", one.setup),
            Asked::Stop(one.setup.clone()),
        ),
        _ => (
            "Stop all",
            "Stops generating every setup, and those waiting their turn.".to_string(),
            Asked::StopAll,
        ),
    };
    widgets::button(
        ui,
        Variant::Secondary,
        Size::Sm,
        Some(widgets::Icon::Square),
        label,
    )
    .on_hover_text(hover)
    .clicked()
    .then_some(asks)
}

/// That `what`, a model or a layout, has no program.
fn alone(ui: &mut egui::Ui, what: &str) {
    ui.label(widgets::hint_text(format!(
        "{what} has no program. Programs belong to setups. Select a setup, or one of its operations, to see it cut."
    )));
}

/// What setup `name` is, said: generated, out of date, generating, not
/// generated, stopped, failed and why. Its Generate is at the line's right
/// end ([`slot`]). Whether Checks was asked for ([`run_result`]).
fn state_said(ui: &mut egui::Ui, doc: &Document, name: &str) -> bool {
    let status = doc.status(name);
    let state = doc.setups.get(name);
    let unfit = state.is_some_and(out_of_date);
    // Why it cannot be generated now, said beside the Generate it greys.
    let why_not = doc.cannot_generate(name, None);
    let (text, hover): (String, Option<String>) = match status {
        // Stopped, its work winding down.
        Status::Running
            if doc
                .bar_of(name, doc.shown_machine_of(name).as_deref())
                .is_none() =>
        {
            ("Stopping. What it has made is kept.".into(), None)
        }
        Status::Running => {
            ui.spinner();
            let text = match doc.generated_share(name) {
                Some(share) => format!("Generating: {}.", progress::percent(share)),
                None => "Generating. Arranging the models and stock.".into(),
            };
            (text, None)
        }
        Status::NotRun => match &why_not {
            Some(why) => (format!("Not generated: {why}"), Some(why.clone())),
            None => ("Not generated.".into(), None),
        },
        Status::Stopped => (
            "Stopped. What shows is as far as it got.".into(),
            Some("It generates again when it changes.".into()),
        ),
        // What went wrong, in the line and whole on hovering; the log has
        // the rest.
        Status::Failed => match failed_why(doc, name) {
            Some(why) => (
                format!("Generating it failed: {why}"),
                Some(format!(
                    "{why}\n\nWhat shows is as far as it got; the log has the rest."
                )),
            ),
            None => (
                "Generating it failed. See the log.".into(),
                Some("What shows is as far as it got.".into()),
            ),
        },
        Status::Stale if unfit => (
            "Out of date. It is shown as designed until it is generated again.".into(),
            Some("A model, the stock or the layout changed since it was generated.".into()),
        ),
        Status::Stale => (
            "Out of date. What shows was made before the setup changed.".into(),
            Some(
                "It generates again as soon as editing settles, if Generate is on in Settings."
                    .into(),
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
        return run_result(ui, state);
    }
    false
}

/// Why setup `name`'s last run, for the machine it is shown for, failed.
fn failed_why(doc: &Document, name: &str) -> Option<String> {
    let machine = doc.shown_machine_of(name);
    let state = doc.setups.get(name)?;
    match &state.run_for(machine.as_deref()).halted?.1 {
        Halt::Failed { why, .. } => Some(why.clone()),
        Halt::Stopped => None,
    }
}

/// What the last run of `state` found, beside *Generated.*: that nothing
/// is wrong, or how many problems or warnings there are, with a button that
/// opens Checks, where each is said in full and can be gone to. Whether the
/// button was pressed.
fn run_result(ui: &mut egui::Ui, state: &SetupState) -> bool {
    let Some(ran) = &state.ran else {
        return false;
    };
    // The one count the tree's mark and the Checks window take theirs from.
    let look = ran.ran.to_look_at();
    let (failed, warned) = (look.failures.len(), look.warnings.len());
    let count = |n: usize, one: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {one}s")
        }
    };
    let (level, said) = if failed > 0 {
        let said = format!(
            "{} found. Do not run this program.",
            count(failed, "problem")
        );
        (widgets::Level::Err, said)
    } else if !ran.ran.result.is_clean() {
        let said = "It did not pass its checks. Do not run this program.".to_string();
        (widgets::Level::Err, said)
    } else if warned > 0 {
        let said = format!("{} to look at.", count(warned, "warning"));
        (widgets::Level::Warn, said)
    } else {
        ui.colored_label(widgets::Level::Ok.color(), "No problems found.");
        return false;
    };
    ui.colored_label(level.color(), said);
    widgets::button(
        ui,
        widgets::Variant::Secondary,
        widgets::Size::Sm,
        None,
        "Show",
    )
    .on_hover_text("Opens Checks, which says what each one is and goes to where it is")
    .clicked()
}

/// Opened, under the transport: the timeline along what the analysis
/// reads, inset by the graphs' gutter, and the graphs directly under it on
/// its time axis, so the playhead is one line through them all; beside
/// them, what is at the playhead, what is read, the figures, the time by
/// chip and the flags. Over the timeline, tabs: the graphs or the program,
/// under the timeline in their place; too narrow for both columns, also
/// what is at the playhead and the figures. Where a "go there" in them
/// went.
fn opened_dock(ui: &mut egui::Ui, doc: &mut Document, name: &str, m: Measure) -> Option<GoneTo> {
    let on = doc.simulating();
    let tree = playback::selected_operation(&doc.selection, name);
    let state = doc.setups.get_mut(name)?;
    // Its place in the run, where it was cut tool by tool.
    let tree = tree.map(|i| state.place_of(i));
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
    let mut tab = tab(&ctx);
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
                        let mut two = usize::from(tab == PROGRAM);
                        let tabs = [widgets::Tab::new("Over time"), widgets::Tab::new("Program")];
                        if widgets::tabs(ui, &mut two, &tabs) {
                            tab = if two == 1 { PROGRAM } else { OVER_TIME };
                            set_tab(ui.ctx(), tab);
                        }
                        ui.add_space(theme::SPACE_2);
                        timeline(ui, state);
                        if tab == PROGRAM {
                            program::show(ui, state, tree);
                        } else {
                            graphs(ui, state, m);
                        }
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
    let tabs = [
        widgets::Tab::new("Over time"),
        widgets::Tab::new("At the playhead"),
        widgets::Tab::new("Figures"),
        widgets::Tab::new("Program"),
    ];
    if widgets::tabs(ui, &mut tab, &tabs) {
        set_tab(ui.ctx(), tab);
    }
    ui.add_space(theme::SPACE_2);
    timeline(ui, state);
    match tab {
        1 => {
            at_playhead(ui, state, m, on);
            None
        }
        2 => side(ui, state, (kept, name), m, on, false),
        PROGRAM => {
            program::show(ui, state, tree);
            None
        }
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
