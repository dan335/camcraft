//! The person's settings: how the app shows things, remembered between runs.
//!
//! They live in eframe's storage with the rest of what the app remembers, not in
//! any job, so opening someone else's job never changes them. Those that are
//! the same on every computer, the [`Preferences`], are kept in the shared
//! folder too where one is chosen ([`crate::shared`], decision 0092): where
//! it is, and how the window is laid out, stay each computer's own.

use std::path::PathBuf;

use camcraft_session::library::LIBRARY_ENV;
use camcraft_session::library::machines::MACHINE_LIBRARY_ENV;
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::shared::Shared;
use camcraft_ui::field;
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::help::topics::app;
use camcraft_ui::measure::Measure;
use camcraft_ui::themes::{self, Choice};
use camcraft_ui::widgets;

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
    /// The shared folder, where one is chosen: the tool and machine
    /// libraries, the themes and the [`Preferences`], the same on every
    /// computer that uses it ([`crate::shared`]). Not chosen, each is kept on
    /// this computer. Read from where an older camcraft kept the folder it
    /// kept the tool library in, which becomes the shared folder.
    #[serde(alias = "tool_library", skip_serializing_if = "Option::is_none")]
    pub shared_folder: Option<PathBuf>,
    /// What the person asked of that folder, for the app to do.
    #[serde(skip)]
    pub folder_asked: Option<FolderAsked>,
}

/// What the person asked of the shared folder in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderAsked {
    /// Choose one, in the file dialog.
    Choose,
    /// Stop using it, once asked whether to.
    Stop,
    /// Move camcraft's files in it to a folder of their own, once asked
    /// whether to.
    Separate,
}

/// The settings that are the same on every computer that uses the shared
/// folder, kept there as `settings.toml`: all but the folder itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// [`Settings::measure`].
    pub measure: Measure,
    /// [`Settings::decimals`].
    pub decimals: Decimals,
    /// [`Settings::drag`].
    pub drag: bool,
    /// [`Settings::generate`].
    pub generate: bool,
    /// [`Settings::theme`].
    pub theme: Choice,
}

impl Default for Preferences {
    fn default() -> Self {
        Settings::default().preferences()
    }
}

impl Preferences {
    /// What `settings.toml` holds for them.
    pub fn text(&self) -> String {
        let body = toml::to_string(self).unwrap_or_default();
        format!(
            "# camcraft settings, the same on every computer that uses this folder.\n\
             # Written by the app. Where the folder is, and the window's size and\n\
             # layout, are each computer's own.\n\n{body}"
        )
    }

    /// Those `text` holds, or why it holds none.
    pub fn read(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// `theirs`, as another computer left them, with each that was changed
    /// here from `base` to `ours` since they were last read here.
    pub fn merge(base: &Self, ours: &Self, theirs: &Self) -> Self {
        fn pick<T: PartialEq + Clone>(base: &T, ours: &T, theirs: &T) -> T {
            if ours == base { theirs } else { ours }.clone()
        }
        Self {
            measure: pick(&base.measure, &ours.measure, &theirs.measure),
            decimals: pick(&base.decimals, &ours.decimals, &theirs.decimals),
            drag: pick(&base.drag, &ours.drag, &theirs.drag),
            generate: pick(&base.generate, &ours.generate, &theirs.generate),
            theme: pick(&base.theme, &ours.theme, &theirs.theme),
        }
    }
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
            shared_folder: None,
            folder_asked: None,
        }
    }
}

impl Settings {
    /// Those that are the same on every computer.
    pub fn preferences(&self) -> Preferences {
        Preferences {
            measure: self.measure,
            decimals: self.decimals,
            drag: self.drag,
            generate: self.generate,
            theme: self.theme.clone(),
        }
    }

    /// Take `preferences`, as another computer or the shared folder has them.
    pub fn take(&mut self, preferences: Preferences) {
        let Preferences {
            measure,
            decimals,
            drag,
            generate,
            theme,
        } = preferences;
        self.measure = measure;
        self.decimals = decimals;
        self.drag = drag;
        self.generate = generate;
        self.theme = theme;
    }

    /// How number fields show and change numbers, as these say.
    pub fn input(&self) -> field::show::Input {
        field::show::Input {
            mm_decimals: self.decimals.mm,
            inch_decimals: self.decimals.inch,
            drag: self.drag,
        }
    }

    /// The id of its window, which is also its layer's.
    pub fn window_id() -> egui::Id {
        egui::Id::new("camcraft-settings")
    }

    /// The settings window, while `open`: Input, how numbers are typed and
    /// shown, then the rest. Each setting has nothing to do with the next,
    /// so they stand a group's gap apart; and each field is one line, as a
    /// form's row lines its field up with its label for one line. Kept
    /// inside `area`: under the button that opens and closes it.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        shared: &Shared,
        area: egui::Rect,
    ) {
        egui::Window::new("Settings")
            .id(Self::window_id())
            .open(open)
            .constrain_to(area)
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
                    widgets::row(ui, &app::SHARED_FOLDER, |ui| self.folder_buttons(ui, shared));
                    // Where it is, under the way to change it, then what it
                    // holds, in words that need no help.
                    ui.label("");
                    let (level, text) = shared.line();
                    if level == widgets::Level::Ok {
                        widgets::hint(ui, &text);
                    } else {
                        ui.add(egui::Label::new(egui::RichText::new(text).color(level.color())).wrap());
                    }
                    ui.end_row();
                    if shared.folder().is_some() {
                        ui.label("");
                        widgets::hint(
                            ui,
                            &format!(
                                "camcraft keeps {} there: your tools, machines, themes and these settings, the same on every computer that uses this folder.",
                                listed(&shared.inside().ours)
                            ),
                        );
                        ui.end_row();
                        if shared.inside().others {
                            ui.label("");
                            widgets::hint(ui, "The folder has other files in it too.");
                            ui.end_row();
                            ui.label("");
                            if ui.button("Move to a folder of its own…").clicked() {
                                self.folder_asked = Some(FolderAsked::Separate);
                            }
                            ui.end_row();
                        }
                    }
                    // A library its variable keeps elsewhere, said.
                    for env in [LIBRARY_ENV, MACHINE_LIBRARY_ENV] {
                        if let Some(at) = std::env::var_os(env) {
                            ui.label("");
                            widgets::hint(
                                ui,
                                &format!("{env} keeps that library at {}", PathBuf::from(at).display()),
                            );
                            ui.end_row();
                        }
                    }
                });
                d.apply(self);
            });
    }

    /// The Shared folder setting: choose one, and, where one is chosen, see it
    /// or stop using it.
    fn folder_buttons(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        if ui.button("Choose folder…").clicked() {
            self.folder_asked = Some(FolderAsked::Choose);
        }
        if let Some(folder) = shared.folder()
            && ui.button("Show in folder").clicked()
        {
            // Where it cannot be opened, its place is said under this.
            let _ = camcraft_ui::file_manager::open(folder);
        }
        if self.shared_folder.is_some() && ui.button("Stop sharing…").clicked() {
            self.folder_asked = Some(FolderAsked::Stop);
        }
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

/// `names` as a sentence lists them: `a, b and c`.
fn listed(names: &[String]) -> String {
    match names {
        [] => "its files".into(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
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
            shared_folder: Some(PathBuf::from("/shared/camcraft")),
            folder_asked: None,
        };
        let stored = toml::to_string(&imperial).unwrap();
        assert_eq!(toml::from_str::<Settings>(&stored).unwrap(), imperial);
        assert_eq!(toml::from_str::<Settings>("").unwrap(), Settings::default());
    }

    /// The folder an older camcraft kept the tool library in is the shared
    /// folder, from where the app keeps its settings, with no question: it
    /// holds `tools.toml` already, which the shared folder keeps there.
    #[test]
    fn the_tool_library_folder_becomes_the_shared_folder() {
        let mut kept = Kept::default();
        let mut older = Settings {
            measure: Measure::Imperial,
            ..Settings::default()
        };
        older.shared_folder = Some(PathBuf::from("/shared/tools"));
        eframe::set_value(&mut kept, "settings", &older);
        let stored = kept.get_string("settings").unwrap();
        let renamed = stored.replace("shared_folder", "tool_library");
        assert_ne!(renamed, stored);
        kept.set_string("settings", renamed);
        let read: Settings = eframe::get_value(&kept, "settings").unwrap();
        assert_eq!(read, older);
        // Saved again, under its new name only.
        eframe::set_value(&mut kept, "settings", &read);
        let again = kept.get_string("settings").unwrap();
        assert!(again.contains("shared_folder") && !again.contains("tool_library"));
    }

    /// The preferences are written and read back as they are; a file with
    /// fewer reads the rest as the defaults, and one setting with a key this
    /// build does not know is read without it.
    #[test]
    fn preferences_are_kept_as_text() {
        let mine = Preferences {
            measure: Measure::Imperial,
            decimals: Decimals { mm: 1, inch: 3 },
            drag: false,
            generate: false,
            theme: Choice::Bundled("nord".into()),
        };
        assert_eq!(Preferences::read(&mine.text()).unwrap(), mine);
        let some = Preferences::read("drag = false\nlater = 1\n").unwrap();
        assert_eq!(
            some,
            Preferences {
                drag: false,
                ..Preferences::default()
            }
        );
        let mut settings = Settings::default();
        settings.take(mine.clone());
        assert_eq!(settings.preferences(), mine);
    }

    /// What was changed here goes over what another computer left; the rest
    /// is theirs.
    #[test]
    fn preferences_changed_on_two_computers_are_both_kept() {
        let base = Preferences::default();
        let ours = Preferences {
            measure: Measure::Imperial,
            ..base.clone()
        };
        let theirs = Preferences {
            generate: false,
            theme: Choice::Camcraft,
            ..base.clone()
        };
        let merged = Preferences::merge(&base, &ours, &theirs);
        assert_eq!(merged.measure, Measure::Imperial);
        assert!(!merged.generate);
        assert_eq!(merged.theme, Choice::Camcraft);
        assert_eq!(merged.decimals, base.decimals);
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
