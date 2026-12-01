//! What the machine library's edits do to it, drawn or not: saving it, and
//! making, copying, renaming and removing machines, the System machines kept
//! as they are.

use std::collections::BTreeMap;

use camcraft_core::job::Machine;
use camcraft_session::library::free_name;
use camcraft_session::library::machines::MachineLibrary;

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

    /// A new machine, with nothing said of it yet, to fill in.
    pub(super) fn new_machine(&mut self) {
        let name = free_name("machine", &self.library.edited);
        self.library.edit().insert(name.clone(), Machine::default());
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
