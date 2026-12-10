//! The tab as drawn, in the panel on the right: the operations read, the
//! figures, the graphs on one time axis with the playhead through them all,
//! the time cutting by chip thickness, and the checks' findings.

pub(super) mod bars;
mod comparison;
pub(super) mod figures;
mod flags;
pub(super) mod graphs;

use camcraft_core::load::Window;
use eframe::egui;

use super::analysis;
use super::compare::{self, Kept};
use super::series::{Axis, Columns, Trace};
use super::summary::Summary;
use crate::document::SetupState;
use crate::help::topics::app;
use crate::help::{Help, Topic};
use crate::playback::{go_to_move, transport};
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant};
use crate::view::scene::{OpPower, OpSpan, Scene};

use comparison::Asked;

/// Room on a graph's left for its scale.
const GUTTER: f32 = 44.0;

/// How tall a graph's plot is.
const PLOT: f32 = 56.0;

/// The thinnest a graph's plot is drawn, however narrow the panel.
const LEAST_PLOT: f32 = 80.0;

/// Cubic millimetres in a cubic inch.
const MM3_PER_IN3: f64 = 16_387.064;

/// The tab, for the setup `state`, with `tree` the operation of this setup
/// selected in the tree, if one is, in `m`'s units. Returns where to bring the
/// view in on, and how far round it to show, where a finding was asked to be
/// shown.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut SetupState,
    (kept, setup): (&mut Option<Kept>, &str),
    tree: Option<usize>,
    m: Measure,
) -> Option<crate::playback::GoneTo> {
    state.view.picked.follow(tree);
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Analyze"))
            .help(&app::ANALYZE);
    });
    let count = state.ran.as_ref()?.scene.ops.len();
    operations(ui, state, count);
    analysis(state)?;
    match comparison::comparing(ui, state, kept.as_ref(), count) {
        Some(Asked::Keep) => {
            let ran = state.ran.as_ref()?;
            *kept = Some(Kept::of(state.analysis.as_ref()?, &ran.scene, setup));
        }
        Some(Asked::Drop) => *kept = None,
        None => {}
    }
    let pair = kept.is_none() && compare::side_by_side(&state.view.picked, count);
    let at = state.view.at;
    let width = (ui.available_width() - GUTTER).max(LEAST_PLOT);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total = width.round() as usize;
    let (ran, analysis) = (state.ran.as_ref()?, state.analysis.as_mut()?);
    let scene = &ran.scene;
    let key = ViewKey {
        total,
        pair,
        kept: kept.as_ref().map(|k| k.at),
        measure: m,
    };
    if analysis.view.as_ref().is_none_or(|v| v.key != key) {
        analysis.view = Some(Prepared::of(analysis, scene, kept.as_ref(), key));
    }
    let v = analysis.view.as_ref()?;

    widgets::section(ui, "Figures");
    match &v.against {
        Some(a) => {
            let first = match kept.as_ref() {
                Some(k) => format!("kept, {}", widgets::elapsed(k.at)),
                None => a.first.clone(),
            };
            comparison::compared(ui, &v.table, (&first, &a.second));
        }
        None => figures::figures(ui, &v.figures, &v.sense),
    }

    widgets::section(ui, "Over time");
    let now = scene.time_of(at);
    let frame = Frame {
        axis: &v.axis,
        scene,
        playhead: v.axis.on_axis(now),
        m,
        summary: &v.summary,
        length: v.length,
        total,
        share: pair,
        other: v
            .other
            .as_ref()
            .zip(v.against.as_ref())
            .map(|(c, a)| Other {
                columns: c,
                summary: &a.summary,
                label: &a.first,
                now: &a.second,
                length: a.length,
                playhead: a.axis.as_ref().and_then(|x| x.on_axis(now)),
            }),
    };
    let mut go = graphs::graphs(ui, &frame, &v.cols);

    widgets::section(ui, "Time by chip");
    bars::chip_bars(ui, &frame);

    widgets::section(ui, "Flags");
    let shown = flags::flags(ui, &state.analysis.as_ref()?.flags);

    if let Some(t) = go.take() {
        let ran = state.ran.as_ref()?;
        let to = ran.scene.locate(t);
        transport::stand(state, to);
    }
    show_flag(state, shown?)
}

/// What a prepared view was worked out for, besides the run and the
/// operations read, which its analysis is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ViewKey {
    /// How many pixel columns its graphs are across.
    total: usize,
    /// Whether two operations are side by side.
    pair: bool,
    /// When the reading set against was kept, where one is.
    kept: Option<std::time::Instant>,
    /// The units its text is in.
    measure: Measure,
}

/// What the tab draws, worked out once for a run, the operations read, the
/// width, the reading kept and the units, not each frame: the columns of
/// what is read now and of what it is set against, and every figure's
/// text.
#[derive(Debug, Clone)]
pub(super) struct Prepared {
    key: ViewKey,
    /// What is read now: its axis and figures.
    axis: Axis,
    summary: Summary,
    /// What it is set against, where anything is.
    against: Option<Against>,
    /// How long the axis is, in seconds: each cut's own time where two
    /// operations are side by side, the axis then a share of it.
    length: f64,
    /// The columns now, and of what it is set against.
    cols: Columns,
    other: Option<Columns>,
    /// The figures' text: alone, or set against another, a row each.
    figures: Vec<(&'static str, Vec<String>, &'static Topic)>,
    sense: Vec<(&'static str, Vec<String>, &'static Topic)>,
    table: Vec<TableRow>,
}

/// One figure set against another, as text.
#[derive(Debug, Clone)]
pub(super) struct TableRow {
    section: compare::Section,
    label: &'static str,
    first: Option<String>,
    second: Option<String>,
    /// The difference, and its share of the first where it has one.
    difference: Option<(String, Option<String>)>,
}

impl Prepared {
    /// Work out what `analysis` of `scene` draws, set against `kept` where a
    /// reading is kept, for `key`.
    fn of(
        analysis: &mut super::Analysis,
        scene: &Scene,
        kept: Option<&Kept>,
        key: ViewKey,
    ) -> Self {
        let pair = key.pair && analysis.pair.is_some();
        let (axis, summary) = match (&analysis.pair, pair) {
            (Some((_, second)), true) => (second.axis.clone(), second.summary.clone()),
            _ => (analysis.axis.clone(), analysis.summary.clone()),
        };
        let against: Option<Against> = match (kept, &analysis.pair, pair) {
            (Some(k), _, _) => Some(Against {
                first: "kept".into(),
                second: "now".into(),
                summary: k.summary.clone(),
                length: k.length,
                axis: None,
            }),
            (None, Some((first, second)), true) => Some(Against {
                first: comparison::op_name(scene, first.op),
                second: comparison::op_name(scene, second.op),
                summary: first.summary.clone(),
                length: first.axis.length,
                axis: Some(first.axis.clone()),
            }),
            _ => None,
        };
        // Kept against now, each on its own time from its own start, the
        // axis as long as the longer; two operations side by side, each over
        // its own whole length, as two operations do not correspond in time.
        let length = match (&against, pair) {
            (Some(a), false) => a.length.max(axis.length),
            _ => axis.length,
        };
        let total = key.total;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let share_of = |l: f64| -> usize {
            if pair {
                total
            } else if length <= 0.0 {
                0
            } else {
                ((l / length) * total as f64).round().max(1.0) as usize
            }
        };
        let cols = match (&mut analysis.pair, pair) {
            (Some((_, second)), true) => second.columns(scene, share_of(axis.length)).clone(),
            _ => analysis.columns(scene, share_of(axis.length)).clone(),
        };
        let other = match (kept, &mut analysis.pair, pair) {
            (Some(k), _, _) => Some(k.fine.rebin(share_of(k.length))),
            (None, Some((first, _)), true) => {
                let w = share_of(first.axis.length);
                Some(first.columns(scene, w).clone())
            }
            _ => None,
        };
        let m = key.measure;
        let table = against
            .as_ref()
            .map(|a| comparison::table(&a.summary, &summary, m, total < 396))
            .unwrap_or_default();
        Self {
            key,
            figures: figures::figure_rows(&summary, scene, m),
            sense: figures::sense_rows(&summary, scene, m),
            table,
            axis,
            summary,
            against,
            length,
            cols,
            other,
        }
    }
}

/// Take the playhead to the end of `segment`, a finding's move, as every "go
/// there" does ([`crate::playback::go_to_move`]); where to bring the view in
/// on, and how far round it to show.
pub(crate) fn show_flag(state: &mut SetupState, segment: usize) -> Option<crate::playback::GoneTo> {
    go_to_move(state, segment)
}

/// The operations read, a button each, lit where it is read; and one for
/// all of them.
fn operations(ui: &mut egui::Ui, state: &mut SetupState, count: usize) {
    let Some(ran) = state.ran.as_ref() else {
        return;
    };
    let names: Vec<String> = ran
        .scene
        .ops
        .iter()
        .enumerate()
        .map(|(i, o)| format!("{}. {}", i + 1, o.name))
        .collect();
    let read = state.view.picked.ops(count);
    let mut toggled = None;
    let mut all = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_2, theme::SPACE_2);
        ui.label(
            egui::RichText::new("operations")
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_3())),
        )
        .help(&app::AN_OPERATIONS);
        for (i, name) in names.iter().enumerate() {
            let on = read.contains(&i);
            let variant = if on {
                Variant::Secondary
            } else {
                Variant::Ghost
            };
            let hover = if on {
                "read: click to leave it out"
            } else {
                "not read: click to read it too"
            };
            if widgets::button(ui, variant, Size::Sm, None, name)
                .on_hover_text(hover)
                .clicked()
            {
                toggled = Some(i);
            }
        }
        if read.len() < count
            && widgets::button(ui, Variant::Ghost, Size::Sm, None, "all")
                .on_hover_text("read the whole setup")
                .clicked()
        {
            all = true;
        }
    });
    if let Some(i) = toggled {
        state.view.picked.toggle(i, count);
    }
    if all {
        state.view.picked.all();
    }
    // What it reads, and what chose it, said plainly.
    let says = state
        .view
        .picked
        .says(count, |i| names.get(i).cloned().unwrap_or_default());
    ui.add(egui::Label::new(widgets::hint_text(says)).wrap());
}

/// What every graph is drawn against.
struct Frame<'a> {
    axis: &'a Axis,
    scene: &'a Scene,
    /// Where the playhead is on the axis, if in an operation read.
    playhead: Option<f64>,
    m: Measure,
    summary: &'a Summary,
    /// How long the axis is, in seconds: the reading's own time, or the
    /// longer of two set side by side.
    length: f64,
    /// How many pixel columns the axis is across.
    total: usize,
    /// Whether the axis is a share of each cut's own time, as for two
    /// operations side by side, rather than seconds.
    share: bool,
    /// What the reading is set against, where it is.
    other: Option<Other<'a>>,
}

/// A reading set against the one now, as the graphs draw it: its mean line
/// only, in a colour of its own.
struct Other<'a> {
    /// Its columns, across as much of the axis as its time takes.
    columns: &'a Columns,
    summary: &'a Summary,
    /// What it is called, and what the reading now is.
    label: &'a str,
    now: &'a str,
    /// How long it takes, in seconds.
    length: f64,
    /// Where the playhead is on its own time, where it is in it: one of two
    /// operations side by side.
    playhead: Option<f64>,
}

/// What a reading is set against: a kept one, or the first of two
/// operations side by side.
#[derive(Debug, Clone)]
struct Against {
    /// What the first is called, and the second.
    first: String,
    second: String,
    summary: Summary,
    /// How long it takes, in seconds.
    length: f64,
    /// Its axis in the program, where it is one of its operations.
    axis: Option<Axis>,
}

impl Frame<'_> {
    fn op(&self, i: usize) -> Option<&OpSpan> {
        self.scene.ops.get(i)
    }

    /// Operation `i`'s power in all, where it is known.
    fn power(&self, i: usize) -> Option<&OpPower> {
        match &self.op(i)?.power {
            Some(Ok(p)) => Some(p),
            _ => None,
        }
    }

    fn window(&self, i: usize) -> Option<Window> {
        match &self.op(i)?.chips {
            Some(Ok(c)) => Some(c.window),
            _ => None,
        }
    }

    /// A trace's figure, in millimetres and the like, as the graph shows it.
    fn shown(&self, trace: Trace, v: f64) -> f64 {
        match trace {
            Trace::Chip | Trace::Depth | Trace::Height | Trace::Asked | Trace::Reached => {
                self.m.show(v)
            }
            Trace::Width => 100.0 * v,
            Trace::Power => v,
            Trace::Removal => match self.m {
                Measure::Metric => v / 1000.0,
                Measure::Imperial => v / MM3_PER_IN3,
            },
        }
    }

    /// A trace's unit, as its axis says it.
    fn unit(&self, trace: Trace) -> &'static str {
        match trace {
            Trace::Chip | Trace::Depth | Trace::Height => self.m.unit(),
            Trace::Asked | Trace::Reached => self.m.feed_unit(),
            Trace::Width => "% of the bit",
            Trace::Power => "kW",
            Trace::Removal => match self.m {
                Measure::Metric => "cm³/min",
                Measure::Imperial => "in³/min",
            },
        }
    }
}

/// A count as a float, for drawing.
fn f32_of(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let f = n as f32;
    f
}
