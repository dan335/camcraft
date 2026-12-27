//! The machine library: the person's own machines, as the tool library holds
//! their tools ([decision 0055]).
//!
//! It opens in a window inside the app and is where a machine is edited. An
//! NC program chooses its machine ([`choice`]), which puts it into the job,
//! and the job's copy follows the library's machine from then on, every field,
//! in every open job and in a job opened later ([decision 0077]).
//!
//! The machines are listed on the left, the person's own and under them the
//! System machines, built in, which cannot be changed and are copied out of.
//! The one selected is edited in place on the right ([`editor`]): what it is,
//! the tools loaded in it ([`tool_table`]), its spindle's nose with a drawing of it holding a bit, what its spindle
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

use camcraft_ui::help::Help;
use camcraft_ui::help::topics::machine as topics;
use crate::tools::manager::short_path;
use camcraft_ui::field;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Level, Size, Variant, list_row_background};
use crate::undo::Edited;

use editor::machine_fields;

/// Why a System machine cannot be changed, and what to do instead.
const LOCKED: &str = "You can't change a System machine. Copy it to your machines to change it.";

/// What copying a System machine out is called.
const COPY_OUT: &str = "Copy to my machines";

/// A machine in the list: one of the person's, or one of the System ones, by
/// name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    /// One of the person's own.
    Mine(String),
    /// One of the System machines.
    System(String),
}

impl Which {
    fn name(&self) -> &str {
        match self {
            Self::Mine(n) | Self::System(n) => n,
        }
    }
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
    Select(Which),
    Rename(String),
    Duplicate(Which),
    Delete(Which),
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
    /// The built-in machines, in their order.
    system: Vec<(&'static str, Machine)>,
    /// The machine being edited.
    selected: Option<Which>,
    /// The name field takes the keyboard next frame, as for a new machine.
    focus_name: bool,
    message: Option<Said>,
    /// Closing was asked for with unsaved changes.
    closing: bool,
    /// The machine of the person's, by name, a profile file was asked for,
    /// for its post: the app opens the file dialog.
    pub profile_requested: Option<String>,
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
            system: camcraft_session::builtin_machines(),
            selected: None,
            focus_name: false,
            message: library::repeated_said(&repeated),
            closing: false,
            profile_requested: None,
            tool_requested: None,
        }
    }

    /// Have the person's machine `name` post with the machine profile file
    /// at `path`, kept by where it is: the library writes it from its own
    /// folder where it is in it.
    pub fn post_with_file(&mut self, name: &str, path: &Path) {
        if let Some(m) = self.library.edit().get_mut(name) {
            m.post = path.display().to_string();
        }
        self.library.checkpoint();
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

    /// The System machines, in their order.
    pub fn system(&self) -> &[(&'static str, Machine)] {
        &self.system
    }

    fn system_machine(&self, name: &str) -> Option<&Machine> {
        self.system
            .iter()
            .find_map(|(n, m)| (*n == name).then_some(m))
    }

    fn select(&mut self, which: Option<Which>) {
        self.selected = which;
    }

    fn selected_machine(&self) -> Option<&Machine> {
        match self.selected.as_ref()? {
            Which::Mine(name) => self.library.edited.get(name),
            Which::System(name) => self.system_machine(name),
        }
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
        self.select(Some(Which::Mine(name.to_string())));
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

    /// Show the System machine `name`. Only the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn system_for_snapshot(&mut self, name: &str) {
        self.select(Some(Which::System(name.to_string())));
    }

    /// The id of its window, which is also its layer's: to tell when it is on
    /// top.
    pub fn window_id() -> egui::Id {
        egui::Id::new("camcraft-machine-manager")
    }

    /// Show the window, if open, inside `area`: under the button that opens
    /// and closes it. `tools` is the tool library machines' tool tables are
    /// filled from, none where it could not be read.
    pub fn show(&mut self, ctx: &egui::Context, area: egui::Rect, tools: Option<&Folder>) {
        camcraft_ui::typed::without_formulas(
            "a machine is in the library, which has no variables",
            || self.show_window(ctx, area, tools),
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
        // A field writes only what is taken from it, on Enter or on leaving
        // it, or at the end of a drag: each frame's edits, once nothing is
        // dragged, are one step to undo, and saved.
        if camcraft_ui::field::pending::settled(ui.ctx()) {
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
                    self.new_machine();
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

    /// The machines: the person's own, then the System ones.
    fn list(&mut self, ui: &mut egui::Ui) {
        let mut actions = Vec::new();
        group_heading(ui, "My machines", None);
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.library.edited.is_empty() {
            ui.add_space(theme::SPACE_2);
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    widgets::hint(
                        ui,
                        "No machines of yours yet. Make a new one, or copy a System machine to start from.",
                    );
                });
        }
        for (name, machine) in &self.library.edited {
            let which = Which::Mine(name.clone());
            machine_row(ui, &which, machine, self.selected.as_ref(), &mut actions);
        }
        ui.add_space(theme::SPACE_6);
        group_heading(
            ui,
            "System",
            Some("Built in and read-only. Copy one to your machines to change it."),
        );
        for (name, machine) in &self.system {
            let which = Which::System((*name).to_string());
            machine_row(ui, &which, machine, self.selected.as_ref(), &mut actions);
        }
        for action in actions {
            match action {
                ListAction::Select(which) => {
                    if self.selected.as_ref() != Some(&which) {
                        self.select(Some(which));
                    }
                }
                ListAction::Rename(name) => {
                    self.select(Some(Which::Mine(name)));
                    self.focus_name = true;
                }
                ListAction::Duplicate(which) => self.duplicate(&which),
                ListAction::Delete(which) => self.delete(&which),
            }
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, tools: Option<&Folder>) {
        let Some(which) = self.selected.clone() else {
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
                self.new_machine();
            }
            return;
        };
        let Some(original) = self.selected_machine().cloned() else {
            self.select(None);
            return;
        };
        let locked = matches!(which, Which::System(_));
        // Its name, edited in place, beside what its spindle takes. A name
        // another machine has, or none, is refused in the field, which says
        // why.
        ui.horizontal(|ui| {
            let id = ui.id().with("machine name");
            let name = which.name().to_string();
            ui.add_enabled(
                !locked,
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
            if !original.spindle.is_empty() {
                widgets::tag(ui, &original.spindle)
                    .on_hover_text("what its spindle holds tools in");
            }
            if locked {
                widgets::tag(ui, "System").on_hover_text("built in, read-only");
            }
        });
        ui.add_space(theme::SPACE_3);
        ui.horizontal(|ui| {
            if locked {
                ui.label(widgets::hint_text(
                    "This is a System machine, so you can't change it.",
                ));
                ui.add_space(theme::SPACE_3);
                if widgets::button(ui, Variant::Secondary, Size::Sm, Some(Icon::Copy), COPY_OUT)
                    .on_hover_text("copy it into your machines, where you can change it")
                    .clicked()
                {
                    self.duplicate(&which);
                }
            } else {
                if widgets::button(ui, Variant::Ghost, Size::Sm, Some(Icon::Copy), "Duplicate")
                    .clicked()
                {
                    self.duplicate(&which);
                }
                if widgets::button(ui, Variant::Danger, Size::Sm, Some(Icon::Trash), "Delete")
                    .clicked()
                {
                    self.delete(&which);
                }
            }
        });
        ui.add_space(theme::SPACE_5);
        let mut machine = original.clone();
        let asked = machine_fields(
            ui,
            &mut machine,
            (&self.system, tools),
            self.measure,
            !locked,
        );
        if let Which::Mine(name) = &which {
            if asked.profile {
                self.profile_requested = Some(name.clone());
            }
            if let Some(under) = asked.tools.wanted {
                self.tool_requested = Some((name.clone(), under));
            }
        }
        if let Some(said) = asked.tools.said {
            self.message = Some(Said::ok(said));
        }
        // The edit lands under whatever name the machine has now.
        if machine != original
            && !locked
            && let Some(Which::Mine(name)) = self.selected.clone()
            && let Some(slot) = self.library.edit().get_mut(&name)
        {
            *slot = machine;
        }
    }
}

/// A heading over a group of machines, with what it is on hover.
fn group_heading(ui: &mut egui::Ui, title: &str, about: Option<&str>) {
    ui.horizontal(|ui| {
        ui.add_space(theme::SPACE_2);
        let r = ui.label(widgets::section_label(title));
        if let Some(about) = about {
            r.on_hover_text(about);
        }
    });
    ui.add_space(theme::SPACE_3);
}

/// One machine's row: its name and what its spindle takes, selected on a
/// click, with what can be done to it on a right-click.
fn machine_row(
    ui: &mut egui::Ui,
    which: &Which,
    machine: &Machine,
    selected: Option<&Which>,
    actions: &mut Vec<ListAction>,
) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::CONTROL_MD + 4.0),
        egui::Sense::click(),
    );
    let is = selected == Some(which);
    list_row_background(ui, rect, is, response.hovered());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(theme::SPACE_3, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = theme::SPACE_3;
    let color = if is { theme::text_1() } else { theme::text_2() };
    // What the spindle takes on the right, drawn first so the name truncates
    // before it.
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(
            widgets::mono(machine.spindle.as_str(), theme::TEXT_XS)
                .color(theme::egui_color(theme::text_4())),
        );
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(which.name()).color(theme::egui_color(color)))
                    .truncate()
                    .selectable(false),
            );
        });
    });
    if response.clicked() || response.secondary_clicked() {
        actions.push(ListAction::Select(which.clone()));
    }
    let response = if machine.description.is_empty() {
        response
    } else {
        response.on_hover_text(&machine.description)
    };
    response.context_menu(|ui| match which {
        Which::System(_) => {
            if ui.button(COPY_OUT).clicked() {
                actions.push(ListAction::Duplicate(which.clone()));
                ui.close();
            }
        }
        Which::Mine(name) => {
            if ui.button("Rename").clicked() {
                actions.push(ListAction::Rename(name.clone()));
                ui.close();
            }
            if ui.button("Duplicate").clicked() {
                actions.push(ListAction::Duplicate(which.clone()));
                ui.close();
            }
            ui.separator();
            if ui.button(widgets::error_text("Delete")).clicked() {
                actions.push(ListAction::Delete(which.clone()));
                ui.close();
            }
        }
    });
}
