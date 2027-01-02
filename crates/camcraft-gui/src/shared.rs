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
//!   looked at again: gone, each goes back to this computer's own copy for
//!   as long as it is ([`Shared::missing`], which the app shows); back, the
//!   folder's files are used again, and what was changed here meanwhile stays
//!   in this computer's copies, never written over them, which is said where
//!   anything was. There, a library or the preferences another computer
//!   changed are read again, where nothing changed here waits to be saved.
//! - Settings choosing no folder takes what is in it home first
//!   ([`take_home`]), so the tools and machines stay as they were seen. A folder
//!   that holds other files too can have camcraft's moved into a folder of
//!   their own in it ([`Shared::separate`]).
//! - A preference changed here is written to the folder once editing settles,
//!   only over what was read; where another computer changed them since, its
//!   are taken with this one's changes on top ([`Preferences::merge`]).
//!
//! [decision 0092]: ../../../docs/decisions/0092-the-shared-folder.md

use std::path::{Path, PathBuf};

use camcraft_session::library::shared::{
    Contents, Kept, KeptError, Places, Reach, contents, fill, move_to_own, take_home,
};

use crate::document::Level;
use crate::machines::MachineManager;
use crate::settings::{Preferences, Settings};
use crate::tools::manager::ToolManager;
use camcraft_ui::widgets;

/// Where everything the shared folder may hold is kept now.
#[derive(Debug)]
pub struct Shared {
    /// The folder chosen when everything was last placed.
    chosen: Option<PathBuf>,
    /// Whether it was there then.
    reach: Reach,
    /// What the folder had in it when it was last looked at.
    inside: Contents,
    /// Where each is kept.
    places: Places,
    /// Where each is kept on this computer.
    own: Places,
    /// The preferences' file in the folder, as last read or written here;
    /// none where the folder is not used, or its file could not be read.
    file: Option<Kept>,
    /// The preferences it held then.
    written: Option<Preferences>,
    /// The preferences of this computer that it would not take, if any.
    owed: Option<Owed>,
    /// Whether the app's window had the keyboard last frame, and Settings
    /// was open: to tell when to look at the folder again.
    focused: bool,
    settings_open: bool,
    /// Whether the person asked for it to be looked at again.
    asked: bool,
    /// Whether it was still not there when they did.
    still_missing: bool,
    /// While the folder is not there, this computer's own as they were when
    /// it went.
    away: Option<Away>,
}

/// This computer's tools, machines and preferences as the shared folder went,
/// to tell which were changed before it came back.
#[derive(Debug)]
struct Away {
    tools: Option<String>,
    machines: Option<String>,
    preferences: Preferences,
}

impl Away {
    fn now(own: &Places, settings: &Settings) -> Self {
        Self {
            tools: text_of(own.tools.as_deref()),
            machines: text_of(own.machines.as_deref()),
            preferences: settings.preferences(),
        }
    }
}

/// What the file at `path` holds, where there is one to read.
fn text_of(path: Option<&Path>) -> Option<String> {
    std::fs::read_to_string(path?).ok()
}

/// Preferences changed here that could not be written to the folder.
#[derive(Debug)]
struct Owed {
    ours: Preferences,
    /// Why not, as it was said.
    why: String,
    /// Whether to try them again, though nothing has changed since.
    now: bool,
}

impl Default for Shared {
    /// Nothing chosen: everything on this computer.
    fn default() -> Self {
        Self {
            chosen: None,
            reach: Reach::Unchosen,
            inside: Contents::default(),
            places: Places::this_computers(),
            own: Places::this_computers(),
            file: None,
            written: None,
            owed: None,
            focused: true,
            settings_open: false,
            asked: false,
            still_missing: false,
            away: None,
        }
    }
}

/// Something to put in the app's Log.
pub type Said = (Level, String);

/// Save each library where it is kept now, before it is kept elsewhere:
/// whether both could be, why not said.
fn saved_first(
    tools: &mut ToolManager,
    machines: &mut MachineManager,
    said: &mut Vec<Said>,
) -> bool {
    let mut saved = true;
    for left in [tools.save_before_leaving(), machines.save_before_leaving()] {
        if let Err(why) = left {
            said.push((Level::Error, format!("Nothing was moved: {why}")));
            saved = false;
        }
    }
    saved
}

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
        let inside = Contents {
            ours: ["tools.toml", "machines.toml", "settings.toml", "themes"]
                .map(str::to_string)
                .to_vec(),
            others: true,
        };
        Self {
            chosen: folder,
            reach,
            inside,
            ..Self::default()
        }
    }

    /// The shared folder, where one is chosen and there.
    pub fn folder(&self) -> Option<&Path> {
        self.reach.reached()
    }

    /// The shared folder, where one is chosen and is not there: this
    /// computer's own copies are used until it is.
    pub fn missing(&self) -> Option<&Path> {
        match &self.reach {
            Reach::Unreached(f) => Some(f),
            Reach::Unchosen | Reach::Reached(_) => None,
        }
    }

    /// Whether it was still missing when the person last asked for it to be
    /// looked at again.
    pub fn still_missing(&self) -> bool {
        self.still_missing
    }

    /// Look at the folder again with the next [`Self::follow`].
    pub fn try_again(&mut self) {
        self.asked = true;
    }

    /// What it had in it when it was last looked at.
    pub fn inside(&self) -> &Contents {
        &self.inside
    }

    /// Move camcraft's files in the folder into a folder of their own in it,
    /// and use that ([`move_to_own`]). What came of it, to say; nothing is
    /// moved where a library has an edit that cannot be saved first.
    pub fn separate(
        &mut self,
        settings: &mut Settings,
        tools: &mut ToolManager,
        machines: &mut MachineManager,
    ) -> Vec<Said> {
        let mut said = Vec::from_iter(self.write_preferences(settings));
        let Some(folder) = self.folder().map(Path::to_path_buf) else {
            return said;
        };
        if !saved_first(tools, machines, &mut said) {
            return said;
        }
        match move_to_own(&folder) {
            Ok(own) => {
                settings.shared_folder = Some(own.clone());
                if self.move_to(
                    settings,
                    tools,
                    machines,
                    Reach::Reached(own.clone()),
                    &mut said,
                ) {
                    said.push((
                        Level::Info,
                        format!("camcraft's files are now in {}", own.display()),
                    ));
                }
            }
            Err(why) => said.push((Level::Error, format!("Nothing was moved: {why}"))),
        }
        said
    }

    /// Where each is kept now.
    pub fn places(&self) -> &Places {
        &self.places
    }

    /// The themes folder now, the shared folder's or this computer's own:
    /// for [`camcraft_ui::themes::keep_in`].
    pub fn themes(&self) -> Option<PathBuf> {
        self.places.themes.clone()
    }

    /// What Settings says under the folder: where it is, or that there is
    /// none, or that it is not there.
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
                    "Not found: {}. camcraft is using the copies on this computer until it is back.",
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
        let asked = std::mem::take(&mut self.asked);
        let look = asked || (focused && !self.focused) || (settings_open && !self.settings_open);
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
        self.still_missing = self.missing().is_some() && (asked || self.still_missing);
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
        let Some(folder) = self.reach.reached() else {
            return;
        };
        self.inside = contents(folder);
        tools.refresh();
        machines.refresh();
        if let Some(owed) = &mut self.owed {
            owed.now = true;
        }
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
        if !saved_first(tools, machines, said) {
            return false;
        }
        if reach == Reach::Unchosen && self.reach.reached().is_some() {
            let home = take_home(&self.own, &self.places);
            if !home.failed.is_empty() {
                for why in home.failed {
                    said.push((
                        Level::Error,
                        format!(
                            "The shared folder is still in use, because this could not be \
                             copied: {why}"
                        ),
                    ));
                }
                return false;
            }
        }
        let came_back = matches!(self.reach, Reach::Unreached(_))
            && reach.reached().is_some()
            && settings.shared_folder == self.chosen;
        let kept_here = came_back
            .then(|| self.changed_while_away(settings))
            .flatten();
        self.place_files(settings, reach, said);
        for moved in [
            tools.keep_at(self.places.tools.clone()),
            machines.keep_at(self.places.machines.clone()),
        ] {
            if let Err(why) = moved {
                said.push((Level::Error, why));
            }
        }
        said.extend(kept_here.map(|text| (Level::Warn, text)));
        true
    }

    /// The shared folder back, what was changed here while it was away, and
    /// where that is now; nothing where nothing was. Asked before the
    /// folder's files are taken up again.
    fn changed_while_away(&self, settings: &Settings) -> Option<String> {
        let away = self.away.as_ref()?;
        let changed: Vec<(&str, String)> = [
            ("tools", &away.tools, &self.own.tools),
            ("machines", &away.machines, &self.own.machines),
        ]
        .into_iter()
        .filter_map(|(what, before, path)| {
            let path = path.as_deref()?;
            (text_of(Some(path)) != *before).then(|| (what, path.display().to_string()))
        })
        .collect();
        let mut text = String::from("The shared folder is back, and camcraft is using it again.");
        if !changed.is_empty() {
            let (what, files): (Vec<&str>, Vec<String>) = changed.iter().cloned().unzip();
            text.push_str(&format!(
                " Your changes to {} while it was away were saved on this computer only, in {}.",
                what.join(" and "),
                files.join(" and ")
            ));
        }
        let settings_changed = away.preferences != settings.preferences();
        if settings_changed {
            text.push_str(
                " Settings you changed while it was away are back to the shared folder's.",
            );
        }
        (settings_changed || !changed.is_empty()).then_some(text)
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
                    format!("Could not copy to the shared folder: {failed}"),
                ));
            }
            if !filled.copied.is_empty() {
                said.push((
                    Level::Info,
                    format!(
                        "Copied to the shared folder {}: {}",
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
        self.away = matches!(reach, Reach::Unreached(_)).then(|| Away::now(&self.own, settings));
        self.file = None;
        self.written = None;
        self.chosen.clone_from(&settings.shared_folder);
        self.reach = reach;
        if let Some(path) = places.settings.clone() {
            self.read_preferences(settings, path, said);
        }
        self.places = places;
        self.inside = self.reach.reached().map(contents).unwrap_or_default();
    }

    /// Take up the preferences in the file at `path`, or give it this
    /// computer's where it has none. One that cannot be read is said, and
    /// never written over.
    fn read_preferences(&mut self, settings: &mut Settings, path: PathBuf, said: &mut Vec<Said>) {
        self.file = None;
        self.written = None;
        self.owed = None;
        let not_read = |e: &dyn std::fmt::Display| {
            (
                Level::Error,
                format!(
                    "Could not read the settings in the shared folder, so camcraft is using \
                     this computer's: {e}"
                ),
            )
        };
        let (mut file, theirs) = match read_kept(path) {
            Ok(read) => read,
            Err(why) => return said.push(not_read(&why)),
        };
        let theirs = match theirs {
            Some(theirs) => theirs,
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
    /// changes on top. Called once editing settles. What could not be written
    /// is not tried every frame, but with the next change and as the folder
    /// is looked at again, and why is said once.
    pub fn write_preferences(&mut self, settings: &mut Settings) -> Option<Said> {
        let ours = settings.preferences();
        if self.written.as_ref() == Some(&ours) {
            self.owed = None;
            return None;
        }
        if self.owed.as_ref().is_some_and(|o| !o.now && o.ours == ours) {
            return None;
        }
        let why = match self.write_over(settings, ours)? {
            Ok(()) => {
                self.owed = None;
                return None;
            }
            Err(why) => why,
        };
        let known = self.owed.as_ref().is_some_and(|o| o.why == why);
        self.owed = Some(Owed {
            ours: settings.preferences(),
            why: why.clone(),
            now: false,
        });
        (!known).then(|| {
            (
                Level::Error,
                format!("Could not save your settings in the shared folder: {why}"),
            )
        })
    }

    /// Write `ours` over the folder's preferences, or over what another
    /// computer has made them meanwhile, its changes taken up with them; or
    /// why they are not written. Nothing where the folder's are not used.
    fn write_over(
        &mut self,
        settings: &mut Settings,
        ours: Preferences,
    ) -> Option<Result<(), String>> {
        let file = self.file.as_mut()?;
        let base = self.written.as_ref()?;
        let written = match file.write(&ours.text()) {
            Ok(()) => Ok(ours),
            Err(KeptError::ChangedElsewhere) => {
                match read_kept(file.path().to_path_buf()) {
                    Ok((now, Some(theirs))) => {
                        let merged = Preferences::merge(base, &ours, &theirs);
                        settings.take(merged.clone());
                        *file = now;
                        self.written = Some(theirs);
                        file.write(&merged.text())
                            .map(|()| merged)
                            .map_err(|e| e.to_string())
                    }
                    // Gone: written anew where there is still none.
                    Ok((now, None)) => {
                        *file = now;
                        file.write(&ours.text())
                            .map(|()| ours)
                            .map_err(|e| e.to_string())
                    }
                    Err(why) => Err(why),
                }
            }
            Err(e) => Err(e.to_string()),
        };
        Some(written.map(|now| self.written = Some(now)))
    }
}

/// The preferences' file at `path`, and what it holds, where there is one;
/// or why it cannot be read.
fn read_kept(path: PathBuf) -> Result<(Kept, Option<Preferences>), String> {
    let file = Kept::read(path).map_err(|e| e.to_string())?;
    let theirs = file.text().map(Preferences::read).transpose();
    let theirs = theirs.map_err(|e| e.to_string())?;
    Ok((file, theirs))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
