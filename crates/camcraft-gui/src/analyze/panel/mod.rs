//! The analysis as drawn, in the dock under the view opened ([`crate::dock`]):
//! the operations read, the figures, the graphs under the timeline on its
//! time axis with the playhead through them all, the time cutting by chip
//! thickness, and the checks' findings. Each is drawn by a function of its
//! own, so the dock lays them out by its width; [`prepare`] works out what
//! they draw first.

pub(super) mod bars;
mod comparison;
pub(super) mod figures;
mod flags;
pub(super) mod graphs;

use camcraft_job::chip_window::Window;
use eframe::egui;

use super::analysis;
use super::compare::{self, Kept};
use super::series::{Axis, Columns, Trace};
use super::summary::Summary;
use crate::document::SetupState;
use crate::playback::{go_to_move, transport};
use camcraft_ui::help::topics::app;
use camcraft_ui::help::{Help, Topic};
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant};
use camcraft_view::scene::{OpPower, OpSpan, Scene};

use comparison::Asked;

/// Room on a graph's left for its scale: where the timeline starts too,
/// while the graphs are under it.
pub const GUTTER: f32 = 44.0;

/// How tall a graph's plot is.
const PLOT: f32 = 56.0;

/// The thinnest a graph's plot is drawn, however narrow the dock.
const LEAST_PLOT: f32 = 80.0;

/// Cubic millimetres in a cubic inch.
const MM3_PER_IN3: f64 = 16_387.064;

/// Work out what the analysis of setup `state` draws, where it has a run:
/// what is read following `tree`, the operation of this setup selected in
/// the tree if one is; set against `kept` where a reading is kept; its
/// graphs `plot` points across, their gutter left out; in `m`'s units.
/// Again only where any of those changed.
pub fn prepare(
    state: &mut SetupState,
    kept: Option<&Kept>,
    tree: Option<usize>,
    plot: f32,
    m: Measure,
) -> Option<()> {
    state.view.picked.follow(tree);
    let count = state.ran.as_ref()?.scene.ops.len();
    analysis(state)?;
    let pair = kept.is_none() && compare::side_by_side(&state.view.picked, count);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total = plot.max(LEAST_PLOT).round() as usize;
    let (ran, analysis) = (state.ran.as_ref()?, state.analysis.as_mut()?);
    let key = ViewKey {
        total,
        pair,
        kept: kept.map(|k| k.at),
        measure: m,
    };
    if analysis.view.as_ref().is_none_or(|v| v.key != key) {
        analysis.view = Some(Prepared::of(analysis, &ran.scene, kept, key));
    }
    Some(())
}

/// What the graphs are drawn along, once [`prepare`]d: the operations read,
/// end to end, and how long the graphs' width is, in seconds. The timeline
/// over them is drawn along the same.
pub fn along(state: &SetupState) -> Option<(&Axis, f64)> {
    let v = state.analysis.as_ref()?.view.as_ref()?;
    Some((&v.axis, v.length))
}

/// The analysis's heading, the operations read, a button each, and what is
/// read said; then keeping a reading to compare, or dropping it. For setup
/// `state`, named `setup`, `kept` the job's reading kept.
pub fn reading(
    ui: &mut egui::Ui,
    state: &mut SetupState,
    (kept, setup): (&mut Option<Kept>, &str),
) {
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Analyze"))
            .help(&app::ANALYZE);
    });
    let Some(count) = state.ran.as_ref().map(|r| r.scene.ops.len()) else {
        return;
    };
    operations(ui, state, count);
    if analysis(state).is_none() {
        return;
    }
    match comparison::comparing(ui, state, kept.as_ref(), count) {
        Some(Asked::Keep) => {
            if let (Some(ran), Some(a)) = (state.ran.as_ref(), state.analysis.as_ref()) {
                *kept = Some(Kept::of(a, &ran.scene, setup));
            }
        }
        Some(Asked::Drop) => *kept = None,
        None => {}
    }
}

/// What every graph of `state`'s prepared analysis is drawn against.
fn frame(state: &SetupState, m: Measure) -> Option<(Frame<'_>, &Prepared)> {
    let scene = &state.ran.as_ref()?.scene;
    let v = state.analysis.as_ref()?.view.as_ref()?;
    let now = scene.time_of(state.view.at);
    let frame = Frame {
        axis: &v.axis,
        scene,
        playhead: v.axis.on_axis(now),
        m,
        summary: &v.summary,
        length: v.length,
        total: v.key.total,
        share: v.key.pair,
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
    Some((frame, v))
}

/// The figures, and whether the path makes sense; set against the reading
/// `kept`, or the first of two operations side by side, where it is.
pub fn figures(ui: &mut egui::Ui, state: &SetupState, kept: Option<&Kept>) {
    let Some(v) = state.analysis.as_ref().and_then(|a| a.view.as_ref()) else {
        return;
    };
    widgets::section(ui, "Figures");
    match &v.against {
        Some(a) => {
            let first = match kept {
                Some(k) => format!("kept, {}", widgets::elapsed(k.at)),
                None => a.first.clone(),
            };
            comparison::compared(ui, &v.table, (&first, &a.second));
        }
        None => figures::figures(ui, &v.figures, &v.sense),
    }
}

/// The graphs over time, one under the other, the playhead through them
/// all, as wide as the plot [`prepare`] was given with the gutter; a click
/// or a drag on one stands the playhead there, as on the timeline.
pub fn over_time(ui: &mut egui::Ui, state: &mut SetupState, m: Measure) {
    let go = {
        let Some((f, v)) = frame(state, m) else {
            return;
        };
        graphs::graphs(ui, &f, &v.cols)
    };
    if let Some(t) = go
        && let Some(ran) = state.ran.as_ref()
    {
        let to = ran.scene.locate(t);
        transport::stand(state, to);
    }
}

/// The time cutting by chip thickness, and the checks' findings in what is
/// read. Where a finding's *show me* went.
pub fn chips_and_flags(
    ui: &mut egui::Ui,
    state: &mut SetupState,
    m: Measure,
    on: bool,
) -> Option<crate::playback::GoneTo> {
    if let Some((f, _)) = frame(state, m) {
        widgets::section(ui, "Time by chip");
        bars::chip_bars(ui, &f);
    }
    widgets::section(ui, "Flags");
    let analysis = state.analysis.as_ref()?;
    let shown = flags::flags(ui, &analysis.flags);
    flags::marks(ui, crate::playback::pins(state, on).len());
    let steep = state
        .ran
        .as_ref()
        .and_then(|ran| flags::steep(ui, ran, &analysis.key.1, m));
    if let Some(s) = steep {
        return crate::playback::jump_to(state, s);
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
