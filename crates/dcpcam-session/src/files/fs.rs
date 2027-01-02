//! Files: where a job is and what it is called, where its models are, and
//! writing so that a crash or a full disk never leaves half a file.
//!
//! A job names its models by paths relative to its own folder, with `/` between
//! folders on every system, so a job and its models can move together.

use std::path::{Component, Path, PathBuf};

use crate::library::renamed::BEFORE;

/// Where a file is written before it is moved to `path`: beside it, so the
/// move is a rename within one folder, named for what is `doing` it.
pub(crate) fn beside(path: &Path, doing: &str) -> PathBuf {
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".dcpcam-{doing}"));
    PathBuf::from(temp)
}

/// Write `contents`, text or a picture's bytes, beside `path` and move it into
/// place; on failure, nothing is left beside it.
///
/// What is written is on the disk before it is moved into place
/// ([`write_synced`]), so a power cut leaves `path` holding what it held or
/// what was written, never an empty or half-written file under its name:
/// without that, a file system may record the move before the bytes, and
/// come back with the new name over nothing. The folder's entry is then
/// made to last where the system has a way to ask ([`sync_folder`]).
pub fn write_atomically(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    let temp = beside(path, "saving");
    let written =
        write_synced(&temp, contents.as_ref()).and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    } else {
        sync_folder(path);
    }
    written
}

/// Write `contents` to a new file at `path`, and have the system put it on
/// the disk before this returns (`fsync`, or `FlushFileBuffers` on Windows):
/// what a file moved into place afterwards holds whatever happens next.
pub(crate) fn write_synced(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::File::create(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

/// Have the system put the folder entry of `path`, a file just moved into
/// place, on the disk, where it has a way to ask.
///
/// On Linux and macOS a folder is opened and synced as a file is, so the
/// move itself lasts through a power cut. It is asked and not insisted on:
/// some file systems refuse to sync a folder, and the file is whole either
/// way. Windows gives no way to sync a folder through the standard library;
/// NTFS journals the move, so after a power cut the name is the old file's
/// or the new one's, each whole, and which of them is not promised.
#[cfg(unix)]
pub(crate) fn sync_folder(path: &Path) {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty())
        && let Ok(dir) = std::fs::File::open(dir)
    {
        let _ = dir.sync_all();
    }
}

/// As on Linux and macOS, where there is a way to ask: here there is none,
/// and nothing is done.
#[cfg(not(unix))]
pub(crate) fn sync_folder(_path: &Path) {}

/// Where a path a job gives is, from the job's folder. An absolute path is where
/// it says.
pub fn resolve(job_dir: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        job_dir.join(p)
    }
}

/// The folder a job's relative paths start from: the job file's own, or the
/// current folder for a bare file name.
pub fn job_dir(path: &Path) -> PathBuf {
    path.parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// The extension of a job's file, then the one it had before 0.30.0.
pub const JOB_EXTENSIONS: [&str; 2] = ["dcpcam", BEFORE];

/// `path` with the job extension, if it has none; in place of the one before.
pub fn with_job_extension(path: &Path) -> PathBuf {
    let [now, before] = JOB_EXTENSIONS;
    let has = |ext: &str| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    };
    if has(now) {
        path.to_path_buf()
    } else if has(before) {
        path.with_extension(now)
    } else {
        let mut p = path.as_os_str().to_owned();
        p.push(".dcpcam");
        PathBuf::from(p)
    }
}

/// A path as the file system has it, links followed, when it exists; otherwise
/// its folder's, with its name on the end; otherwise as given. Two paths to
/// the same file, however written (`..` in them, another case, `\\?\` before
/// them), are the same path here. It asks the file system, which may take as
/// long as a network share asleep takes to wake: never from the window's
/// thread.
pub fn real(path: &Path) -> PathBuf {
    if let Ok(p) = path.canonicalize() {
        return p;
    }
    match (path.parent(), path.file_name()) {
        (Some(dir), Some(name)) => dir
            .canonicalize()
            .map_or_else(|_| path.to_path_buf(), |d| d.join(name)),
        _ => path.to_path_buf(),
    }
}

/// `path` as written, made whole and plain without asking the file system:
/// from the current folder where it is relative, `.` left out, each `..`
/// taken with the folder before it, and on Windows without the `\\?\` a path
/// the file system has resolved starts with ([`unverbatim`]). Windows takes
/// `..` this way itself, so there it names the file the path names;
/// elsewhere a `..` after a link goes up from where the link leads, which
/// only [`real`] knows.
pub fn tidy(path: &Path) -> PathBuf {
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let whole = unverbatim(&whole).unwrap_or(whole);
    let mut out = PathBuf::new();
    for c in whole.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                // The root's parent is the root.
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(".."),
            },
            other => out.push(other),
        }
    }
    out
}

/// What tells the file `path` names from any other by its name alone,
/// without asking the file system: [`tidy`], and on Windows in one case, as
/// Windows compares names. Two names of one file that differ only so are the
/// same here; a name through a link, or a short name Windows made, is not.
pub fn named(path: &Path) -> PathBuf {
    let tidy = tidy(path);
    if cfg!(windows) {
        PathBuf::from(tidy.to_string_lossy().to_lowercase())
    } else {
        tidy
    }
}

/// How a job in `from_dir` names `to`: relative, with `/` between folders, or
/// absolute when the two share no root (another drive), as a person writes it.
///
/// On Windows the two are compared as written ([`tidy`], a folder's name in
/// either case), as Windows takes them itself, and nothing is asked of the
/// file system: a job's folder and its models may be on a network share that
/// is asleep, and a model is named this way as it is added, on the window's
/// thread. Elsewhere `..` goes up from where a link leads, so the two are
/// found as the file system has them ([`real`]).
pub fn relative_path(from_dir: &Path, to: &Path) -> String {
    #[cfg(windows)]
    let (from, target) = (tidy(from_dir), tidy(to));
    #[cfg(not(windows))]
    let (from, target) = (real(from_dir), real(to));
    let a: Vec<Component<'_>> = from.components().collect();
    let b: Vec<Component<'_>> = target.components().collect();
    let common = a
        .iter()
        .zip(&b)
        .take_while(|(x, y)| same_part(x, y))
        .count();
    // Nothing in common but the root, or not even that: not worth walking up to.
    let shared = a
        .iter()
        .take(common)
        .any(|c| matches!(c, Component::Normal(_)));
    if !shared {
        return target.display().to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..a.len() {
        parts.push("..".into());
    }
    for c in b.iter().skip(common) {
        parts.push(c.as_os_str().to_string_lossy().into_owned());
    }
    parts.join("/")
}

/// Whether `a` and `b` name the same part of a path: on Windows, a drive or
/// a folder named in either case.
fn same_part(a: &Component<'_>, b: &Component<'_>) -> bool {
    if cfg!(windows) {
        let lower = |c: &Component<'_>| c.as_os_str().to_string_lossy().to_lowercase();
        std::mem::discriminant(a) == std::mem::discriminant(b) && lower(a) == lower(b)
    } else {
        a == b
    }
}

/// `path` as a person writes it, where Windows has resolved it: a path the
/// file system has resolved starts `\\?\` (`\\?\C:\...`,
/// `\\?\UNC\server\...`), which tells Windows to take it exactly as written;
/// without it (`C:\...`, `\\server\...`) it is the path everything else
/// expects, and Rust's own file functions put it back on a path too long to
/// do without it. `None` for a path without it, or on another system.
fn unverbatim(path: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let mut parts = path.components();
        if let Some(Component::Prefix(prefix)) = parts.next() {
            let head = match prefix.kind() {
                Prefix::VerbatimDisk(drive) => format!("{}:", char::from(drive)),
                Prefix::VerbatimUNC(server, share) => format!(
                    r"\\{}\{}",
                    server.to_string_lossy(),
                    share.to_string_lossy()
                ),
                _ => return None,
            };
            let mut written = std::ffi::OsString::from(head);
            written.push(parts.as_path().as_os_str());
            return Some(PathBuf::from(written));
        }
    }
    let _ = path;
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dcpcam-fs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models/m.step"), "").unwrap();
        dir
    }

    #[test]
    fn paths_are_relative_to_the_job() {
        let root = temp("rel");
        assert_eq!(
            relative_path(&root.join("a"), &root.join("models/m.step")),
            "../models/m.step"
        );
        assert_eq!(
            relative_path(&root, &root.join("models/m.step")),
            "models/m.step"
        );
        assert_eq!(
            resolve(&root.join("a"), "../models/m.step")
                .canonicalize()
                .unwrap(),
            root.join("models/m.step").canonicalize().unwrap()
        );
    }

    /// A model on another drive is named whole, as a person writes it: not with
    /// the `\\?\` Windows puts before a path it has resolved, and still the
    /// same file.
    #[cfg(windows)]
    #[test]
    fn a_path_on_another_drive_is_written_plainly() {
        let root = temp("plain");
        let file = root.join("models/m.step");
        let canonical = file.canonicalize().unwrap();
        assert!(canonical.to_string_lossy().starts_with(r"\\?\"));
        let written = tidy(&canonical);
        assert!(
            !written.to_string_lossy().starts_with(r"\\?\"),
            "{written:?}"
        );
        assert_eq!(real(&written), canonical);
        // From a folder on a drive it shares nothing with, given as Windows
        // resolved it.
        let named = relative_path(Path::new(r"Z:\dcpcam-nowhere"), &canonical);
        assert!(!named.starts_with(r"\\?\"), "{named}");
        assert!(Path::new(&named).is_absolute(), "{named}");
        assert_eq!(real(Path::new(&named)), canonical);
        // A path Windows did not resolve is left as it was.
        assert_eq!(tidy(Path::new(r"C:\x\y")), Path::new(r"C:\x\y"));
    }

    /// Without asking the file system, a path is made whole and plain: `.`
    /// left out, `..` taken with the folder before it, never past the root;
    /// and on Windows a folder named in another case, or the drive, is the
    /// same folder, and the job names its model from it as Windows would.
    #[test]
    fn a_path_is_made_plain_as_written() {
        let root = if cfg!(windows) {
            PathBuf::from(r"C:\nowhere-dcpcam")
        } else {
            PathBuf::from("/nowhere-dcpcam")
        };
        let job = root.join("jobs");
        assert_eq!(
            tidy(&job.join("./a/../../models/m.step")),
            root.join("models/m.step")
        );
        assert_eq!(tidy(&root.join("../../..")), tidy(&root.join("..")));
        assert_eq!(
            relative_path(&job, &root.join("models/m.step")),
            "../models/m.step"
        );
        if cfg!(windows) {
            assert_eq!(
                named(Path::new(r"c:\Nowhere-Dcpcam\JOBS\..\Models\M.step")),
                named(&root.join("models/m.step"))
            );
            assert_eq!(
                relative_path(
                    Path::new(r"c:\NOWHERE-dcpcam\Jobs"),
                    &root.join("models/m.step")
                ),
                "../models/m.step"
            );
        }
    }

    #[test]
    fn a_job_names_its_folder_and_extension() {
        assert_eq!(job_dir(Path::new("part.dcpcam")), Path::new("."));
        assert_eq!(job_dir(Path::new("jobs/part.dcpcam")), Path::new("jobs"));
        assert_eq!(
            with_job_extension(Path::new("part")),
            Path::new("part.dcpcam")
        );
        assert_eq!(
            with_job_extension(Path::new("part.camcraft")),
            Path::new("part.dcpcam"),
            "the one before gives way"
        );
        assert_eq!(
            with_job_extension(Path::new("part.DCPCAM")),
            Path::new("part.DCPCAM")
        );
    }
}
