//! Generating, shown as bars ([decision 0103]): laid over the foot of the 3D
//! view while anything generates, so the dock under it keeps its size; one
//! thin bar for all, words saying what is being done, and a row for each
//! run in flight or waiting its turn, split into its operations, the one
//! under way named with how far it has got; and in the tree, a thin bar on
//! the row of each setup and operation being worked on.
//!
//! Every bar is as honest as what it measures: each operation of a run an
//! equal share, as the percent counts it; one laying out, with nothing yet
//! to measure, says so and shows no share; one waiting shows none of its
//! own. The strip appears only once generating has gone on for
//! [`APPEAR`], so a run that is over at once does not flash; and stays
//! [`LINGER`] at full once what it made is done, so its end is seen.
//!
//! [decision 0103]: ../../../docs/decisions/0103-generating-over-the-view.md

use std::time::{Duration, Instant};

use eframe::egui;

use crate::document::progress::{Bar, Doing, Part, overall};
use crate::document::{OpWork, Status};
use crate::help::Help as _;
use crate::help::topics::app;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant};

/// How long generating goes on before the strip appears.
pub const APPEAR: Duration = Duration::from_millis(500);

/// How long the strip stays at full once all it showed is generated.
pub const LINGER: Duration = Duration::from_millis(800);

/// The width of the column naming each bar's setup.
const NAMES: f32 = 150.0;

/// The width of the column saying what each bar is doing.
const DOING: f32 = 260.0;

/// The height of a setup's bar: room for an operation's name in it.
const BAR: f32 = 15.0;

/// The height of the bar for all.
const ALL: f32 = 6.0;

/// How long the overlay takes to fade in, and out.
pub const FADE: Duration = Duration::from_millis(200);

/// The most runs given a row each; more are counted under them.
const ROWS_MOST: usize = 4;

/// The overlay's margin inside its scrim.
const PAD: f32 = 8.0;

/// The height of the overlay's first line: the bar for all.
const HEAD: f32 = 20.0;

/// The height of a line of words in the overlay.
const WORDS: f32 = 18.0;

/// The widest the overlay is, however wide the view.
const WIDEST: f32 = 820.0;

/// How much of the scrim's colour covers the view under it.
const SCRIM: f32 = 0.9;

/// The least width a bar is given before the words beside it give way.
const BAR_LEAST: f32 = 48.0;

/// The least width of a column of words: narrower, it would show no more
/// than an ellipsis, so it is left out.
const WORDS_LEAST: f32 = 24.0;

/// The thin bar of a row of the tree: its width and height.
pub const ROW_BAR: egui::Vec2 = egui::vec2(28.0, 3.0);

/// What the strip shows now.
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    /// The runs, as bars.
    pub bars: Vec<Bar>,
    /// Since when the first of them has been in flight.
    pub since: Option<Instant>,
    /// Whether it stays a moment after they are generated, every bar full.
    pub lingering: bool,
}

/// What the strip remembers of the frames before, for one job.
#[derive(Debug, Clone, Default)]
struct Seen {
    /// Since when something has generated, without a break.
    first: Option<Instant>,
    /// What was last shown.
    last: Option<Strip>,
    /// When it last stopped generating, while it lingers.
    ended: Option<Instant>,
}

/// The strip to show for job `job`, its runs `bars` now, `status` saying
/// how each setup stands: `None` until something has generated for
/// [`APPEAR`], and once it lingers no longer. While it lingers, the bars of
/// setups generated are shown full; one stopped or failed goes at once.
pub fn shown(
    ctx: &egui::Context,
    job: u64,
    bars: Vec<Bar>,
    status: impl Fn(&str) -> Status,
) -> Option<Strip> {
    let id = egui::Id::new(("progress-strip", job));
    let now = Instant::now();
    let mut seen: Seen = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let strip = if bars.is_empty() {
        // Over: what was shown stays a moment, the setups generated full;
        // what never appeared does not.
        seen.first = None;
        match seen.last.take() {
            Some(last) => {
                let ended = *seen.ended.get_or_insert(now);
                let generated = |b: &&Bar| {
                    matches!(
                        status(&b.setup),
                        Status::Verified | Status::Warnings | Status::Refused
                    )
                };
                let bars: Vec<Bar> = last.bars.iter().filter(generated).map(full).collect();
                (now.duration_since(ended) < LINGER && !bars.is_empty()).then_some(Strip {
                    bars,
                    since: last.since,
                    lingering: true,
                })
            }
            None => {
                seen.ended = None;
                None
            }
        }
    } else {
        seen.ended = None;
        let first = *seen.first.get_or_insert(now);
        let since = bars.iter().filter_map(|b| b.since).min();
        (now.duration_since(first) >= APPEAR).then_some(Strip {
            bars,
            since,
            lingering: false,
        })
    };
    seen.last.clone_from(&strip);
    // A moment still to come: it appearing, or going.
    let coming = seen.first.is_some() && strip.is_none();
    let going = strip.as_ref().is_some_and(|s| s.lingering);
    ctx.data_mut(|d| d.insert_temp(id, seen));
    let waiting = coming || going;
    if waiting {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    strip
}

/// `bar` with every operation made: as it stands once generated.
fn full(bar: &Bar) -> Bar {
    let mut bar = bar.clone();
    bar.doing = Doing::Operations;
    for s in &mut bar.ops {
        if s.part != Part::Kept {
            s.part = Part::Made;
        }
    }
    bar
}

/// What the overlay keeps from frame to frame, for one job: the strip last
/// shown, so it can fade out after it has gone; where it was drawn, so the
/// pointer over it shows each run's row; and whether its rows were opened by
/// a click.
#[derive(Debug, Clone, Default)]
struct Over {
    last: Option<Strip>,
    rect: Option<egui::Rect>,
    opened: bool,
}

/// Generating, laid over the foot of the 3D view `view` for job `job`
/// ([decision 0103]): a thin bar for all, its percent and time, and words
/// saying what is being done, on a scrim; under them a row for each run
/// where there are several, or where the pointer is over it or its rows
/// were opened, four at the most. It fades in once `strip` shows, stays
/// while it lingers at full, and fades out after; with animations off, it
/// comes and goes at once. Only its own controls take the pointer: it is
/// drawn in the view's own `ui`, after the view, its text not selectable,
/// so a drag that starts on it turns the view. The setups whose Stop was
/// pressed.
///
/// [decision 0103]: ../../../docs/decisions/0103-generating-over-the-view.md
pub fn overlay(
    ui: &mut egui::Ui,
    view: egui::Rect,
    strip: Option<&Strip>,
    job: u64,
) -> Vec<String> {
    let ctx = ui.ctx().clone();
    let id = egui::Id::new(("progress-overlay", job));
    let mut over: Over = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if let Some(s) = strip {
        over.last = Some(s.clone());
    }
    let fade = if ui.style().animation_time > 0.0 {
        FADE.as_secs_f32()
    } else {
        0.0
    };
    let opacity = ctx.animate_bool_with_time(id.with("fade"), strip.is_some(), fade);
    let mut asked = Vec::new();
    let shown = match over.last.clone() {
        Some(shown) if opacity > 0.0 => shown,
        _ => {
            ctx.data_mut(|d| {
                d.insert_temp(id, Over::default());
                d.remove::<egui::Rect>(egui::Id::new("progress-overlay-rect"));
            });
            return asked;
        }
    };
    let several = shown.bars.len() > 1;
    let hovered = over
        .rect
        .zip(ctx.pointer_hover_pos())
        .is_some_and(|(r, p)| r.contains(p));
    // Four rows at the most, and no more than half the view holds.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fit = ((view.height() / 2.0 - height(ui, 0, true)) / run_height(ui))
        .floor()
        .max(1.0) as usize;
    let rows = if several || hovered || over.opened {
        shown.bars.len().min(ROWS_MOST).min(fit)
    } else {
        0
    };
    let more = shown.bars.len().saturating_sub(rows);
    let rect = place(ui, view, rows, rows > 0 && more > 0);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("progress-overlay", job))
            .max_rect(rect.shrink(PAD))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_opacity(opacity);
    // What is drawn in it, for a picture to tell it from what is under it.
    #[cfg(all(test, feature = "ui-snapshots"))]
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("progress-overlay-ui"), child.unique_id()));
    child.style_mut().interaction.selectable_labels = false;
    // The scrim, so its words read over whatever the view shows.
    child.painter().rect(
        rect,
        theme::RADIUS_SM,
        theme::egui_color(theme::surface_1()).gamma_multiply(SCRIM),
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
        egui::StrokeKind::Inside,
    );
    let cols = Cols::of(rect.width() - 2.0 * PAD);
    if all_row(
        &mut child,
        &shown,
        cols,
        !several && !shown.lingering,
        over.opened,
    ) {
        over.opened = !over.opened;
    }
    child.add(
        egui::Label::new(widgets::hint_text(now_doing(&shown)))
            .truncate()
            .selectable(false),
    );
    if rows > 0 {
        child.add_space(theme::SPACE_1);
        asked = runs(&mut child, &shown, rows, cols);
        if more > 0 {
            child.add(
                egui::Label::new(widgets::hint_text(format!("and {more} more")))
                    .truncate()
                    .selectable(false),
            );
        }
    }
    over.rect = Some(rect);
    ctx.data_mut(|d| d.insert_temp(id, over));
    // Where it was drawn, for a picture and a test to find it.
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("progress-overlay-rect"), rect));
    asked
}

/// The room left under the band: the view's line saying how to move it
/// stays in sight below it.
const UNDER: f32 = 28.0;

/// Where the overlay is drawn in the view `view`, with `rows` runs' rows
/// and a line counting the rest where `more`: across the view's foot, above
/// its line saying how to move it, a margin from its sides, no wider than
/// [`WIDEST`].
fn place(ui: &egui::Ui, view: egui::Rect, rows: usize, more: bool) -> egui::Rect {
    let width = (view.width() - 2.0 * theme::SPACE_3).clamp(0.0, WIDEST);
    let height = height(ui, rows, more).min(view.height() - theme::SPACE_3 - UNDER);
    egui::Rect::from_min_size(
        egui::pos2(
            view.center().x - width / 2.0,
            view.bottom() - UNDER - height,
        ),
        egui::vec2(width, height),
    )
}

/// How tall the overlay is with `rows` runs' rows, and a line counting the
/// rest where `more`.
fn height(ui: &egui::Ui, rows: usize, more: bool) -> f32 {
    let gap = ui.spacing().item_spacing.y;
    let line = HEAD + gap + WORDS;
    #[allow(clippy::cast_precision_loss)]
    let rows = if rows > 0 {
        theme::SPACE_1 + gap + rows as f32 * run_height(ui)
    } else {
        0.0
    };
    let more = if more { WORDS + gap } else { 0.0 };
    2.0 * PAD + line + rows + more
}

/// The most the overlay is ever: four runs' rows and the line under them.
#[cfg(test)]
fn most_height(ui: &egui::Ui) -> f32 {
    height(ui, ROWS_MOST, true)
}

/// How tall a run's row is: as tall as its Stop.
fn run_height(ui: &egui::Ui) -> f32 {
    theme::CONTROL_SM + ui.spacing().item_spacing.y
}

/// The widths the columns naming each run and saying what it does want, in
/// an overlay `width` wide: as they are where there is room, less where the
/// view is narrow. What a row gives them is [`Cols::share`].
#[derive(Debug, Clone, Copy)]
struct Cols {
    names: f32,
    doing: f32,
}

/// The widths a row gives its name, its bar and its words.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Widths {
    names: f32,
    bar: f32,
    doing: f32,
}

impl Cols {
    fn of(width: f32) -> Self {
        Self {
            names: NAMES.min(width * 0.25),
            doing: DOING.min(width * 0.32),
        }
    }

    /// The widths of a row's name, bar and words in `room`, what is left of
    /// the row once the button at its end has its place, `gap` between each
    /// two drawn. The bar gives way first, down to [`BAR_LEAST`]; then the
    /// name; then the words; then the bar again. A column of words narrower
    /// than [`WORDS_LEAST`] is left out, its gap with it. Together, gaps and
    /// all, they are never wider than `room`.
    fn share(self, room: f32, gap: f32) -> Widths {
        let left = |w: f32| if w < WORDS_LEAST { 0.0 } else { w };
        let bar = |names: f32, doing: f32| {
            let gaps = [names, doing].iter().filter(|w| **w > 0.0).count();
            #[allow(clippy::cast_precision_loss)]
            let gaps = gaps as f32 * gap;
            room - names - doing - gaps
        };
        let mut names = left(self.names);
        let mut doing = left(self.doing);
        let short = BAR_LEAST - bar(names, doing);
        if short > 0.0 {
            names = left(names - short);
        }
        // The words only once the name has gone.
        let short = BAR_LEAST - bar(names, doing);
        if short > 0.0 && names == 0.0 {
            doing = left(doing - short);
        }
        Widths {
            names,
            bar: bar(names, doing).max(0.0),
            doing,
        }
    }
}

/// What is being done, in a sentence: the first run in flight and what it
/// is doing, and how many more there are; or, lingering, what was generated.
fn now_doing(strip: &Strip) -> String {
    let n = strip.bars.len();
    if strip.lingering {
        return match strip.bars.as_slice() {
            [one] => format!("Setup '{}' is generated.", one.setup),
            _ => format!("{n} setups are generated."),
        };
    }
    let first = strip
        .bars
        .iter()
        .find(|b| b.since.is_some())
        .or_else(|| strip.bars.first());
    let Some(first) = first else {
        return String::new();
    };
    let now = format!("Setup '{}': {}.", first.setup, doing(first));
    let waiting = strip.bars.iter().filter(|b| b.since.is_none()).count();
    let others = n - 1;
    let waiting = if first.since.is_none() {
        waiting.saturating_sub(1)
    } else {
        waiting
    };
    match (others, waiting) {
        (0, _) => now,
        (1, 0) => format!("{now} 1 more is generating."),
        (o, 0) => format!("{now} {o} more are generating."),
        (1, 1) => format!("{now} 1 more is waiting its turn."),
        (o, w) if w == o => format!("{now} {w} more are waiting their turn."),
        (o, w) => format!("{now} {} more are generating, and {w} waiting.", o - w),
    }
}

/// The bar for all: how far every run has got together, and for how long;
/// with a button opening each run's row at its right where `toggle`, the
/// rows `opened` or not. Whether it was pressed.
fn all_row(ui: &mut egui::Ui, strip: &Strip, cols: Cols, toggle: bool, opened: bool) -> bool {
    let share = if strip.lingering {
        Some(1.0)
    } else {
        overall(&strip.bars)
    };
    let mut pressed = false;
    // Right to left, as a run's row is: the button keeps its place at the
    // end, and the rest shares what is left.
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), HEAD),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if toggle {
                let (icon, tip) = if opened {
                    (widgets::Icon::ChevronDown, "Hide the run's operations.")
                } else {
                    (widgets::Icon::ChevronUp, "Show the run's operations.")
                };
                pressed = widgets::icon_button(ui, icon, tip).clicked();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let w = cols.share(ui.available_width(), ui.spacing().item_spacing.x);
                let title = if strip.lingering {
                    "Generated"
                } else {
                    "Generating"
                };
                fixed(ui, w.names, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(title).strong()).selectable(false))
                        .help(&app::GENERATING);
                });
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(w.bar, ALL), egui::Sense::hover());
                let said = match share {
                    Some(s) => format!("{} of everything generating", percent(s)),
                    None => "laying out: nothing yet to measure".into(),
                };
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, &said)
                });
                track(ui, rect, share);
                let time = strip.since.map(widgets::elapsed);
                let text = match (share, time) {
                    (Some(s), Some(t)) => format!("{} · {t}", percent(s)),
                    (Some(s), None) => percent(s),
                    (None, Some(t)) => format!("laying out · {t}"),
                    (None, None) => "laying out".into(),
                };
                fixed(ui, w.doing, |ui| {
                    ui.add(egui::Label::new(widgets::mono(text, theme::TEXT_SM)).selectable(false));
                });
            });
        },
    );
    pressed
}

/// The first `rows` runs of `strip`, a row each, in columns `cols`. Each
/// run's row has its own Stop where there is more than one and they are
/// still generating. The setups whose Stop was pressed.
fn runs(ui: &mut egui::Ui, strip: &Strip, rows: usize, cols: Cols) -> Vec<String> {
    let mut asked = Vec::new();
    let stop = strip.bars.len() > 1 && !strip.lingering;
    for bar in strip.bars.iter().take(rows) {
        if run_row(ui, bar, cols, stop) {
            asked.push(bar.setup.clone());
        }
    }
    asked
}

/// A run's row: its setup's name and how far it has got, its bar split into
/// its operations, and what it is doing; with its own Stop where `stop`.
/// Whether that was pressed.
///
/// It is laid out right to left, so Stop keeps its size and its place at
/// the row's end, wholly in sight however narrow the view; the rest of the
/// row is shared as [`Cols::share`] says, the name shortened where it must
/// be and whole on hovering it.
fn run_row(ui: &mut egui::Ui, bar: &Bar, cols: Cols, stop: bool) -> bool {
    let mut pressed = false;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), theme::CONTROL_SM),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.set_min_height(theme::CONTROL_SM);
            if stop {
                pressed = widgets::button(
                    ui,
                    Variant::Secondary,
                    Size::Sm,
                    Some(widgets::Icon::Square),
                    "Stop",
                )
                .on_hover_text(format!("Stops generating setup '{}'.", bar.setup))
                .clicked();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let w = cols.share(ui.available_width(), ui.spacing().item_spacing.x);
                fixed(ui, w.names, |ui| name_and_share(ui, bar, w.names));
                segmented(ui, bar, w.bar);
                fixed(ui, w.doing, |ui| {
                    ui.add(egui::Label::new(widgets::hint_text(doing(bar))).selectable(false))
                        .on_hover_text(doing_at_length(bar));
                });
            });
        },
    );
    pressed
}

/// A run's setup and how far it has got, in a column `width` wide: the
/// share keeps its room, and the name gives way to it, shortened with an
/// ellipsis and whole on hovering it.
fn name_and_share(ui: &mut egui::Ui, bar: &Bar, width: f32) {
    let name = match &bar.machine {
        Some(m) => format!("{} · on {m}", bar.setup),
        None => bar.setup.clone(),
    };
    let share = bar
        .share()
        .map(|s| widgets::hint_text(percent(s)).size(theme::TEXT_SM));
    let kept = share.as_ref().map_or(0.0, |s| {
        egui::WidgetText::from(s.clone())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            )
            .size()
            .x
            + ui.spacing().item_spacing.x
    });
    fixed(ui, width - kept, |ui| {
        ui.add(egui::Label::new(name).truncate().selectable(false));
    });
    if let Some(s) = share {
        ui.add(egui::Label::new(s).selectable(false));
    }
}

/// A run's bar, `width` wide: an equal segment for each operation, filled
/// as far as it has got, a kept one quiet, its name in it where it fits and
/// on hovering where not.
fn segmented(ui: &mut egui::Ui, bar: &Bar, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, BAR), egui::Sense::hover());
    if width <= 0.0 {
        return;
    }
    let n = bar.ops.len().max(1);
    let gap = 2.0;
    #[allow(clippy::cast_precision_loss)]
    let each = (rect.width() - gap * (n - 1) as f32) / n as f32;
    let font = egui::FontId::proportional(theme::TEXT_XS);
    for (k, s) in bar.ops.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let left = rect.left() + k as f32 * (each + gap);
        let seg = egui::Rect::from_min_size(egui::pos2(left, rect.top()), egui::vec2(each, BAR));
        let painter = ui.painter();
        painter.rect_filled(seg, theme::RADIUS_SM, theme::egui_color(theme::surface_3()));
        let (fill, color) = match s.part {
            Part::Kept => (1.0, theme::egui_color(theme::text_4())),
            part => (part.done(), widgets::Level::Ok.color()),
        };
        if fill > 0.0 {
            #[allow(clippy::cast_possible_truncation)]
            let done = egui::Rect::from_min_size(seg.min, egui::vec2(each * fill as f32, BAR));
            painter.rect_filled(done, theme::RADIUS_SM, color);
        }
        let label = format!("{}. {}", s.index + 1, s.name);
        let galley = painter.layout_no_wrap(label.clone(), font.clone(), egui::Color32::WHITE);
        let fits = galley.size().x + 8.0 <= each;
        if fits {
            // Dark on what is filled, light on the track.
            let text = if fill >= 0.5 {
                theme::egui_color(theme::bg())
            } else {
                theme::egui_color(theme::text_1())
            };
            let at = egui::pos2(seg.left() + 4.0, seg.center().y - galley.size().y / 2.0);
            painter.galley_with_override_text_color(at, galley, text);
        }
        let r = ui.interact(
            seg,
            ui.id().with(("segment", &bar.setup, k)),
            egui::Sense::hover(),
        );
        let shown = if fits { label.clone() } else { String::new() };
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &shown));
        r.on_hover_text(format!("{label}: {}", part_text(s.part)));
    }
}

/// What an operation of a run is at, in a few words, for its hover.
pub fn part_text(part: Part) -> String {
    match part {
        Part::Kept => "kept from the last run: nothing to make".into(),
        Part::Made => "made".into(),
        Part::Working { work, done, since } => format!(
            "{}, {} · {}",
            work_words(work),
            percent(done),
            widgets::elapsed(since)
        ),
        Part::Waiting => "waits for the operations before it".into(),
    }
}

/// What an operation's work is, in a few words.
pub fn work_words(work: OpWork) -> &'static str {
    match work {
        OpWork::Planning => "working out its passes",
        OpWork::Cutting => "linking its passes and cutting them into the stock",
    }
}

/// What a run is doing, shortly, beside its bar: the operation under way,
/// named, with how far it has got.
pub fn doing(bar: &Bar) -> String {
    match &bar.doing {
        Doing::LayingOut => "laying out the models and stock".into(),
        Doing::Verifying => "verifying".into(),
        Doing::Checking => "checking".into(),
        Doing::Waits { on, .. } if *on == bar.setup => {
            "waits for its run on another machine".into()
        }
        Doing::Waits { on, .. } => format!("waits for '{on}'"),
        Doing::Operations => {
            let working = bar.working();
            let next = || bar.ops.iter().find(|s| s.part == Part::Waiting);
            match (working, working.map(|s| s.part)) {
                (Some(s), Some(Part::Working { work, done, .. })) => format!(
                    "{}. {} {} · {}",
                    s.index + 1,
                    s.name,
                    percent(done),
                    match work {
                        OpWork::Planning => "planning",
                        OpWork::Cutting => "cutting",
                    }
                ),
                _ => match next() {
                    Some(s) => format!("{}. {} next", s.index + 1, s.name),
                    None => "generated".into(),
                },
            }
        }
    }
}

/// What a run is doing, at length, on hovering: each operation under way,
/// or why it waits.
fn doing_at_length(bar: &Bar) -> String {
    if let Doing::Waits { why, .. } = &bar.doing {
        return format!("Waits {why}.");
    }
    let working: Vec<String> = bar
        .ops
        .iter()
        .filter(|s| matches!(s.part, Part::Working { .. }))
        .map(|s| format!("{}. {}: {}", s.index + 1, s.name, part_text(s.part)))
        .collect();
    if working.is_empty() {
        doing(bar)
    } else {
        working.join("\n")
    }
}

/// `share`, 0 to 1, as a whole percent.
pub fn percent(share: f64) -> String {
    format!("{:.0}%", (share * 100.0).clamp(0.0, 100.0))
}

/// A plain bar in `rect`, filled as far as `share`; empty where there is
/// nothing to measure.
fn track(ui: &egui::Ui, rect: egui::Rect, share: Option<f64>) {
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        theme::RADIUS_SM,
        theme::egui_color(theme::surface_3()),
    );
    if let Some(s) = share {
        #[allow(clippy::cast_possible_truncation)]
        let done = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * s.clamp(0.0, 1.0) as f32, rect.height()),
        );
        painter.rect_filled(done, theme::RADIUS_SM, widgets::Level::Ok.color());
    }
}

/// `add` in a column `width` wide, whatever it holds, its words shortened to
/// fit; nothing, not even the gap after it, where `width` is less than
/// [`WORDS_LEAST`].
fn fixed(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    if width < WORDS_LEAST {
        return;
    }
    ui.allocate_ui_with_layout(
        egui::vec2(width, BAR),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            add(ui);
        },
    );
}

/// The thin bar on a row of the tree while it is worked on, in `rect`
/// ([`ROW_BAR`] in size), filled as far as `share` has got, empty where
/// there is nothing yet to measure. The tree's only bar: a setup's row and
/// an operation's draw it alike, the percent or what it is doing beside it.
pub fn row_track(ui: &egui::Ui, rect: egui::Rect, share: Option<f64>) {
    track(ui, rect, share);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
