//! The tab as drawn, in the panel on the right: the operations read, the
//! figures, the graphs on one time axis with the playhead through them all,
//! the time cutting by chip thickness, and the checks' findings.

use camcraft_core::load::{State, Window, chip_known, deeper_than};
use camcraft_session::checks::Level;
use eframe::egui;
use glam::DVec3;

use super::compare::{self, Kept};
use super::series::{Axis, Column, Columns, Trace};
use super::summary::{ChipTotals, Summary};
use super::{Flag, analysis};
use crate::document::SetupState;
use crate::help::topics::app;
use crate::help::{Help, Topic};
use crate::playback::{go_to_move, thousands, transport};
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant};
use crate::view::scene::{OpPower, OpSpan, Scene, clock};
use crate::view::shading::{ColorBy, DEPTHS};

/// Room on a graph's left for its scale.
const GUTTER: f32 = 44.0;

/// How tall a graph's plot is.
const PLOT: f32 = 56.0;

/// The thinnest a graph's plot is drawn, however narrow the panel.
const LEAST_PLOT: f32 = 80.0;

/// How many bars the time by chip thickness has at most, and how wide one is
/// at least.
const BARS: usize = 40;
const LEAST_BAR: f32 = 5.0;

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
) -> Option<(DVec3, f32)> {
    state.view.picked.follow(tree);
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Analyze"))
            .help(&app::ANALYZE);
    });
    let count = state.ran.as_ref()?.scene.ops.len();
    operations(ui, state, count);
    analysis(state)?;
    match comparing(ui, state, kept.as_ref(), count) {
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
            compared(ui, &v.table, (&first, &a.second));
        }
        None => figures(ui, &v.figures, &v.sense),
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
    let mut go = graphs(ui, &frame, &v.cols);

    widgets::section(ui, "Time by chip");
    chip_bars(ui, &frame);

    widgets::section(ui, "Flags");
    let shown = flags(ui, &state.analysis.as_ref()?.flags);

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
                first: op_name(scene, first.op),
                second: op_name(scene, second.op),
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
            .map(|a| table(&a.summary, &summary, m, total < 396))
            .unwrap_or_default();
        Self {
            key,
            figures: figure_rows(&summary, scene, m),
            sense: sense_rows(&summary, scene, m),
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

/// The figures of `first` and `second` as text, a row each that applies to
/// either: `narrow`, a difference's share goes under it.
fn table(first: &Summary, second: &Summary, m: Measure, narrow: bool) -> Vec<TableRow> {
    compare::rows(first, second)
        .into_iter()
        .map(|r| TableRow {
            section: r.section,
            label: r.label,
            first: r.first.map(|v| r.unit.write(v, m, false)),
            second: r.second.map(|v| r.unit.write(v, m, false)),
            difference: r.difference().map(|d| {
                (
                    r.unit.write(d, m, true),
                    r.share().map(|s| {
                        format!(
                            "{}{}",
                            if narrow { "\n" } else { ", " },
                            compare::percent(s)
                        )
                    }),
                )
            }),
        })
        .collect()
}

/// Take the playhead to the end of `segment`, a finding's move, as every "go
/// there" does ([`crate::playback::go_to_move`]); where to bring the view in
/// on, and how far round it to show.
pub(crate) fn show_flag(state: &mut SetupState, segment: usize) -> Option<(DVec3, f32)> {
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

/// A share as a whole percentage.
fn pct(part: f64, whole: f64) -> String {
    if whole > 0.0 {
        format!("{:.0}%", 100.0 * part / whole)
    } else {
        "0%".into()
    }
}

/// A distance, long ones in metres or feet.
fn distance(m: Measure, mm: f64) -> String {
    match m {
        Measure::Metric if mm >= 1000.0 => format!("{:.2} m", mm / 1000.0),
        Measure::Imperial if mm >= 12.0 * 25.4 => format!("{:.1} ft", mm / (12.0 * 25.4)),
        _ => m.length(mm, 1),
    }
}

/// A volume, from cubic millimetres: a small one in cubic millimetres, or
/// to more places in inches.
fn volume(m: Measure, mm3: f64) -> String {
    match m {
        Measure::Metric if mm3 < 1000.0 => format!("{mm3:.0} mm³"),
        Measure::Metric => format!("{:.1} cm³", mm3 / 1000.0),
        Measure::Imperial if mm3 < 0.1 * MM3_PER_IN3 => {
            format!("{:.4} in³", mm3 / MM3_PER_IN3)
        }
        Measure::Imperial => format!("{:.2} in³", mm3 / MM3_PER_IN3),
    }
}

/// The figures, as text: each a label and its lines, never blank.
pub(super) fn figure_rows(
    s: &Summary,
    scene: &Scene,
    m: Measure,
) -> Vec<(&'static str, Vec<String>, &'static Topic)> {
    let name = |op: usize| {
        scene
            .ops
            .get(op)
            .map_or(String::new(), |o| format!("{}. {}", op + 1, o.name))
    };
    let mut rows = Vec::new();
    let time = match (&scene.machine, s.asked) {
        (Some(machine), Some(asked)) => vec![
            format!("{} on machine '{machine}'", clock(s.time)),
            format!("{} at the feeds asked", clock(asked)),
        ],
        _ => vec![format!("{} at the feeds asked, estimated", clock(s.time))],
    };
    rows.push(("time", time, &app::AN_TIME));
    rows.push(("fed", vec![distance(m, s.fed)], &app::AN_FED));
    let material = match (s.material, s.air()) {
        (Some(inside), Some(air)) => vec![
            format!("{} in material, {}", clock(inside), pct(inside, s.time)),
            format!("{} in air, {}", clock(air), pct(air, s.time)),
        ],
        _ => vec!["not read on this run".into()],
    };
    rows.push(("in material", material, &app::AN_MATERIAL));
    let mut chips = Vec::new();
    if let Some(c) = &s.chips {
        let all = c.seconds.total();
        // Of which operations, where some read have none.
        let of = if s.no_chips.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = c.ops.iter().map(|&op| name(op)).collect();
            format!("of {}: ", names.join(", "))
        };
        chips.push(format!(
            "{of}{} thin, {} in the window, {} thick",
            pct(c.seconds.below, all),
            pct(c.seconds.inside, all),
            pct(c.seconds.above, all)
        ));
        if let Some((v, op)) = c.largest {
            chips.push(format!("largest {}, in {}", m.length(v, 3), name(op)));
        }
    }
    for (op, why) in &s.no_chips {
        chips.push(format!("{}: none, {why}", name(*op)));
    }
    rows.push(("chips", chips, &app::AN_CHIPS));
    // In a metal only, so a job in wood reads as it always has.
    if s.metal {
        let mut power = Vec::new();
        if let Some(p) = &s.power {
            if let Some((kw, nm, share, op)) = p.most {
                let share = share.map_or(String::new(), |v| {
                    format!(", {:.0}% of the spindle", 100.0 * v)
                });
                power.push(format!(
                    "most {kw:.2} kW, {nm:.2} N·m{share}, in {}",
                    name(op)
                ));
            }
            if let Some(kw) = p.typical {
                power.push(format!("typical {kw:.2} kW"));
            }
            if p.over_spindle > 0.0 {
                power.push(format!(
                    "more torque than the spindle has for {}",
                    clock(p.over_spindle)
                ));
            }
            if let Some((mm, limit, op)) = p.most_bend {
                let over = if p.over_bend > 0.0 {
                    format!(
                        ", past the {} limit for {}",
                        m.length(limit, 3),
                        clock(p.over_bend)
                    )
                } else {
                    String::new()
                };
                power.push(format!(
                    "bends its tool up to {} at the tip, in {}{over}",
                    m.length(mm, 3),
                    name(op)
                ));
            }
        }
        for (op, why) in &s.no_power {
            power.push(format!("{}: none, {why}", name(*op)));
        }
        if power.is_empty() {
            power.push("none worked out".into());
        }
        rows.push(("power", power, &app::AN_POWER));
    }
    let deepest = match s.deepest {
        None => vec!["not read on this run".into()],
        Some(d) if s.full_width > 0.0 => vec![
            m.length(d, 1),
            format!(
                "full width for {}, at most {} deep",
                distance(m, s.full_width),
                m.length(s.full_width_deepest, 1)
            ),
        ],
        Some(d) => vec![m.length(d, 1), "never full width".into()],
    };
    rows.push(("deepest", deepest, &app::AN_DEEPEST));
    let e = s.entries;
    // How it goes down, only where it goes down into material at all.
    let mut entries = Vec::new();
    if e.helix + e.ramp + e.straight > 0 {
        entries.push(format!(
            "{} down a helix, {} down a ramp, {} straight down",
            thousands(e.helix),
            thousands(e.ramp),
            thousands(e.straight)
        ));
    }
    entries.push(format!("{} lifts", thousands(s.lifts)));
    rows.push(("entries", entries, &app::AN_ENTRIES));
    rows.push(("removed", vec![volume(m, s.removed)], &app::AN_REMOVED));
    rows
}

/// Whether the paths read make sense, as text: each a label and its lines,
/// never blank ([`camcraft_core::load::sense`]).
pub(super) fn sense_rows(
    s: &Summary,
    scene: &Scene,
    m: Measure,
) -> Vec<(&'static str, Vec<String>, &'static Topic)> {
    use camcraft_core::load::sense::KINDS;
    let name = |op: usize| {
        scene
            .ops
            .get(op)
            .map_or(String::new(), |o| format!("{}. {}", op + 1, o.name))
    };
    let n = &s.sense;
    if n.read == 0 {
        return vec![("read", vec!["not read on this run".into()], &app::SENSE)];
    }
    // Each row only where its measure applies to something read: entries
    // where one went down into material, lifts that could have stayed down
    // where it lifted, which side where it was asked to cut one way, a
    // finish's depth where it finishes a surface, the entry feeds where it is
    // fed at them.
    let mut rows = Vec::new();
    if n.entries > 0 {
        let mut entries = vec![format!(
            "{} helix or ramp entries into material; {} took less than the tool's own body",
            thousands(n.entries),
            thousands(n.starved)
        )];
        if let Some((took, own, op)) = n.least {
            entries.push(format!(
                "the least {} of the {} its body would, in {}",
                volume(m, took),
                volume(m, own),
                name(op)
            ));
        }
        rows.push(("entries", entries, &app::SN_ENTRIES));
    }
    let air: Vec<String> = KINDS
        .iter()
        .zip(n.air)
        .filter(|(_, (t, _))| *t > 0.0)
        .map(|(k, (t, d))| format!("{} {}, {}", k.name(), clock(t), distance(m, d)))
        .collect();
    rows.push((
        "fed in air",
        if air.is_empty() {
            vec!["none".into()]
        } else {
            air
        },
        &app::SN_AIR,
    ));
    if let Some((h, op)) = n.highest.filter(|_| n.entries > 0) {
        rows.push((
            "above",
            vec![format!(
                "{} fed down before meeting material; the highest {} up, in {}",
                clock(n.above_seconds),
                m.length(h, 2),
                name(op)
            )],
            &app::SN_ABOVE,
        ));
    }
    let lifts = vec![if n.lifts > 0 {
        format!(
            "{} lifts; {} could have stayed down, {}",
            thousands(n.lifts),
            thousands(n.needless),
            clock(n.needless_seconds)
        )
    } else {
        "never lifts".into()
    }];
    rows.push(("lifts", lifts, &app::SN_LIFTS));
    let [right, left, both] = n.sides;
    let sided = right + left + both;
    if n.directed > 0 {
        let mut sides = vec![format!(
            "{} climb, {} conventional, {} both sides",
            pct(right, sided),
            pct(left, sided),
            pct(both, sided)
        )];
        if n.against > 0 {
            sides.push(format!(
                "{} of {} passes mostly the way not asked",
                thousands(n.against),
                thousands(n.passes)
            ));
        }
        rows.push(("side", sides, &app::SN_SIDES));
    }
    let turns: usize = n.turns.iter().sum();
    let by: Vec<String> = KINDS
        .iter()
        .zip(n.turns)
        .filter(|(_, c)| *c > 0)
        .map(|(k, c)| format!("{} into a {}", thousands(c), k.name()))
        .collect();
    let mut turning = vec![if by.is_empty() {
        "never turns back in material".into()
    } else {
        format!(
            "turns back in material {}: {}",
            thousands(turns),
            by.join(", ")
        )
    }];
    if let Some(t) = n.slowing {
        turning.push(format!("slowing in material takes {}", clock(t)));
    }
    rows.push(("turning", turning, &app::SN_TURNS));
    let (half, bit) = (n.deeper_than_half, n.deeper_than_bit);
    if n.finishing > 0 {
        rows.push((
            "finish",
            vec![if half.length > 0.0 {
                format!(
                    "deeper than half its bit {}, {}; than all of it {}, {}",
                    distance(m, half.length),
                    clock(half.seconds),
                    distance(m, bit.length),
                    clock(bit.seconds)
                )
            } else {
                "no finishing cut deeper than half its bit".into()
            }],
            &app::SN_FINISH,
        ));
    }
    if n.entry_moves > 0 {
        rows.push((
            "entry feeds",
            vec![format!(
                "{} of the time in material at the ramp or plunge feed",
                pct(n.entry_feed, n.in_material)
            )],
            &app::SN_ENTRY_FEED,
        ));
    }
    rows
}

/// A figure as the tab writes it: a label, its lines, and its help.
type Row = (&'static str, Vec<String>, &'static Topic);

/// A block of rows, each a label and its lines.
fn rows_block(ui: &mut egui::Ui, id: &str, rows: &[Row]) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(egui::vec2(theme::SPACE_4, theme::ROW_GAP))
        .min_col_width(68.0)
        .show(ui, |ui| {
            for (label, lines, topic) in rows {
                ui.label(
                    egui::RichText::new(*label)
                        .size(theme::TEXT_XS)
                        .color(theme::egui_color(theme::text_3())),
                )
                .help(topic);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = theme::SPACE_1;
                    for line in lines {
                        ui.add(
                            egui::Label::new(
                                widgets::mono(line.as_str(), theme::TEXT_SM)
                                    .color(theme::egui_color(theme::text_1())),
                            )
                            .wrap(),
                        );
                    }
                });
                ui.end_row();
            }
        });
}

/// The figures block.
fn figures(ui: &mut egui::Ui, figures: &[Row], sense: &[Row]) {
    rows_block(ui, "analyze-figures", figures);
    ui.add_space(theme::SPACE_4);
    ui.horizontal(|ui| {
        ui.label(widgets::section_label("Does the path make sense"))
            .help(&app::SENSE);
    });
    ui.add_space(theme::SPACE_2);
    rows_block(ui, "analyze-sense", sense);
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

/// What the person asked of the comparing row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Keep,
    Drop,
}

/// An operation's name as the tab writes it.
fn op_name(scene: &Scene, op: usize) -> String {
    scene
        .ops
        .get(op)
        .map_or_else(String::new, |o| format!("{}. {}", op + 1, o.name))
}

/// The row that keeps a reading to compare with or drops it, and with two
/// operations read and nothing kept, switches them between added up and side
/// by side.
fn comparing(
    ui: &mut egui::Ui,
    state: &mut SetupState,
    kept: Option<&Kept>,
    count: usize,
) -> Option<Asked> {
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_2, theme::SPACE_2);
        match kept {
            Some(k) => {
                ui.label(widgets::hint_text(format!(
                    "Against {}, kept {} ago.",
                    k.label,
                    widgets::elapsed(k.at)
                )))
                .help(&app::AN_KEEP);
                if widgets::button(ui, Variant::Ghost, Size::Sm, None, "drop")
                    .on_hover_text("forget the reading kept")
                    .clicked()
                {
                    asked = Some(Asked::Drop);
                }
            }
            None => {
                if widgets::button(ui, Variant::Secondary, Size::Sm, None, "keep to compare")
                    .on_hover_text("hold this reading, to set what is read later against it")
                    .help(&app::AN_KEEP)
                    .clicked()
                {
                    asked = Some(Asked::Keep);
                }
                if state.view.picked.ops(count).len() == 2 {
                    let mut side = state.view.picked.side_by_side;
                    widgets::segmented(
                        ui,
                        &mut side,
                        &[(false, "added up"), (true, "side by side")],
                    )
                    .help(&app::AN_SIDE_BY_SIDE);
                    state.view.picked.side_by_side = side;
                }
            }
        }
    });
    asked
}

/// The figures of two readings, a column each and the difference between:
/// the second less the first, and where a figure is a quantity, that as a
/// share of the first, `table` their text. No colour says better or worse.
fn compared(ui: &mut egui::Ui, table: &[TableRow], names: (&str, &str)) {
    let quiet = |t: &str| {
        egui::RichText::new(t)
            .size(theme::TEXT_XS)
            .color(theme::egui_color(theme::text_3()))
    };
    let value =
        |t: &str| widgets::mono(t, theme::TEXT_XS).color(theme::egui_color(theme::text_1()));
    let blank = || widgets::mono("—", theme::TEXT_XS).color(theme::egui_color(theme::text_4()));
    for (section, id, title) in [
        (compare::Section::Figures, "analyze-compare", None),
        (
            compare::Section::Sense,
            "analyze-compare-sense",
            Some("Does the path make sense"),
        ),
    ] {
        if let Some(title) = title {
            ui.add_space(theme::SPACE_4);
            ui.label(widgets::section_label(title)).help(&app::SENSE);
            ui.add_space(theme::SPACE_2);
        }
        egui::Grid::new(id)
            .num_columns(4)
            .spacing(egui::vec2(theme::SPACE_3, theme::SPACE_1))
            .striped(true)
            .show(ui, |ui| {
                ui.label("");
                ui.label(quiet(names.0));
                ui.label(quiet(names.1));
                ui.label(quiet("difference")).help(&app::AN_DIFFERENCE);
                ui.end_row();
                for r in table.iter().filter(|r| r.section == section) {
                    ui.label(quiet(r.label));
                    for v in [&r.first, &r.second] {
                        match v {
                            Some(v) => ui.label(value(v)),
                            None => ui.label(blank()),
                        };
                    }
                    match &r.difference {
                        Some((d, Some(s))) => ui.label(value(&format!("{d}{s}"))),
                        Some((d, None)) => ui.label(value(d)),
                        None => ui.label(blank()),
                    };
                    ui.end_row();
                }
            });
    }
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

/// One graph's choices.
struct Graph {
    title: &'static str,
    topic: &'static Topic,
    /// Drawn as bars from least to most in each column.
    bars: Trace,
    /// Drawn as a dashed line at each column's most.
    line: Option<Trace>,
    /// What its solid and dashed lines are, where it has two.
    legend: Option<&'static str>,
    /// Its scale starts at nothing, rather than at its least.
    from_zero: bool,
    /// Its scale reaches at least this, shown.
    at_least: f64,
}

/// A round number no smaller than `v`: 1, 2, 2.5 or 5 of a power of ten.
pub(super) fn nice(v: f64) -> f64 {
    if !(v.is_finite() && v > 0.0) {
        return 1.0;
    }
    let e = 10f64.powf(v.log10().floor());
    let f = v / e;
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .find(|s| *s >= f - 1e-9)
        .unwrap_or(10.0);
    step * e
}

/// A scale's figure, to as many places as it needs.
fn tick(v: f64) -> String {
    let a = v.abs();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let places = if a == 0.0 {
        0
    } else {
        (2.0 - a.log10().floor()).clamp(0.0, 4.0) as usize
    };
    format!("{v:.places$}")
}

/// The graphs, one under the other on the axis, with the operations named
/// where each starts, the playhead through them all and the time under them.
/// Returns the program's time clicked or dragged to.
fn graphs(ui: &mut egui::Ui, f: &Frame<'_>, cols: &Columns) -> Option<f64> {
    if f.length <= 0.0 {
        ui.label(widgets::hint_text("Nothing to read: no moves."));
        return None;
    }
    names_lane(ui, f);
    if let Some(o) = &f.other {
        legend(ui, o, f.share);
    }
    let mut list = vec![
        Graph {
            title: "chip per tooth",
            topic: &app::GRAPH_CHIP,
            bars: Trace::Chip,
            line: None,
            legend: None,
            from_zero: true,
            at_least: f.summary.chips.as_ref().map_or(0.0, |c| {
                c.windows
                    .iter()
                    .map(|(w, _)| f.m.show(w.most))
                    .fold(0.0, f64::max)
            }),
        },
        Graph {
            title: "speed",
            topic: &app::GRAPH_SPEED,
            bars: Trace::Reached,
            line: Some(Trace::Asked),
            legend: Some("solid reached, dashed asked"),
            from_zero: true,
            at_least: 0.0,
        },
        Graph {
            title: "depth of cut",
            topic: &app::GRAPH_DEPTH,
            bars: Trace::Depth,
            line: None,
            legend: None,
            from_zero: true,
            at_least: 0.0,
        },
        Graph {
            title: "width of cut",
            topic: &app::GRAPH_WIDTH,
            bars: Trace::Width,
            line: None,
            legend: None,
            from_zero: true,
            at_least: 100.0,
        },
        Graph {
            title: "removal",
            topic: &app::GRAPH_REMOVAL,
            bars: Trace::Removal,
            line: None,
            legend: None,
            from_zero: true,
            at_least: 0.0,
        },
        Graph {
            title: "height",
            topic: &app::GRAPH_HEIGHT,
            bars: Trace::Height,
            line: None,
            legend: None,
            from_zero: false,
            at_least: f64::NEG_INFINITY,
        },
    ];
    // In a metal only, under the chip's, so a job in wood shows what it
    // always has.
    if f.summary.metal {
        list.insert(
            1,
            Graph {
                title: "power",
                topic: &app::GRAPH_POWER,
                bars: Trace::Power,
                line: None,
                legend: Some("dashed: what the spindle has"),
                from_zero: true,
                // So what the spindle has is on the scale.
                at_least: f
                    .axis
                    .sections
                    .iter()
                    .filter_map(|s| f.power(s.op)?.spindle_power())
                    .fold(0.0, f64::max),
            },
        );
    }
    let mut go = None;
    for g in &list {
        if let Some(t) = graph(ui, f, cols, g) {
            go = Some(t);
        }
    }
    time_axis(ui, f);
    ui.label(widgets::hint_text(
        "Click or drag on a graph to move the playhead there.",
    ));
    go
}

/// The plot's rect on a row as wide as the panel, its scale in the gutter.
fn plot_rect(ui: &mut egui::Ui, height: f32, sense: egui::Sense) -> (egui::Rect, egui::Response) {
    let width = ui.available_width().max(GUTTER + LEAST_PLOT);
    let (row, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let plot = egui::Rect::from_min_max(egui::pos2(row.left() + GUTTER, row.top()), row.max);
    (plot, response)
}

/// The x of time `a` on the axis, in `plot`.
fn x_of(f: &Frame<'_>, plot: egui::Rect, a: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let share = (a / f.length).clamp(0.0, 1.0) as f32;
    plot.left() + plot.width() * share
}

/// The operations named over the graphs, each where it starts.
fn names_lane(ui: &mut egui::Ui, f: &Frame<'_>) {
    let (plot, _) = plot_rect(ui, 16.0, egui::Sense::hover());
    let painter = ui.painter_at(plot.expand2(egui::vec2(0.0, 1.0)));
    // Two operations side by side, each over the whole axis: both named,
    // now's on the left as it is drawn solid, the other's on the right in
    // its colour.
    if let Some(o) = f.other.as_ref().filter(|_| f.share) {
        let half = plot.width() / 2.0 - 6.0;
        for (text, color, at, align) in [
            (
                o.now,
                theme::text_2(),
                plot.left() + 3.0,
                egui::Align2::LEFT_CENTER,
            ),
            (
                o.label,
                other_color(),
                plot.right() - 3.0,
                egui::Align2::RIGHT_CENTER,
            ),
        ] {
            let galley = egui::WidgetText::from(
                egui::RichText::new(text)
                    .size(theme::TEXT_XS)
                    .color(theme::egui_color(color)),
            )
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                half,
                egui::TextStyle::Body,
            );
            let rect = align.anchor_size(egui::pos2(at, plot.center().y), galley.size());
            painter.galley(rect.min, galley, theme::egui_color(color));
        }
        return;
    }
    let sections = &f.axis.sections;
    for (k, s) in sections.iter().enumerate() {
        let a = x_of(f, plot, s.at);
        let b = sections
            .get(k + 1)
            .map_or(plot.right(), |n| x_of(f, plot, n.at));
        let Some(op) = f.op(s.op) else { continue };
        let text = egui::RichText::new(format!("{}. {}", s.op + 1, op.name))
            .size(theme::TEXT_XS)
            .color(theme::egui_color(theme::text_2()));
        let galley = egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (b - a - 6.0).max(12.0),
            egui::TextStyle::Body,
        );
        painter.line_segment(
            [egui::pos2(a, plot.top()), egui::pos2(a, plot.bottom())],
            egui::Stroke::new(1.0, theme::egui_color(theme::text_3())),
        );
        if b - a > 18.0 {
            painter.galley(
                egui::pos2(a + 3.0, plot.center().y - galley.size().y / 2.0),
                galley,
                theme::egui_color(theme::text_2()),
            );
        }
    }
}

/// The colour a column's bar is drawn in, from the stage-1 classes where its
/// measure has them.
fn bar_color(f: &Frame<'_>, g: &Graph, c: &Column, hi: f32) -> [u8; 3] {
    // The text's colour, softened, so a graph full of bars does not shout.
    let neutral = theme::mix(theme::surface_2(), theme::text_2(), 0.6);
    match g.bars {
        Trace::Chip => {
            let Some(w) = f.window(c.op) else {
                return neutral;
            };
            let depth = c.of(Trace::Depth).map_or(0.0, |(_, d)| f64::from(d));
            let h = f64::from(hi);
            let shade = match w.state(h, depth, chip_known(h)) {
                State::Below => 2,
                State::Inside => 3,
                State::Above => 4,
            };
            ColorBy::Chip.shade_srgb(shade)
        }
        Trace::Depth => {
            let diameter = f.op(c.op).map_or(0.0, |o| o.diameter);
            if diameter <= 0.0 {
                return neutral;
            }
            let past = DEPTHS
                .iter()
                .filter(|d| deeper_than(f64::from(hi), **d * diameter))
                .count();
            ColorBy::Depth.shade_srgb(2 + u8::try_from(past).unwrap_or(3))
        }
        Trace::Reached => {
            let asked = c.of(Trace::Asked).map_or(0.0, |(_, a)| f64::from(a));
            if asked <= 0.0 {
                return neutral;
            }
            // By the fastest in the column: where it never gets to the
            // feed. Its least is a corner's in nearly every column.
            let share = f64::from(hi) / asked;
            let shade = if share >= crate::view::shading::AT_FEED {
                2
            } else if share >= crate::view::shading::UNDER {
                3
            } else {
                4
            };
            ColorBy::Speed.shade_srgb(shade)
        }
        // Past what the spindle has, in the colour of a chip too thick.
        Trace::Power => match f.power(c.op).and_then(OpPower::spindle_power) {
            Some(kw) if f64::from(hi) > kw => ColorBy::Chip.shade_srgb(4),
            _ => neutral,
        },
        _ => neutral,
    }
}

/// One graph: its title and unit, its scale, a bar from least to most in
/// each column, the playhead, and what it reads under the pointer. Returns
/// the program's time clicked or dragged to.
fn graph(ui: &mut egui::Ui, f: &Frame<'_>, cols: &Columns, g: &Graph) -> Option<f64> {
    let unit = f.unit(g.bars);
    ui.add_space(theme::SPACE_2);
    ui.horizontal(|ui| {
        ui.add_space(GUTTER);
        ui.label(
            egui::RichText::new(format!("{}, {unit}", g.title))
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_2())),
        )
        .help(g.topic);
        if let Some(legend) = g.legend {
            ui.label(
                egui::RichText::new(legend)
                    .size(theme::TEXT_XS)
                    .color(theme::egui_color(theme::text_3())),
            );
        }
    });
    let (plot, response) = plot_rect(ui, PLOT, egui::Sense::click_and_drag());
    // Where it was drawn, for the pictures to point at.
    #[cfg(all(test, feature = "ui-snapshots"))]
    ui.data_mut(|d| d.insert_temp(egui::Id::new("analyze-plot").with(g.title), plot));
    let painter = ui.painter_at(plot.expand2(egui::vec2(GUTTER, 2.0)));
    painter.rect_filled(
        plot,
        theme::RADIUS_SM,
        theme::egui_color(theme::surface_2()),
    );

    // The scale.
    let most = [Some(g.bars), g.line]
        .into_iter()
        .flatten()
        .filter_map(|t| cols.most(t).map(|v| f.shown(t, f64::from(v))))
        .fold(g.at_least, f64::max);
    // What it is set against on the same scale.
    let theirs = |pick: fn(f32, f32) -> f32| {
        f.other.as_ref().and_then(|o| {
            o.columns
                .columns
                .iter()
                .filter_map(|c| c.mean(g.bars))
                .reduce(pick)
                .map(|v| f.shown(g.bars, f64::from(v)))
        })
    };
    let most = theirs(f32::max).map_or(most, |v| most.max(v));
    let least = cols
        .least(g.bars)
        .map(|v| f.shown(g.bars, f64::from(v)))
        .unwrap_or(0.0);
    let least = theirs(f32::min).map_or(least, |v| least.min(v));
    let (lo, hi) = if g.from_zero {
        (0.0, nice(most))
    } else if most - least > 1e-9 {
        (least, most)
    } else {
        (least - 1.0, least + 1.0)
    };
    #[allow(clippy::cast_possible_truncation)]
    let y_of = |v: f64| {
        let share = ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
        plot.bottom() - plot.height() * share
    };
    let quiet = theme::egui_color(theme::text_3());
    let scale = |v: f64, y: f32, align: egui::Align2| {
        painter.text(
            egui::pos2(plot.left() - theme::SPACE_2, y),
            align,
            tick(v),
            egui::FontId::monospace(theme::TEXT_XS - 1.0),
            quiet,
        );
    };
    scale(hi, plot.top(), egui::Align2::RIGHT_TOP);
    scale(lo, plot.bottom(), egui::Align2::RIGHT_BOTTOM);

    let empty = cols.most(g.bars).is_none();
    // Lines each operation's bit draws: the chip's window, half the bit.
    for (k, s) in f.axis.sections.iter().enumerate() {
        let a = x_of(f, plot, s.at);
        let b = f
            .axis
            .sections
            .get(k + 1)
            .map_or(plot.right(), |n| x_of(f, plot, n.at));
        if k > 0 {
            painter.line_segment(
                [egui::pos2(a, plot.top()), egui::pos2(a, plot.bottom())],
                egui::Stroke::new(1.0, theme::egui_color(theme::text_4())),
            );
        }
        match g.bars {
            Trace::Chip => {
                if let Some(w) = f.window(s.op) {
                    let band = egui::Rect::from_x_y_ranges(
                        a..=b,
                        y_of(f.m.show(w.most))..=y_of(f.m.show(w.least)),
                    );
                    let green = ColorBy::Chip.shade_srgb(3);
                    painter.rect_filled(
                        band,
                        0.0,
                        theme::egui_color(theme::mix(theme::surface_2(), green, 0.22)),
                    );
                    if b - a > 60.0 {
                        painter.text(
                            egui::pos2(b - 3.0, band.top() + 1.0),
                            egui::Align2::RIGHT_TOP,
                            "window",
                            egui::FontId::proportional(theme::TEXT_XS - 1.0),
                            theme::egui_color(theme::text_2()),
                        );
                    }
                }
            }
            Trace::Power => {
                if let Some(kw) = f.power(s.op).and_then(OpPower::spindle_power) {
                    let y = y_of(kw);
                    painter.extend(egui::Shape::dashed_line(
                        &[egui::pos2(a, y), egui::pos2(b, y)],
                        egui::Stroke::new(1.0, theme::egui_color(theme::text_2())),
                        4.0,
                        3.0,
                    ));
                    if b - a > 60.0 {
                        painter.text(
                            egui::pos2(b - 3.0, y + 1.0),
                            egui::Align2::RIGHT_TOP,
                            "spindle",
                            egui::FontId::proportional(theme::TEXT_XS - 1.0),
                            theme::egui_color(theme::text_2()),
                        );
                    }
                }
            }
            Trace::Depth => {
                if let Some(op) = f.op(s.op).filter(|o| o.diameter > 0.0) {
                    let y = y_of(f.m.show(op.diameter / 2.0));
                    if y > plot.top() {
                        painter.extend(egui::Shape::dashed_line(
                            &[egui::pos2(a, y), egui::pos2(b, y)],
                            egui::Stroke::new(1.0, theme::egui_color(theme::text_3())),
                            4.0,
                            3.0,
                        ));
                        if b - a > 60.0 {
                            painter.text(
                                egui::pos2(b - 3.0, y - 1.0),
                                egui::Align2::RIGHT_BOTTOM,
                                "half the bit",
                                egui::FontId::proportional(theme::TEXT_XS - 1.0),
                                theme::egui_color(theme::text_2()),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // Each column's least to most, faint, so a one-move peak shows; and its
    // mean over the time in it, at full strength, so the level reads.
    let step = plot.width() / f32_of(f.total.max(1));
    let surface = theme::surface_2();
    for (i, c) in cols.columns.iter().enumerate() {
        let Some((a, b)) = c.of(g.bars) else { continue };
        let x = plot.left() + step * f32_of(i);
        let (top, bottom) = (
            y_of(f.shown(g.bars, f64::from(b))),
            y_of(f.shown(g.bars, f64::from(a))),
        );
        // A pixel tall at least, so a level stretch shows.
        let bottom = bottom.max(top + 1.0);
        let color = bar_color(f, g, c, b);
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + step.max(1.0), bottom)),
            0.0,
            theme::egui_color(theme::mix(surface, color, 0.35)),
        );
    }
    let mut last: Option<egui::Pos2> = None;
    for (i, c) in cols.columns.iter().enumerate() {
        let Some(mean) = c.mean(g.bars) else {
            last = None;
            continue;
        };
        let x = plot.left() + step * (f32_of(i) + 0.5);
        let p = egui::pos2(x, y_of(f.shown(g.bars, f64::from(mean))));
        let color = theme::egui_color(bar_color(f, g, c, mean));
        let from = last.unwrap_or(egui::pos2(p.x - step / 2.0, p.y));
        painter.line_segment([from, p], egui::Stroke::new(1.5, color));
        last = Some(p);
    }
    // What it is set against: its mean only, dotted, in a colour of its
    // own.
    if let Some(o) = &f.other {
        let color = theme::egui_color(other_color());
        let mut last: Option<egui::Pos2> = None;
        for (i, c) in o.columns.columns.iter().enumerate() {
            let Some(mean) = c.mean(g.bars) else {
                last = None;
                continue;
            };
            let x = plot.left() + step * (f32_of(i) + 0.5);
            let p = egui::pos2(x, y_of(f.shown(g.bars, f64::from(mean))));
            // Two pixels on, two off, by where it lies.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let on = (((x - plot.left()) / 2.0) as usize).is_multiple_of(2);
            if let Some(from) = last.filter(|_| on) {
                painter.line_segment([from, p], egui::Stroke::new(2.0, color));
            }
            last = Some(p);
        }
    }
    // The feed asked, dashed, at each column's most: a line of its own in
    // the strongest text, over the speed reached where the two are the same,
    // and a pixel above it so it is not hidden there.
    if let Some(line) = g.line {
        let stroke = egui::Stroke::new(1.5, theme::egui_color(theme::text_1()));
        for (i, c) in cols.columns.iter().enumerate() {
            let Some((_, b)) = c.of(line) else { continue };
            let x = plot.left() + step * f32_of(i);
            // Three pixels on, three off, by where the column lies.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let on = (((x - plot.left()) / 3.0) as usize).is_multiple_of(2);
            if !on {
                continue;
            }
            let y = y_of(f.shown(line, f64::from(b))) - 1.5;
            painter.line_segment([egui::pos2(x, y), egui::pos2(x + step.max(1.0), y)], stroke);
        }
    }
    playhead(&painter, f, plot);
    // Where a stretch has nothing to show, why, written in it.
    for (k, s) in f.axis.sections.iter().enumerate() {
        let why = match g.bars {
            Trace::Chip if f.window(s.op).is_none() => f
                .summary
                .no_chips
                .iter()
                .find(|(op, _)| *op == s.op)
                .map(|(_, why)| format!("no chips: {why}")),
            Trace::Power if f.power(s.op).is_none() => f
                .summary
                .no_power
                .iter()
                .find(|(op, _)| *op == s.op)
                .map(|(_, why)| format!("no power: {why}")),
            _ if empty && k == 0 => Some(if g.bars == Trace::Reached {
                "no machine says how it moves: only the feeds asked".into()
            } else {
                "not read on this run".into()
            }),
            _ => None,
        };
        let Some(why) = why else { continue };
        let a = x_of(f, plot, s.at);
        let b = if empty && !matches!(g.bars, Trace::Chip | Trace::Power) {
            plot.right()
        } else {
            f.axis
                .sections
                .get(k + 1)
                .map_or(plot.right(), |n| x_of(f, plot, n.at))
        };
        let galley = egui::WidgetText::from(
            egui::RichText::new(why)
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_2())),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            (b - a - 8.0).max(24.0),
            egui::TextStyle::Body,
        );
        let at = egui::pos2(
            a + ((b - a) - galley.size().x) / 2.0,
            plot.center().y - galley.size().y / 2.0,
        );
        // On a ground of its own, over the playhead, so nothing runs
        // through it.
        painter.rect_filled(
            egui::Rect::from_min_size(at, galley.size()).expand(3.0),
            theme::RADIUS_SM,
            theme::egui_color(theme::surface_2()),
        );
        painter.galley(at, galley, theme::egui_color(theme::text_2()));
    }

    // Under the pointer: the time, and what the column reads.
    let mut go = None;
    if let Some(pos) = response.hover_pos().filter(|p| plot.contains(*p)) {
        painter.line_segment(
            [
                egui::pos2(pos.x, plot.top()),
                egui::pos2(pos.x, plot.bottom()),
            ],
            egui::Stroke::new(1.0, theme::egui_color(theme::text_3())),
        );
        let text = reading(f, cols, g, plot, pos.x);
        response.clone().on_hover_text_at_pointer(text);
    }
    if (response.is_pointer_button_down_on() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        go = Some(f.axis.in_program(axis_at(f, plot, pos.x)));
    }
    go
}

/// The time on the axis at `x` in `plot`.
fn axis_at(f: &Frame<'_>, plot: egui::Rect, x: f32) -> f64 {
    f64::from(((x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0)) * f.length
}

/// What a graph reads at `x`: the time and the operation there, and the
/// least to the most of its measure in that column.
fn reading(f: &Frame<'_>, cols: &Columns, g: &Graph, plot: egui::Rect, x: f32) -> String {
    let a = axis_at(f, plot, x);
    let t = f.axis.in_program(a);
    let op = f
        .axis
        .section_at(a)
        .and_then(|s| f.op(s.op))
        .map_or("", |o| o.name.as_str());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = (((x - plot.left()) / plot.width().max(1.0)) * f32_of(f.total))
        .floor()
        .max(0.0) as usize;
    let column = cols.columns.get(i);
    let figure = |trace: Trace| {
        let c = column?;
        let (lo, hi) = c.of(trace)?;
        let mean = f.shown(trace, f64::from(c.mean(trace)?));
        let (lo, hi) = (f.shown(trace, f64::from(lo)), f.shown(trace, f64::from(hi)));
        Some(if (hi - lo).abs() < 1e-9 * hi.abs().max(1.0) {
            format!("{} {}", tick(hi), f.unit(trace))
        } else {
            format!(
                "{} {} on average, {} to {}",
                tick(mean),
                f.unit(trace),
                tick(lo),
                tick(hi)
            )
        })
    };
    let value = match (figure(g.bars), g.line.and_then(figure)) {
        (Some(v), Some(asked)) => format!("{v} reached, {asked} asked"),
        (Some(v), None) => v,
        (None, Some(asked)) => format!("{asked} asked"),
        (None, None) if column.is_none() => "past its end".into(),
        (None, None) if g.bars == Trace::Reached => "rapid".into(),
        (None, None) => "in air".into(),
    };
    let Some(o) = &f.other else {
        return format!("{}  {op}\n{}: {value}", clock(t), g.title);
    };
    // Set against another, each on its own time from its own start: both
    // read there.
    let theirs = match o.columns.columns.get(i) {
        None => "past its end".to_string(),
        Some(c) => c.mean(g.bars).map_or_else(
            || "in air".to_string(),
            |v| {
                format!(
                    "{} {} on average",
                    tick(f.shown(g.bars, f64::from(v))),
                    f.unit(g.bars)
                )
            },
        ),
    };
    if f.share {
        // Each over its own whole length: the same share of each one's time.
        let share = a / f.length.max(1e-9);
        return format!(
            "{:.0}% through each\n{} {} ({}): {value}\n{} ({}): {theirs}",
            100.0 * share,
            g.title,
            o.now,
            clock(a),
            o.label,
            clock(share * o.length)
        );
    }
    format!(
        "{} from the start\n{} {}: {value}\n{}: {theirs}",
        clock(a),
        g.title,
        o.now,
        o.label
    )
}

/// The colour a reading set against the one now is drawn in: a violet no
/// class of the stage-1 colours uses, deepened on a light palette so it
/// reads on either; told apart by its dots as well as its colour.
fn other_color() -> [u8; 3] {
    let violet = [0xB0, 0x7C, 0xFF];
    if theme::palette().dark {
        violet
    } else {
        theme::mix(violet, [0; 3], 0.4)
    }
}

/// What the two lines on each graph are: the reading now, solid over its
/// faint range, and what it is set against, dotted.
fn legend(ui: &mut egui::Ui, o: &Other<'_>, share: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(GUTTER);
        ui.label(
            egui::RichText::new(format!("solid: {}", o.now))
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_2())),
        );
        ui.label(
            egui::RichText::new(format!("dotted: {}", o.label))
                .size(theme::TEXT_XS)
                .color(theme::egui_color(other_color())),
        );
        if share {
            ui.label(
                egui::RichText::new("each over its own whole time")
                    .size(theme::TEXT_XS)
                    .color(theme::egui_color(theme::text_3())),
            );
        }
    });
}

/// The playhead, a line through the plot, where it is in an operation read:
/// the accent's, edged each side in the page's own colour so it stands out
/// whatever it crosses, on a dark palette or a light, with a notch at the
/// top as the timeline's.
fn playhead(painter: &egui::Painter, f: &Frame<'_>, plot: egui::Rect) {
    // One of two operations side by side: on whichever it is in, along its
    // own whole length.
    let at = f.playhead.map(|a| x_of(f, plot, a)).or_else(|| {
        let o = f.other.as_ref()?;
        let a = o.playhead?;
        #[allow(clippy::cast_possible_truncation)]
        let share = (a / o.length.max(1e-9)).clamp(0.0, 1.0) as f32;
        Some(plot.left() + plot.width() * share)
    });
    if let Some(x) = at {
        let line = [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())];
        painter.line_segment(
            line,
            egui::Stroke::new(5.0, theme::egui_color(theme::palette().bg)),
        );
        let accent = theme::egui_color(theme::accent());
        painter.line_segment(line, egui::Stroke::new(2.0, accent));
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(x - 4.0, plot.top()),
                egui::pos2(x + 4.0, plot.top()),
                egui::pos2(x, plot.top() + 5.0),
            ],
            accent,
            egui::Stroke::NONE,
        ));
    }
}

/// A count as a float, for drawing.
fn f32_of(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let f = n as f32;
    f
}

/// The time under the graphs, at round steps.
fn time_axis(ui: &mut egui::Ui, f: &Frame<'_>) {
    let (plot, _) = plot_rect(ui, 18.0, egui::Sense::hover());
    let painter = ui.painter_at(plot.expand2(egui::vec2(GUTTER, 0.0)));
    const STEPS: [f64; 16] = [
        1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0,
        10800.0, 21600.0,
    ];
    let quiet = theme::egui_color(theme::text_3());
    // Two operations side by side: each over its own whole length, the axis
    // a share of each one's time.
    if f.share {
        painter.text(
            egui::pos2(plot.left() - theme::SPACE_2, plot.top()),
            egui::Align2::RIGHT_TOP,
            "share",
            egui::FontId::proportional(theme::TEXT_XS),
            quiet,
        );
        for k in 0..=4u8 {
            let share = f32::from(k) / 4.0;
            let x = plot.left() + plot.width() * share;
            painter.line_segment(
                [egui::pos2(x, plot.top()), egui::pos2(x, plot.top() + 3.0)],
                egui::Stroke::new(1.0, quiet),
            );
            let align = match k {
                0 => egui::Align2::LEFT_TOP,
                4 => egui::Align2::RIGHT_TOP,
                _ => egui::Align2::CENTER_TOP,
            };
            painter.text(
                egui::pos2(x, plot.top() + 4.0),
                align,
                format!("{}%", 25 * u32::from(k)),
                egui::FontId::monospace(theme::TEXT_XS - 1.0),
                quiet,
            );
        }
        return;
    }
    let room = 64.0;
    let step = STEPS
        .into_iter()
        .find(|s| f64::from(plot.width()) * s / f.length >= room)
        .unwrap_or(f.length);
    painter.text(
        egui::pos2(plot.left() - theme::SPACE_2, plot.top()),
        egui::Align2::RIGHT_TOP,
        "time",
        egui::FontId::proportional(theme::TEXT_XS),
        quiet,
    );
    let mut t = 0.0;
    while t <= f.length + 1e-9 {
        let x = x_of(f, plot, t);
        painter.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.top() + 3.0)],
            egui::Stroke::new(1.0, quiet),
        );
        let align = if t == 0.0 {
            egui::Align2::LEFT_TOP
        } else if x + 20.0 > plot.right() {
            egui::Align2::RIGHT_TOP
        } else {
            egui::Align2::CENTER_TOP
        };
        painter.text(
            egui::pos2(x, plot.top() + 4.0),
            align,
            clock(t),
            egui::FontId::monospace(theme::TEXT_XS - 1.0),
            quiet,
        );
        t += step;
    }
}

/// The time cutting by chip thickness, as bars, with the windows marked.
fn chip_bars(ui: &mut egui::Ui, f: &Frame<'_>) {
    ui.horizontal(|ui| {
        ui.add_space(GUTTER);
        ui.label(
            egui::RichText::new(format!("% of the time cutting, by chip in {}", f.m.unit()))
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_2())),
        )
        .help(&app::CHIP_BARS);
    });
    let Some(c) = f.summary.chips.as_ref().filter(|c| c.seconds.total() > 0.0) else {
        let why = f
            .summary
            .no_chips
            .first()
            .map_or("no chips: never in material", |(_, w)| w.as_str());
        ui.label(widgets::hint_text(format!("No chips: {why}.")));
        return;
    };
    let (plot, response) = plot_rect(ui, PLOT, egui::Sense::hover());
    let painter = ui.painter_at(plot.expand2(egui::vec2(GUTTER, 16.0)));
    painter.rect_filled(
        plot,
        theme::RADIUS_SM,
        theme::egui_color(theme::surface_2()),
    );
    // What it is set against, on the same bars.
    let theirs = f
        .other
        .as_ref()
        .and_then(|o| o.summary.chips.as_ref())
        .filter(|t| t.seconds.total() > 0.0);
    let reach = theirs.map_or(reach(c), |t| reach(c).max(reach(t)));
    let bars = gather(c, reach, count(plot.width()));
    let other = theirs.map(|t| gather(t, reach, bars.shares.len()));
    let Some(top) = bars
        .shares
        .iter()
        .chain(other.iter().flat_map(|o| o.shares.iter()))
        .copied()
        .reduce(f64::max)
    else {
        return;
    };
    let hi = nice(100.0 * top);
    let quiet = theme::egui_color(theme::text_3());
    for (v, y, align) in [
        (hi, plot.top(), egui::Align2::RIGHT_TOP),
        (0.0, plot.bottom(), egui::Align2::RIGHT_BOTTOM),
    ] {
        painter.text(
            egui::pos2(plot.left() - theme::SPACE_2, y),
            align,
            tick(v),
            egui::FontId::monospace(theme::TEXT_XS - 1.0),
            quiet,
        );
    }
    #[allow(clippy::cast_possible_truncation)]
    let x_of = |mm: f64| plot.left() + plot.width() * (mm / bars.reach).clamp(0.0, 1.0) as f32;
    for (w, _) in &c.windows {
        let band = egui::Rect::from_x_y_ranges(x_of(w.least)..=x_of(w.most), plot.y_range());
        let green = ColorBy::Chip.shade_srgb(3);
        painter.rect_filled(
            band,
            0.0,
            theme::egui_color(theme::mix(theme::surface_2(), green, 0.22)),
        );
        painter.text(
            egui::pos2(band.center().x, plot.top() + 1.0),
            egui::Align2::CENTER_TOP,
            "window",
            egui::FontId::proportional(theme::TEXT_XS - 1.0),
            theme::egui_color(theme::text_2()),
        );
    }
    let single = (c.windows.len() == 1)
        .then(|| c.windows.first().map(|(w, _)| *w))
        .flatten();
    let width = plot.width() / f32_of(bars.shares.len().max(1));
    for (i, share) in bars.shares.iter().enumerate() {
        if *share <= 0.0 {
            continue;
        }
        #[allow(clippy::cast_possible_truncation)]
        let h = plot.height() * (100.0 * share / hi).clamp(0.0, 1.0) as f32;
        let x = plot.left() + width * f32_of(i);
        let middle = bars.step * (f64::from(f32_of(i)) + 0.5);
        let shade = single.map_or(3, |w| match w.state(middle, 0.0, 0.0) {
            State::Below => 2,
            State::Inside => 3,
            State::Above => 4,
        });
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x + 0.5, plot.bottom() - h.max(1.0)),
                egui::pos2(x + width - 0.5, plot.bottom()),
            ),
            0.0,
            theme::egui_color(ColorBy::Chip.shade_srgb(shade)),
        );
    }
    // What it is set against: each bar an outline, in its colour.
    if let Some(o) = &other {
        let stroke = egui::Stroke::new(1.5, theme::egui_color(other_color()));
        for (i, share) in o.shares.iter().enumerate() {
            if *share <= 0.0 {
                continue;
            }
            #[allow(clippy::cast_possible_truncation)]
            let h = plot.height() * (100.0 * share / hi).clamp(0.0, 1.0) as f32;
            let x = plot.left() + width * f32_of(i);
            painter.rect_stroke(
                egui::Rect::from_min_max(
                    egui::pos2(x + 1.0, plot.bottom() - h.max(1.0)),
                    egui::pos2(x + width - 1.0, plot.bottom()),
                ),
                0.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
    }
    // The thickness under them.
    for (mm, align) in [
        (0.0, egui::Align2::LEFT_TOP),
        (bars.reach / 2.0, egui::Align2::CENTER_TOP),
        (bars.reach, egui::Align2::RIGHT_TOP),
    ] {
        painter.text(
            egui::pos2(x_of(mm), plot.bottom() + 2.0),
            align,
            tick(f.m.show(mm)),
            egui::FontId::monospace(theme::TEXT_XS - 1.0),
            quiet,
        );
    }
    ui.add_space(16.0);
    if let Some(pos) = response.hover_pos().filter(|p| plot.contains(*p)) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = ((pos.x - plot.left()) / width).floor().max(0.0) as usize;
        if let Some(share) = bars.shares.get(i) {
            let a = bars.step * f64::from(f32_of(i));
            let total = c.seconds.total();
            let mut text = format!(
                "{} to {} {}: {:.0}% of the time cutting, {}",
                tick(f.m.show(a)),
                tick(f.m.show(a + bars.step)),
                f.m.unit(),
                100.0 * share,
                clock(share * total)
            );
            if let (Some(o), Some(theirs)) = (&f.other, other.as_ref()) {
                let s = theirs.shares.get(i).copied().unwrap_or(0.0);
                text = format!("{text} ({})\n{}: {:.0}%", o.now, o.label, 100.0 * s);
            }
            response.on_hover_text_at_pointer(text);
        }
    }
}

/// The time cutting by chip thickness, gathered into bars.
pub(super) struct Bars {
    /// Each bar's share of the time cutting, thinnest first.
    pub shares: Vec<f64>,
    /// How thick a chip each bar spans, in millimetres.
    pub step: f64,
    /// How thick a chip the last reaches, in millimetres.
    pub reach: f64,
}

/// `c`'s time cutting by thousandths gathered into bars across `width`
/// points: as far as the largest chip, or a little past the windows.
#[cfg(test)]
pub(super) fn bars(c: &ChipTotals, width: f32) -> Bars {
    gather(c, reach(c), count(width))
}

/// How thick a chip `c`'s bars reach, in millimetres: as far as its largest
/// chip, or a little past its windows.
fn reach(c: &ChipTotals) -> f64 {
    let largest = c.largest.map_or(0.0, |(v, _)| v);
    let windows = c.windows.iter().map(|(w, _)| w.most).fold(0.0, f64::max);
    nice(largest.max(windows * 1.2)).max(camcraft_core::load::THICKNESS_STEP)
}

/// How many bars fit across `width` points.
fn count(width: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fit = (width / LEAST_BAR).floor().max(1.0) as usize;
    BARS.min(fit).max(1)
}

/// `c`'s time cutting gathered into `count` bars as far as `reach`.
fn gather(c: &ChipTotals, reach: f64, count: usize) -> Bars {
    use camcraft_core::load::THICKNESS_STEP;
    #[allow(clippy::cast_precision_loss)]
    let step = reach / count as f64;
    let total = c.seconds.total();
    let mut shares = vec![0.0; count];
    for (k, seconds) in c.by_thickness.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let middle = (k as f64 + 0.5) * THICKNESS_STEP;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = ((middle / step).floor() as usize).min(count - 1);
        if let Some(s) = shares.get_mut(i)
            && total > 0.0
        {
            *s += seconds / total;
        }
    }
    Bars {
        shares,
        step,
        reach,
    }
}

/// The checks' findings for the operations read, each with a button that
/// takes the playhead to its move where it is at one. Returns the segment
/// asked for.
fn flags(ui: &mut egui::Ui, flags: &[Flag]) -> Option<usize> {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{} found", thousands(flags.len())))
                .size(theme::TEXT_XS)
                .color(theme::egui_color(theme::text_3())),
        )
        .help(&app::FLAGS);
    });
    if flags.is_empty() {
        ui.label(widgets::hint_text("The checks found nothing here."));
        return None;
    }
    let mut asked = None;
    for flag in flags {
        let message = format!("{}  {}: {}", flag.code, flag.group, flag.message);
        let mut show = |ui: &mut egui::Ui| {
            if let Some(segment) = flag.segment
                && widgets::button(ui, Variant::Ghost, Size::Sm, None, "show me")
                    .on_hover_text("take the playhead to its move")
                    .clicked()
            {
                asked = Some(segment);
            }
        };
        match flag.level {
            Level::Fail => {
                widgets::diagnostic(ui, widgets::Level::Err, &message, &mut show);
            }
            Level::Warn => {
                widgets::diagnostic(ui, widgets::Level::Warn, &message, &mut show);
            }
            // The system's diagnostics have no level for a note: said
            // quietly, as the checks window says it.
            Level::Note | Level::Pass => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        widgets::mono("note", theme::TEXT_XS)
                            .color(theme::egui_color(theme::text_3())),
                    );
                    ui.label(message.as_str());
                    show(ui);
                });
            }
        }
        ui.add_space(theme::SPACE_1);
    }
    asked
}
