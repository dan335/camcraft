//! The machines a job is cut on, and its programs.
//!
//! A setup says how the part sits and what is cut; it can be cut on any
//! machine. A machine of a job ([`JobMachine`]) is a copy of the person's, with
//! what this job says of it: how its files are written, and its programs. A
//! program ([`Program`]) is one setup cut on that machine: the work offset it
//! is cut at there, the operations it takes, and where its files go and how
//! they are named. It is what is posted. Its post is its machine's
//! ([decision 0081]).
//!
//! ```toml
//! [[machine]]
//! name = "My router"
//! files = "per-setup"
//!
//! [machine.spec]
//! post = "grbl"
//!
//! [[machine.program]]
//! setup = "bowl"
//! wcs = 55
//! folder = "nc"
//! file = "bowl-top"
//! operations = ["adaptive", "3d-spiral"]
//! posted = "9f2c…"
//!
//! [[machine.program.posted_operation]]
//! name = "adaptive"
//! fingerprint = "41d0…"
//!
//! [[machine.program.posted_operation]]
//! name = "3d-spiral"
//! fingerprint = "7a3e…"
//!
//! [[machine.program.posted_file]]
//! name = "bowl-top.nc"
//! content = "c41b…"
//! ```
//!
//! [decision 0081]: ../../../docs/decisions/0081-the-post-is-the-machines.md

use serde::{Deserialize, Serialize};

use super::{Machine, Setup, is_default};

/// A machine of a job: what it is, and the programs cut on it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobMachine {
    /// Its name, unique among the job's machines: the machine library's, where
    /// it follows one there.
    pub name: String,
    /// One file for each setup, for each operation, or for each run of
    /// operations with one tool.
    #[serde(default, skip_serializing_if = "is_default")]
    pub files: Files,
    /// Whether each of its programs is written as soon as its setup has been
    /// generated and passed its checks.
    #[serde(default, skip_serializing_if = "is_default")]
    pub auto: bool,
    /// What it is: the post processor its programs are written with, what holds
    /// a tool that has no holder of its own, how it moves. A copy of the
    /// library's, never a link, as the job's tools are.
    #[serde(default)]
    pub spec: Machine,
    /// Its programs, in the order of the setups.
    #[serde(default, rename = "program", skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<Program>,
}

impl JobMachine {
    /// Machine `spec`, called `name`, with no program yet.
    pub fn new(name: impl Into<String>, spec: Machine) -> Self {
        Self {
            name: name.into(),
            files: Files::default(),
            auto: false,
            spec,
            programs: Vec::new(),
        }
    }

    /// Its program of setup `setup`, where it cuts it.
    pub fn program(&self, setup: &str) -> Option<&Program> {
        self.programs.iter().find(|p| p.setup == setup)
    }

    /// Its program of setup `setup`, to change, where it cuts it.
    pub fn program_mut(&mut self, setup: &str) -> Option<&mut Program> {
        self.programs.iter_mut().find(|p| p.setup == setup)
    }

    /// Each of its programs, with it.
    pub fn each(&self) -> impl Iterator<Item = ProgramOf<'_>> {
        self.programs.iter().map(move |program| ProgramOf {
            machine: self,
            program,
        })
    }

    /// Whether it cuts setup `setup`.
    pub fn cuts(&self, setup: &str) -> bool {
        self.program(setup).is_some()
    }
}

/// A program of a job and the machine it is of: what is posted, and where a
/// program stands.
#[derive(Debug, Clone, Copy)]
pub struct ProgramOf<'a> {
    /// The machine it is cut on.
    pub machine: &'a JobMachine,
    /// The program.
    pub program: &'a Program,
}

/// One setup cut on a machine: a program, posted by itself.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    /// The setup, by name.
    pub setup: String,
    /// The work offset it is cut at on this machine, 54 for `G54`.
    #[serde(default = "default_wcs", skip_serializing_if = "is_default_wcs")]
    pub wcs: u8,
    /// The folder its files are written into, relative to the job's or
    /// absolute. Left out, the job file's own folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// What its files are named after: its one file `<file>.<ext>`, each
    /// operation's `<file>-NN-<operation>.<ext>`, or each tool's run of
    /// operations `<file>-NN-T<tool>.<ext>`. Letters, digits, `-` and `_`
    /// ([`is_file_name`]). Left out, the setup's name, made [`file_safe`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The operations written, by name, in the setup's order whatever the
    /// order here. Left out, every operation, those added later too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operations: Option<Vec<String>>,
    /// The fingerprint of what decided its files when they were last written:
    /// none where they have not been.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted: Option<String>,
    /// The fingerprint of each operation its files held when they were last
    /// written, in the setup's order: of the operation alone and the tool it
    /// names, so that where `posted` differs later, which operation changed
    /// can be told. Empty where they have not been written, or were by a
    /// build before these were recorded.
    #[serde(
        default,
        rename = "posted_operation",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub posted_operations: Vec<PostedOperation>,
    /// The files it wrote when its files were last written, each
    /// by its name in the setup's folder and by its
    /// content then ([decision 0112]): what says a file there is this job's
    /// own, to write over or remove, and whether it is still as written.
    /// Left out where they have not been written, or were by a build before
    /// files were recorded (0.24.0 or earlier); given empty, `posted_file =
    /// []`, where they were written and there was none.
    ///
    /// [decision 0112]: ../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md
    #[serde(
        default,
        rename = "posted_file",
        skip_serializing_if = "Option::is_none"
    )]
    pub posted_files: Option<Vec<PostedFile>>,
}

/// A file as a program last wrote it: its name and what it held.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PostedFile {
    /// Its name, with its extension, in the setup's folder.
    pub name: String,
    /// The SHA-256 of the bytes written, in hex.
    pub content: String,
}

/// An operation as a program last wrote it: its name and its own
/// fingerprint then.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PostedOperation {
    /// The operation, by name.
    pub name: String,
    /// Its fingerprint.
    pub fingerprint: String,
}

impl Program {
    /// Setup `setup`, all of it, at `G54`, its files named after it.
    pub fn new(setup: impl Into<String>) -> Self {
        Self {
            setup: setup.into(),
            wcs: default_wcs(),
            folder: None,
            file: None,
            operations: None,
            posted: None,
            posted_operations: Vec::new(),
            posted_files: None,
        }
    }

    /// Forget that it was ever written: no fingerprint, no operations and
    /// no files recorded, as a program not posted yet.
    pub fn forget_posted(&mut self) {
        self.posted = None;
        self.posted_operations.clear();
        self.posted_files = None;
    }

    /// Whether it was written by a build that recorded no files (0.24.0 or
    /// earlier): a fingerprint, and no files.
    pub fn posted_before_files(&self) -> bool {
        self.posted.is_some() && self.posted_files.is_none()
    }

    /// What its files are named after: `file` as it is given, or the setup's
    /// name made [`file_safe`].
    pub fn file_name(&self) -> String {
        self.file.clone().unwrap_or_else(|| file_safe(&self.setup))
    }

    /// Whether it writes operation `name`.
    pub fn takes(&self, name: &str) -> bool {
        self.operations
            .as_ref()
            .is_none_or(|ops| ops.iter().any(|o| o == name))
    }

    /// The places in `setup` of the operations it writes, in the setup's
    /// order.
    pub fn taken(&self, setup: &Setup) -> Vec<usize> {
        setup
            .operations
            .iter()
            .enumerate()
            .filter(|(_, op)| self.takes(&op.name))
            .map(|(i, _)| i)
            .collect()
    }
}

/// How a machine's files are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Files {
    /// One program per operation, each named for its setup and operation:
    /// what a machine that does not say gets.
    #[default]
    PerOperation,
    /// One program for the whole setup, named for it, holding every
    /// operation in order, the tool changed inside it where the next
    /// operation's is another ([decision 0074]).
    ///
    /// [decision 0074]: ../../../docs/decisions/0074-one-program-for-a-setup.md
    PerSetup,
    /// One program for each run of the setup's operations, one after another,
    /// that cut with one tool, in the setup's order: for a machine whose
    /// operator changes and zeroes each tool by hand between programs. Each is
    /// whole by itself, as a program of one operation is, numbered in the
    /// order it is cut and named for its tool. The operations are never put
    /// in another order to gather a tool's: one used again later has a file
    /// of its own again.
    PerTool,
}

/// The work offset a setup that does not say is cut at.
pub const DEFAULT_WCS: u8 = 54;

fn default_wcs() -> u8 {
    DEFAULT_WCS
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_wcs(wcs: &u8) -> bool {
    *wcs == DEFAULT_WCS
}

/// `name` kept usable as a file name on every system: each character but an
/// ASCII letter, a digit or `-` made `-`. What a program's file is named
/// from a setup's or an operation's name.
pub fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Whether `name` can be the name a program gives its files: not
/// empty, and nothing but ASCII letters, digits, `-` and `_`, which every
/// system's files and every post's comments hold. A name typed may have `_`;
/// one made from a setup's name ([`file_safe`]) never does, so the programs
/// named after setups are named as they were.
pub fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
