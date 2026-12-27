//! The time cutting by chip thickness, as bars, with the windows marked.

use camcraft_job::chip_window::State;
use eframe::egui;

use super::graphs::{nice, other_color, plot_rect, tick};
use super::{Frame, GUTTER, PLOT, f32_of};
use crate::analyze::summary::ChipTotals;
use camcraft_view::scene::clock;
use camcraft_view::shading::ColorBy;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app;
use camcraft_ui::theme;
use camcraft_ui::widgets;

/// How many bars the time by chip thickness has at most, and how wide one is
/// at least.
const BARS: usize = 40;
const LEAST_BAR: f32 = 5.0;

/// The time cutting by chip thickness, as bars, with the windows marked.
pub(super) fn chip_bars(ui: &mut egui::Ui, f: &Frame<'_>) {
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
            .map_or("no chips, because it never cuts the stock", |(_, w)| {
                w.as_str()
            });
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
    window_bands(&painter, c, plot, &x_of);
    let width = plot.width() / f32_of(bars.shares.len().max(1));
    shares(&painter, c, &bars, plot, (width, hi));
    if let Some(o) = &other {
        their_shares(&painter, o, plot, (width, hi));
    }
    thickness(&painter, f, &bars, plot, &x_of);
    ui.add_space(16.0);
    hover(f, c, (&bars, other.as_ref()), (plot, width), response);
}

/// Each window, a band across the bars from its least to its most.
fn window_bands(
    painter: &egui::Painter,
    c: &ChipTotals,
    plot: egui::Rect,
    x_of: &impl Fn(f64) -> f32,
) {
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
}

/// Each bar, `width` points wide and as tall as its share against `hi` per
/// cent, in the colour of the window it falls in where there is one.
fn shares(
    painter: &egui::Painter,
    c: &ChipTotals,
    bars: &Bars,
    plot: egui::Rect,
    (width, hi): (f32, f64),
) {
    let single = (c.windows.len() == 1)
        .then(|| c.windows.first().map(|(w, _)| *w))
        .flatten();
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
}

/// What it is set against, `o`: each bar an outline, in its colour.
fn their_shares(painter: &egui::Painter, o: &Bars, plot: egui::Rect, (width, hi): (f32, f64)) {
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

/// The thickness under the bars.
fn thickness(
    painter: &egui::Painter,
    f: &Frame<'_>,
    bars: &Bars,
    plot: egui::Rect,
    x_of: &impl Fn(f64) -> f32,
) {
    let quiet = theme::egui_color(theme::text_3());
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
}

/// Under the pointer: the bar's thickness and its share of the time, and
/// what it is set against has there.
fn hover(
    f: &Frame<'_>,
    c: &ChipTotals,
    (bars, other): (&Bars, Option<&Bars>),
    (plot, width): (egui::Rect, f32),
    response: egui::Response,
) {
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
            if let (Some(o), Some(theirs)) = (&f.other, other) {
                let s = theirs.shares.get(i).copied().unwrap_or(0.0);
                text = format!("{text} ({})\n{}: {:.0}%", o.now, o.label, 100.0 * s);
            }
            response.on_hover_text_at_pointer(text);
        }
    }
}

/// The time cutting by chip thickness, gathered into bars.
pub(in crate::analyze) struct Bars {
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
pub(in crate::analyze) fn bars(c: &ChipTotals, width: f32) -> Bars {
    gather(c, reach(c), count(width))
}

/// How thick a chip `c`'s bars reach, in millimetres: as far as its largest
/// chip, or a little past its windows.
fn reach(c: &ChipTotals) -> f64 {
    let largest = c.largest.map_or(0.0, |(v, _)| v);
    let windows = c.windows.iter().map(|(w, _)| w.most).fold(0.0, f64::max);
    nice(largest.max(windows * 1.2)).max(camcraft_toolpath::load::THICKNESS_STEP)
}

/// How many bars fit across `width` points.
fn count(width: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fit = (width / LEAST_BAR).floor().max(1.0) as usize;
    BARS.min(fit).max(1)
}

/// `c`'s time cutting gathered into `count` bars as far as `reach`.
fn gather(c: &ChipTotals, reach: f64, count: usize) -> Bars {
    use camcraft_toolpath::load::THICKNESS_STEP;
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
