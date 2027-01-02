//! The checks window's body: what the checks found for a setup's run, the
//! failures first and then the warnings, each as its sentence with a button
//! that shows the place when it is at a move, and its code small at the end;
//! the notes and the passes folded away under one line. When nothing failed
//! and nothing warns, one line says so. A run that is not whole has not been
//! checked, and one its setup has changed since was checked as it was: each
//! says so, and neither is said to have passed.

use camcraft_session::Warned;
use camcraft_session::checks::{Finding, Group, Level};
use eframe::egui;

use super::{finding_segment, go_to_move};
use crate::document::{SetupState, Status};
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, hint_text};

/// What the checks found for this setup's run, which stands as `status` says,
/// failures first; showing a finding that is at a move goes there. Returns a
/// point to bring the camera in on, and how far round it to show.
pub fn checks(ui: &mut egui::Ui, state: &mut SetupState, status: Status) -> Option<super::GoneTo> {
    let ran = state.ran.as_ref()?;
    let checked = ran.ran.finished;
    if let Some(said) = not_as_it_stands(status, checked) {
        widgets::hint(ui, said);
    }
    let checks = &ran.ran.checks;
    let scene = &ran.scene;
    // The one count the dock and the tree take theirs from.
    let look = ran.ran.to_look_at();
    let failed = look.failures.len();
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
    let (notes, passed) = (of(Level::Note), of(Level::Pass));
    match status {
        Status::Verified => {
            ui.colored_label(widgets::Level::Ok.color(), "No problems found.");
        }
        Status::Refused if failed == 0 => {
            ui.colored_label(
                widgets::Level::Err.color(),
                "It did not pass its checks. Do not run this program.",
            );
        }
        _ => {}
    }
    let mut go = None;
    for &(group, f) in &look.failures {
        let segment = finding_segment(scene, group.op, f);
        if finding(ui, Some(&group.title), f, segment.is_some()) {
            go = segment;
        }
    }
    for warned in &look.warnings {
        match warned {
            Warned::Check(group, f) => {
                let segment = finding_segment(scene, group.op, f);
                if finding(ui, Some(&group.title), f, segment.is_some()) {
                    go = segment;
                }
            }
            // What an operation warned of as it was made: no check's, so no
            // code.
            Warned::Operation { .. } => {
                widgets::diagnostic(ui, widgets::Level::Warn, &warned.line(), |_| {});
            }
        }
    }
    if !checked {
        return go_to_move(state, go?);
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

/// What is said first of a run that is not the setup's as it stands, `status`:
/// that it is not checked, where it was not `checked`, or that what follows
/// was found before the setup changed.
fn not_as_it_stands(status: Status, checked: bool) -> Option<&'static str> {
    Some(match status {
        Status::NotRun | Status::Verified | Status::Warnings | Status::Refused => return None,
        _ if checked => {
            "The setup has changed since these checks were made. Generate it to check it again."
        }
        Status::Running => "Still generating. It is checked once every operation is made.",
        Status::Stopped => {
            "Generating was stopped, so this is not checked. Generate it to check it."
        }
        Status::Failed => "Generating failed, so this is not checked.",
        Status::Stale => "Not every operation is generated, so this is not checked yet.",
    })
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
