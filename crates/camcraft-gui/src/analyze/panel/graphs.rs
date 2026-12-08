//! The graphs, one under the other on one time axis, with the operations
//! named where each starts, the playhead through them all and the time
//! under them.

use camcraft_core::load::{State, chip_known, deeper_than};
use eframe::egui;

use super::{Frame, GUTTER, LEAST_PLOT, Other, PLOT, f32_of};
use crate::analyze::series::{Column, Columns, Trace};
use crate::help::topics::app;
use crate::help::{Help, Topic};
use crate::ui::theme;
use crate::ui::widgets;
use crate::view::scene::{OpPower, clock};
use crate::view::shading::{ColorBy, DEPTHS};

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
pub(in crate::analyze) fn nice(v: f64) -> f64 {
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
pub(super) fn tick(v: f64) -> String {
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
pub(super) fn graphs(ui: &mut egui::Ui, f: &Frame<'_>, cols: &Columns) -> Option<f64> {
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
pub(super) fn plot_rect(
    ui: &mut egui::Ui,
    height: f32,
    sense: egui::Sense,
) -> (egui::Rect, egui::Response) {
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
    heading(ui, f, g);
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

    let (lo, hi) = scale(&painter, f, cols, g, plot);
    #[allow(clippy::cast_possible_truncation)]
    let y_of = |v: f64| {
        let share = ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
        plot.bottom() - plot.height() * share
    };
    bit_lines(&painter, f, g, plot, &y_of);
    let step = plot.width() / f32_of(f.total.max(1));
    columns(&painter, f, cols, g, (plot, step), &y_of);
    theirs(&painter, f, g, (plot, step), &y_of);
    asked(&painter, f, cols, g, (plot, step), &y_of);
    playhead(&painter, f, plot);
    nothing_to_show(ui, &painter, f, (cols, g), plot);
    pointer(&painter, f, cols, g, (plot, &response))
}

/// A graph's title and unit, and what its lines are, where it says.
fn heading(ui: &mut egui::Ui, f: &Frame<'_>, g: &Graph) {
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
}

/// A graph's scale, from its least to its most and what it is set against
/// on the same scale, its figures written in the gutter: its bottom and top.
fn scale(
    painter: &egui::Painter,
    f: &Frame<'_>,
    cols: &Columns,
    g: &Graph,
    plot: egui::Rect,
) -> (f64, f64) {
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
    (lo, hi)
}

/// The lines each operation's bit draws across its stretch: the chip's
/// window, what the spindle has, half the bit; and where each operation
/// after the first begins.
fn bit_lines(
    painter: &egui::Painter,
    f: &Frame<'_>,
    g: &Graph,
    plot: egui::Rect,
    y_of: &impl Fn(f64) -> f32,
) {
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
}

/// Each column's least to most, faint, so a one-move peak shows; and its
/// mean over the time in it, at full strength, so the level reads; the
/// columns `step` points wide.
fn columns(
    painter: &egui::Painter,
    f: &Frame<'_>,
    cols: &Columns,
    g: &Graph,
    (plot, step): (egui::Rect, f32),
    y_of: &impl Fn(f64) -> f32,
) {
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
}

/// What the reading is set against: its mean only, dotted, in a colour of
/// its own.
fn theirs(
    painter: &egui::Painter,
    f: &Frame<'_>,
    g: &Graph,
    (plot, step): (egui::Rect, f32),
    y_of: &impl Fn(f64) -> f32,
) {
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
}

/// The feed asked, dashed, at each column's most: a line of its own in the
/// strongest text, over the speed reached where the two are the same, and a
/// pixel above it so it is not hidden there.
fn asked(
    painter: &egui::Painter,
    f: &Frame<'_>,
    cols: &Columns,
    g: &Graph,
    (plot, step): (egui::Rect, f32),
    y_of: &impl Fn(f64) -> f32,
) {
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
}

/// Where a stretch of a graph has nothing to show, why, written in it.
fn nothing_to_show(
    ui: &egui::Ui,
    painter: &egui::Painter,
    f: &Frame<'_>,
    (cols, g): (&Columns, &Graph),
    plot: egui::Rect,
) {
    let empty = cols.most(g.bars).is_none();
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
}

/// Under the pointer: the time, and what the column reads. Returns the
/// program's time clicked or dragged to.
fn pointer(
    painter: &egui::Painter,
    f: &Frame<'_>,
    cols: &Columns,
    g: &Graph,
    (plot, response): (egui::Rect, &egui::Response),
) -> Option<f64> {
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
pub(super) fn other_color() -> [u8; 3] {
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
