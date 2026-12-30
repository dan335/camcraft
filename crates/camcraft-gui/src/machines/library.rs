//! What the machine library's edits do to it, drawn or not: saving it, and
//! making, copying, renaming and removing machines, the System machines kept
//! as they are.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use camcraft_job::{Machine, TableTool};
use camcraft_session::library::machines::{MachineLibrary, clear_repeated_ids};
use camcraft_session::library::shared::Kept;
use camcraft_session::library::{free_name, new_id};

use super::{LOCKED, MachineManager, Said, Which, tool_table};
use crate::undo::Edited;
use camcraft_ui::widgets::Level;

/// The library at `path` and its file as read: an empty library where there
/// is no file yet.
pub(super) fn read(path: PathBuf) -> Result<(MachineLibrary, Kept), String> {
    let file = Kept::read(path).map_err(|e| e.to_string())?;
    let library = match file.text() {
        Some(text) => MachineLibrary::from_text(text, file.path()).map_err(|e| e.to_string())?,
        None => MachineLibrary::default(),
    };
    Ok((library, file))
}

/// What to say of the machines read as having no id, `repeated`, where any
/// were: two machines of a file edited by hand had one.
pub(super) fn repeated_said(repeated: &[String]) -> Option<Said> {
    (!repeated.is_empty()).then(|| Said {
        level: Level::Warn,
        text: format!(
            "given an id another machine has, so read as having none: {}",
            repeated.join(", ")
        ),
    })
}

/// The person's machines as edited, kept as a job's edits are, to undo and
/// redo ([decision 0019]).
///
/// [decision 0019]: ../../../../docs/decisions/0019-undo.md
impl Edited<BTreeMap<String, Machine>> {
    /// Rename machine `from` to `to`.
    pub(super) fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        if to.is_empty() {
            return Err("a machine needs a name".into());
        }
        if to == from {
            return Ok(());
        }
        if self.edited.contains_key(to) {
            return Err(format!("there is already a machine called '{to}'"));
        }
        let machine = self
            .edit()
            .remove(from)
            .ok_or_else(|| format!("no machine called '{from}'"))?;
        self.edit().insert(to.to_string(), machine);
        Ok(())
    }
}

impl MachineManager {
    /// Save the library if an edit has landed since it was last saved, or
    /// tried, and the edits can be kept: every machine checks clean. The
    /// window does this itself as edits finish; the app calls it too, on the
    /// way out.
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
        } else if let Some(file) = &mut self.file {
            let lib = MachineLibrary {
                machines: self.library.edited.clone(),
            };
            // Written only over what was read here: a folder several
            // computers share may hold another's changes by now.
            match lib.text_at(file.path()) {
                Ok(text) => file.write(&text).err().map(|e| e.to_string()),
                Err(e) => Some(e.to_string()),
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

    /// Where the library's file is, where there is somewhere to keep it.
    pub fn path(&self) -> Option<&Path> {
        self.file.as_ref().map(Kept::path)
    }

    /// Show `library`, read from `file`, in place of the one showing: nothing
    /// of the old one is selected or to be undone.
    fn take(&mut self, mut library: MachineLibrary, file: Kept) {
        let repeated = clear_repeated_ids(&mut library.machines);
        self.library = Edited::new(library.machines);
        self.file = Some(file);
        self.library_error = None;
        self.library_unsaved = None;
        self.select(None);
        self.closing = false;
        self.message = repeated_said(&repeated);
    }

    /// Read the library from its file again, whatever has been edited since:
    /// what another computer wrote, or what could not be read before.
    pub fn reload(&mut self) {
        let Some(path) = self.path().map(Path::to_path_buf) else {
            return;
        };
        match read(path) {
            Ok((library, file)) => {
                self.take(library, file);
                self.message
                    .get_or_insert_with(|| Said::ok("read again from its file".into()));
            }
            Err(e) => self.library_error = Some(e),
        }
    }

    /// Read the library again if its file has changed since it was read or
    /// written here and nothing edited here would be lost: what another
    /// computer wrote to a folder they share. Asked as the window opens and
    /// as the app comes to the front, not every frame: a network folder is
    /// slow to answer.
    pub fn refresh(&mut self) {
        if self.dirty() || self.library_error.is_some() {
            return;
        }
        if self.file.as_ref().is_some_and(Kept::changed) {
            self.reload();
        }
    }

    /// Save what is edited where the library is kept now, and say why not
    /// where it cannot be: before it is kept somewhere else.
    pub fn save_before_leaving(&mut self) -> Result<(), String> {
        // Looked at again, so what is edited is saved where it was kept first.
        let _ = self.library.edit();
        self.save_library();
        if self.dirty() && self.library_error.is_none() {
            return Err(format!(
                "the machine library has changes that could not be saved where it is now: {}",
                self.library_unsaved.as_deref().unwrap_or("not saved")
            ));
        }
        Ok(())
    }

    /// Keep the library at `path` from now on: what is there is the library,
    /// an empty one where there is no file yet ([`camcraft_session::library::shared`]
    /// fills a folder before). Call [`Self::save_before_leaving`] first.
    /// Nothing changes where the file there cannot be read, and why is said.
    pub fn keep_at(&mut self, path: Option<PathBuf>) -> Result<(), String> {
        if path.as_deref() == self.path() {
            return Ok(());
        }
        let Some(path) = path else {
            self.file = None;
            self.library_error =
                Some(camcraft_session::library::machines::MachineLibraryError::NoHome.to_string());
            return Ok(());
        };
        let (library, file) = read(path.clone())
            .map_err(|e| format!("the machine library stays where it is: {e}"))?;
        self.take(library, file);
        self.message = Some(Said::ok(format!("kept in {}", path.display())));
        Ok(())
    }

    /// Load `tool`, of the tool library, in the person's machine `machine`:
    /// under `under` in its tool table, in place of the tool there, or, for
    /// none, under the next number. One step to undo, and said; refused, and
    /// said, where the table has that tool already.
    pub fn load_tool(&mut self, machine: &str, under: Option<u32>, tool: TableTool) {
        let Some(m) = self.library.edited.get(machine) else {
            return;
        };
        let name = tool.name.clone();
        let mut table = m.tool_table.clone();
        self.message = Some(match tool_table::load(&mut table, under, tool) {
            Ok(n) => {
                if let Some(m) = self.library.edit().get_mut(machine) {
                    m.tool_table = table;
                }
                self.library.checkpoint();
                self.save_library();
                Said::ok(format!("'{name}' is now T{n} on {machine}"))
            }
            Err(why) => Said::err(why),
        });
    }

    /// Give the person's machine `name` an id where it has none, for a job
    /// to follow it: as no edit to undo, so no undo takes it away and leaves
    /// the job's copy of nothing. Saved as an edit is, by the next
    /// [`MachineManager::save_library`]. Its id; none where there is no such
    /// machine, or the library could not be read.
    pub fn give_id(&mut self, name: &str) -> Option<String> {
        if self.library_error.is_some() {
            return None;
        }
        if let Some(id) = &self.library.edited.get(name)?.id {
            return Some(id.clone());
        }
        let id = new_id();
        self.library.amend(|lib| {
            if let Some(m) = lib.get_mut(name)
                && m.id.is_none()
            {
                m.id = Some(id.clone());
            }
        });
        Some(id)
    }

    /// Open the window on the machine whose id is `id`. Whether there is one.
    pub fn show_id(&mut self, id: &str) -> bool {
        let mine = self
            .library
            .edited
            .iter()
            .find(|(_, m)| m.id.as_deref() == Some(id))
            .map(|(n, _)| Which::Mine(n.clone()));
        let which = mine.or_else(|| {
            self.system
                .iter()
                .find(|(_, m)| m.id.as_deref() == Some(id))
                .map(|(n, _)| Which::System((*n).to_string()))
        });
        let Some(which) = which else {
            return false;
        };
        self.select(Some(which));
        self.open = true;
        true
    }

    /// Open the window on a new machine, for a job to use once the window is
    /// closed. Its id; none, and the window says why, where the library could
    /// not be read.
    pub fn make_for_a_job(&mut self) -> Option<String> {
        self.open = true;
        if self.library_error.is_some() {
            return None;
        }
        self.new_machine();
        self.message = Some(Said::ok(
            "Set up this machine, then close this window. The job then uses it.".into(),
        ));
        let Some(Which::Mine(name)) = &self.selected else {
            return None;
        };
        self.library.edited.get(name)?.id.clone()
    }

    /// The name now of the person's machine whose id is `id`.
    pub fn name_of(&self, id: &str) -> Option<String> {
        let mut all = self.library.edited.iter();
        all.find(|(_, m)| m.id.as_deref() == Some(id))
            .map(|(n, _)| n.clone())
    }

    /// A new machine, with nothing said of it yet, to fill in.
    pub(super) fn new_machine(&mut self) {
        let name = free_name("machine", &self.library.edited);
        let machine = Machine {
            id: Some(new_id()),
            ..Machine::default()
        };
        self.library.edit().insert(name.clone(), machine);
        self.select(Some(Which::Mine(name)));
        self.focus_name = true;
    }

    /// A copy of a machine to change: of one of the person's beside it, or of
    /// a System machine into their library.
    pub(super) fn duplicate(&mut self, which: &Which) {
        let (machine, base) = match which {
            Which::Mine(name) => match self.library.edited.get(name) {
                Some(m) => (m.clone(), format!("{name}-copy")),
                None => return,
            },
            Which::System(name) => match self.system_machine(name) {
                Some(m) => (m.clone(), name.clone()),
                None => return,
            },
        };
        let as_name = free_name(&base, &self.library.edited);
        // Another machine: an id of its own.
        let machine = Machine {
            id: Some(new_id()),
            ..machine
        };
        self.library.edit().insert(as_name.clone(), machine);
        if let Which::System(name) = which {
            self.message = Some(Said::ok(if as_name == *name {
                format!("copied '{name}' to your machines")
            } else {
                format!("copied '{name}' to your machines as '{as_name}'")
            }));
        }
        self.select(Some(Which::Mine(as_name)));
    }

    /// Take machine `which` out of the library; a System machine stays.
    pub(super) fn delete(&mut self, which: &Which) {
        match which {
            Which::Mine(name) => {
                self.library.edit().remove(name);
                if self.selected.as_ref() == Some(which) {
                    self.select(None);
                }
                self.message = Some(Said::ok(format!("deleted '{name}'")));
            }
            Which::System(_) => self.message = Some(Said::err(LOCKED.into())),
        }
    }

    /// Rename the person's machine `from` to `to`, and keep it selected; or
    /// say why not.
    pub(super) fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        self.library.rename(from, to)?;
        self.selected = Some(Which::Mine(to.trim().to_string()));
        Ok(())
    }
}
