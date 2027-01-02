//! The tool manager: the user's tool library.
//!
//! It opens in a window inside the app, and is where a tool is edited. A
//! job's tools are chosen inside its operations, which put them into the job,
//! and the job's copy follows the library's tool from then on, every field,
//! in every open job and in a job opened later ([decision 0077]): a tool
//! renamed or moved here is still the same tool, by its id.
//!
//! Tools are grouped in folders that nest: one per machine, say. The folders are
//! on the left ([`tree`]); a tool moves between them by dragging it onto one, or
//! with "Move to". Tools are listed in a table ([`rows`]) and edited in place,
//! and the library saves itself whenever an edit is finished and every tool
//! checks clean, to the user's app-data folder or the folder chosen in Settings
//! (`camcraft_session::library`). That folder may be one several computers
//! share, so the library is never written over a file changed since it was
//! read here, and is read again when its window or a tool picker opens
//! ([`library`]).
//! What an edit does to the library, apart from how it is drawn, is in
//! [`library`].
//!
//! The System library, a folder of common bits built in, shows among them. Nothing
//! in it can be changed; a bit is copied out of it into the person's own folders,
//! with a button or by dragging it onto one.
//!
//! [decision 0077]: ../../../../../docs/decisions/0077-jobs-follow-their-libraries.md

mod library;
mod rows;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
mod tree;

use std::path::{Path, PathBuf};

use camcraft_job::{Machine, ToolSpec};
use camcraft_session::library::shared::Kept;
#[cfg(all(test, feature = "ui-snapshots"))]
use camcraft_session::library::system::SYSTEM;
use camcraft_session::library::system::is_system;
use camcraft_session::library::{Folder, FolderPath, Library, LibraryError, folder_label};
use eframe::egui;

use crate::machines::tool_table::loaded_on;
use crate::tools::drawing::paint_tool;
use crate::tools::editor::{WorkFor, tool_fields};
use crate::tools::list::{self, Column, Filters, Order};
use camcraft_ui::field::{self, pending};
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Level, Size, Variant};

use crate::undo::Edited;

/// Why nothing in the System library can be changed, and what to do instead.
const LOCKED: &str = "You can't change the System library. Choose one of your folders, or \
                      copy a bit into one.";

/// What copying a System library bit out is called.
const COPY_OUT: &str = "Copy to my library";

/// Where a System library bit's copy goes, said on the button.
fn copy_out_hint(to: &[String]) -> String {
    format!("Makes a copy you can change, in {}", folder_label(to))
}

/// The last thing that happened, for the status bar: how it went, a line short
/// enough to read there, and anything more, one item a line, for its hover.
#[derive(Debug, Clone, PartialEq)]
struct Message {
    level: Level,
    text: String,
    detail: Vec<String>,
}

impl Message {
    fn ok(text: String) -> Self {
        Self {
            level: Level::Ok,
            text,
            detail: Vec::new(),
        }
    }

    fn err(text: String) -> Self {
        Self {
            level: Level::Err,
            text,
            detail: Vec::new(),
        }
    }
}

/// A tool being dragged onto a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ToolDrag {
    folder: FolderPath,
    name: String,
}

/// The manager's state.
pub struct ToolManager {
    /// Whether its window is showing.
    pub open: bool,
    /// How lengths and feeds are shown; the tools themselves stay in millimetres.
    pub measure: Measure,
    /// The library's file, as last read or written here: another
    /// computer's write shows as a change, and is never written over. None
    /// where there is nowhere to keep it.
    file: Option<Kept>,
    /// Whether the window was showing last frame, to tell its opening.
    was_open: bool,
    library: Edited<Folder>,
    library_error: Option<String>,
    /// Why the library's last edits could not be saved: tried again once
    /// another edit lands, not every frame.
    library_unsaved: Option<String>,
    /// The folder showing.
    folder: FolderPath,
    /// The last of the person's own folders shown: where a System library bit is
    /// copied to.
    own_folder: FolderPath,
    /// Tools in the folders inside it show too.
    include_subfolders: bool,
    /// The tool being edited: its folder and name.
    selected: Option<(FolderPath, String)>,
    /// A folder being renamed, and the name so far.
    renaming: Option<FolderPath>,
    /// A folder with tools in it, to be deleted once confirmed.
    confirm_delete: Option<FolderPath>,
    /// What the table is narrowed to, and how it is ordered.
    filters: Filters,
    order: Order,
    /// For how many frames more the table goes to the tool selected: a few, as
    /// a window's first is drawn unseen, to size it.
    scroll: u8,
    message: Option<Message>,
    /// Closing was asked for with unsaved changes.
    closing: bool,
    /// The person asked to import a tool library CSV; the app opens the dialog.
    pub import_requested: bool,
    /// What a preset is worked out for, and a new tool's speed: the open
    /// job's stock and machine, set by the app each frame.
    pub work_for: WorkFor,
    /// The person's machines that have a tool table, by name, set by the app
    /// each frame ([`crate::libraries::machines_with_tools`]): where a tool
    /// is loaded.
    pub loaded_in: Vec<(String, Machine)>,
}

impl ToolManager {
    /// A manager for the person's library, kept at `path`: in the shared
    /// folder, or on this computer ([`camcraft_session::library::shared::Places`]).
    /// None, there is nowhere to keep it, and it says so.
    pub fn at(path: Option<PathBuf>) -> Self {
        match path {
            Some(path) => Self::with_library(path),
            None => {
                let mut m = Self::with_library(PathBuf::new());
                m.file = None;
                m.library_error = Some(LibraryError::NoHome.to_string());
                m
            }
        }
    }

    /// A manager for the library at `path`, with the System library in it.
    pub fn with_library(path: PathBuf) -> Self {
        let (library, file, library_error) = match library::read(path.clone()) {
            Ok((lib, file)) => (lib, file, None),
            Err(e) => (Library::default(), Kept::at(path), Some(e)),
        };
        let (root, repeated) = library::as_read(library);
        let mut manager = Self {
            open: false,
            measure: Measure::default(),
            file: Some(file),
            was_open: false,
            library: Edited::new(root),
            library_error,
            library_unsaved: None,
            folder: Vec::new(),
            own_folder: Vec::new(),
            include_subfolders: true,
            selected: None,
            renaming: None,
            confirm_delete: None,
            filters: Filters::default(),
            order: Order::by(Column::Type),
            scroll: 0,
            message: None,
            closing: false,
            import_requested: false,
            work_for: WorkFor::default(),
            loaded_in: Vec::new(),
        };
        manager.say_repeated(&repeated);
        manager
    }

    /// The library as it stands, edits included: what a tool is picked from.
    pub fn library(&self) -> &Folder {
        &self.library.edited
    }

    /// The library as edited, to change as the window would, and a step to
    /// undo once the change is done. Only tests ask.
    #[cfg(test)]
    pub(crate) fn edit_for_test(&mut self, f: impl FnOnce(&mut Folder)) {
        f(self.library.edit());
        self.library.checkpoint();
    }

    /// Say `text` as an error on the status bar, as a failed import is said.
    pub fn report_error(&mut self, text: String) {
        self.message = Some(Message::err(text));
    }

    /// Show `name` selected in the folder showing, after `tool` is put there under
    /// it. Only the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn show_for_snapshot(&mut self, name: &str, tool: Option<ToolSpec>) {
        if let (Some(tool), Some(folder)) = (tool, self.library.edit().at_mut(&self.folder)) {
            folder.tools.insert(name.to_string(), tool);
        }
        self.select(Some((self.folder.clone(), name.to_string())));
    }

    /// Fill the library with folders for two machines and show the first. Only the
    /// snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn folders_for_snapshot(&mut self) {
        library::fill_for_snapshot(self.library.edit());
        self.folder = vec!["machine_01".into()];
        self.include_subfolders = true;
        self.select(Some((
            vec!["machine_01".into(), "flat".into()],
            "flat-6".into(),
        )));
    }

    /// Show the System library with one of its bits selected. Only the snapshot
    /// harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn system_for_snapshot(&mut self) {
        self.folder = vec![SYSTEM.into()];
        self.select(Some((
            vec![SYSTEM.into(), "End mills".into()],
            "1/4 upcut".into(),
        )));
    }

    /// Show a new, empty folder, with nothing selected. Only the snapshot harness
    /// asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn empty_folder_for_snapshot(&mut self) {
        if let Ok(path) = self.library.edit().create(&[], "empty") {
            self.folder = path;
        }
        self.select(None);
    }

    fn select(&mut self, tool: Option<(FolderPath, String)>) {
        self.selected = tool;
    }

    /// Undo the library's last edit; the tool selected stays so if it is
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

    /// Let go of the tool selected if an undo or redo took it away.
    fn keep_selection(&mut self) {
        if self.selected_tool().is_none() {
            self.select(None);
        }
    }

    fn selected_tool(&self) -> Option<&ToolSpec> {
        self.tool_at(self.selected.as_ref())
    }

    /// The tool at `place`: its folder and its name.
    fn tool_at(&self, place: Option<&(FolderPath, String)>) -> Option<&ToolSpec> {
        let (folder, name) = place?;
        self.library.edited.at(folder)?.tools.get(name)
    }

    /// Show the window, if open, inside `area`: under the button that opens
    /// and closes it.
    pub fn show(&mut self, ctx: &egui::Context, area: egui::Rect) {
        // Opened: another computer may have changed the library since.
        if self.open && !self.was_open {
            self.refresh();
        }
        self.was_open = self.open;
        if !self.open {
            return;
        }
        // A window inside the app's own, as Settings is, rather than an OS window:
        // a tiling window manager would tile an OS window beside the app.
        let screen = area.shrink(16.0);
        let mut open = true;
        egui::Window::new("Tool library")
            .id(egui::Id::new("camcraft-tool-manager"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(egui::vec2(1280.0, 720.0).min(screen.size()))
            .min_size(egui::vec2(940.0, 480.0).min(screen.size()))
            .max_size(screen.size())
            .constrain_to(screen)
            .show(ctx, |ui| self.ui(ui));
        if !open {
            self.save_library();
            if self.dirty() {
                self.closing = true;
            } else {
                self.open = false;
            }
        }
    }

    /// The whole manager, in `ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let was = self.selected.clone();
        // Before the search field is drawn, which has keys of its own.
        let key = list::keys(ui.ctx(), search_field(), false);
        let bar = egui::Frame::new()
            .fill(theme::egui_color(theme::surface_1()))
            .inner_margin(egui::Margin::symmetric(12, 8));
        egui::Panel::top("tools-top")
            .frame(bar)
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("tools-status")
            .frame(bar.inner_margin(egui::Margin::symmetric(12, 4)))
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("tools-folders")
            .resizable(true)
            .default_size(theme::SIDEBAR - 40.0)
            .min_size(160.0)
            .frame(bar.inner_margin(egui::Margin::symmetric(8, 8)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.folders(ui));
            });
        // Another tool, or none, chosen while a field is typed into: the one it
        // is of is drawn once more, for the field to take what is typed.
        let hold = self.selected != was
            && self.tool_at(was.as_ref()).is_some()
            && pending::under_way(&ctx);
        let chosen = hold.then(|| {
            pending::finish(&ctx, true);
            std::mem::replace(&mut self.selected, was.clone())
        });
        egui::Panel::right("tools-editor")
            .resizable(true)
            .default_size(theme::PANEL + 60.0)
            .min_size(theme::PANEL + 40.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::egui_color(theme::surface_1()))
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.editor(ui));
            });
        if let Some(to) = chosen {
            self.select(to);
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::egui_color(theme::bg()))
                    .inner_margin(egui::Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| self.table(ui, key));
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

    /// The library's name and count, the filter, and the two ways to add tools.
    /// A question waiting on an answer takes the row over, so it is not missed.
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
        if let Some(path) = self.confirm_delete.clone() {
            let n = self.library.edited.at(&path).map_or(0, Folder::count);
            let tools = if n == 1 { "tool" } else { "tools" };
            let question = format!(
                "Delete the folder {} and the {n} {tools} in it?",
                folder_label(&path)
            );
            widgets::diagnostic(ui, Level::Warn, &question, |ui| {
                if widgets::button(ui, Variant::Danger, Size::Sm, Some(Icon::Trash), "Delete")
                    .clicked()
                {
                    self.delete_folder(&path);
                    self.confirm_delete = None;
                }
                if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Keep it").clicked() {
                    self.confirm_delete = None;
                }
            });
            ui.add_space(theme::SPACE_3);
        }
        ui.horizontal(|ui| {
            ui.label(
                widgets::medium("Tool library", theme::TEXT_MD)
                    .family(egui::FontFamily::Name(theme::SEMIBOLD.into()))
                    .color(theme::egui_color(theme::text_1())),
            );
            widgets::tag(ui, &self.library.edited.count().to_string())
                .on_hover_text("tools in the library");
            ui.add_space(theme::SPACE_5);
            let width = (ui.available_width() - 400.0).clamp(160.0, 360.0);
            self.filters.search(ui, search_field(), width);
            let locked = is_system(&self.folder);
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
                ui.add_enabled_ui(!locked, |ui| {
                    if widgets::button(ui, Variant::Primary, Size::Md, Some(Icon::Plus), "New tool")
                        .on_hover_text("add a new tool to the folder shown")
                        .on_disabled_hover_text(LOCKED)
                        .clicked()
                    {
                        self.new_tool();
                    }
                    if widgets::button(
                        ui,
                        Variant::Secondary,
                        Size::Md,
                        Some(Icon::Upload),
                        "Import…",
                    )
                    .on_hover_text(
                        "Import tools into the folder shown, from a tool library CSV file as \
                             tool makers publish them",
                    )
                    .on_disabled_hover_text(LOCKED)
                    .clicked()
                    {
                        self.import_requested = true;
                    }
                });
            });
        });
    }

    /// Where the library is kept and whether it is saved, and the last thing that
    /// happened, on one quiet line at the bottom.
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
            if let Some(message) = &self.message {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let color = match message.level {
                        Level::Ok => theme::egui_color(theme::text_2()),
                        level => level.color(),
                    };
                    let label = ui.add(
                        egui::Label::new(egui::RichText::new(&message.text).color(color))
                            .truncate(),
                    );
                    if !message.detail.is_empty() {
                        label.on_hover_ui(|ui| {
                            for line in &message.detail {
                                ui.label(line);
                            }
                        });
                    }
                });
            }
        });
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let Some((folder, name)) = self.selected.clone() else {
            widgets::empty_state(
                ui,
                Icon::Search,
                "No tool selected",
                "Choose one from the list to see and change it.",
                |_| {},
            );
            return;
        };
        let Some(original) = self.selected_tool().cloned() else {
            self.select(None);
            return;
        };

        // Which tool this is: its folder, then its name, edited in place. A
        // name another tool of the folder has, or none, is refused in the
        // field, which says why.
        let locked = is_system(&folder);
        breadcrumb(ui, &folder);
        ui.horizontal(|ui| {
            let mut renamed = None;
            let width = ui.available_width() - 64.0;
            let library = &mut self.library;
            ui.add_enabled(
                !locked,
                field::checked(&name, |to| {
                    library.rename(&folder, &name, to)?;
                    renamed = Some(to.to_string());
                    Ok(())
                })
                .id(ui.id().with("tool name"))
                .font(egui::FontId::new(
                    theme::TEXT_MD,
                    egui::FontFamily::Name(theme::SEMIBOLD.into()),
                ))
                .width(width),
            );
            if let Some(new) = renamed {
                self.selected = Some((folder.clone(), new));
            }
        });
        if locked {
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                ui.label(widgets::hint_text(
                    "This is in the System library, so you can't change it.",
                ));
                if widgets::button(ui, Variant::Secondary, Size::Sm, Some(Icon::Copy), COPY_OUT)
                    .on_hover_text(copy_out_hint(&self.own_folder()))
                    .clicked()
                {
                    self.duplicate(&folder, &name);
                }
            });
        }
        // Where it is loaded, which its machine says: shown, never set here.
        let loaded = loaded_on(&self.loaded_in, &name, &original);
        if !loaded.is_empty() {
            ui.add_space(theme::SPACE_2);
            ui.horizontal_wrapped(|ui| {
                ui.label(widgets::hint_text("Loaded as"));
                for (machine, n) in loaded {
                    widgets::tag(ui, &format!("T{n} on {machine}")).on_hover_text(
                        "You change this in the machine library, on the machine's Tools tab.",
                    );
                }
            });
        }
        ui.add_space(theme::SPACE_3);
        paint_tool(ui, &original, None, self.measure);
        ui.add_space(theme::SPACE_3);

        let mut tool = original.clone();
        tool_fields(ui, &mut tool, self.measure, !locked, &self.work_for);
        // The edit lands under whatever name the tool has now.
        if tool != original
            && !locked
            && let Some((folder, key)) = self.selected.clone()
            && let Some(slot) = self
                .library
                .edit()
                .at_mut(&folder)
                .and_then(|f| f.tools.get_mut(&key))
        {
            *slot = tool;
        }
    }
}

/// The search field's name, to know when the keyboard is in it.
fn search_field() -> egui::Id {
    egui::Id::new("tool library search")
}

/// Where a folder is: `Library / machine_01 / flat`, the last part brightest.
fn breadcrumb(ui: &mut egui::Ui, path: &[String]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        let parts = std::iter::once("Library").chain(path.iter().map(String::as_str));
        let last = path.len();
        for (i, part) in parts.enumerate() {
            if i > 0 {
                ui.label(
                    widgets::mono("/", theme::TEXT_SM).color(theme::egui_color(theme::text_4())),
                );
            }
            let color = if i == last {
                theme::text_2()
            } else {
                theme::text_3()
            };
            ui.label(widgets::mono(part, theme::TEXT_SM).color(theme::egui_color(color)));
        }
    });
}

/// A library path, with the home folder as `~`, to fit on the status line: the
/// tool library's and the machine library's.
pub(crate) fn short_path(path: &Path) -> String {
    let full = path.display().to_string();
    match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        Some(home) => {
            let home = home.to_string_lossy();
            match full.strip_prefix(home.as_ref()) {
                Some(rest) if !home.is_empty() => format!("~{rest}"),
                _ => full,
            }
        }
        None => full,
    }
}
