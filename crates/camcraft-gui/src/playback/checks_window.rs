//! The checks window's body: what the checks found for a setup's run, the
//! failures first and then the warnings, each as its sentence with a button
//! that shows the place when it is at a move, and its code small at the end;
//! the notes and the passes folded away under one line. When nothing failed
//! and nothing warns, one line says so.

use camcraft_session::checks::{Finding, Group, Level};
use eframe::egui;

use super::{finding_segment, go_to_move};
use crate::document::SetupState;
use crate::ui::theme;
use crate::ui::widgets::{self, hint_text};

/// What the checks found for this setup's run, failures first; showing a finding
/// that is at a move goes there. Returns a point to bring the camera in on, and
/// how far round it to show.
pub fn checks(ui: &mut egui::Ui, state: &mut SetupState) -> Option<super::GoneTo> {
    let ran = state.ran.as_ref()?;
    let checks = &ran.ran.checks;
    let scene = &ran.scene;
    let failed = checks.failures().count();
    if failed > 0 {
        // On `--err-subtle`, edged in `--err`, as the system's danger is.
        let err = theme::egui_color(theme::err());
        egui::Frame::new()
            .fill(theme::err_subtle().color())
            .stroke(egui::Stroke::new(1.0, err))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .corner_radius(theme::RADIUS_SM)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(
                    err,
                    egui::RichText::new(if failed == 1 {
                        "1 problem found. Do not run this program.".to_string()
                    } else {
                        format!("{failed} problems found. Do not run this program.")
                    })
                    .strong(),
                );
            });
    }
    let all: Vec<(&Group, &Finding)> = checks
        .groups
        .iter()
        .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
        .collect();
    let of = |level: Level| -> Vec<(&Group, &Finding)> {
        all.iter()
            .copied()
            .filter(|(_, f)| f.level == level)
            .collect()
    };
    let (warnings, notes, passed) = (of(Level::Warn), of(Level::Note), of(Level::Pass));
    let warned = operation_warnings(&ran.ran);
    if failed == 0 && warnings.is_empty() && warned.is_empty() {
        ui.colored_label(widgets::Level::Ok.color(), "No problems found.");
    }
    let mut go = None;
    for (group, f) in of(Level::Fail).into_iter().chain(warnings) {
        let segment = finding_segment(scene, group.op, f);
        if finding(ui, Some(&group.title), f, segment.is_some()) {
            go = segment;
        }
    }
    // What an operation warned of as it was made: no check's, so no code.
    for said in &warned {
        widgets::diagnostic(ui, widgets::Level::Warn, said, |_| {});
    }
    egui::CollapsingHeader::new(folded(notes.len(), passed.len()))
        .id_salt("passed")
        .show(ui, |ui| {
            for (group, f) in notes {
                let segment = finding_segment(scene, group.op, f);
                if finding(ui, Some(&group.title), f, segment.is_some()) {
                    go = segment;
                }
            }
            for (group, f) in passed {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}: {}", group.title, f.message));
                    ui.label(code(f.code));
                });
            }
        });
    go_to_move(state, go?)
}

/// What each operation of `ran` warned of as it was made, each after where
/// it is, its operation as the checks title it ("1. rough"). These turn its
/// setup's mark amber as a check's warning does, so they are shown with them.
pub fn operation_warnings(ran: &camcraft_session::Ran) -> Vec<String> {
    ran.result
        .operations
        .iter()
        .enumerate()
        .flat_map(|(i, op)| {
            let title = ran
                .checks
                .groups
                .iter()
                .find(|g| g.op == Some(i))
                .map_or_else(|| op.name.clone(), |g| g.title.clone());
            op.warnings.iter().map(move |w| format!("{title}: {w}"))
        })
        .collect()
}

/// The line the notes and the passes are folded under: how many of each.
fn folded(notes: usize, passed: usize) -> String {
    let notes = match notes {
        0 => String::new(),
        1 => "1 note and ".into(),
        n => format!("{n} notes and "),
    };
    match passed {
        1 => format!("{notes}1 check passed"),
        n => format!("{notes}{n} checks passed"),
    }
}

/// A finding's code, small and quiet, after its sentence.
fn code(code: &str) -> egui::RichText {
    widgets::mono(code, theme::TEXT_XS).color(theme::egui_color(theme::text_3()))
}

/// One finding, as a diagnostic: where it is, `place`, its operation or the
/// setup, where that is not plain from beside it; its sentence; a button
/// that shows it when it is at a move; its code, small at the end; and
/// under it what to do. Returns whether the button was clicked.
pub(super) fn finding(ui: &mut egui::Ui, place: Option<&str>, f: &Finding, goes: bool) -> bool {
    let message = match place {
        Some(place) => format!("{place}: {}", f.message),
        None => f.message.clone(),
    };
    let mut clicked = false;
    let mut actions = |ui: &mut egui::Ui| {
        ui.label(code(f.code));
        if goes {
            clicked = widgets::button(
                ui,
                widgets::Variant::Ghost,
                widgets::Size::Sm,
                None,
                "Show me",
            )
            .on_hover_text("Moves the view there, and shows the stock as it is at that point.")
            .clicked();
        }
    };
    match f.level {
        Level::Fail => {
            widgets::diagnostic(ui, widgets::Level::Err, &message, actions);
        }
        Level::Warn => {
            widgets::diagnostic(ui, widgets::Level::Warn, &message, actions);
        }
        Level::Pass => {
            widgets::diagnostic(ui, widgets::Level::Ok, &message, actions);
        }
        // The system's diagnostics have no level for a note: said quietly.
        Level::Note => {
            ui.horizontal(|ui| {
                ui.label(
                    widgets::mono("note", theme::TEXT_XS).color(theme::egui_color(theme::text_3())),
                );
                // The actions first, from the right; the sentence wraps in
                // the room left of them.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    actions(ui);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(message).wrap());
                    });
                });
            });
        }
    }
    if !f.detail.is_empty() {
        ui.label(hint_text(&f.detail));
    }
    clicked
}
