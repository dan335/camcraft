//! The person's settings: how the app shows things, remembered between runs.
//!
//! They live in eframe's storage with the rest of what the app remembers, not in
//! any job, so opening someone else's job never changes them.

use std::path::PathBuf;

use camcraft_session::library::{LIBRARY_ENV, library_path_in};
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::help::topics::app;
use crate::ui::defaults::Defaults;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::themes::{self, Choice};
use crate::ui::widgets;

/// What is remembered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Millimetres or inches, everywhere a length, feed or volume is shown.
    pub measure: Measure,
    /// Generate each setup as soon as editing it settles, rather than only
    /// when asked: on unless turned off.
    pub generate: bool,
    /// The window's colours: the desktop's, the design system's, or a
    /// palette file's.
    pub theme: Choice,
    /// The folder the tool library is kept in, as `tools.toml`, where one is
    /// chosen: one several computers share, say. Not chosen, it is in the
    /// person's app-data folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_library: Option<PathBuf>,
    /// The person asked to choose that folder; the app opens the dialog.
    #[serde(skip)]
    pub choose_tool_library: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            measure: Measure::default(),
            generate: true,
            theme: Choice::default(),
            tool_library: None,
            choose_tool_library: false,
        }
    }
}

impl Settings {
    /// The settings window, while `open`. Each setting has nothing to do with
    /// the next, so they stand a group's gap apart; and each field is one
    /// line, as a form's row lines its field up with its label for one line.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        egui::Window::new("Settings")
            .open(open)
            .collapsible(false)
            .resizable(false)
            .frame(widgets::window_frame(&ctx.global_style()))
            .min_width(widgets::WINDOW_WIDTH)
            .show(ctx, |ui| {
                let mut d = Defaults::of(&*self, &Settings::default());
                widgets::form(ui, "settings", |ui| {
                    d.row(ui, &app::UNITS, "measure", |ui| {
                        // Side by side, further apart than a button is from
                        // its own label, so each label reads with its button.
                        ui.spacing_mut().item_spacing.x = theme::SPACE_4;
                        for m in Measure::ALL {
                            ui.radio_value(&mut self.measure, m, m.name());
                        }
                    });
                    // What Units is about, under its choices.
                    ui.label("");
                    widgets::hint(
                        ui,
                        "How the app shows lengths and feeds. Jobs and programs stay in millimetres.",
                    );
                    ui.end_row();
                    widgets::form_break(ui);
                    d.row(ui, &app::GENERATE, "generate", |ui| {
                        ui.checkbox(&mut self.generate, "as soon as editing settles");
                    });
                    widgets::form_break(ui);
                    d.row(ui, &app::THEME, "theme", |ui| self.theme_choice(ui));
                    widgets::form_break(ui);
                    d.row(ui, &app::TOOL_LIBRARY, "tool_library", |ui| {
                        // Somewhere else is over a folder chosen here.
                        let elsewhere = std::env::var_os(LIBRARY_ENV).is_some();
                        if ui
                            .add_enabled(!elsewhere, egui::Button::new("Choose folder…"))
                            .on_disabled_hover_text(format!("{LIBRARY_ENV} says where it is"))
                            .clicked()
                        {
                            self.choose_tool_library = true;
                        }
                    });
                    // Where it is, under the way to change it.
                    ui.label("");
                    widgets::hint(
                        ui,
                        &library_path_in(self.tool_library.as_deref())
                            .map_or_else(|e| e.to_string(), |p| p.display().to_string()),
                    );
                    ui.end_row();
                });
                d.apply(self);
            });
    }

    /// The Theme setting: the desktop's, the design system's, Omarchy's, and
    /// each palette in the themes folder, with a way to that folder beside it.
    fn theme_choice(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("theme")
            .selected_text(self.theme.title())
            .height(480.0)
            .show_ui(ui, |ui| themes::pick(ui, &mut self.theme));
        if ui
            .button("Themes folder")
            .on_hover_text(themes::folder().map_or_else(String::new, |f| {
                format!("{}: palette files, and Omarchy theme folders", f.display())
            }))
            .clicked()
        {
            // Where it cannot be opened, its place is in the hover.
            let _ = themes::open_folder();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use eframe::Storage as _;

    use super::*;

    /// A choice survives being stored, and storage from before a setting existed
    /// reads as the defaults.
    #[test]
    fn settings_are_remembered_and_old_storage_still_reads() {
        let imperial = Settings {
            measure: Measure::Imperial,
            generate: false,
            theme: Choice::File("tokyo-night".into()),
            tool_library: Some(PathBuf::from("/shared/tools")),
            choose_tool_library: false,
        };
        let stored = toml::to_string(&imperial).unwrap();
        assert_eq!(toml::from_str::<Settings>(&stored).unwrap(), imperial);
        assert_eq!(toml::from_str::<Settings>("").unwrap(), Settings::default());
    }

    /// Where the app keeps its settings: eframe's storage, by key.
    #[derive(Default)]
    struct Kept(std::collections::HashMap<String, String>);

    impl eframe::Storage for Kept {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_string(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    /// Settings kept by an older camcraft, with a setting since taken out
    /// (`unreviewed`, which offered the operations not yet reviewed), read as
    /// they were, the key ignored, from where the app keeps them.
    #[test]
    fn a_setting_taken_out_is_ignored() {
        let imperial = Settings {
            measure: Measure::Imperial,
            generate: false,
            ..Settings::default()
        };
        let mut kept = Kept::default();
        eframe::set_value(&mut kept, "settings", &imperial);
        let stored = kept.get_string("settings").unwrap();
        let older = stored.replacen('(', "(unreviewed:true,", 1);
        assert_ne!(older, stored);
        kept.set_string("settings", older);
        assert_eq!(eframe::get_value(&kept, "settings"), Some(imperial.clone()));
        let older = "unreviewed = true\nmeasure = \"Imperial\"\ngenerate = false\n";
        let read: Settings = toml::from_str(older).unwrap();
        assert_eq!(read, imperial);
    }
}
