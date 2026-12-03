//! The per-user machine library: the person's own machines, as the tool
//! library holds their tools.
//!
//! A machine is the same [`Machine`] a job keeps, so choosing one for an NC
//! program puts it into the job literally, and the job's copy follows it in
//! the app from then on, as a tool's does ([decision 0077]): each machine has
//! an `id`, given when it is made in the app or when a job first uses it, and
//! the built-in ones a fixed one. Two machines with one id in a file edited
//! by hand: the later ones are read as having none ([`clear_repeated_ids`]).
//!
//! The file is `[machines.<name>]`, a table for each machine, the same table a
//! job has. It lives beside the tool library, in the user's app-data folder
//! (`~/Library/Application Support/camcraft/machines.toml` on macOS), or
//! wherever `CAMCRAFT_MACHINE_LIBRARY` points. Machines are few, so there are
//! no folders.
//!
//! Beside the person's own the app shows the built-in machines
//! ([`crate::builtin_machines`]) as the System machines, which cannot be
//! changed, are copied out of to be changed, and are never saved here.
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use camcraft_core::job::{Machine, MachineFault};
use serde::{Deserialize, Serialize};

use crate::fs::write_atomically;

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

/// Where the machine library lives: beside the tool library.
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

impl MachineLibrary {
    /// Read the library at `path`. A library that does not exist yet is empty.
    pub fn load(path: &Path) -> Result<Self, MachineLibraryError> {
        let name = path.display().to_string();
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => return Err(MachineLibraryError::Io { path: name, source }),
        };
        toml::from_str(&text).map_err(|source| MachineLibraryError::Parse { path: name, source })
    }

    /// Write the library to `path`, making its folder if need be. Refuses a
    /// machine that does not check clean ([`Machine::fault`]), so the library
    /// never holds one a job would refuse.
    pub fn save(&self, path: &Path) -> Result<(), MachineLibraryError> {
        for (name, machine) in &self.machines {
            if let Some(fault) = machine.fault() {
                return Err(MachineLibraryError::BadMachine {
                    name: name.clone(),
                    fault,
                });
            }
        }
        let body = toml::to_string(self)?;
        let text = format!(
            "# camcraft machine library. Written by the app's machine library. A machine\n\
             # here is the same [machines.<name>] a job keeps.\n\n{body}"
        );
        let io = |source| MachineLibraryError::Io {
            path: path.display().to_string(),
            source,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        write_atomically(path, &text).map_err(io)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_core::job::{HolderSegment, Job, Motion};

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
            description: "a router".into(),
            spindle: "ER20".into(),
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

    /// A library machine drops into a job's machines unchanged: one schema.
    #[test]
    fn a_library_machine_is_a_job_machine() {
        let path = temp("schema");
        let mut lib = MachineLibrary::default();
        lib.machines.insert("my router".into(), router());
        lib.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let job: Job = toml::from_str(&format!(
            "version = {}\n{text}",
            camcraft_core::job::JOB_VERSION
        ))
        .unwrap();
        job.check_common().unwrap();
        assert_eq!(job.machines["my router"], lib.machines["my router"]);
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
