//! The checks' findings for the operations read.

use camcraft_session::checks::Level;
use eframe::egui;

use crate::analyze::Flag;
use crate::help::Help;
use crate::help::topics::app;
use crate::playback::thousands;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Variant};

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
