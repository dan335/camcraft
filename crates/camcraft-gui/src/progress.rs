//! Generating, shown as bars ([decision 0093], as built: generating in the
//! dock): in the dock while anything generates, one bar for all, then one
//! for each run in flight or waiting its turn, split into its operations,
//! the one under way named with how far it has got; and in the tree, a thin
//! bar on the row of each setup and operation being worked on.
//!
//! Every bar is as honest as what it measures: each operation of a run an
//! equal share, as the percent counts it; one laying out, with nothing yet
//! to measure, says so and shows no share; one waiting shows none of its
//! own. The strip appears only once generating has gone on for
//! [`APPEAR`], so a run that is over at once does not flash; and stays
//! [`LINGER`] at full once what it made is done, so its end is seen.
//!
//! [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md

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

/// The thin bar of a row of the tree: its width and height.
const ROW_BAR: egui::Vec2 = egui::vec2(28.0, 3.0);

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

/// The strip, at most `most` tall: the bar for all, then a bar for each
/// run, scrolled past what fits. Each run's has its own Stop where there is
/// more than one. The setups whose Stop was pressed.
pub fn strip(ui: &mut egui::Ui, strip: &Strip, most: f32) -> Vec<String> {
    let mut asked = Vec::new();
    all_row(ui, strip);
    let several = strip.bars.len() > 1;
    // A row is as tall as its Stop.
    let row = theme::CONTROL_SM + ui.spacing().item_spacing.y;
    // Four runs in sight at the most, and never more than it is given.
    #[allow(clippy::cast_precision_loss)]
    let tall = (row * strip.bars.len().min(4) as f32)
        .min(most - row)
        .max(row);
    egui::ScrollArea::vertical()
        .id_salt("progress-strip")
        .max_height(tall)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for bar in &strip.bars {
                if run_row(ui, bar, several && !strip.lingering) {
                    asked.push(bar.setup.clone());
                }
            }
        });
    asked
}

/// The bar for all, under the dock's line: how far every run has got
/// together, and for how long.
fn all_row(ui: &mut egui::Ui, strip: &Strip) {
    let share = if strip.lingering {
        Some(1.0)
    } else {
        overall(&strip.bars)
    };
    ui.horizontal(|ui| {
        let title = if strip.lingering {
            "Generated"
        } else {
            "Generating"
        };
        fixed(ui, NAMES, |ui| {
            ui.label(egui::RichText::new(title).strong())
                .help(&app::GENERATING);
        });
        let width = (ui.available_width() - DOING - ui.spacing().item_spacing.x).max(40.0);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ALL), egui::Sense::hover());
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
        fixed(ui, DOING, |ui| {
            ui.label(widgets::mono(text, theme::TEXT_SM));
        });
    });
}

/// A run's row: its setup's name and how far it has got, its bar split into
/// its operations, and what it is doing; with its own Stop where `stop`.
/// Whether that was pressed.
fn run_row(ui: &mut egui::Ui, bar: &Bar, stop: bool) -> bool {
    let mut pressed = false;
    ui.horizontal(|ui| {
        fixed(ui, NAMES, |ui| {
            let name = match &bar.machine {
                Some(m) => format!("{} · on {m}", bar.setup),
                None => bar.setup.clone(),
            };
            ui.label(name);
            if let Some(s) = bar.share() {
                ui.label(widgets::hint_text(percent(s)).size(theme::TEXT_SM));
            }
        });
        let button = if stop { 64.0 } else { 0.0 };
        let width =
            (ui.available_width() - DOING - button - 2.0 * ui.spacing().item_spacing.x).max(40.0);
        segmented(ui, bar, width);
        fixed(ui, DOING, |ui| {
            ui.label(widgets::hint_text(doing(bar)))
                .on_hover_text(doing_at_length(bar));
        });
        if stop {
            pressed = widgets::button(
                ui,
                Variant::Secondary,
                Size::Sm,
                Some(widgets::Icon::Square),
                "Stop",
            )
            .on_hover_text(format!("stop generating setup '{}'", bar.setup))
            .clicked();
        }
    });
    pressed
}

/// A run's bar, `width` wide: an equal segment for each operation, filled
/// as far as it has got, a kept one quiet, its name in it where it fits and
/// on hovering where not.
fn segmented(ui: &mut egui::Ui, bar: &Bar, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, BAR), egui::Sense::hover());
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
        OpWork::Cutting => "linking its passes and cutting them into the material",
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

/// `add` in a column `width` wide, whatever it holds.
fn fixed(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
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

/// The thin bar on a row of the tree while it is worked on, filled as far
/// as `share` has got, empty where there is nothing yet to measure, and
/// beside it `text`, the percent or what it is doing; `hover` on hovering.
/// The tree's only bar: a setup's row and an operation's draw it alike.
pub fn row_bar(ui: &mut egui::Ui, share: Option<f64>, text: &str, hover: &str) {
    let (rect, gauge) = ui.allocate_exact_size(
        egui::vec2(ROW_BAR.x, ui.spacing().interact_size.y),
        egui::Sense::hover(),
    );
    track(
        ui,
        egui::Rect::from_center_size(rect.center(), ROW_BAR),
        share,
    );
    gauge
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, text));
    gauge.on_hover_text(hover);
    ui.label(widgets::hint_text(text).size(theme::TEXT_SM))
        .on_hover_text(hover);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
