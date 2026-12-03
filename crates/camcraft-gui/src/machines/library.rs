//! What the machine library's edits do to it, drawn or not: saving it, and
//! making, copying, renaming and removing machines, the System machines kept
//! as they are.

use std::collections::BTreeMap;

use camcraft_core::job::Machine;
use camcraft_session::library::machines::MachineLibrary;
use camcraft_session::library::{free_name, new_id};

use super::{LOCKED, MachineManager, Said, Which};
use crate::undo::Edited;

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
        } else if let Some(path) = self.library_path.clone() {
            let lib = MachineLibrary {
                machines: self.library.edited.clone(),
            };
            lib.save(&path).err().map(|e| e.to_string())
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

    /// Add `machine`, a job's, to the person's machines, as an edit of the
    /// library, under its name `hint` or a free one, and save it: with its
    /// own id where it has one no machine of the library has, so the job's
    /// copy follows it as it is, or else a new one. Its name and id there;
    /// none where the library could not be read.
    pub fn add(&mut self, hint: &str, machine: &Machine) -> Option<(String, String)> {
        if self.library_error.is_some() {
            return None;
        }
        let taken = |id: &String| {
            self.library
                .edited
                .values()
                .chain(self.system.iter().map(|(_, m)| m))
                .any(|m| m.id.as_ref() == Some(id))
        };
        let id = machine
            .id
            .clone()
            .filter(|id| !taken(id))
            .unwrap_or_else(new_id);
        let name = free_name(hint, &self.library.edited);
        let machine = Machine {
            id: Some(id.clone()),
            ..machine.clone()
        };
        self.library.edit().insert(name.clone(), machine);
        self.library.checkpoint();
        self.save_library();
        self.message = Some(Said::ok(format!("added '{name}' from a job")));
        Some((name, id))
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

    /// Rename the person's machine `from` to `to`, and keep it selected.
    pub(super) fn rename(&mut self, from: &str, to: &str) {
        match self.library.rename(from, to) {
            Ok(()) => {
                let to = to.trim().to_string();
                self.selected = Some(Which::Mine(to.clone()));
                self.name_buffer = to;
            }
            Err(e) => {
                self.message = Some(Said::err(e));
                self.name_buffer = from.to_string();
            }
        }
    }
}
