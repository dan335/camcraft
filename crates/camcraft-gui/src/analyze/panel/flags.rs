//! The checks' findings for the operations read.

use camcraft_session::checks::Level;
use eframe::egui;

use crate::analyze::Flag;
use crate::document::RanSetup;
use crate::playback::thousands;
use camcraft_view::scene::Steep;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::app;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant};

/// How many steep descents are listed, deepest first: the worst are the
/// ones to look at.
const STEEP_LISTED: usize = 50;

/// The marks on the path in the view, `n` of them, said: what they are, and
/// that a click on one goes there.
pub(super) fn marks(ui: &mut egui::Ui, n: usize) {
    if n == 0 {
        return;
    }
    ui.add_space(theme::SPACE_2);
    ui.add(
        egui::Label::new(widgets::hint_text(format!(
            "{} on the path in the view: what the checks found at a move. Click one to go there.",
            marks_on_path(n)
        )))
        .wrap(),
    )
    .help(&app::FINDINGS_ON_PATH);
}

/// `n` marks, counted in words: `1 mark`, `3 marks`.
fn marks_on_path(n: usize) -> String {
    match n {
        1 => "1 mark".into(),
        n => format!("{} marks", thousands(n)),
    }
}

/// The steep descents of operations `ops` of `ran`, by operation and then
/// deepest first, each with a button that goes there. The one asked for.
pub(super) fn steep(ui: &mut egui::Ui, ran: &RanSetup, ops: &[usize], m: Measure) -> Option<Steep> {
    let scene = &ran.scene;
    let mine: Vec<&Steep> = scene.steep.iter().filter(|s| ops.contains(&s.op)).collect();
    if mine.is_empty() {
        return None;
    }
    ui.add_space(theme::SPACE_3);
    ui.label(widgets::section_label("Steep descents"))
        .help(&app::STEEP);
    for &i in ops {
        let theirs: Vec<&&Steep> = mine.iter().filter(|s| s.op == i).collect();
        let Some(op) = scene.ops.get(i).filter(|_| !theirs.is_empty()) else {
            continue;
        };
        let deepest = theirs.iter().map(|s| s.drop).fold(0.0, f64::max);
        // What the run allowed it.
        let allowance = ran
            .ran
            .result
            .operations
            .get(i)
            .map_or(0.0, |o| o.max_cut_step);
        ui.add(
            egui::Label::new(format!(
                "{}. {}: {}, deepest {} of {} allowed",
                i + 1,
                op.name,
                match theirs.len() {
                    1 => "1 descent".to_string(),
                    n => format!("{} descents", thousands(n)),
                },
                m.length(deepest, 2),
                m.length(allowance, 2)
            ))
            .wrap(),
        );
    }
    // Deepest first, as the scene keeps them.
    ui.label(widgets::hint_text(format!(
        "drop, operation and position ({})",
        m.unit()
    )));
    let mut asked = None;
    for s in mine.iter().take(STEEP_LISTED) {
        ui.horizontal(|ui| {
            ui.label(widgets::mono(
                format!(
                    "{}  {}. at {}, {}, {}",
                    m.number(s.drop, 2),
                    s.op + 1,
                    m.number(s.at.x, 1),
                    m.number(s.at.y, 1),
                    m.number(s.at.z, 1)
                ),
                theme::TEXT_SM,
            ));
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "show me")
                .on_hover_text(
                    "Takes the playhead to its move and shows the stock as it is at that point.",
                )
                .clicked()
            {
                asked = Some(**s);
            }
        });
    }
    if mine.len() > STEEP_LISTED {
        ui.label(widgets::hint_text(format!(
            "and {} shallower",
            thousands(mine.len() - STEEP_LISTED)
        )));
    }
    asked
}

/// The checks' findings for the operations read, each with a button that
/// takes the playhead to its move where it is at one. Returns the segment
/// asked for.
pub(super) fn flags(ui: &mut egui::Ui, flags: &[Flag]) -> Option<usize> {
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

#[cfg(test)]
mod tests {
    #[test]
    fn marks_are_counted_in_words() {
        assert_eq!(super::marks_on_path(1), "1 mark");
        assert_eq!(super::marks_on_path(3), "3 marks");
        assert_eq!(super::marks_on_path(1200), "1,200 marks");
    }
}
