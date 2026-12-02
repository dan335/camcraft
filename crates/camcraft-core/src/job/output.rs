//! NC programs: what is a machine's, kept apart from what is cut.
//!
//! A setup says how the part sits and what is cut; it can be cut on any
//! machine. An NC program says everything of one machine: its post
//! processor, the machine itself (what holds a tool, how it moves), the work
//! offset each setup is cut at there, and where its files go and how they are
//! named. It is the job's, not a setup's, and lists the setups it writes, each
//! with the operations it takes of it.
//!
//! ```toml
//! [[output]]
//! name = "Masso"
//! post = "masso"
//! machine = "ISO20 ATC spindle"
//! folder = "nc"
//! files = "per-setup"
//!
//! [[output.setup]]
//! name = "bowl"
//! wcs = 55
//! file = "bowl-top"
//! operations = ["adaptive", "3d-spiral"]
//! posted = "9f2c…"
//! ```

use serde::{Deserialize, Serialize};

use super::{Setup, is_default};

/// One machine's programs of a job: how and where they are written, and the
/// setups and operations they cut.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NcProgram {
    /// Name, unique among the job's NC programs: "Masso".
    pub name: String,
    /// The post processor: a built-in name, or a profile file relative to the
    /// job.
    #[serde(default = "default_post", skip_serializing_if = "is_default_post")]
    pub post: String,
    /// The machine its setups are cut on, one of the job's, by name: what
    /// holds a tool that has no holder of its own, and how it moves. None
    /// where it is not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The folder its files are written into, relative to the job's or
    /// absolute. Left out, the job file's own folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// One file for each setup, or one for each operation.
    #[serde(default, skip_serializing_if = "is_default")]
    pub files: Files,
    /// Whether it is written as soon as every setup it takes has been
    /// generated and passed its checks.
    #[serde(default, skip_serializing_if = "is_default")]
    pub auto: bool,
    /// The setups it writes, in order.
    #[serde(default, rename = "setup", skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<OutputSetup>,
}

impl NcProgram {
    /// An NC program called `name`, posted with `post`, writing no setup yet.
    pub fn new(name: impl Into<String>, post: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            post: post.into(),
            machine: None,
            folder: None,
            files: Files::default(),
            auto: false,
            setups: Vec::new(),
        }
    }

    /// Its entry for setup `name`, where it writes it.
    pub fn setup(&self, name: &str) -> Option<&OutputSetup> {
        self.setups.iter().find(|s| s.name == name)
    }

    /// Its entry for setup `name`, to change, where it writes it.
    pub fn setup_mut(&mut self, name: &str) -> Option<&mut OutputSetup> {
        self.setups.iter_mut().find(|s| s.name == name)
    }

    /// Whether it writes setup `name`.
    pub fn includes(&self, name: &str) -> bool {
        self.setup(name).is_some()
    }
}

/// A setup as an NC program writes it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutputSetup {
    /// The setup, by name.
    pub name: String,
    /// The work offset it is cut at on this machine, 54 for `G54`.
    #[serde(default = "default_wcs", skip_serializing_if = "is_default_wcs")]
    pub wcs: u8,
    /// What its files are named after: its one file `<file>.<ext>`, or each
    /// operation's `<file>-NN-<operation>.<ext>`. Letters, digits, `-` and `_`
    /// ([`is_file_name`]). Left out, the setup's name, made [`file_safe`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The operations written, by name, in the setup's order whatever the
    /// order here. Left out, every operation, those added later too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operations: Option<Vec<String>>,
    /// The fingerprint of what decided its files when they were last written
    /// by this NC program: none where they have not been.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted: Option<String>,
}

impl OutputSetup {
    /// Setup `name`, all of it, at `G54`, its files named after it.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            wcs: default_wcs(),
            file: None,
            operations: None,
            posted: None,
        }
    }

    /// What its files are named after: `file` as it is given, or the setup's
    /// name made [`file_safe`].
    pub fn file_name(&self) -> String {
        self.file.clone().unwrap_or_else(|| file_safe(&self.name))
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

/// How an NC program's files are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Files {
    /// One program per operation, each named for its setup and operation:
    /// what an NC program that does not say gets.
    #[default]
    PerOperation,
    /// One program for the whole setup, named for it, holding every
    /// operation in order, the tool changed inside it where the next
    /// operation's is another ([decision 0074]).
    ///
    /// [decision 0074]: ../../../../docs/decisions/0074-one-program-for-a-setup.md
    PerSetup,
}

/// The post processor an NC program that does not say is posted with.
pub const DEFAULT_POST: &str = "masso";

fn default_post() -> String {
    DEFAULT_POST.into()
}

fn is_default_post(post: &String) -> bool {
    post == DEFAULT_POST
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

/// Whether `name` can be the name an NC program gives a setup's files: not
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
