//! What dcpcam keeps of the name it had before 0.30.0, camcraft
//! ([decision 0149]): what it made under that name is found and read.
//!
//! A job saved as `.camcraft` opens ([`crate::files::fs::JOB_EXTENSIONS`]), a
//! program's head that names camcraft is dcpcam's own
//! ([`dcpcam_post::render::written_by_dcpcam`]), and a shared folder's
//! `camcraft` folder is the one used ([`super::shared::Reach::of`]). This
//! brings over what the computer itself keeps: the tool and machine
//! libraries, the themes, and what the app remembers.
//!
//! [decision 0149]: ../../../../docs/decisions/0149-the-name-is-dcpcam.md

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

/// The name before.
pub const BEFORE: &str = "camcraft";

/// Where this computer keeps dcpcam's files.
pub fn folders() -> Option<ProjectDirs> {
    ProjectDirs::from("", "", "dcpcam")
}

/// Copy what camcraft kept on this computer to where dcpcam keeps it, where
/// dcpcam has nothing yet: once, as the app starts, before anything is read. Camcraft's own stays as it was, for a version of it still in use.
/// Why a folder could not be copied, a line each; it is tried again at the
/// next start.
pub fn bring_over() -> Vec<String> {
    let (Some(now), Some(before)) = (folders(), ProjectDirs::from("", "", BEFORE)) else {
        return Vec::new();
    };
    let mut pairs = vec![
        (
            before.data_dir().to_path_buf(),
            now.data_dir().to_path_buf(),
        ),
        (
            before.config_dir().to_path_buf(),
            now.config_dir().to_path_buf(),
        ),
    ];
    pairs.dedup();
    pairs
        .iter()
        .filter_map(|(from, to)| {
            bring(from, to)
                .err()
                .map(|e| format!("{} could not be copied: {e}", from.display()))
        })
        .collect()
}

/// Copy the folder `from` to `to`, whole or not at all, where there is a
/// `from` and no `to`.
fn bring(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() || !from.is_dir() {
        return Ok(());
    }
    // Made beside it and then named, so one cut short is not taken for it.
    let mut part = to.as_os_str().to_owned();
    part.push(format!(".{}", std::process::id()));
    let part = PathBuf::from(part);
    let done = copy(from, &part).and_then(|()| std::fs::rename(&part, to));
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&part);
        // Another start of it, at the same moment, got there first.
        if to.exists() {
            return Ok(());
        }
    }
    done
}

/// Copy the folder `from` and all in it to `to`.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to)?;
        } else {
            std::fs::copy(&path, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dcpcam-renamed-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// All that was kept comes over, folders in it too, and what was there
    /// stays; a second start copies nothing over what has changed since.
    #[test]
    fn what_was_kept_comes_over_once() {
        let dir = scratch("once");
        let (from, to) = (dir.join("camcraft/data"), dir.join("dcpcam/data"));
        std::fs::create_dir_all(from.join("themes")).unwrap();
        std::fs::write(from.join("tools.toml"), "tools").unwrap();
        std::fs::write(from.join("themes/mine.toml"), "theme").unwrap();
        bring(&from, &to).unwrap();
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        assert_eq!(read(to.join("tools.toml")), "tools");
        assert_eq!(read(to.join("themes/mine.toml")), "theme");
        assert_eq!(read(from.join("tools.toml")), "tools", "left as it was");
        let only: Vec<_> = std::fs::read_dir(dir.join("dcpcam")).unwrap().collect();
        assert_eq!(only.len(), 1, "no part of a copy is left");

        std::fs::write(to.join("tools.toml"), "changed").unwrap();
        bring(&from, &to).unwrap();
        assert_eq!(read(to.join("tools.toml")), "changed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A computer that never had camcraft gets no folder.
    #[test]
    fn nothing_kept_brings_nothing() {
        let dir = scratch("none");
        bring(&dir.join("camcraft"), &dir.join("dcpcam")).unwrap();
        assert!(!dir.join("dcpcam").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
