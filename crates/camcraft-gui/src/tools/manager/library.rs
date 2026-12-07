//! What the manager's edits do to the library, drawn or not: saving it, bringing
//! a tool library CSV in, and making, copying, moving and removing tools and
//! folders, the System library's kept as they are.

use std::path::Path;

use camcraft_core::job::ToolSpec;
use camcraft_session::library::system::{add_system, is_system};
use camcraft_session::library::{
    Folder, FolderPath, Library, folder_label, free_name, library_path_in, new_id, tool_csv,
};

use super::{LOCKED, Message, ToolManager};
use crate::ui::widgets::Level;
use crate::undo::Edited;

/// Why a library is not written over a file changed since it was read here.
const CHANGED_ELSEWHERE: &str = "its file has been changed since it was read here, by another \
                                 computer or by hand, so it is not written over; read it again";

/// "1 tool", "3 tools".
fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The tool library as edited: its folders and tools, kept as a job's edits
/// are, to undo and redo ([decision 0019]).
///
/// [decision 0019]: ../../../../../docs/decisions/0019-undo.md
impl Edited<Folder> {
    /// Rename a tool within its folder.
    pub(super) fn rename(&mut self, folder: &[String], from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        if to.is_empty() {
            return Err("a tool needs a name".into());
        }
        if to == from {
            return Ok(());
        }
        let tools = &mut self
            .edit()
            .at_mut(folder)
            .ok_or_else(|| format!("there is no folder {}", folder_label(folder)))?
            .tools;
        if tools.contains_key(to) {
            return Err(format!("there is already a tool called '{to}' here"));
        }
        let tool = tools
            .remove(from)
            .ok_or_else(|| format!("no tool called '{from}'"))?;
        tools.insert(to.to_string(), tool);
        Ok(())
    }

    /// A tool number none of the person's own tools uses yet. The System
    /// library's numbers are its own, and do not push theirs up.
    pub(super) fn next_number(&self) -> u32 {
        self.edited
            .walk()
            .iter()
            .filter(|(f, _, _)| !is_system(f))
            .map(|(_, _, t)| t.number)
            .max()
            .unwrap_or(0)
            + 1
    }
}

impl ToolManager {
    /// Save the library if an edit has landed since it was last saved, or tried,
    /// and the edits can be kept. The manager does this itself as edits finish;
    /// the app calls it too, on the way out.
    pub fn save_library(&mut self) {
        if !self.library.take_touched() {
            return;
        }
        if !self.library.dirty() {
            self.library_unsaved = None;
            return;
        }
        let why = if self.library_error.is_some() {
            // Writing now would replace the file that failed to load with only
            // what has been added since.
            Some("the library file could not be read, so it is not written over".into())
        } else if let Some(path) = self.library_path.clone() {
            let lib = Library {
                root: self.library.edited.clone(),
            };
            // Written only over what was read here: a folder several
            // computers share may hold another's changes by now.
            match Library::text_at(&path) {
                Err(e) => Some(e.to_string()),
                Ok(now) if now != self.on_disk => Some(CHANGED_ELSEWHERE.into()),
                Ok(_) => match lib.save_text(&path) {
                    Ok(text) => {
                        self.on_disk = Some(text);
                        None
                    }
                    Err(e) => Some(e.to_string()),
                },
            }
        } else {
            Some("there is nowhere to keep the library".into())
        };
        if why.is_none() {
            self.library.saved();
        }
        self.library_unsaved = why;
    }

    /// Whether anything is unsaved.
    pub fn dirty(&self) -> bool {
        self.library.dirty()
    }

    /// The folder the person keeps the library in, where they chose one.
    pub fn kept_in(&self) -> Option<&Path> {
        self.kept_in.as_deref()
    }

    /// Show `library`, read from text `on_disk`, in place of the one showing:
    /// nothing of the old one is selected, shown or to be undone.
    fn take(&mut self, library: Library, on_disk: Option<String>) {
        let (root, repeated) = as_read(library);
        self.library = Edited::new(root);
        self.on_disk = on_disk;
        self.library_error = None;
        self.library_unsaved = None;
        self.folder.clear();
        self.own_folder.clear();
        self.select(None);
        self.renaming = None;
        self.confirm_delete = None;
        self.closing = false;
        self.say_repeated(&repeated);
    }

    /// Say which tools were read as having no id, `repeated`,
    /// where any were: two tools of a file edited by hand had one.
    pub(super) fn say_repeated(&mut self, repeated: &[String]) {
        if !repeated.is_empty() {
            self.message = Some(Message {
                level: Level::Warn,
                text: format!(
                    "{} given an id another tool has: read as having none · hover for which",
                    count(repeated.len(), "tool")
                ),
                detail: repeated.to_vec(),
            });
        }
    }

    /// The library jobs' tools follow, as its last finished edit left it:
    /// `None` where it could not be read, when none follows it.
    pub fn followed(&self) -> Option<&Folder> {
        self.library_error
            .is_none()
            .then_some(self.library.settled())
    }

    /// An edit finished, as the app sees it, the window open or not: one
    /// step to undo, and what jobs follow.
    pub fn settle(&mut self) {
        self.library.checkpoint();
    }

    /// Give tool `name` of the folder at `folder` an id where it has none,
    /// for a job to follow it: as no edit to undo, so no undo takes it away
    /// and leaves the job's copy of nothing. Saved as an edit is, by the next
    /// [`ToolManager::save_library`], so several given at once are written
    /// once. Its id; none where there is no such tool, or the library could
    /// not be read, when nothing given could be kept.
    pub fn give_id(&mut self, folder: &[String], name: &str) -> Option<String> {
        if self.library_error.is_some() {
            return None;
        }
        let tool = self.library.edited.at(folder)?.tools.get(name)?;
        if let Some(id) = &tool.id {
            return Some(id.clone());
        }
        let id = new_id();
        self.library.amend(|lib| {
            if let Some(t) = lib.tool_mut(folder, name)
                && t.id.is_none()
            {
                t.id = Some(id.clone());
            }
        });
        Some(id)
    }

    /// Give the tool whose id is `id` tool number `number`, as an edit of the
    /// library, and save it: the jobs that follow it follow. Whether it could
    /// be: a System library bit cannot be changed.
    pub fn renumber(&mut self, id: &str, number: u32) -> bool {
        let Some((folder, name, _)) = self.library.edited.find_id(id) else {
            return false;
        };
        if is_system(&folder) {
            return false;
        }
        let name = name.to_string();
        if let Some(t) = self.library.edit().tool_mut(&folder, &name) {
            t.number = number;
        }
        self.library.checkpoint();
        self.save_library();
        true
    }

    /// Open the window on the tool whose id is `id`, selected in its folder.
    /// Whether there is one.
    pub fn show_id(&mut self, id: &str) -> bool {
        let Some((folder, name, _)) = self.library.edited.find_id(id) else {
            return false;
        };
        let name = name.to_string();
        self.folder.clone_from(&folder);
        if !is_system(&folder) {
            self.own_folder.clone_from(&folder);
        }
        self.select(Some((folder, name)));
        self.open = true;
        true
    }

    /// Read the library from its file again, whatever has been edited since:
    /// what another computer wrote, or what could not be read before.
    pub fn reload(&mut self) {
        let Some(path) = self.library_path.clone() else {
            return;
        };
        match Library::read(&path) {
            Ok((library, text)) => {
                self.take(library, text);
                self.message = Some(Message::ok("read again from its file".into()));
            }
            Err(e) => self.library_error = Some(e.to_string()),
        }
    }

    /// Read the library again if its file has changed since it was read or
    /// written here and nothing edited here would be lost: what another
    /// computer wrote to a folder they share. Asked as the window or a tool
    /// picker opens, not every frame: a network folder is slow to answer.
    pub fn refresh(&mut self) {
        if self.dirty() || self.library_error.is_some() {
            return;
        }
        let Some(path) = self.library_path.clone() else {
            return;
        };
        if Library::text_at(&path).is_ok_and(|now| now != self.on_disk) {
            self.reload();
        }
    }

    /// Keep the library in `folder` from now on, or where it is kept when no
    /// folder is chosen. A library already there is the one used, so a second
    /// computer pointed at a shared folder reads what the first put there; a
    /// folder with none gets this one. What is edited is saved where it was
    /// kept first. Nothing changes if it cannot be done, and why is said.
    pub fn keep_in(&mut self, folder: Option<&Path>) -> Result<(), String> {
        let path = library_path_in(folder).map_err(|e| e.to_string())?;
        if self.library_path.as_deref() == Some(path.as_path()) {
            self.kept_in = folder.map(Path::to_path_buf);
            return Ok(());
        }
        // Looked at again, so what is edited is saved where it was kept first.
        let _ = self.library.edit();
        self.save_library();
        if self.dirty() && self.library_error.is_none() {
            return Err(format!(
                "the library has changes that could not be saved where it is now: {}",
                self.library_unsaved.as_deref().unwrap_or("not saved")
            ));
        }
        let said = match Library::read(&path).map_err(|e| e.to_string())? {
            (library, Some(text)) => {
                self.take(library, Some(text));
                format!("using the library already in {}", path.display())
            }
            (_, None) => {
                let own = Library {
                    root: self.library.edited.clone(),
                };
                let text = own.save_text(&path).map_err(|e| e.to_string())?;
                self.on_disk = Some(text);
                self.library.saved();
                self.library_error = None;
                self.library_unsaved = None;
                format!("the library is now kept in {}", path.display())
            }
        };
        self.library_path = Some(path);
        self.kept_in = folder.map(Path::to_path_buf);
        self.message = Some(Message::ok(said));
        Ok(())
    }

    /// Bring the tools in the tool library CSV at `path` into the folder
    /// showing. A tool already there gets the file's presets beside its own.
    pub fn import_csv(&mut self, path: &Path) {
        if is_system(&self.folder) {
            self.message = Some(Message::err(LOCKED.into()));
            return;
        }
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.message = Some(Message::err(format!("{}: {e}", path.display())));
                return;
            }
        };
        let imported = match tool_csv::import(&text) {
            Ok(i) => i,
            Err(e) => {
                self.message = Some(Message::err(format!("{}: {e}", path.display())));
                return;
            }
        };
        let Some(folder) = self.library.edit().at_mut(&self.folder) else {
            return;
        };
        let merged = tool_csv::merge(folder, imported.tools);
        // Counts on the status bar, which has room for little; each tool and
        // each skip by name on its hover.
        let mut said = Vec::new();
        let mut detail = Vec::new();
        if !merged.added.is_empty() {
            said.push(format!("{} added", count(merged.added.len(), "tool")));
            detail.push(format!("added {}", merged.added.join(", ")));
        }
        let grown = merged.extended.iter().filter(|(_, n)| *n > 0).count();
        if grown > 0 {
            said.push(format!("presets added to {}", count(grown, "tool")));
        }
        let already = merged.extended.len() - grown;
        if already > 0 {
            said.push(format!("{} already there", count(already, "tool")));
        }
        for (name, n) in &merged.extended {
            detail.push(match n {
                0 => format!("'{name}' already has these presets"),
                1 => format!("added 1 preset to '{name}'"),
                n => format!("added {n} presets to '{name}'"),
            });
        }
        if !imported.skipped.is_empty() {
            said.push(format!("{} skipped", imported.skipped.len()));
            detail.extend(imported.skipped.iter().map(|s| format!("skipped {s}")));
        }
        if said.is_empty() {
            said.push("no tools in it".into());
        }
        let file = path.file_name().map_or_else(
            || path.display().to_string(),
            |f| f.to_string_lossy().into_owned(),
        );
        let more = if detail.is_empty() {
            ""
        } else {
            " · hover for details"
        };
        // Rows it could not take are worth a look, but the rest came in.
        let level = if imported.skipped.is_empty() {
            Level::Ok
        } else {
            Level::Warn
        };
        self.message = Some(Message {
            level,
            text: format!("{file}: {}{more}", said.join(", ")),
            detail,
        });
        let first = merged
            .added
            .first()
            .or_else(|| merged.extended.first().map(|(n, _)| n))
            .cloned();
        if let Some(name) = first {
            self.select(Some((self.folder.clone(), name)));
        }
    }

    pub(super) fn new_folder(&mut self, parent: &[String]) {
        let taken: Vec<String> = self
            .library
            .edited
            .at(parent)
            .map(|f| f.folders.keys().cloned().collect())
            .unwrap_or_default();
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    "New folder".to_string()
                } else {
                    format!("New folder {n}")
                }
            })
            .find(|n| !taken.contains(n))
            .unwrap_or_default();
        match self.library.edit().create(parent, &name) {
            Ok(path) => {
                self.folder = path.clone();
                self.own_folder = path.clone();
                self.select(None);
                self.renaming = Some((path, name));
            }
            Err(e) => self.message = Some(Message::err(e.to_string())),
        }
    }

    pub(super) fn delete_folder(&mut self, path: &[String]) {
        match self.library.edit().remove(path) {
            Ok(_) => {
                if self.folder.starts_with(path) {
                    self.folder = path
                        .split_last()
                        .map(|(_, p)| p.to_vec())
                        .unwrap_or_default();
                }
                if self
                    .selected
                    .as_ref()
                    .is_some_and(|(f, _)| f.starts_with(path))
                {
                    self.select(None);
                }
            }
            Err(e) => self.message = Some(Message::err(e.to_string())),
        }
    }

    /// Move a tool to folder `to`; a System library bit is copied there instead.
    pub(super) fn move_tool(&mut self, from: &[String], name: &str, to: &[String]) {
        if from == to {
            return;
        }
        if is_system(to) {
            self.message = Some(Message::err(LOCKED.into()));
            return;
        }
        if is_system(from) {
            self.copy_tool(from, name, to);
            return;
        }
        match self.library.edit().move_tool(from, name, to) {
            Ok(as_name) => {
                let was = self
                    .selected
                    .as_ref()
                    .is_some_and(|(f, n)| f.as_slice() == from && n == name);
                if was {
                    self.select(Some((to.to_vec(), as_name.clone())));
                }
                self.message = Some(Message::ok(format!(
                    "moved '{name}' to {} as '{as_name}'",
                    folder_label(to)
                )));
            }
            Err(e) => self.message = Some(Message::err(e.to_string())),
        }
    }

    pub(super) fn new_tool(&mut self) {
        if is_system(&self.folder) {
            self.message = Some(Message::err(LOCKED.into()));
            return;
        }
        let number = self.library.next_number();
        let Some(here) = self.library.edit().at_mut(&self.folder) else {
            return;
        };
        let name = free_name("tool", &here.tools);
        let mut tool = ToolSpec {
            id: Some(new_id()),
            number,
            ..ToolSpec::default()
        };
        // Made while a job in a metal is open, it turns as the metal wants
        // on its machine, not at a router's speed.
        if let Some(rpm) = self.work_for.work_out(&tool).and_then(|w| w.preset.rpm) {
            tool.rpm = rpm;
        }
        here.tools.insert(name.clone(), tool);
        self.select(Some((self.folder.clone(), name)));
    }

    /// A copy of a tool beside it; a System library bit's copy goes to the
    /// person's own folder instead.
    pub(super) fn duplicate(&mut self, folder: &[String], name: &str) {
        if is_system(folder) {
            let to = self.own_folder();
            self.copy_tool(folder, name, &to);
            return;
        }
        let number = self.library.next_number();
        let Some(here) = self.library.edit().at_mut(folder) else {
            return;
        };
        let Some(tool) = here.tools.get(name).cloned() else {
            return;
        };
        let copy = free_name(&format!("{name}-copy"), &here.tools);
        // Another tool: an id of its own.
        let tool = ToolSpec {
            id: Some(new_id()),
            number,
            ..tool
        };
        here.tools.insert(copy.clone(), tool);
        self.select(Some((folder.to_vec(), copy)));
    }

    /// The folder a System library bit is copied to: the last of the person's own
    /// shown, while it is still there, or else the top of the library.
    pub(super) fn own_folder(&self) -> FolderPath {
        if !is_system(&self.own_folder) && self.library.edited.at(&self.own_folder).is_some() {
            self.own_folder.clone()
        } else {
            Vec::new()
        }
    }

    /// Copy tool `name` of `from` into folder `to` under a free name and the next
    /// tool number, and show it there.
    fn copy_tool(&mut self, from: &[String], name: &str, to: &[String]) {
        let Some(tool) = self
            .library
            .edited
            .at(from)
            .and_then(|f| f.tools.get(name))
            .cloned()
        else {
            return;
        };
        let number = self.library.next_number();
        let Some(there) = self.library.edit().at_mut(to) else {
            return;
        };
        let as_name = free_name(name, &there.tools);
        // The person's own now, another tool than the bit: an id of its own.
        let tool = ToolSpec {
            id: Some(new_id()),
            number,
            ..tool
        };
        there.tools.insert(as_name.clone(), tool);
        let said = if as_name == name {
            format!("copied '{name}' to {} as T{number}", folder_label(to))
        } else {
            format!(
                "copied '{name}' to {} as '{as_name}', T{number}",
                folder_label(to)
            )
        };
        self.message = Some(Message::ok(said));
        self.folder = to.to_vec();
        self.own_folder = to.to_vec();
        self.select(Some((to.to_vec(), as_name)));
    }

    pub(super) fn delete(&mut self, folder: &[String], name: &str) {
        if is_system(folder) {
            self.message = Some(Message::err(LOCKED.into()));
            return;
        }
        if let Some(here) = self.library.edit().at_mut(folder) {
            here.tools.remove(name);
        }
        self.select(None);
    }
}

/// The person's tools of `library` with the System library beside them, as
/// the manager keeps them, and those read as having no id, with their
/// folders, as two had one ([`Folder::clear_repeated_ids`]).
pub(super) fn as_read(library: Library) -> (Folder, Vec<String>) {
    let mut root = library.root;
    let repeated = root.clear_repeated_ids();
    add_system(&mut root);
    (root, repeated)
}

/// Two machines' folders of tools, for pictures and tests.
#[cfg(test)]
pub(super) fn fill_for_snapshot(root: &mut Folder) {
    use camcraft_core::job::ToolKind;
    let tool = |kind, diameter: f64, number, comment: &str| ToolSpec {
        kind,
        diameter,
        number,
        comment: comment.into(),
        flutes: Some(2),
        stickout: Some(diameter * 4.0),
        ..ToolSpec::default()
    };
    for (machine, first) in [("machine_01", 1), ("machine_02", 11)] {
        let m = root.create(&[], machine).unwrap_or_default();
        let flat = root.create(&m, "flat").unwrap_or_default();
        let ball = root.create(&m, "ball").unwrap_or_default();
        if let Some(f) = root.at_mut(&flat) {
            f.tools.insert(
                "flat-6".into(),
                tool(ToolKind::Flat, 6.0, first, "6mm flat"),
            );
            f.tools.insert(
                "flat-3".into(),
                tool(ToolKind::Flat, 3.0, first + 1, "3mm flat"),
            );
        }
        if let Some(f) = root.at_mut(&ball) {
            f.tools.insert(
                "ball-6".into(),
                tool(ToolKind::Ball, 6.0, first + 2, "6mm ball"),
            );
        }
    }
}
