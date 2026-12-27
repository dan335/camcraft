//! The per-user tool library.
//!
//! One file of tools, grouped in folders that nest (one per machine, say, and
//! within it one per shank size). A tool is the same `ToolSpec` a job keeps, so
//! choosing one for an operation puts it into the job literally. The job's
//! copy follows the library's tool in the app from then on ([`follow`],
//! [decision 0077]): each library tool has an `id`, given when it is made in
//! the app ([`new_id`]) or when a job first uses it, kept in the file and in
//! every job's copy, so a tool renamed or moved to another folder is still
//! the same tool. The System library's have fixed ones ([`system_id`]). A file
//! edited by hand that gives two tools one id has the later ones read as
//! having none ([`Folder::clear_repeated_ids`]). `camcraft job` reads no
//! library: a job file is complete in itself.
//!
//! The file is `[tools.<name>]` for tools at the top and
//! `[folders.<folder>.tools.<name>]` below, folder within folder. A library from
//! before folders is a file of top-level tools, and reads as one.
//!
//! It lives in the user's app-data folder (`~/Library/Application Support/camcraft/
//! tools.toml` on macOS), in the shared folder the person chooses instead
//! ([`crate::library::shared`]), or wherever `CAMCRAFT_TOOL_LIBRARY` points, which is
//! over both.
//!
//! The shared folder is one several computers share. Each reads the whole
//! file and writes the whole file, so one that wrote over a file another had
//! changed since would lose the other's changes: whoever keeps a library open
//! keeps the text it last read or wrote and writes only over that
//! ([`crate::library::shared::Kept`], with [`Library::from_text`] and
//! [`Library::text`]).
//!
//! Beside the user's own tools the library shows the [`system`] library, a folder
//! of common bits that is built in, cannot be changed, and is never saved.
//!
//! Beside the tool library is the person's [`machines`] library, kept and saved
//! by the same rules.
//!
//! [decision 0077]: ../../../docs/decisions/0077-jobs-follow-their-libraries.md

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

use camcraft_core::job::{ToolFieldError, ToolSpec};
use serde::{Deserialize, Serialize};

use crate::files::fs::write_atomically;

pub(crate) mod builtin;
pub mod follow;
pub mod machines;
pub mod presets;
pub mod shared;
pub mod system;
pub mod tool_csv;

use camcraft_geom::MM_PER_INCH;

/// Overrides where the library lives.
pub const LIBRARY_ENV: &str = "CAMCRAFT_TOOL_LIBRARY";

/// A library that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    /// There is nowhere to keep it: no home or app-data folder.
    #[error("there is no app-data folder to keep the tool library in; set {LIBRARY_ENV}")]
    NoHome,
    /// The file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The file is not a tool library.
    #[error("{path} is not a tool library: {source}")]
    Parse {
        /// Which file.
        path: String,
        /// Why.
        source: toml::de::Error,
    },
    /// A tool could not be written.
    #[error("cannot write the tool library: {0}")]
    Write(#[from] toml::ser::Error),
    /// A tool is not physically meaningful; the library does not keep it.
    #[error("tool '{name}', {source}")]
    BadTool {
        /// Which tool, with its folders: `machine_01/6-ball`.
        name: String,
        /// Why.
        source: ToolFieldError,
    },
}

/// Why a change to the library's folders was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FolderError {
    /// No folder there.
    #[error("there is no folder {0}")]
    NoFolder(String),
    /// No tool there.
    #[error("there is no tool '{0}' there")]
    NoTool(String),
    /// Something of that name is there already.
    #[error("there is already a folder called '{0}' there")]
    Taken(String),
    /// A name that is empty or only spaces.
    #[error("a folder needs a name")]
    NoName,
    /// A name with a `/`, which is how folders are written apart.
    #[error("a folder's name cannot have a '/' in it")]
    Slash,
    /// The top of the library is not a folder that can be renamed or removed.
    #[error("the top of the library cannot be renamed or removed")]
    Root,
}

/// Where a folder is: its name and each above it, outermost first. Empty is the
/// top of the library.
pub type FolderPath = Vec<String>;

/// How a person reads a folder path: `machine_01/1-4 shank`, or `Library` for the
/// top.
pub fn folder_label(path: &[String]) -> String {
    if path.is_empty() {
        "Library".into()
    } else {
        path.join("/")
    }
}

/// Tools, and folders of more.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    /// The tools here, by name; names are unique within a folder.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tools: BTreeMap<String, ToolSpec>,
    /// The folders here, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folders: BTreeMap<String, Folder>,
}

impl Folder {
    /// The folder at `path` below this one.
    pub fn at(&self, path: &[String]) -> Option<&Folder> {
        path.iter().try_fold(self, |f, name| f.folders.get(name))
    }

    /// The folder at `path` below this one, to change.
    pub fn at_mut(&mut self, path: &[String]) -> Option<&mut Folder> {
        path.iter()
            .try_fold(self, |f, name| f.folders.get_mut(name))
    }

    fn at_or_err(&mut self, path: &[String]) -> Result<&mut Folder, FolderError> {
        self.at_mut(path)
            .ok_or_else(|| FolderError::NoFolder(folder_label(path)))
    }

    /// Make a folder called `name` in the one at `parent`, and say where it is.
    pub fn create(&mut self, parent: &[String], name: &str) -> Result<FolderPath, FolderError> {
        let name = check_name(name)?;
        let folder = self.at_or_err(parent)?;
        if folder.folders.contains_key(&name) {
            return Err(FolderError::Taken(name));
        }
        folder.folders.insert(name.clone(), Folder::default());
        let mut path = parent.to_vec();
        path.push(name);
        Ok(path)
    }

    /// Rename the folder at `path`, and say where it is now.
    pub fn rename(&mut self, path: &[String], to: &str) -> Result<FolderPath, FolderError> {
        let to = check_name(to)?;
        let (name, parent) = path.split_last().ok_or(FolderError::Root)?;
        if *name == to {
            return Ok(path.to_vec());
        }
        let folder = self.at_or_err(parent)?;
        if folder.folders.contains_key(&to) {
            return Err(FolderError::Taken(to));
        }
        let moved = folder
            .folders
            .remove(name)
            .ok_or_else(|| FolderError::NoFolder(folder_label(path)))?;
        folder.folders.insert(to.clone(), moved);
        let mut path = parent.to_vec();
        path.push(to);
        Ok(path)
    }

    /// Take the folder at `path` out, with everything in it.
    pub fn remove(&mut self, path: &[String]) -> Result<Folder, FolderError> {
        let (name, parent) = path.split_last().ok_or(FolderError::Root)?;
        self.at_or_err(parent)?
            .folders
            .remove(name)
            .ok_or_else(|| FolderError::NoFolder(folder_label(path)))
    }

    /// Move tool `name` from the folder at `from` to the one at `to`, under a free
    /// name there, and say what it is called now.
    pub fn move_tool(
        &mut self,
        from: &[String],
        name: &str,
        to: &[String],
    ) -> Result<String, FolderError> {
        if from == to {
            return Ok(name.to_string());
        }
        self.at_or_err(to)?;
        let tool = self
            .at_or_err(from)?
            .tools
            .remove(name)
            .ok_or_else(|| FolderError::NoTool(name.to_string()))?;
        let target = self.at_or_err(to)?;
        let as_name = free_name(name, &target.tools);
        target.tools.insert(as_name.clone(), tool);
        Ok(as_name)
    }

    /// Every tool here and below, with its folder, folder by folder, outermost
    /// first.
    pub fn walk(&self) -> Vec<(FolderPath, &str, &ToolSpec)> {
        let mut out = Vec::new();
        self.walk_into(&mut Vec::new(), &mut out);
        out
    }

    fn walk_into<'a>(
        &'a self,
        path: &mut FolderPath,
        out: &mut Vec<(FolderPath, &'a str, &'a ToolSpec)>,
    ) {
        for (name, tool) in &self.tools {
            out.push((path.clone(), name.as_str(), tool));
        }
        for (name, folder) in &self.folders {
            path.push(name.clone());
            folder.walk_into(path, out);
            path.pop();
        }
    }

    /// The tools here, and in every folder below when `below`, whose name or
    /// description has `filter` in it (see [`tool_matches`]): with their folders,
    /// in the order of [`Folder::walk`].
    pub fn find(&self, below: bool, filter: &str) -> Vec<(FolderPath, &str, &ToolSpec)> {
        let tools = if below {
            self.walk()
        } else {
            self.tools
                .iter()
                .map(|(n, t)| (Vec::new(), n.as_str(), t))
                .collect()
        };
        tools
            .into_iter()
            .filter(|(_, n, t)| tool_matches(n, t, filter))
            .collect()
    }

    /// Every folder here and below, this one first.
    pub fn folder_paths(&self) -> Vec<FolderPath> {
        let mut out = vec![Vec::new()];
        for (name, folder) in &self.folders {
            for mut p in folder.folder_paths() {
                p.insert(0, name.clone());
                out.push(p);
            }
        }
        out
    }

    /// How many tools here and below.
    pub fn count(&self) -> usize {
        self.tools.len() + self.folders.values().map(Folder::count).sum::<usize>()
    }

    /// The tool here or below whose id is `id`, with its folder and name: the
    /// first in the order of [`Folder::walk`]. Looked for without copying a
    /// folder path but for the one found, as it is asked every frame.
    pub fn find_id(&self, id: &str) -> Option<(FolderPath, &str, &ToolSpec)> {
        if let Some((name, tool)) = self.tools.iter().find(|(_, t)| t.id.as_deref() == Some(id)) {
            return Some((Vec::new(), name, tool));
        }
        self.folders.iter().find_map(|(folder, f)| {
            f.find_id(id).map(|(mut path, name, tool)| {
                path.insert(0, folder.clone());
                (path, name, tool)
            })
        })
    }

    /// Tool `name` of the folder at `path`, to change.
    pub fn tool_mut(&mut self, path: &[String], name: &str) -> Option<&mut ToolSpec> {
        self.at_mut(path)?.tools.get_mut(name)
    }

    /// Take the id off every tool that has one an earlier tool has, in the
    /// order of [`Folder::walk`]: a file edited by hand may give two tools one
    /// id, and which a job's copy is of is then not known, so the later ones
    /// are read as having none, never guessed at. Each, with its folders, as
    /// `machine_01/flat-6`.
    pub fn clear_repeated_ids(&mut self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut cleared = Vec::new();
        self.clear_repeated_into(&mut Vec::new(), &mut seen, &mut cleared);
        cleared
    }

    fn clear_repeated_into(
        &mut self,
        path: &mut FolderPath,
        seen: &mut BTreeSet<String>,
        cleared: &mut Vec<String>,
    ) {
        for (name, tool) in &mut self.tools {
            if let Some(id) = &tool.id
                && !seen.insert(id.clone())
            {
                tool.id = None;
                let mut at = path.clone();
                at.push(name.clone());
                cleared.push(at.join("/"));
            }
        }
        for (name, folder) in &mut self.folders {
            path.push(name.clone());
            folder.clear_repeated_into(path, seen, cleared);
            path.pop();
        }
    }
}

/// A new id for a tool or machine of a library ([`ToolSpec::id`]), none like
/// it anywhere: sixteen hex digits, from what the system gives each program
/// at random to key its hash tables with, the time and a count.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(COUNT.fetch_add(1, Ordering::Relaxed));
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u32(std::process::id());
    format!("{:016x}", h.finish())
}

/// The fixed id of the System library's tool, or the built-in machine,
/// called `name`: never written to a library file, the same in every build
/// that has it.
pub fn system_id(name: &str) -> String {
    format!("system:{name}")
}

/// Whether a tool called `name` is one a person filtering by `filter` wants: the
/// filter is in its name or its description, ignoring case. An empty filter wants
/// every tool.
pub fn tool_matches(name: &str, tool: &ToolSpec, filter: &str) -> bool {
    let filter = filter.to_lowercase();
    filter.is_empty()
        || name.to_lowercase().contains(&filter)
        || tool.comment.to_lowercase().contains(&filter)
}

fn check_name(name: &str) -> Result<String, FolderError> {
    let name = name.trim();
    if name.is_empty() {
        Err(FolderError::NoName)
    } else if name.contains('/') {
        Err(FolderError::Slash)
    } else {
        Ok(name.to_string())
    }
}

/// The library: its top folder.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Library {
    /// The top of the library, which is a folder like any other but has no name.
    pub root: Folder,
}

/// Where this computer keeps the library: in its app-data folder, or where
/// `CAMCRAFT_TOOL_LIBRARY` says.
pub fn library_path() -> Result<PathBuf, LibraryError> {
    if let Some(p) = std::env::var_os(LIBRARY_ENV) {
        return Ok(PathBuf::from(p));
    }
    directories::ProjectDirs::from("", "", "camcraft")
        .map(|d| d.data_dir().join("tools.toml"))
        .ok_or(LibraryError::NoHome)
}

impl Library {
    /// Read the library at `path`. A library that does not exist yet is empty.
    pub fn load(path: &Path) -> Result<Self, LibraryError> {
        Self::read(path).map(|(library, _)| library)
    }

    /// The library at `path` and the text it was read from: no text, and an
    /// empty library, where there is no file yet.
    pub fn read(path: &Path) -> Result<(Self, Option<String>), LibraryError> {
        let Some(text) = Self::text_at(path)? else {
            return Ok((Self::default(), None));
        };
        let library = Self::from_text(&text, path)?;
        Ok((library, Some(text)))
    }

    /// The library `text` read from the file at `path`. A tool's `number`,
    /// which every library written before tool tables has, is left out: a tool's
    /// number is its machine's (decision 0132). Nothing else is.
    pub fn from_text(text: &str, path: &Path) -> Result<Self, LibraryError> {
        let parse = |source| LibraryError::Parse {
            path: path.display().to_string(),
            source,
        };
        // As it is first, so what is wrong in a file with no numbers in it is
        // shown where it is.
        let why = match toml::from_str(text) {
            Ok(library) => return Ok(library),
            Err(why) => why,
        };
        let mut file: toml::Table = toml::from_str(text).map_err(parse)?;
        if !drop_numbers(&mut file) {
            return Err(parse(why));
        }
        file.try_into().map_err(parse)
    }

    /// What the file at `path` holds now, or nothing where there is none.
    pub fn text_at(path: &Path) -> Result<Option<String>, LibraryError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(LibraryError::Io {
                path: path.display().to_string(),
                source,
            }),
        }
    }

    /// Write the library to `path`, making its folder if need be. Refuses a tool
    /// that does not check clean, so the library never holds one a job would refuse.
    /// The System library, being built in, is left out.
    pub fn save(&self, path: &Path) -> Result<(), LibraryError> {
        self.save_text(path).map(|_| ())
    }

    /// [`Self::save`], handing back the text written: what the file holds
    /// until someone writes it again.
    pub fn save_text(&self, path: &Path) -> Result<String, LibraryError> {
        let text = self.text()?;
        let io = |source| LibraryError::Io {
            path: path.display().to_string(),
            source,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        write_atomically(path, &text).map_err(io)?;
        Ok(text)
    }

    /// What [`Self::save`] writes, for whoever writes it by the shared
    /// folder's rule ([`crate::library::shared::Kept`]): the System library left out,
    /// and refused for a tool that does not check clean.
    pub fn text(&self) -> Result<String, LibraryError> {
        let mut own = self.clone();
        own.root.folders.remove(system::SYSTEM);
        for (folder, name, tool) in own.root.walk() {
            if let Some(source) = tool.check().into_iter().next() {
                let mut at = folder;
                at.push(name.to_string());
                return Err(LibraryError::BadTool {
                    name: at.join("/"),
                    source,
                });
            }
        }
        let body = toml::to_string(&own)?;
        Ok(format!(
            "# camcraft tool library. Written by the tool manager. A tool here is the\n\
             # same [tools.<name>] a job keeps; folders are [folders.<name>].\n\n{body}"
        ))
    }
}

/// Take the `number` off every tool of `folder` and of the folders in it, as
/// a library file has them. Whether there was one.
fn drop_numbers(folder: &mut toml::Table) -> bool {
    let mut dropped = false;
    if let Some(toml::Value::Table(tools)) = folder.get_mut("tools") {
        for tool in tools.iter_mut().filter_map(|(_, t)| t.as_table_mut()) {
            dropped |= tool.remove("number").is_some();
        }
    }
    if let Some(toml::Value::Table(folders)) = folder.get_mut("folders") {
        for inner in folders.iter_mut().filter_map(|(_, f)| f.as_table_mut()) {
            dropped |= drop_numbers(inner);
        }
    }
    dropped
}

/// A name not yet in `taken`, tools or machines: `base`, or `base-2`, `base-3`
/// and so on; `tool` for a blank base, which only a tool imported without a
/// name has.
pub fn free_name<V>(base: &str, taken: &BTreeMap<String, V>) -> String {
    let base = if base.trim().is_empty() {
        "tool"
    } else {
        base.trim()
    };
    if !taken.contains_key(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|n| !taken.contains_key(n))
        .unwrap_or_else(|| base.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
