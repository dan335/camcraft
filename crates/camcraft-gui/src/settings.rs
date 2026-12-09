//! The person's settings: how the app shows things, remembered between runs.
//!
//! They live in eframe's storage with the rest of what the app remembers, not in
//! any job, so opening someone else's job never changes them.

use std::path::PathBuf;

use camcraft_session::library::{LIBRARY_ENV, library_path_in};
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::help::topics::app;
use crate::ui::field;
use crate::ui::field::choice;
use crate::ui::form::Form;
use crate::ui::measure::Measure;
use crate::ui::themes::{self, Choice};
use crate::ui::widgets;

/// What is remembered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Millimetres or inches for a new job, and for the tool and machine
    /// libraries, which belong to no job. A job shows its own unit.
    pub measure: Measure,
    /// The most places a length shows, in each unit.
    pub decimals: Decimals,
    /// A number field changes as it is dragged: on unless turned off.
    pub drag: bool,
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

/// The most places a length shows in millimetres and in inches: one
/// setting, put back to its default together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decimals {
    /// In millimetres.
    pub mm: usize,
    /// In inches.
    pub inch: usize,
}

impl Default for Decimals {
    fn default() -> Self {
        let input = field::show::Input::default();
        Self {
            mm: input.mm_decimals,
            inch: input.inch_decimals,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            measure: Measure::default(),
            decimals: Decimals::default(),
            drag: true,
            generate: true,
            theme: Choice::default(),
            tool_library: None,
            choose_tool_library: false,
        }
    }
}

impl Settings {
    /// How number fields show and change numbers, as these say.
    pub fn input(&self) -> field::show::Input {
        field::show::Input {
            mm_decimals: self.decimals.mm,
            inch_decimals: self.decimals.inch,
            drag: self.drag,
        }
    }

    /// The settings window, while `open`: Input, how numbers are typed and
    /// shown, then the rest. Each setting has nothing to do with the next,
    /// so they stand a group's gap apart; and each field is one line, as a
    /// form's row lines its field up with its label for one line.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        egui::Window::new("Settings")
            .open(open)
            .collapsible(false)
            .resizable(false)
            .frame(widgets::window_frame(&ctx.global_style()))
            .min_width(widgets::WINDOW_WIDTH)
            .show(ctx, |ui| {
                let mut d = Form::of(&*self, &Settings::default())
                    .keeps_none("a setting is the app's, which has no variables");
                // One form, so the labels of both parts are one column.
                widgets::form(ui, "settings", |ui| {
                    ui.label(widgets::section_label("Input"));
                    ui.end_row();
                    d.row(ui, &app::UNITS, "measure", |ui| {
                        let units = Measure::ALL.map(|m| (m, m.name()));
                        choice::segmented(ui, &mut self.measure, &units);
                    });
                    // What it is about, under its choices.
                    ui.label("");
                    widgets::hint(
                        ui,
                        "A job shows its own unit, chosen on its Job panel. Files and programs stay in millimetres.",
                    );
                    ui.end_row();
                    d.row(ui, &app::DECIMALS, "decimals", |ui| {
                        // The app's own setting, not a job's: its range is
                        // its own, and each field says whose places it holds.
                        ui.add(field::number(&mut self.decimals.mm).range(0..=6).unit("mm"));
                        ui.add(
                            field::number(&mut self.decimals.inch)
                                .range(0..=8)
                                .unit("in"),
                        );
                    });
                    d.row(ui, &app::DRAG, "drag", |ui| {
                        choice::toggle(ui, &mut self.drag, "drag a number to change it");
                    });
                    widgets::form_break(ui);
                    ui.label(widgets::section_label("App"));
                    ui.end_row();
                    d.row(ui, &app::GENERATE, "generate", |ui| {
                        choice::toggle(ui, &mut self.generate, "as soon as editing settles");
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
        let theme = &mut self.theme;
        choice::Select::new("theme", theme.title()).show(ui, |list| {
            for (heading, choices) in themes::offered() {
                if !heading.is_empty() {
                    list.heading(heading);
                }
                for c in choices {
                    let title = c.title();
                    if list.option(*theme == c, title) {
                        *theme = c;
                    }
                }
            }
        });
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
            decimals: Decimals { mm: 2, inch: 5 },
            drag: false,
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
        // From before Input: its places and dragging as they always were.
        assert_eq!(read.input(), field::show::Input::default());
    }
}
