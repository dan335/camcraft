//! The machine library: the person's own machines, as the tool library holds
//! their tools ([decision 0055]).
//!
//! It opens in a window inside the app and is where a machine is edited. A
//! job chooses its machine ([`choice`]), which puts it into the job,
//! and the job's copy follows the library's machine from then on, every field,
//! in every open job and in a job opened later ([decision 0077]).
//!
//! The machines are listed on the left, all the person's own: camcraft has none
//! built in, only what a machine's settings can start from ([`editor`]). A new
//! one is asked for by a dialog ([`new`]). The one selected is edited in place on the right ([`editor`]): what it is,
//! the tools loaded in it ([`tool_table`]), what holds a tool, with a drawing of it holding a bit, what its spindle
//! does, and how it moves. The
//! library saves itself whenever an edit is finished and every machine checks
//! clean, beside the tool library, in the user's app-data folder or the shared
//! folder (`camcraft_session::library::machines`), never over a file changed
//! since it was read here, as the tool library is not
//! ([`camcraft_session::library::shared::Kept`]). What an edit does to the library,
//! apart from how it is drawn, is in [`library`].
//!
//! [decision 0055]: ../../../../docs/decisions/0055-a-library-of-machines.md
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

pub mod choice;
pub mod editor;
mod library;
mod new;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_tools;
pub mod tool_table;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use camcraft_job::Machine;
use camcraft_session::library::Folder;
use camcraft_session::library::machines::{
    MachineLibrary, MachineLibraryError, clear_repeated_ids,
};
use camcraft_session::library::shared::Kept;
use eframe::egui;

use crate::tools::manager::short_path;
use crate::undo::Edited;
use camcraft_ui::field::{self, pending};
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::machine as topics;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Level, Size, Variant, list_row_background};

use editor::machine_fields;

pub use new::MadeFor;

/// Post processor `post` as it is shown: a built-in one's name, or a file's,
/// without its folder.
fn post_label(post: &str) -> String {
    if camcraft_session::is_builtin_post(post) {
        return post.to_string();
    }
    Path::new(post)
        .file_name()
        .map_or_else(|| post.to_string(), |n| n.to_string_lossy().into_owned())
}

/// The last thing that happened, for the status bar.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    level: Level,
    text: String,
}

impl Said {
    fn ok(text: String) -> Self {
        Self {
            level: Level::Ok,
            text,
        }
    }

    fn err(text: String) -> Self {
        Self {
            level: Level::Err,
            text,
        }
    }
}

/// Something done to a machine in the list, applied once it has been drawn.
enum ListAction {
    Select(String),
    Rename(String),
    Duplicate(String),
    Delete(String),
}

/// The machine library window's state.
pub struct MachineManager {
    /// Whether its window is showing.
    pub open: bool,
    /// How lengths and speeds are shown; the machines stay in millimetres.
    pub measure: Measure,
    /// The library's file, as last read or written here: another
    /// computer's write shows as a change, and is never written over. None
    /// where there is nowhere to keep it.
    file: Option<Kept>,
    /// Whether the window was showing last frame, to tell its opening.
    was_open: bool,
    library: Edited<BTreeMap<String, Machine>>,
    library_error: Option<String>,
    /// Why the library's last edits could not be saved: tried again once
    /// another edit lands, not every frame.
    library_unsaved: Option<String>,
    /// The machine being edited, by name.
    selected: Option<String>,
    /// The machine being made, while its dialog asks.
    making: Option<new::NewMachine>,
    /// A machine just made for a job, by name, and which job: for the app to
    /// put into it.
    pub made: Option<(String, MadeFor)>,
    /// The name field takes the keyboard next frame, as for a new machine.
    focus_name: bool,
    message: Option<Said>,
    /// Closing was asked for with unsaved changes.
    closing: bool,
    /// The machine a profile file was asked for, for its post, by name, or, for
    /// none, the one being made: the app opens the file dialog.
    pub profile_requested: Option<Option<String>>,
    /// The machine of the person's, by name, a tool of the tool library was
    /// asked for, for its tool table, and the number it is for
    /// ([`tool_table::ToolWanted`]): the app opens the picker.
    pub tool_requested: Option<(String, tool_table::ToolWanted)>,
}

impl MachineManager {
    /// A manager for the person's library, kept at `path`: in the shared
    /// folder, or on this computer ([`camcraft_session::library::shared::Places`]).
    /// None, there is nowhere to keep it, and it says so.
    pub fn at(path: Option<PathBuf>) -> Self {
        match path {
            Some(path) => Self::with_library(path),
            None => {
                let mut m = Self::with_library(PathBuf::new());
                m.file = None;
                m.library_error = Some(MachineLibraryError::NoHome.to_string());
                m
            }
        }
    }

    /// A manager for the library at `path`.
    pub fn with_library(path: PathBuf) -> Self {
        let (mut library, file, library_error) = match library::read(path.clone()) {
            Ok((lib, file)) => (lib, file, None),
            Err(e) => (MachineLibrary::default(), Kept::at(path), Some(e)),
        };
        // Two machines of a file edited by hand with one id: the later read
        // as having none, never guessed at, and said.
        let repeated = clear_repeated_ids(&mut library.machines);
        Self {
            open: false,
            measure: Measure::default(),
            file: Some(file),
            was_open: false,
            library: Edited::new(library.machines),
            library_error,
            library_unsaved: None,
            selected: None,
            making: None,
            made: None,
            focus_name: false,
            message: library::repeated_said(&repeated),
            closing: false,
            profile_requested: None,
            tool_requested: None,
        }
    }

    /// Have machine `name`, or, for none, the one being made, post with the
    /// machine profile file at `path`, kept by where it is: the library writes
    /// it from its own folder where it is in it.
    pub fn post_with_file(&mut self, name: Option<&str>, path: &Path) {
        let post = path.display().to_string();
        match name {
            Some(name) => {
                if let Some(m) = self.library.edit().get_mut(name) {
                    m.post = post;
                }
                self.library.checkpoint();
            }
            None => {
                if let Some(new) = &mut self.making {
                    new.post = Some(post);
                }
            }
        }
    }

    /// The person's machines jobs' machines follow, as the last finished
    /// edit left them: `None` where the library could not be read, when none
    /// follows it.
    pub fn followed(&self) -> Option<&BTreeMap<String, Machine>> {
        self.library_error
            .is_none()
            .then_some(self.library.settled())
    }

    /// An edit finished, as the app sees it, the window open or not: one
    /// step to undo, and what jobs follow.
    pub fn settle(&mut self) {
        self.library.checkpoint();
    }

    /// The person's machines as edited, to change as the window would, and
    /// a step to undo once the change is done. Only tests ask.
    #[cfg(test)]
    pub(crate) fn edit_for_test(&mut self, f: impl FnOnce(&mut BTreeMap<String, Machine>)) {
        f(self.library.edit());
        self.library.checkpoint();
    }

    fn select(&mut self, name: Option<String>) {
        self.selected = name;
    }

    fn selected_machine(&self) -> Option<&Machine> {
        self.library.edited.get(self.selected.as_ref()?)
    }

    /// Undo the library's last edit; the machine selected stays so if it is
    /// still there.
    pub fn undo(&mut self) {
        self.library.undo();
        self.keep_selection();
    }

    /// Redo the library's last undone edit.
    pub fn redo(&mut self) {
        self.library.redo();
        self.keep_selection();
    }

    /// Let go of the machine selected if an undo or redo took it away.
    fn keep_selection(&mut self) {
        if self.selected_machine().is_none() {
            self.select(None);
        }
    }

    /// Show one of the person's machines, `name`, put there as `machine`. Only
    /// the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn show_for_snapshot(&mut self, name: &str, machine: Machine) {
        self.library.edit().insert(name.to_string(), machine);
        self.library.checkpoint();
        self.select(Some(name.to_string()));
    }

    /// The person's machines as they stand. Only the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn library_for_snapshot(&self) -> &BTreeMap<String, Machine> {
        &self.library.edited
    }

    /// The person's machines, to change. Only the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn library_edit_for_snapshot(&mut self) -> &mut BTreeMap<String, Machine> {
        self.library.edit()
    }

    /// The id of its window, which is also its layer's: to tell when it is on
    /// top.
    pub fn window_id() -> egui::Id {
        egui::Id::new("camcraft-machine-manager")
    }

    /// Show the window, if open, inside `area`: under the button that opens
    /// and closes it; and the dialog that asks for a new machine, while it
    /// does. `tools` is the tool library machines' tool tables are filled from,
    /// none where it could not be read.
    pub fn show(&mut self, ctx: &egui::Context, area: egui::Rect, tools: Option<&Folder>) {
        camcraft_ui::typed::without_formulas(
            "a machine is in the library, which has no variables",
            || {
                self.show_window(ctx, area, tools);
                self.show_new(ctx);
            },
        );
    }

    fn show_window(&mut self, ctx: &egui::Context, area: egui::Rect, tools: Option<&Folder>) {
        // Opened: another computer may have changed the library since.
        if self.open && !self.was_open {
            self.refresh();
        }
        self.was_open = self.open;
        if !self.open {
            return;
        }
        // A window inside the app's own, as the tool library is.
        let screen = area.shrink(16.0);
        let mut open = true;
        egui::Window::new("Machine library")
            .id(Self::window_id())
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(egui::vec2(1080.0, 700.0).min(screen.size()))
            .min_size(egui::vec2(860.0, 500.0).min(screen.size()))
            .max_size(screen.size())
            .constrain_to(screen)
            .show(ctx, |ui| self.ui(ui, tools));
        if !open {
            self.save_library();
            if self.dirty() {
                self.closing = true;
            } else {
                self.open = false;
            }
        }
    }

    /// The whole window, in `ui`, beside the tool library `tools`.
    pub fn ui(&mut self, ui: &mut egui::Ui, tools: Option<&Folder>) {
        let ctx = ui.ctx().clone();
        let was = self.selected.clone();
        let bar = egui::Frame::new()
            .fill(theme::egui_color(theme::surface_1()))
            .inner_margin(egui::Margin::symmetric(12, 8));
        egui::Panel::top("machines-top")
            .frame(bar)
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("machines-status")
            .frame(bar.inner_margin(egui::Margin::symmetric(12, 4)))
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("machines-list")
            .resizable(true)
            .default_size(theme::SIDEBAR + 20.0)
            .min_size(200.0)
            .frame(bar.inner_margin(egui::Margin::symmetric(8, 12)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.list(ui));
            });
        // Another machine chosen while a field is typed into: the one it is
        // of is drawn once more, for the field to take what is typed.
        let there = |name: &String| self.library.edited.contains_key(name);
        let hold =
            self.selected != was && was.as_ref().is_some_and(there) && pending::under_way(&ctx);
        let chosen = hold.then(|| {
            pending::finish(&ctx, true);
            std::mem::replace(&mut self.selected, was.clone())
        });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::egui_color(theme::bg()))
                    .inner_margin(egui::Margin::symmetric(24, 16)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.editor(ui, tools));
            });
        if let Some(to) = chosen {
            self.select(to);
        }
        if self.selected != was {
            pending::shows_another(&ctx);
        }
        // A field writes only what is taken from it, on Enter or on leaving
        // it, or at the end of a drag: each frame's edits, once nothing is
        // dragged, are one step to undo, and saved.
        if pending::settled(&ctx) {
            self.library.checkpoint();
            self.save_library();
        }
    }

    /// The library's name and count, and the way to add a machine. A question
    /// waiting on an answer takes the row over, so it is not missed.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        if self.closing {
            widgets::diagnostic(ui, Level::Warn, "There are unsaved changes.", |ui| {
                if widgets::button(ui, Variant::Danger, Size::Sm, None, "Discard and close")
                    .clicked()
                {
                    self.library.revert();
                    self.closing = false;
                    self.open = false;
                }
                if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Keep editing").clicked()
                {
                    self.closing = false;
                }
            });
            ui.add_space(theme::SPACE_3);
        }
        ui.horizontal(|ui| {
            ui.label(
                widgets::medium("Machine library", theme::TEXT_MD)
                    .family(egui::FontFamily::Name(theme::SEMIBOLD.into()))
                    .color(theme::egui_color(theme::text_1())),
            );
            widgets::tag(ui, &self.library.edited.len().to_string()).on_hover_text("your machines");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let keys = |key| {
                    ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(
                        egui::Modifiers::COMMAND,
                        key,
                    ))
                };
                let (undo_keys, redo_keys) = (keys(egui::Key::Z), keys(egui::Key::Y));
                ui.add_enabled_ui(self.library.can_redo(), |ui| {
                    if widgets::button(ui, Variant::Ghost, Size::Md, None, "Redo")
                        .on_hover_text(format!("redo the library's last undone edit ({redo_keys})"))
                        .clicked()
                    {
                        self.redo();
                    }
                });
                ui.add_enabled_ui(self.library.can_undo(), |ui| {
                    if widgets::button(ui, Variant::Ghost, Size::Md, None, "Undo")
                        .on_hover_text(format!("undo the library's last edit ({undo_keys})"))
                        .clicked()
                    {
                        self.undo();
                    }
                });
                if widgets::button(
                    ui,
                    Variant::Primary,
                    Size::Md,
                    Some(Icon::Plus),
                    "New machine",
                )
                .on_hover_text("make a new machine")
                .clicked()
                {
                    self.ask_for_new(None);
                }
            });
        });
    }

    /// Where the library is kept and whether it is saved, and the last thing
    /// that happened, on one quiet line at the bottom.
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (level, text) = if let Some(e) = &self.library_error {
                (Level::Err, format!("not read: {e}"))
            } else if let Some(why) = &self.library_unsaved {
                (Level::Err, format!("not saved: {why}"))
            } else {
                (Level::Ok, "saved automatically".to_string())
            };
            widgets::status_dot(ui, level.color(), true);
            let color = if level == Level::Ok {
                theme::egui_color(theme::text_3())
            } else {
                Level::Err.color()
            };
            ui.add(egui::Label::new(egui::RichText::new(text).color(color)).truncate());
            // Not read or not saved: read it again, as once a shared folder is
            // back, or to take what another computer wrote.
            if level == Level::Err
                && widgets::button(ui, Variant::Secondary, Size::Sm, None, "Read again")
                    .on_hover_text("Reads the library again from its file. You lose changes that are not saved.")
                    .clicked()
            {
                self.reload();
            }
            if let Some(p) = self.file.as_ref().map(Kept::path) {
                ui.label(
                    widgets::mono(short_path(p), theme::TEXT_XS)
                        .color(theme::egui_color(theme::text_4())),
                )
                .on_hover_text(p.display().to_string());
            }
            if let Some(said) = &self.message {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let color = match said.level {
                        Level::Ok => theme::egui_color(theme::text_2()),
                        level => level.color(),
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new(&said.text).color(color)).truncate(),
                    );
                });
            }
        });
    }

    /// The machines, by name.
    fn list(&mut self, ui: &mut egui::Ui) {
        let mut actions = Vec::new();
        group_heading(ui, "My machines");
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.library.edited.is_empty() {
            ui.add_space(theme::SPACE_2);
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    widgets::hint(ui, "No machines yet. Make one with New machine.");
                });
        }
        for name in self.library.edited.keys() {
            machine_row(ui, name, self.selected.as_ref(), &mut actions);
        }
        for action in actions {
            match action {
                ListAction::Select(name) => {
                    if self.selected.as_ref() != Some(&name) {
                        self.select(Some(name));
                    }
                }
                ListAction::Rename(name) => {
                    self.select(Some(name));
                    self.focus_name = true;
                }
                ListAction::Duplicate(name) => self.duplicate(&name),
                ListAction::Delete(name) => self.delete(&name),
            }
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, tools: Option<&Folder>) {
        let Some(name) = self.selected.clone() else {
            let mut new = false;
            widgets::empty_state(
                ui,
                Icon::Search,
                "No machine selected",
                "Choose one from the list to see and change it, or make a new one.",
                |ui| {
                    new = widgets::button(
                        ui,
                        Variant::Secondary,
                        Size::Md,
                        Some(Icon::Plus),
                        "New machine",
                    )
                    .clicked();
                },
            );
            if new {
                self.ask_for_new(None);
            }
            return;
        };
        let Some(original) = self.selected_machine().cloned() else {
            self.select(None);
            return;
        };
        // Its name, edited in place. A name
        // another machine has, or none, is refused in the field, which says
        // why.
        ui.horizontal(|ui| {
            let id = ui.id().with("machine name");
            ui.add(
                field::checked(&name, |to| self.rename(&name, to))
                    .id(id)
                    .font(egui::FontId::new(
                        theme::TEXT_MD,
                        egui::FontFamily::Name(theme::SEMIBOLD.into()),
                    ))
                    .width(360.0),
            )
            .help(&topics::NAME);
            if std::mem::take(&mut self.focus_name) {
                ui.memory_mut(|m| m.request_focus(id));
            }
        });
        ui.add_space(theme::SPACE_3);
        let (duplicate, delete) = ui
            .horizontal(|ui| {
                let duplicate =
                    widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Copy), "Duplicate");
                let delete =
                    widgets::button(ui, Variant::Danger, Size::Sm, Some(Icon::Trash), "Delete");
                (duplicate.clicked(), delete.clicked())
            })
            .inner;
        ui.add_space(theme::SPACE_5);
        let mut machine = original.clone();
        let asked = machine_fields(ui, &mut machine, tools, self.measure);
        if asked.profile {
            self.profile_requested = Some(Some(name.clone()));
        }
        if let Some(under) = asked.tools.wanted {
            self.tool_requested = Some((name.clone(), under));
        }
        if let Some(said) = asked.tools.said {
            self.message = Some(Said::ok(said));
        }
        // The edit lands under whatever name the machine has now, and what was
        // asked of it is done with the edit in it.
        let Some(name) = self.selected.clone() else {
            return;
        };
        if machine != original
            && let Some(slot) = self.library.edit().get_mut(&name)
        {
            *slot = machine;
        }
        if duplicate {
            self.duplicate(&name);
        }
        if delete {
            self.delete(&name);
        }
    }
}

/// A heading over the machines.
fn group_heading(ui: &mut egui::Ui, title: &str) {
    ui.horizontal(|ui| {
        ui.add_space(theme::SPACE_2);
        ui.label(widgets::section_label(title));
    });
    ui.add_space(theme::SPACE_3);
}

/// One machine's row: its name, selected on a click, with what can be done to
/// it on a right-click.
fn machine_row(
    ui: &mut egui::Ui,
    name: &str,
    selected: Option<&String>,
    actions: &mut Vec<ListAction>,
) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::CONTROL_MD + 4.0),
        egui::Sense::click(),
    );
    let is = selected.is_some_and(|s| s == name);
    list_row_background(ui, rect, is, response.hovered());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(theme::SPACE_3, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = theme::SPACE_3;
    let color = if is { theme::text_1() } else { theme::text_2() };
    row.add(
        egui::Label::new(egui::RichText::new(name).color(theme::egui_color(color)))
            .truncate()
            .selectable(false),
    );
    if response.clicked() || response.secondary_clicked() {
        actions.push(ListAction::Select(name.to_string()));
    }
    response.context_menu(|ui| {
        if ui.button("Rename").clicked() {
            actions.push(ListAction::Rename(name.to_string()));
            ui.close();
        }
        if ui.button("Duplicate").clicked() {
            actions.push(ListAction::Duplicate(name.to_string()));
            ui.close();
        }
        ui.separator();
        if ui.button(widgets::error_text("Delete")).clicked() {
            actions.push(ListAction::Delete(name.to_string()));
            ui.close();
        }
    });
}
