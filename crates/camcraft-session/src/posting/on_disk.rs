//! The files a job says it wrote, and how each is on disk now
//! ([decision 0112]).
//!
//! When an NC program writes a setup's files, the job records each one: its
//! name in the NC program's folder and the SHA-256 of the bytes written
//! (`posted_file`, [`camcraft_core::job::PostedFile`]). The hash is of the
//! file as it was written, the line naming the build with it: what is asked
//! of it is whether the file there is the one this job wrote, which any
//! build can answer by reading it, and not whether this build would write
//! the same, which the fingerprint answers of the job
//! ([`crate::posting::fingerprint`]) with the build left out.
//!
//! From that record:
//!
//! - where an NC program stands is true of the disk: a job that is as it
//!   was posted, but whose file is missing or is not what it wrote, is
//!   [`Standing::NotAsPosted`], never current;
//! - posting writes over a file without asking only where the record says
//!   it is this job's and it is still as written, and removes only such
//!   files ([`crate::posting::post`]).
//!
//! A setup posted by a build before files were recorded has a fingerprint
//! and no files: nothing is known of its files, and it stands by the job
//! alone until it is posted again, which records them.
//!
//! Reading a file to know is never the window's: a front end asks from a
//! worker ([`look`]), which reads a file again only where its size or date
//! has changed since it last did.
//!
//! [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use camcraft_core::job::{Job, NcProgram};

use crate::posting::fingerprint::{Standing, content_of};
use crate::posting::post::output_folder;

/// How a file a job recorded writing is on disk now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileNow {
    /// There, holding what the job wrote.
    AsWritten,
    /// Not there.
    Missing,
    /// There, holding something else: another job's program, this job's
    /// from changes that were not saved, or the file edited.
    Changed,
    /// There, but it cannot be read: why.
    Unreadable(String),
}

/// A file's size and date when it was last read: where neither has changed,
/// it is not read again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: SystemTime,
}

/// A file as it was last looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// How it was.
    pub now: FileNow,
    /// The content it was held to.
    content: String,
    stamp: Option<Stamp>,
}

impl Seen {
    /// A file just written holding `content`: as written, until it is
    /// looked at.
    pub fn written(content: impl Into<String>) -> Self {
        Self {
            now: FileNow::AsWritten,
            content: content.into(),
            stamp: None,
        }
    }

    /// Whether it was held to `content`.
    pub fn is_of(&self, content: &str) -> bool {
        self.content == content
    }
}

/// A file a job recorded writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The NC program that wrote it.
    pub output: String,
    /// The setup it is of.
    pub setup: String,
    /// Where it is: in the NC program's folder, by the name recorded.
    pub path: PathBuf,
    /// The SHA-256 of what was written, in hex.
    pub content: String,
}

/// Every file `job` records writing, where each is now, the NC programs'
/// folders found from `job_dir`. Reads nothing.
pub fn recorded_files(job: &Job, job_dir: &Path) -> Vec<Recorded> {
    job.outputs
        .iter()
        .flat_map(|o| recorded_by(o, job_dir))
        .collect()
}

/// The files NC program `output` records writing ([`recorded_files`]).
pub fn recorded_by(output: &NcProgram, job_dir: &Path) -> Vec<Recorded> {
    let dir = output_folder(output, job_dir, None);
    output
        .setups
        .iter()
        .flat_map(|e| {
            e.posted_files
                .iter()
                .flatten()
                .map(|f| (e.name.clone(), f.name.clone(), f.content.clone()))
        })
        .map(|(setup, name, content)| Recorded {
            output: output.name.clone(),
            setup,
            path: dir.join(name),
            content,
        })
        .collect()
}

/// Look at the file at `path`, which a job recorded writing with `content`:
/// how it is now. It is read, all of it, unless `seen` is of the same
/// content and its size and date are what they were then. Reads a file, so
/// never from a window's thread.
pub fn look(path: &Path, content: &str, seen: Option<&Seen>) -> Seen {
    let is = |now, stamp| Seen {
        now,
        content: content.to_string(),
        stamp,
    };
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return is(FileNow::Missing, None),
        Err(e) => return is(FileNow::Unreadable(e.to_string()), None),
    };
    if !meta.is_file() {
        return is(FileNow::Changed, None);
    }
    let stamp = meta.modified().ok().map(|modified| Stamp {
        len: meta.len(),
        modified,
    });
    if let Some(seen) = seen
        && seen.content == content
        && stamp.is_some()
        && seen.stamp == stamp
        && matches!(seen.now, FileNow::AsWritten | FileNow::Changed)
    {
        return seen.clone();
    }
    match std::fs::read(path) {
        Ok(bytes) if content_of(&bytes) == content => is(FileNow::AsWritten, stamp),
        Ok(_) => is(FileNow::Changed, stamp),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => is(FileNow::Missing, None),
        Err(e) => is(FileNow::Unreadable(e.to_string()), None),
    }
}

/// The files NC program `output` of a job records writing that are not as
/// it wrote them, each with how it is, its folder found from `job_dir`.
/// Reads each file.
pub fn not_as_written(output: &NcProgram, job_dir: &Path) -> Vec<(PathBuf, FileNow)> {
    recorded_by(output, job_dir)
        .into_iter()
        .map(|r| {
            let now = look(&r.path, &r.content, None).now;
            (r.path, now)
        })
        .filter(|(_, now)| *now != FileNow::AsWritten)
        .collect()
}

impl Standing {
    /// This standing, of the job, made true of the disk: one that says
    /// every setup is as it was written says so only where every file
    /// recorded is as written too; with `files`, those that are not, it is
    /// [`Standing::NotAsPosted`]. Any other is left: an NC program out of
    /// date is posted again whatever its files hold, and posting says what
    /// is in the way.
    #[must_use]
    pub fn on_disk(self, files: Vec<(PathBuf, FileNow)>) -> Self {
        match self {
            Self::Current if !files.is_empty() => Self::NotAsPosted(files),
            other => other,
        }
    }
}

/// How file `path` is, `now`, in words, as "top.nc is not in its folder":
/// the file by its name alone.
pub fn said(path: &Path, now: &FileNow) -> String {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    match now {
        FileNow::AsWritten => format!("{name} is as this job wrote it"),
        FileNow::Missing => format!("{name} is not in its folder"),
        FileNow::Changed => format!("{name} is not the file this job wrote"),
        FileNow::Unreadable(why) => format!("{name} cannot be read ({why})"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
