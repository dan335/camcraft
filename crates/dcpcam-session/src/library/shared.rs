//! The shared folder ([decision 0092]): one folder, chosen in the app's
//! Settings, that holds what a person wants the same on every computer they
//! use dcpcam on. In it:
//!
//! - `tools.toml`, the tool library ([`crate::library`]);
//! - `machines.toml`, the machine library ([`crate::library::machines`]),
//!   with the profile files its machines post with beside it, found from its
//!   folder;
//! - `themes/`, palette files and theme folders;
//! - `settings.toml`, the app's preferences that are the same everywhere:
//!   the units, the decimals, dragging, generating and the theme. Where the
//!   folder is and how the window is laid out stay with each computer.
//!
//! The rules are one for every file in it:
//!
//! - **A folder that holds the file uses it.** A second computer pointed at a
//!   folder the first filled reads what the first put there.
//! - **A folder without it gets this computer's copy** ([`fill`]): the file
//!   where it was kept until now, the machines' profile files with it, every
//!   theme. Nothing is ever copied over a file that is there.
//! - **Nothing is ever written over a file changed elsewhere since it was read
//!   here** ([`Kept`]): each computer writes a whole file, so one that wrote
//!   over another's change would lose it. Whoever keeps a file open keeps the
//!   text it last read or wrote, and asks what is there before writing.
//!
//! A folder that holds other things too can have dcpcam's moved into a
//! folder of their own in it ([`move_to_own`]), which every computer that chose
//! the first then finds ([`Reach::of`]). A computer that stops using the folder
//! takes what is in it home ([`take_home`]), its own older copies kept beside.
//!
//! `DCPCAM_TOOL_LIBRARY` and `DCPCAM_MACHINE_LIBRARY` are over the folder:
//! the library one names is kept where it says, in a folder or not. A folder
//! chosen that cannot be reached, as a drive not there, is said, and this
//! computer's own copies are used until it can be; then the folder's files
//! are used again, never written over by what was changed here meanwhile.
//! With no folder chosen, everything is where it always was. The command
//! line reads none of this: a job file holds every tool and machine it uses.
//!
//! [decision 0092]: ../../../../docs/decisions/0092-the-shared-folder.md

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::files::fs::write_atomically;
use crate::library::machines::{MACHINE_LIBRARY_ENV, files_named};
use crate::library::renamed::BEFORE;
use crate::library::{LIBRARY_ENV, library_path};

/// The tool library's file in the folder.
pub const TOOLS: &str = "tools.toml";
/// The machine library's file in the folder.
pub const MACHINES: &str = "machines.toml";
/// The preferences' file in the folder.
pub const SETTINGS: &str = "settings.toml";
/// The themes' folder in the folder.
pub const THEMES: &str = "themes";
/// The folder made in it for all of these, where it has other files too.
pub const OWN: &str = "dcpcam";

/// A file not written, or not read.
#[derive(Debug, thiserror::Error)]
pub enum KeptError {
    /// The file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The file is not what it was when it was read here: another computer
    /// or a person wrote it since.
    #[error(
        "its file has been changed since it was read here, by another computer or by hand, \
         so it is not written over; read it again"
    )]
    ChangedElsewhere,
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> KeptError + '_ {
    move |source| KeptError::Io {
        path: path.display().to_string(),
        source,
    }
}

/// A file as this computer last read or wrote it: written again only over
/// what it holds then, so a change another computer made since is never
/// lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    path: PathBuf,
    /// What the file held when it was last read or written here; `None`,
    /// there was no file.
    read: Option<String>,
}

impl Kept {
    /// The file at `path` with nothing read from it: written only where there
    /// is still no file.
    pub fn at(path: PathBuf) -> Self {
        Self { path, read: None }
    }

    /// The file at `path`, read: no text where there is none yet.
    pub fn read(path: PathBuf) -> Result<Self, KeptError> {
        let read = text_at(&path)?;
        Ok(Self { path, read })
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What it held when last read or written here.
    pub fn text(&self) -> Option<&str> {
        self.read.as_deref()
    }

    /// Whether the file holds something else now than when it was last read
    /// or written here. A file that cannot be read now has not changed, as
    /// far as can be told.
    pub fn changed(&self) -> bool {
        text_at(&self.path).is_ok_and(|now| now != self.read)
    }

    /// Write `text` to it, making its folder if need be, only over what it
    /// held when last read or written here; where there was no file, only
    /// where there is still none.
    pub fn write(&mut self, text: &str) -> Result<(), KeptError> {
        let path = self.path.clone();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io(&path))?;
        }
        if self.read.is_none() {
            if !create_new(&path, text.as_bytes()).map_err(io(&path))? {
                return Err(KeptError::ChangedElsewhere);
            }
        } else {
            if text_at(&path)? != self.read {
                return Err(KeptError::ChangedElsewhere);
            }
            write_atomically(&path, text).map_err(io(&path))?;
        }
        self.read = Some(text.to_owned());
        Ok(())
    }
}

/// What the file at `path` holds, or nothing where there is none.
pub fn text_at(path: &Path) -> Result<Option<String>, KeptError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(KeptError::Io {
            path: path.display().to_string(),
            source,
        }),
    }
}

/// Make the file `path` holding `bytes`, only where there is none: whether it
/// was made. A file half written is taken away again.
fn create_new(path: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e),
    };
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(true)
}

/// Whether the folder chosen is there to use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// None is chosen.
    Unchosen,
    /// It is there.
    Reached(PathBuf),
    /// It is chosen and not there, as a drive not plugged in or a network
    /// folder not mounted.
    Unreached(PathBuf),
}

impl Reach {
    /// Whether `folder`, if one is chosen, is there now. One whose libraries
    /// were moved into a folder of their own in it ([`move_to_own`]), on this
    /// computer or another, is that folder, under the name before too.
    pub fn of(folder: Option<&Path>) -> Self {
        let has = |f: &Path| f.join(TOOLS).is_file() || f.join(MACHINES).is_file();
        match folder {
            None => Self::Unchosen,
            Some(f) if !has(f) && has(&f.join(OWN)) => Self::Reached(f.join(OWN)),
            Some(f) if !has(f) && has(&f.join(BEFORE)) => Self::Reached(f.join(BEFORE)),
            Some(f) if f.is_dir() => Self::Reached(f.to_path_buf()),
            Some(f) => Self::Unreached(f.to_path_buf()),
        }
    }

    /// The folder, where it is there to use.
    pub fn reached(&self) -> Option<&Path> {
        match self {
            Self::Reached(f) => Some(f),
            Self::Unchosen | Self::Unreached(_) => None,
        }
    }
}

/// Where each thing the folder may hold is kept: in the folder where it is
/// reached, this computer's own where it is not, or none is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The tool library's file; none where there is no app-data folder and
    /// nothing says where.
    pub tools: Option<PathBuf>,
    /// The machine library's file, likewise.
    pub machines: Option<PathBuf>,
    /// The themes' folder.
    pub themes: Option<PathBuf>,
    /// The preferences' file: only in a folder reached, as this computer
    /// keeps its own with the rest of what the app remembers.
    pub settings: Option<PathBuf>,
}

impl Places {
    /// This computer's own: the app-data folder's libraries and the config
    /// folder's themes, each library where its variable says if it says.
    pub fn this_computers() -> Self {
        let dirs = super::renamed::folders();
        Self {
            tools: library_path().ok(),
            machines: crate::library::machines::machine_library_path().ok(),
            themes: dirs.map(|d| d.config_dir().join(THEMES)),
            settings: None,
        }
    }

    /// Where each is with the folder as `reach` says: in it where it is
    /// reached, but a library its variable puts elsewhere; this computer's
    /// own otherwise.
    pub fn of(reach: &Reach) -> Self {
        Self::with_own(reach, Self::this_computers())
    }

    /// [`Self::of`], with this computer's own places `own`.
    pub fn with_own(reach: &Reach, own: Self) -> Self {
        Self::placed(reach, own, |env| std::env::var_os(env).is_some())
    }

    /// [`Self::of`], from this computer's places `own`, a variable set where
    /// `set` says.
    fn placed(reach: &Reach, own: Self, set: impl Fn(&str) -> bool) -> Self {
        let Some(folder) = reach.reached() else {
            return own;
        };
        let in_folder = |name: &str, env: &str, own: Option<PathBuf>| {
            if set(env) {
                own
            } else {
                Some(folder.join(name))
            }
        };
        Self {
            tools: in_folder(TOOLS, LIBRARY_ENV, own.tools),
            machines: in_folder(MACHINES, MACHINE_LIBRARY_ENV, own.machines),
            themes: Some(folder.join(THEMES)),
            settings: Some(folder.join(SETTINGS)),
        }
    }
}

/// What [`fill`] did: the files it copied, and why any it could not.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Filled {
    /// Each file copied, where it is now.
    pub copied: Vec<PathBuf>,
    /// Why one could not be, a line each.
    pub failed: Vec<String>,
}

/// Give `into` what it lacks of what `from` has: the tool library's file,
/// the machine library's with the profile files it names from its folder,
/// and every theme where `into` has no themes folder. Nothing is copied
/// over a file that is there, nor where the two places are one.
pub fn fill(into: &Places, from: &Places) -> Filled {
    let mut filled = Filled::default();
    if let (Some(to), Some(from)) = (&into.tools, &from.tools) {
        copy_absent(from, to, &mut filled);
    }
    if let (Some(to), Some(from)) = (&into.machines, &from.machines)
        && to != from
        && !to.exists()
    {
        copy_absent(from, to, &mut filled);
        // The profile files it names from its folder, to be found from the
        // new one: those named by where they are on the computer stay.
        if let Ok(Some(text)) = text_at(from) {
            let (from_dir, to_dir) = (
                crate::files::fs::job_dir(from),
                crate::files::fs::job_dir(to),
            );
            for file in files_named(&text) {
                copy_absent(&from_dir.join(&file), &to_dir.join(&file), &mut filled);
            }
        }
    }
    if let (Some(to), Some(from)) = (&into.themes, &from.themes)
        && to != from
        && !to.exists()
        && from.is_dir()
    {
        each_file(from, to, &mut filled, &copy_absent);
    }
    filled
}

/// Give this computer's places `own` what `shared` has, as it stops using the
/// folder: both libraries, the machines' profile files and the themes, so that
/// everything is as it was seen until then. A file of its own that differs is
/// kept beside, as `tools.old.toml`. Nothing in `shared` changes.
pub fn take_home(own: &Places, shared: &Places) -> Filled {
    let mut filled = Filled::default();
    if let (Some(to), Some(from)) = (&own.tools, &shared.tools) {
        copy_over(from, to, &mut filled);
    }
    if let (Some(to), Some(from)) = (&own.machines, &shared.machines)
        && to != from
    {
        if let Ok(Some(text)) = text_at(from) {
            let (from_dir, to_dir) = (
                crate::files::fs::job_dir(from),
                crate::files::fs::job_dir(to),
            );
            for file in files_named(&text) {
                copy_over(&from_dir.join(&file), &to_dir.join(&file), &mut filled);
            }
        }
        copy_over(from, to, &mut filled);
    }
    if let (Some(to), Some(from)) = (&own.themes, &shared.themes)
        && to != from
        && from.is_dir()
    {
        each_file(from, to, &mut filled, &copy_over);
    }
    filled
}

/// Copy file `from` to `to`, where `from` is there. One at `to` that differs
/// is kept beside it first ([`beside`]).
fn copy_over(from: &Path, to: &Path, filled: &mut Filled) {
    if from == to {
        return;
    }
    let old = match (std::fs::read(from), std::fs::read(to)) {
        (Err(e), _) if e.kind() == std::io::ErrorKind::NotFound => return,
        (Err(e), _) => {
            filled.failed.push(format!("{}: {e}", from.display()));
            return;
        }
        (Ok(new), Ok(old)) if new == old => return,
        (Ok(_), Ok(_)) => Some(beside(to)),
        (Ok(_), Err(_)) => None,
    };
    if let Some(old) = old
        && let Err(e) = std::fs::rename(to, &old)
    {
        filled.failed.push(format!("{}: {e}", to.display()));
        return;
    }
    copy_absent(from, to, filled);
}

/// A name beside `path` that no file has: `tools.old.toml`, then
/// `tools.old-2.toml`.
fn beside(path: &Path) -> PathBuf {
    let part = |p: Option<&std::ffi::OsStr>| {
        p.map_or_else(String::new, |p| p.to_string_lossy().into_owned())
    };
    let (stem, ext) = (part(path.file_stem()), part(path.extension()));
    let dot = if ext.is_empty() { "" } else { "." };
    let mut name = path.with_file_name(format!("{stem}.old{dot}{ext}"));
    let mut n = 2;
    while name.exists() {
        name = path.with_file_name(format!("{stem}.old-{n}{dot}{ext}"));
        n += 1;
    }
    name
}

/// What a shared folder has in it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Contents {
    /// Dcpcam's files and folders, by name.
    pub ours: Vec<String>,
    /// Whether anything else is there, but what the desktop or a sync service
    /// keeps for itself.
    pub others: bool,
}

/// What is in the shared folder `folder` now.
pub fn contents(folder: &Path) -> Contents {
    let mut ours: Vec<String> = [TOOLS, MACHINES, SETTINGS, THEMES]
        .into_iter()
        .filter(|name| folder.join(name).exists())
        .map(str::to_string)
        .collect();
    if let Ok(Some(text)) = text_at(&folder.join(MACHINES)) {
        for file in files_named(&text) {
            // A profile in a folder of its own is that folder, once.
            if let Some(first) = file.components().next() {
                let name = first.as_os_str().to_string_lossy().into_owned();
                if folder.join(&name).exists() && !ours.contains(&name) {
                    ours.push(name);
                }
            }
        }
    }
    let system = |name: &str| {
        name.starts_with('.')
            || name.eq_ignore_ascii_case("desktop.ini")
            || name.eq_ignore_ascii_case("thumbs.db")
    };
    let others = std::fs::read_dir(folder).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            !system(&name) && !ours.contains(&name)
        })
    });
    Contents { ours, others }
}

/// Move dcpcam's files in the shared folder `folder` into a folder of their
/// own in it, [`OWN`]: where that is. Each is renamed, never copied, so there
/// is always one of it; where one cannot be, those moved are put back, and why
/// is said.
pub fn move_to_own(folder: &Path) -> Result<PathBuf, String> {
    let own = folder.join(OWN);
    if std::fs::read_dir(&own).is_ok_and(|mut e| e.next().is_some()) {
        return Err(format!("{} already has files in it", own.display()));
    }
    let mut names: Vec<PathBuf> = [TOOLS, MACHINES, SETTINGS, THEMES]
        .into_iter()
        .map(PathBuf::from)
        .collect();
    let machines = text_at(&folder.join(MACHINES)).map_err(|e| e.to_string())?;
    for file in machines.as_deref().map(files_named).unwrap_or_default() {
        let inside = |c: std::path::Component<'_>| matches!(c, std::path::Component::Normal(_));
        if !file.components().all(inside) {
            return Err(format!(
                "a machine uses the post processor file {}, which is outside the folder",
                file.display()
            ));
        }
        if !names.contains(&file) {
            names.push(file);
        }
    }
    names.retain(|name| folder.join(name).exists());
    let mut moved: Vec<&PathBuf> = Vec::new();
    for name in &names {
        let to = own.join(name);
        let done = to
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::rename(folder.join(name), &to));
        if let Err(e) = done {
            let mut why = format!("{}: {e}", folder.join(name).display());
            for back in moved.into_iter().rev() {
                if let Err(e) = std::fs::rename(own.join(back), folder.join(back)) {
                    why = format!("{why}; {} is left there: {e}", own.join(back).display());
                }
            }
            // Only where it is empty again.
            let _ = std::fs::remove_dir(&own);
            return Err(why);
        }
        moved.push(name);
    }
    Ok(own)
}

/// Copy file `from` to `to` where `to` is not there and `from` is.
fn copy_absent(from: &Path, to: &Path, filled: &mut Filled) {
    if from == to || to.exists() {
        return;
    }
    let bytes = match std::fs::read(from) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            filled.failed.push(format!("{}: {e}", from.display()));
            return;
        }
    };
    let made = to
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| create_new(to, &bytes));
    match made {
        Ok(true) => filled.copied.push(to.to_path_buf()),
        Ok(false) => {}
        Err(e) => filled.failed.push(format!("{}: {e}", to.display())),
    }
}

/// `copy` every file in folder `from`, and in the folders in it, to the same
/// place in `to`.
fn each_file(
    from: &Path,
    to: &Path,
    filled: &mut Filled,
    copy: &dyn Fn(&Path, &Path, &mut Filled),
) {
    let entries = match std::fs::read_dir(from) {
        Ok(e) => e,
        Err(e) => {
            filled.failed.push(format!("{}: {e}", from.display()));
            return;
        }
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            each_file(&path, &to.join(name), filled, copy);
        } else {
            copy(&path, &to.join(name), filled);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
