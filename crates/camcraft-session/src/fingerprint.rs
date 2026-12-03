//! Has a setup been output by an NC program, and is it still what the job
//! makes?
//!
//! A setup's fingerprint in an NC program is a SHA-256 over everything that
//! decides the files the NC program writes of it, written out canonically:
//!
//! - of the NC program: its post (a built-in by name, a profile file by its
//!   content, not its path), its machine (by name, and the machine itself),
//!   and whether it writes a file for each setup or for each operation;
//! - of its entry for the setup: the work offset, the name its files are
//!   named after, and the operations it takes;
//! - of the job: the tolerance; the setup itself, its operations up to the
//!   last one written, since each cuts the material the next one cuts and
//!   none after it changes it; the tools those operations name; the stocks
//!   the setup starts from; and each model it is made from, by its file's
//!   content, not its path or the file's date, a box by its size. Which
//!   library tool or machine each is (its `id`) decides nothing written and
//!   is left out, so a job merely linked to its libraries is as it was
//!   posted. A file's
//!   content is the SHA-256 of its bytes ([`content_of`]); a model's is taken
//!   from the bytes read when it was loaded ([`crate::Model::content`]), so
//!   what is recorded is of what the programs were made from, and a front end
//!   that has loaded the job need read nothing to say where it stands.
//!
//! Not the camcraft that wrote it: a program posted again by another build is
//! the same program but for the line naming the build. When a setup's files
//! are written, its fingerprint is recorded in the NC program's entry for it
//! (`posted`); the NC program is current when every setup it writes has the
//! fingerprint recorded, out of date when any has another, and not output when
//! none is recorded; where a fingerprint cannot be worked out, a model not
//! loaded, it is not known. It needs no run: it is known as soon as the job
//! is read and its models loaded.
//! It is the same on every system, and from one session to the next, for the
//! same job and files.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use camcraft_core::job::{
    Files, Job, Machine, ModelDef, NcProgram, OutputSetup, Setup, StockDef, ToolSpec,
};
use camcraft_post::profile::Profile;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{SessionError, fs};

/// What the fingerprint is taken over, in the order it is written.
#[derive(Serialize)]
struct Decides<'a> {
    /// What kind of fingerprint this is, so none other is ever taken for one.
    what: &'static str,
    post: Post<'a>,
    machine: Option<Named<'a, Machine>>,
    files: Files,
    wcs: u8,
    file: &'a str,
    operations: Option<&'a [String]>,
    tolerance: f64,
    setup: Setup,
    tools: BTreeMap<&'a str, ToolSpec>,
    stocks: Vec<&'a StockDef>,
    models: Vec<ModelContent>,
}

/// A post processor: built in, by name, or a file of the job's own, by what
/// it says.
#[derive(Serialize)]
enum Post<'a> {
    Builtin(&'a str),
    File(String),
}

/// Something of the job's, with its name.
#[derive(Serialize)]
struct Named<'a, T> {
    name: &'a str,
    it: T,
}

/// A model as it decides a program: as the job defines it, but for where
/// its file is, and its file's content.
#[derive(Serialize)]
struct ModelContent {
    model: ModelDef,
    content: Option<String>,
}

/// Version of [`Decides`]: changed whenever what goes into a fingerprint
/// does, so no fingerprint recorded before reads as current after.
const WHAT: &str = "camcraft NC program setup, 1";

/// The fingerprint of setup `entry` as NC program `output` of `job` writes
/// it: the SHA-256, in hex, of everything that decides its files (see the
/// module). Files are found from `job_dir`. An error where a model file or
/// profile file cannot be read: what it says cannot be known.
pub fn fingerprint(
    job: &Job,
    output: &NcProgram,
    entry: &OutputSetup,
    job_dir: &Path,
) -> Result<String, SessionError> {
    fingerprint_with(job, output, entry, job_dir, &mut file_content)
}

/// A file's content, as the fingerprint takes it: its SHA-256, in hex, or why
/// it is not known.
pub type Contents<'a> = dyn FnMut(&Path) -> Result<String, SessionError> + 'a;

/// [`fingerprint`], each file's content taken from `contents`, as
/// [`file_content`] gives it: a front end gives what it loaded, each model's
/// content as its file was read when it was loaded ([`crate::Model::content`]),
/// and reads nothing to answer.
pub fn fingerprint_with(
    job: &Job,
    output: &NcProgram,
    entry: &OutputSetup,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Result<String, SessionError> {
    let Some((index, setup)) = job
        .setups
        .iter()
        .enumerate()
        .find(|(_, s)| s.name == entry.name)
    else {
        return Err(camcraft_core::job::JobError::UnknownOutputSetup {
            output: output.name.clone(),
            setup: entry.name.clone(),
        }
        .into());
    };
    let mut setup = setup.clone();
    // Its operations up to the last one written: each one before it cuts the
    // material it cuts, and none after it changes what it writes.
    let last = entry.taken(&setup).last().map_or(0, |&i| i + 1);
    setup.operations.truncate(last);
    let tools = setup
        .operations
        .iter()
        .filter_map(|op| op.tool.as_deref())
        .filter_map(|t| job.tools.get_key_value(t))
        .map(|(name, spec)| (name.as_str(), spec.without_id()))
        .collect();
    let stocks = setup.stocks.iter().filter_map(|s| job.stock(s)).collect();
    let models = job
        .models_for(index)
        .into_iter()
        .map(|m| model_content(m, job_dir, contents))
        .collect::<Result<_, _>>()?;
    let post = if Profile::builtin(&output.post).is_some() {
        Post::Builtin(&output.post)
    } else {
        Post::File(contents(&fs::resolve(job_dir, &output.post))?)
    };
    let machine = output.machine.as_deref().and_then(|name| {
        job.machines.get(name).map(|it| Named {
            name,
            it: it.without_id(),
        })
    });
    let file = entry.file_name();
    let decides = Decides {
        what: WHAT,
        post,
        machine,
        files: output.files,
        wcs: entry.wcs,
        file: &file,
        operations: entry.operations.as_deref(),
        tolerance: job.tolerance,
        setup,
        tools,
        stocks,
        models,
    };
    let text = toml::to_string(&decides)?;
    Ok(hex(&Sha256::digest(text.as_bytes())))
}

/// Model `m` as it decides a program, its file found from `job_dir`.
fn model_content(
    m: &ModelDef,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Result<ModelContent, SessionError> {
    let content = if m.path.is_empty() {
        None
    } else {
        Some(contents(&fs::resolve(job_dir, &m.path))?)
    };
    Ok(ModelContent {
        model: ModelDef {
            path: String::new(),
            ..m.clone()
        },
        content,
    })
}

/// The SHA-256 of the file at `path`, in hex: a file's content, as the
/// fingerprint takes it ([`content_of`] its bytes).
pub fn file_content(path: &Path) -> Result<String, SessionError> {
    let bytes = std::fs::read(path).map_err(|source| SessionError::JobIo {
        path: path.display().to_string(),
        source,
    })?;
    Ok(content_of(&bytes))
}

/// Files' contents known already, by where they are, as [`Contents`]: a file
/// not among them is not known ([`SessionError::NotRead`]), and none is read.
pub fn known(
    contents: &HashMap<PathBuf, String>,
) -> impl FnMut(&Path) -> Result<String, SessionError> + '_ {
    |path| {
        contents
            .get(path)
            .cloned()
            .ok_or_else(|| SessionError::NotRead {
                path: path.display().to_string(),
            })
    }
}

/// The SHA-256 of `bytes`, in hex: what a file holding them says, as the
/// fingerprint takes it. A model is taken so as it is loaded, from the bytes
/// its reader read ([`crate::Model::content`]), so a front end has it without
/// reading the file again.
pub fn content_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Where NC program `output` stands, by the fingerprints of the setups it
/// writes against those recorded when it was last written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// No setup it writes has been written by it.
    NotOutput,
    /// Every setup it writes was written as the job has it now.
    Current,
    /// These setups it writes were written otherwise than the job has them
    /// now, or not written, by name.
    OutOfDate(Vec<String>),
    /// None it writes is known to be out of date, but these, by name, cannot
    /// be fingerprinted now: what a file of theirs says is not known, a model
    /// not loaded yet or that failed to load, or a file that cannot be read.
    NotKnown(Vec<String>),
}

/// Where NC program `output` of `job` stands ([`Standing`]), files found from
/// `job_dir`.
pub fn standing(job: &Job, output: &NcProgram, job_dir: &Path) -> Standing {
    standing_with(job, output, job_dir, &mut file_content)
}

/// [`standing`], each file's content taken from `contents`
/// ([`fingerprint_with`]).
pub fn standing_with(
    job: &Job,
    output: &NcProgram,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Standing {
    if output.setups.iter().all(|s| s.posted.is_none()) {
        return Standing::NotOutput;
    }
    let mut stale = Vec::new();
    let mut unknown = Vec::new();
    for s in &output.setups {
        let Some(posted) = s.posted.as_deref() else {
            stale.push(s.name.clone());
            continue;
        };
        match fingerprint_with(job, output, s, job_dir, contents) {
            Ok(now) if now == posted => {}
            Ok(_) => stale.push(s.name.clone()),
            Err(_) => unknown.push(s.name.clone()),
        }
    }
    if !stale.is_empty() {
        Standing::OutOfDate(stale)
    } else if !unknown.is_empty() {
        Standing::NotKnown(unknown)
    } else {
        Standing::Current
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
