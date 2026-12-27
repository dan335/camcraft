//! The shared folder in the app ([decision 0092]): one folder, chosen in
//! Settings, for the tool and machine libraries, the themes and the
//! [`Preferences`], so every computer that uses it has the same. Where each
//! file goes and the rules each is kept by are
//! [`camcraft_session::library::shared`]'s; this keeps the app on them.
//!
//! - As the app starts, and whenever Settings chooses another folder or none,
//!   each is placed: in the folder where it is there, filled first with what
//!   it lacks from where each was kept until then; on this computer where it
//!   is not, or none is chosen. A library with edits that cannot be saved
//!   where it is now is not moved, and a folder chosen then is not taken up.
//! - As the app comes to the front, and as Settings opens, the folder is
//!   looked at again: gone, each goes back to this computer's own copy, and
//!   the Log says so; back, the folder's files are used again, and what was
//!   changed here meanwhile stays in this computer's copies, never written
//!   over them. There, a library or the preferences another computer changed
//!   are read again, where nothing changed here waits to be saved.
//! - A preference changed here is written to the folder once editing settles,
//!   only over what was read; where another computer changed them since, its
//!   are taken with this one's changes on top ([`Preferences::merge`]).
//!
//! [decision 0092]: ../../../docs/decisions/0092-the-shared-folder.md

use std::path::PathBuf;

use camcraft_session::library::shared::{Kept, KeptError, Places, Reach, fill};

use crate::document::Level;
use crate::machines::MachineManager;
use crate::settings::{Preferences, Settings};
use crate::tools::manager::ToolManager;
use crate::ui::widgets;

/// Where everything the shared folder may hold is kept now.
#[derive(Debug)]
pub struct Shared {
    /// The folder chosen when everything was last placed.
    chosen: Option<PathBuf>,
    /// Whether it was there then.
    reach: Reach,
    /// Where each is kept.
    places: Places,
    /// Where each is kept on this computer.
    own: Places,
    /// The preferences' file in the folder, as last read or written here;
    /// none where the folder is not used, or its file could not be read.
    file: Option<Kept>,
    /// The preferences it held then.
    written: Option<Preferences>,
    /// Whether the app's window had the keyboard last frame, and Settings
    /// was open: to tell when to look at the folder again.
    focused: bool,
    settings_open: bool,
}

impl Default for Shared {
    /// Nothing chosen: everything on this computer.
    fn default() -> Self {
        Self {
            chosen: None,
            reach: Reach::Unchosen,
            places: Places::this_computers(),
            own: Places::this_computers(),
            file: None,
            written: None,
            focused: true,
            settings_open: false,
        }
    }
}

/// Something to put in the app's Log.
pub type Said = (Level, String);

impl Shared {
    /// As the app starts, with `settings` as this computer remembers them:
    /// placed in the folder they choose, or on this computer. The libraries
    /// are opened where [`Self::places`] says.
    pub fn start(settings: &mut Settings, said: &mut Vec<Said>) -> Self {
        Self::default().started(settings, said)
    }

    /// [`Self::start`], this computer's own places `own`.
    #[cfg(test)]
    fn with_own(own: Places) -> Self {
        Self {
            places: own.clone(),
            own,
            ..Self::default()
        }
    }

    /// Placed as `settings` choose, as the app starts.
    fn started(mut self, settings: &mut Settings, said: &mut Vec<Said>) -> Self {
        let reach = Reach::of(settings.shared_folder.as_deref());
        self.place_files(settings, reach, said);
        self
    }

    /// As Settings shows `folder`, there or not. Only the snapshot harness
    /// asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn for_snapshot(folder: Option<PathBuf>, there: bool) -> Self {
        let reach = match folder.clone() {
            None => Reach::Unchosen,
            Some(f) if there => Reach::Reached(f),
            Some(f) => Reach::Unreached(f),
        };
        Self {
            chosen: folder,
            reach,
            ..Self::default()
        }
    }

    /// Where each is kept now.
    pub fn places(&self) -> &Places {
        &self.places
    }

    /// The themes folder, where it is the shared folder's: for
    /// [`crate::ui::themes::keep_in`].
    pub fn themes(&self) -> Option<PathBuf> {
        self.reach.reached().and(self.places.themes.clone())
    }

    /// What Settings says under the folder: where it is, or that there is
    /// none, or that it cannot be reached.
    pub fn line(&self) -> (widgets::Level, String) {
        match &self.reach {
            Reach::Unchosen => (
                widgets::Level::Ok,
                "None chosen: your tools, machines, themes and settings stay on this computer only.".into(),
            ),
            Reach::Reached(f) => (widgets::Level::Ok, f.display().to_string()),
            Reach::Unreached(f) => (
                widgets::Level::Warn,
                format!(
                    "{} cannot be reached, so this computer's own copies are used until it can.",
                    f.display()
                ),
            ),
        }
    }

    /// Each frame: place everything again where Settings chose another
    /// folder, or none; look at the folder again as the app's window comes
    /// to the front, `focused`, or Settings opens, `settings_open`.
    pub fn follow(
        &mut self,
        settings: &mut Settings,
        tools: &mut ToolManager,
        machines: &mut MachineManager,
        (focused, settings_open): (bool, bool),
    ) -> Vec<Said> {
        let look = (focused && !self.focused) || (settings_open && !self.settings_open);
        self.focused = focused;
        self.settings_open = settings_open;
        let mut said = Vec::new();
        if settings.shared_folder != self.chosen {
            let reach = Reach::of(settings.shared_folder.as_deref());
            if !self.move_to(settings, tools, machines, reach, &mut said) {
                // Not taken up: Settings shows where everything still is.
                settings.shared_folder.clone_from(&self.chosen);
            }
        } else if look {
            self.look_again(settings, tools, machines, &mut said);
        }
        said
    }

    /// The folder looked at again: placed anew where it has come or gone;
    /// there, what another computer changed is read again.
    fn look_again(
        &mut self,
        settings: &mut Settings,
        tools: &mut ToolManager,
        machines: &mut MachineManager,
        said: &mut Vec<Said>,
    ) {
        let reach = Reach::of(self.chosen.as_deref());
        if reach != self.reach {
            self.move_to(settings, tools, machines, reach, said);
            return;
        }
        if self.reach.reached().is_none() {
            return;
        }
        tools.refresh();
        machines.refresh();
        let waiting = self.written.as_ref() != Some(&settings.preferences());
        if !waiting && self.file.as_ref().is_some_and(Kept::changed) {
            let path = self.file.as_ref().map(|f| f.path().to_path_buf());
            if let Some(path) = path {
                self.read_preferences(settings, path, said);
            }
        }
    }

    /// Place everything as `reach` says, the libraries with it. Whether it
    /// was done: not where a library's edits could not be saved where it is
    /// now, which is said.
    fn move_to(
        &mut self,
        settings: &mut Settings,
        tools: &mut ToolManager,
        machines: &mut MachineManager,
        reach: Reach,
        said: &mut Vec<Said>,
    ) -> bool {
        let mut unsaved = Vec::new();
        for left in [tools.save_before_leaving(), machines.save_before_leaving()] {
            if let Err(why) = left {
                unsaved.push(why);
            }
        }
        if !unsaved.is_empty() {
            for why in unsaved {
                said.push((Level::Error, format!("nothing is moved: {why}")));
            }
            return false;
        }
        let came_back = matches!(self.reach, Reach::Unreached(_))
            && reach.reached().is_some()
            && settings.shared_folder == self.chosen;
        self.place_files(settings, reach, said);
        for moved in [
            tools.keep_at(self.places.tools.clone()),
            machines.keep_at(self.places.machines.clone()),
        ] {
            if let Err(why) = moved {
                said.push((Level::Error, why));
            }
        }
        if came_back && let Some(f) = self.reach.reached() {
            said.push((
                Level::Warn,
                format!(
                    "the shared folder {} can be reached again, and its files are used: what \
                     was changed here while it could not be is in this computer's own copies \
                     only",
                    f.display()
                ),
            ));
        }
        true
    }

    /// Place the files as `reach` says, a folder there filled with what it
    /// lacks from where each was until now, and take up the preferences the
    /// folder holds, or give it this computer's. The libraries follow
    /// ([`Self::move_to`]), or open where they are placed ([`Self::start`]).
    fn place_files(&mut self, settings: &mut Settings, reach: Reach, said: &mut Vec<Said>) {
        let places = Places::with_own(&reach, self.own.clone());
        if let Some(folder) = reach.reached() {
            let filled = fill(&places, &self.places);
            for failed in filled.failed {
                said.push((
                    Level::Error,
                    format!("not copied to the shared folder: {failed}"),
                ));
            }
            if !filled.copied.is_empty() {
                said.push((
                    Level::Info,
                    format!(
                        "copied into the shared folder {}, which had none: {}",
                        folder.display(),
                        filled
                            .copied
                            .iter()
                            .map(|c| c.strip_prefix(folder).unwrap_or(c).display().to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
        }
        if let Reach::Unreached(f) = &reach {
            said.push((
                Level::Error,
                format!(
                    "the shared folder {} cannot be reached, so this computer's own tools, \
                     machines, themes and settings are used until it can; nothing changed \
                     here will be written over its files",
                    f.display()
                ),
            ));
        }
        self.file = None;
        self.written = None;
        self.chosen.clone_from(&settings.shared_folder);
        self.reach = reach;
        if let Some(path) = places.settings.clone() {
            self.read_preferences(settings, path, said);
        }
        self.places = places;
    }

    /// Take up the preferences in the file at `path`, or give it this
    /// computer's where it has none. One that cannot be read is said, and
    /// never written over.
    fn read_preferences(&mut self, settings: &mut Settings, path: PathBuf, said: &mut Vec<Said>) {
        self.file = None;
        self.written = None;
        let not_read = |e: &dyn std::fmt::Display| {
            (
                Level::Error,
                format!(
                    "the shared folder's settings are not read, nor written over, and this \
                     computer's are used: {e}"
                ),
            )
        };
        let mut file = match Kept::read(path) {
            Ok(file) => file,
            Err(e) => return said.push(not_read(&e)),
        };
        let theirs = match file.text().map(Preferences::read) {
            Some(Ok(theirs)) => theirs,
            Some(Err(e)) => return said.push(not_read(&e)),
            None => {
                let ours = settings.preferences();
                if let Err(e) = file.write(&ours.text()) {
                    return said.push(not_read(&e));
                }
                ours
            }
        };
        settings.take(theirs.clone());
        self.file = Some(file);
        self.written = Some(theirs);
    }

    /// Write the preferences to the folder where they have been changed here
    /// since they were last read or written: only over what was read, and
    /// where another computer has changed them since, its with this one's
    /// changes on top. Called once editing settles.
    pub fn write_preferences(&mut self, settings: &mut Settings) -> Option<Said> {
        let ours = settings.preferences();
        let file = self.file.as_mut()?;
        let base = self.written.clone()?;
        if ours == base {
            return None;
        }
        let not_saved = |e: &dyn std::fmt::Display| {
            (
                Level::Error,
                format!("these settings are not saved in the shared folder: {e}"),
            )
        };
        match file.write(&ours.text()) {
            Ok(()) => {
                self.written = Some(ours);
                None
            }
            Err(KeptError::ChangedElsewhere) => {
                let path = file.path().to_path_buf();
                let mut said = Vec::new();
                self.read_preferences(settings, path, &mut said);
                let (Some(file), Some(theirs)) = (self.file.as_mut(), self.written.clone()) else {
                    // Not read: tried no more until the folder is placed again.
                    return said.pop();
                };
                let merged = Preferences::merge(&base, &ours, &theirs);
                settings.take(merged.clone());
                match file.write(&merged.text()) {
                    Ok(()) => {
                        self.written = Some(merged);
                        None
                    }
                    Err(e) => {
                        self.file = None;
                        Some(not_saved(&e))
                    }
                }
            }
            Err(e) => {
                // Not tried every frame: again once the folder is placed anew.
                self.file = None;
                Some(not_saved(&e))
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
