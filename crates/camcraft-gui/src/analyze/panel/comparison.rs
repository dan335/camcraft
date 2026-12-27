//! Setting one reading against another: the row that keeps a reading or
//! drops it, and puts two operations side by side or adds them up, and the
//! table of the two readings' figures.

use eframe::egui;

use super::TableRow;
use crate::analyze::compare::{self, Kept};
use crate::analyze::summary::Summary;
use crate::document::SetupState;
use camcraft_ui::field::choice;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant};
use camcraft_view::scene::Scene;

/// The figures of `first` and `second` as text, a row each that applies to
/// either: `narrow`, a difference's share goes under it.
pub(super) fn table(first: &Summary, second: &Summary, m: Measure, narrow: bool) -> Vec<TableRow> {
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

/// What the person asked of the comparing row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    Keep,
    Drop,
}

/// An operation's name as the tab writes it.
pub(super) fn op_name(scene: &Scene, op: usize) -> String {
    scene
        .ops
        .get(op)
        .map_or_else(String::new, |o| format!("{}. {}", op + 1, o.name))
}

/// The row that keeps a reading to compare with or drops it, and with two
/// operations read and nothing kept, switches them between added up and side
/// by side.
pub(super) fn comparing(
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
                    choice::segmented(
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
pub(super) fn compared(ui: &mut egui::Ui, table: &[TableRow], names: (&str, &str)) {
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
