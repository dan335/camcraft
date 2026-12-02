//! Showing a file or a folder in the system's file manager.
//!
//! Windows and macOS each have one file manager and a way to ask it for a
//! file picked out in its folder. A Linux desktop may have any, and the one
//! thing all of them answer is being asked to open a folder (`xdg-open`), so
//! there a file's folder is opened and the file is not picked out.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a menu calls [`show`].
pub const SHOW: &str = "Show in folder";

/// Show `file` in the file manager: picked out in its folder where the system
/// can, its folder opened where it cannot. A file that is not there any more
/// has the folder it was in opened instead.
pub fn show(file: &Path) -> io::Result<()> {
    let file = std::path::absolute(file)?;
    if file.exists() {
        return run(picked_out(&file));
    }
    match file.parent() {
        Some(folder) if folder.is_dir() => run(opened(folder)),
        _ => Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("'{}' and its folder are not there", file.display()),
        )),
    }
}

/// Open `folder` in the file manager.
pub fn open(folder: &Path) -> io::Result<()> {
    run(opened(&std::path::absolute(folder)?))
}

/// A program and what it is told.
type Asked = (&'static str, Vec<OsString>);

/// What opens `folder`, an absolute path.
fn opened(folder: &Path) -> Asked {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    (program, vec![folder.into()])
}

/// What shows `file`, an absolute path that exists, picked out in its folder;
/// or opens its folder, on a desktop with no one way to pick a file out.
fn picked_out(file: &Path) -> Asked {
    if cfg!(windows) {
        // One word, the path in quotes after the comma: the form the file
        // manager reads whatever spaces and commas the path has. No Windows
        // path has a quote in it.
        let mut select = OsString::from("/select,\"");
        select.push(file);
        select.push("\"");
        ("explorer", vec![select])
    } else if cfg!(target_os = "macos") {
        ("open", vec!["-R".into(), file.into()])
    } else {
        opened(
            &file
                .parent()
                .map_or_else(|| PathBuf::from("/"), Path::to_path_buf),
        )
    }
}

/// Start `program` with `told`, and leave it to itself: it is waited for off
/// to one side, so it is not left behind as a finished process nobody asked
/// after. How it ends says nothing (Windows' file manager ends in failure
/// having done as asked), so only not starting is an error.
fn run((program, told): Asked) -> io::Result<()> {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        // As written: the quotes are part of the word, not to be escaped.
        use std::os::windows::process::CommandExt;
        for word in &told {
            command.raw_arg(word);
        }
    }
    #[cfg(not(windows))]
    command.args(&told);
    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A file is picked out in its folder on Windows and macOS, and its
    /// folder opened elsewhere; nothing is started here.
    #[test]
    fn a_file_is_picked_out_where_the_system_can() {
        let file = if cfg!(windows) {
            Path::new(r"C:\my parts\bowl, small.step")
        } else {
            Path::new("/home/me/my parts/bowl, small.step")
        };
        let (program, told) = picked_out(file);
        if cfg!(windows) {
            assert_eq!(program, "explorer");
            assert_eq!(
                told,
                [OsString::from(r#"/select,"C:\my parts\bowl, small.step""#)]
            );
        } else if cfg!(target_os = "macos") {
            assert_eq!(program, "open");
            assert_eq!(told, [OsString::from("-R"), file.into()]);
        } else {
            assert_eq!(program, "xdg-open");
            assert_eq!(told, [OsString::from("/home/me/my parts")]);
        }
    }

    /// A folder is opened by the system's own opener, given the folder alone.
    #[test]
    fn a_folder_is_opened_by_the_systems_opener() {
        let folder = if cfg!(windows) {
            Path::new(r"C:\my parts")
        } else {
            Path::new("/home/me/my parts")
        };
        let (program, told) = opened(folder);
        let expected = if cfg!(windows) {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        assert_eq!(program, expected);
        assert_eq!(told, [OsString::from(folder)]);
    }

    /// A file that is gone, in a folder that is gone, is an error that names
    /// it, and nothing is started.
    #[test]
    fn a_file_and_folder_both_gone_is_an_error() {
        let gone = std::env::temp_dir()
            .join("camcraft-no-such-folder-7f3a")
            .join("part.step");
        let e = show(&gone).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::NotFound);
        assert!(e.to_string().contains("part.step"));
    }
}
