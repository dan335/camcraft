//! The per-user machine library: the person's own machines, as the tool
//! library holds their tools.
//!
//! A machine is the same [`Machine`] a job keeps, so choosing one for a
//! program puts it into the job literally, and the job's copy follows it in
//! the app from then on, as a tool's does ([decision 0077]): each machine has
//! an `id`, given when it is made in the app or when a job first uses it. Two machines with one id in a file edited
//! by hand: the later ones are read as having none ([`clear_repeated_ids`]).
//!
//! The file is `[machines.<name>]`, a table for each machine, the same table a
//! job has. It lives beside the tool library, in the user's app-data folder
//! (`~/Library/Application Support/camcraft/machines.toml` on macOS), in the
//! shared folder chosen ([`crate::library::shared`]), or wherever
//! `CAMCRAFT_MACHINE_LIBRARY` points, which is over both. Machines are few,
//! so there are no folders. Each computer writes the whole file, so it is
//! never written over a file changed since it was read here, as the tool
//! library is not ([`crate::library::shared::Kept`]).
//!
//! A machine's post may be a profile file of the person's own
//! ([decision 0081]). In the file it is found from the library file's folder,
//! where it is expected to be kept, or by where it is on the computer; read,
//! the library holds it by where it is on the computer, so a job that takes
//! the machine finds it wherever the job is, and saved, one in the library's
//! folder is written from there again, so the two move together.
//!
//! Every machine is the person's own: camcraft has none built in, only what a
//! machine's settings can start from ([`crate::holding_presets`],
//! [`crate::spindle_presets`], [`crate::motion_kinds`]).
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md
//! [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use camcraft_job::{Machine, MachineFault};
use serde::{Deserialize, Serialize};

use crate::files::fs::write_atomically;

/// Overrides where the machine library lives.
pub const MACHINE_LIBRARY_ENV: &str = "CAMCRAFT_MACHINE_LIBRARY";

/// A machine library that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum MachineLibraryError {
    /// There is nowhere to keep it: no home or app-data folder.
    #[error(
        "there is no app-data folder to keep the machine library in; set {MACHINE_LIBRARY_ENV}"
    )]
    NoHome,
    /// The file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The file is not a machine library.
    #[error("{path} is not a machine library: {source}")]
    Parse {
        /// Which file.
        path: String,
        /// Why.
        source: toml::de::Error,
    },
    /// The library could not be written.
    #[error("cannot write the machine library: {0}")]
    Write(#[from] toml::ser::Error),
    /// A machine has something no machine can have; the library does not keep
    /// it, as a job would not.
    #[error("machine '{name}': {fault}")]
    BadMachine {
        /// Which machine.
        name: String,
        /// Why.
        fault: MachineFault,
    },
}

/// The person's machines, by name.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MachineLibrary {
    /// The machines, by name; a name is the machine's in every job it is
    /// copied into, unless the job has another of that name already.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub machines: BTreeMap<String, Machine>,
}

/// Where this computer keeps the machine library: beside the tool library, or
/// where `CAMCRAFT_MACHINE_LIBRARY` says.
pub fn machine_library_path() -> Result<PathBuf, MachineLibraryError> {
    if let Some(p) = std::env::var_os(MACHINE_LIBRARY_ENV) {
        return Ok(PathBuf::from(p));
    }
    directories::ProjectDirs::from("", "", "camcraft")
        .map(|d| d.data_dir().join("machines.toml"))
        .ok_or(MachineLibraryError::NoHome)
}

/// Take the id off every machine of `machines` that has one an earlier one
/// has, by name: a file edited by hand may give two machines one id, and
/// which a job's copy is of is then not known, so the later ones are read as
/// having none, never guessed at. Their names.
pub fn clear_repeated_ids(machines: &mut BTreeMap<String, Machine>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut cleared = Vec::new();
    for (name, machine) in machines {
        if let Some(id) = &machine.id
            && !seen.insert(id.clone())
        {
            machine.id = None;
            cleared.push(name.clone());
        }
    }
    cleared
}

/// Whether a machine's `post` names a profile file rather than one built in.
fn names_a_file(post: &str) -> bool {
    !crate::builtin_posts().any(|b| b.eq_ignore_ascii_case(post))
}

/// The folder a library file at `path` finds its machines' profile files
/// from.
fn folder_of(path: &Path) -> PathBuf {
    crate::files::fs::job_dir(path)
}

/// The library `text` says, each profile file as it names it. The notes
/// a machine had before job format 9 are dropped, as a job's are.
fn read(text: &str) -> Result<MachineLibrary, toml::de::Error> {
    let mut file: toml::Table = toml::from_str(text)?;
    if let Some(machines) = file.get_mut("machines").and_then(toml::Value::as_table_mut) {
        for (_, machine) in machines.iter_mut() {
            if let Some(machine) = machine.as_table_mut() {
                camcraft_job::migrate::drop_notes(machine);
            }
        }
    }
    file.try_into()
}

/// The profile files the library `text` names from its own folder, as it
/// names them: those that go with it when it is copied to another folder.
/// Those named by where they are on the computer, and a text that is not a
/// library, name none.
pub(crate) fn files_named(text: &str) -> Vec<PathBuf> {
    let Ok(lib) = read(text) else {
        return Vec::new();
    };
    lib.machines
        .values()
        .filter(|m| names_a_file(&m.post))
        .map(|m| Path::new(&m.post).components().collect::<PathBuf>())
        .filter(|p| p.is_relative())
        .collect()
}

impl MachineLibrary {
    /// Read the library at `path`. A library that does not exist yet is
    /// empty. Each machine's profile file is held by where it is on the
    /// computer, found from the library file's folder where the file names
    /// it from there.
    pub fn load(path: &Path) -> Result<Self, MachineLibraryError> {
        let name = path.display().to_string();
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_text(&text, path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(MachineLibraryError::Io { path: name, source }),
        }
    }

    /// The library `text` read from a file at `path`, each profile file
    /// held as [`Self::load`] holds it.
    pub fn from_text(text: &str, path: &Path) -> Result<Self, MachineLibraryError> {
        let mut lib = read(text).map_err(|source| MachineLibraryError::Parse {
            path: path.display().to_string(),
            source,
        })?;
        let folder = folder_of(path);
        for m in lib.machines.values_mut() {
            if names_a_file(&m.post) {
                // Each part as this computer writes a path, `/` or not.
                let parts: PathBuf = Path::new(&m.post).components().collect();
                m.post = folder.join(parts).display().to_string();
            }
        }
        Ok(lib)
    }

    /// The library as written to a file at `path`: a profile file in the
    /// file's folder, or a folder in it, named from there, with `/` between
    /// folders; one elsewhere by where it is on the computer.
    fn as_written_at(&self, path: &Path) -> Self {
        let folder = folder_of(path);
        let mut lib = self.clone();
        for m in lib.machines.values_mut() {
            if names_a_file(&m.post)
                && let Ok(inside) = Path::new(&m.post).strip_prefix(&folder)
            {
                m.post = inside
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
            }
        }
        lib
    }

    /// Write the library to `path`, making its folder if need be. Refuses a
    /// machine that does not check clean ([`Machine::fault`]), so the library
    /// never holds one a job would refuse.
    pub fn save(&self, path: &Path) -> Result<(), MachineLibraryError> {
        let text = self.text_at(path)?;
        let io = |source| MachineLibraryError::Io {
            path: path.display().to_string(),
            source,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        write_atomically(path, &text).map_err(io)
    }

    /// What [`Self::save`] writes to a file at `path`, for whoever writes it
    /// by the shared folder's rule ([`crate::library::shared::Kept`]).
    pub fn text_at(&self, path: &Path) -> Result<String, MachineLibraryError> {
        for (name, machine) in &self.machines {
            if let Some(fault) = machine.fault() {
                return Err(MachineLibraryError::BadMachine {
                    name: name.clone(),
                    fault,
                });
            }
        }
        let body = toml::to_string(&self.as_written_at(path))?;
        Ok(format!(
            "# camcraft machine library. Written by the app's machine library. A machine\n\
             # here is the same [machines.<name>] a job keeps.\n\n{body}"
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_job::{HolderSegment, Job, Motion, TableTool, ToolSpec};

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "camcraft-machine-library-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("nested").join("machines.toml")
    }

    fn router() -> Machine {
        Machine {
            id: Some("a1b2".into()),
            post: "grbl".into(),
            holders: false,
            nose: vec![
                HolderSegment::cylinder(35.0, 19.5),
                HolderSegment::cylinder(80.0, 160.0),
            ],
            motion: Some(Motion {
                top_speed: [8000.0, 8000.0, 500.0],
                acceleration: [500.0, 500.0, 50.0],
                junction_deviation: 0.02,
            }),
            fastest_feed: None,
            // Its spindle's figures, kept and read back as the rest are.
            min_rpm: Some(6000),
            max_rpm: Some(24000),
            power: Some(2.2),
            rated_rpm: None,
            reverses: Some(false),
            coolant: Some(Vec::new()),
            rough_conventional: false,
            tool_table: BTreeMap::from([(3, TableTool::of("flat-6", &ToolSpec::default()))]),
            tool_numbers: BTreeMap::new(),
            given_numbers: BTreeMap::new(),
        }
    }

    #[test]
    fn a_missing_library_is_empty_not_an_error() {
        let lib = MachineLibrary::load(&temp("missing")).unwrap();
        assert!(lib.machines.is_empty());
    }

    /// Saved and read back, the library is the same, and its folder is made
    /// for it.
    #[test]
    fn the_library_round_trips() {
        let path = temp("round-trip");
        let mut lib = MachineLibrary::default();
        lib.machines.insert("my router".into(), router());
        lib.machines.insert("bare".into(), Machine::default());
        lib.save(&path).unwrap();
        assert_eq!(MachineLibrary::load(&path).unwrap(), lib);
    }

    /// A library whose machines have the notes they had before job
    /// format 9 is read without them, and names the same profile files.
    #[test]
    fn an_old_librarys_notes_are_dropped() {
        let path = temp("described");
        let text = "[machines.router]\ndescription = \"4 by 4 ft\"\nspindle = \"ER20\"\npost = \"mine.toml\"\n";
        let lib = MachineLibrary::from_text(text, &path).unwrap();
        let bare = text.replace("description = \"4 by 4 ft\"\nspindle = \"ER20\"\n", "");
        assert_eq!(lib, MachineLibrary::from_text(&bare, &path).unwrap());
        assert_eq!(files_named(text), [PathBuf::from("mine.toml")]);
    }

    /// A machine's profile file in the library's folder is written from
    /// there and read by where it is on the computer, so the library and its
    /// profiles move together; one elsewhere is written as it is; a built-in
    /// post as it is.
    #[test]
    fn a_profile_file_is_found_from_the_library() {
        let path = temp("profiles");
        let folder = path.parent().unwrap().to_path_buf();
        let elsewhere = std::env::temp_dir().join("elsewhere").join("theirs.toml");
        let mut lib = MachineLibrary::default();
        let mine = folder.join("profiles").join("mine.toml");
        lib.machines
            .insert("mine".into(), Machine::posting(mine.display().to_string()));
        lib.machines.insert(
            "theirs".into(),
            Machine::posting(elsewhere.display().to_string()),
        );
        lib.machines.insert("grbl".into(), Machine::posting("grbl"));
        lib.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("post = \"profiles/mine.toml\""), "{text}");
        assert!(text.contains("post = \"grbl\""), "{text}");
        let read = MachineLibrary::load(&path).unwrap();
        assert_eq!(read, lib);
        assert_eq!(Path::new(&read.machines["mine"].post), mine);
        // Moved with its folder, it finds its profile in its new place.
        let moved = temp("profiles-moved");
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::copy(&path, &moved).unwrap();
        let read = MachineLibrary::load(&moved).unwrap();
        assert_eq!(
            Path::new(&read.machines["mine"].post),
            moved.parent().unwrap().join("profiles").join("mine.toml")
        );
    }

    /// A library machine put into a job is saved with it and read back
    /// unchanged: one schema.
    #[test]
    fn a_library_machine_is_a_job_machine() {
        let mut job = Job::default();
        job.put_machine("my router", router());
        let text = crate::files::job_file::job_text(&job).unwrap();
        let job = crate::parse_job(&text, "job").unwrap();
        assert_eq!(job.spec("my router"), Some(&router()));
    }

    /// Two machines with one id, as a file edited by hand may have: the later
    /// one by name is read as having none, and said; the first keeps it.
    #[test]
    fn a_repeated_id_is_taken_off_the_later_machine() {
        let mut machines = BTreeMap::new();
        machines.insert("b router".to_string(), router());
        machines.insert("a router".to_string(), router());
        machines.insert("bare".to_string(), Machine::default());
        assert_eq!(clear_repeated_ids(&mut machines), ["b router"]);
        assert_eq!(machines["a router"].id.as_deref(), Some("a1b2"));
        assert_eq!(machines["b router"].id, None);
        assert!(clear_repeated_ids(&mut machines).is_empty());
    }

    /// A machine a job would refuse is not saved, and the library says which
    /// and why.
    #[test]
    fn a_bad_machine_is_not_saved() {
        let path = temp("bad");
        let mut lib = MachineLibrary::default();
        let mut bad = router();
        bad.nose[1].length = 0.0;
        lib.machines.insert("bad".into(), bad);
        let err = lib.save(&path).unwrap_err();
        assert!(
            matches!(
                err,
                MachineLibraryError::BadMachine {
                    ref name,
                    fault: MachineFault::Nose(2)
                } if name == "bad"
            ),
            "{err}"
        );
        assert_eq!(
            err.to_string(),
            "machine 'bad': nose segment 2 needs positive diameters and a length"
        );
        assert!(!path.exists());
    }

    /// A file that is not a machine library is said to be not one, never read
    /// as an empty one.
    #[test]
    fn a_file_that_is_not_a_library_is_refused() {
        let path = temp("not");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[tools.flat]\nkind = \"flat\"\n").unwrap();
        assert!(matches!(
            MachineLibrary::load(&path),
            Err(MachineLibraryError::Parse { .. })
        ));
    }
}
