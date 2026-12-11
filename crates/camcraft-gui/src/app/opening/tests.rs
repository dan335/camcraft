//! What a job that cannot be opened says: each kind of failure in its own
//! words, told from the system's code or the error's kind, never its text.
//!
//! The failures a test can make are made for real, in a folder of the test's
//! own: a file not there, a folder not there, a file that is no job. A share
//! that refuses this computer, or cannot be reached, cannot be had in a
//! test: for those the codes the systems give are mapped, and the words are
//! made from an error with that code, as reading the file would give it.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::io;
use std::path::{Path, PathBuf};

use camcraft_session::SessionError;

use super::*;

/// A folder of the test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("camcraft-opening-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What opening `path` says, read for real.
fn opened(path: &Path) -> OpenFailed {
    let Err(e) = camcraft_session::open_job(path) else {
        panic!("{} opened", path.display());
    };
    OpenFailed::new(path.to_path_buf(), &e)
}

/// What opening `path` says when reading it fails with the system's `code`.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn failing_with(path: &str, code: i32) -> OpenFailed {
    let e = SessionError::JobIo {
        path: path.into(),
        source: io::Error::from_raw_os_error(code),
    };
    OpenFailed::new(PathBuf::from(path), &e)
}

/// Windows: a share that will not take this computer's sign-in (1326, wrong
/// name or password, as after a restart; 1219, signed in to that server as
/// someone else already; and the account's own troubles), one that cannot
/// be reached (53, the network path not found; 67, the share's name not
/// found; a drive not ready or not there; a network or host down), no
/// permission (5), and the file or folder not there (2, 3). Codes chosen
/// from `winerror.h` for what reading a file on a share or a drive gives.
#[test]
fn windows_codes_say_why() {
    for code in [86, 1219, 1244, 1326, 1327, 1330, 1331, 1909] {
        assert_eq!(windows(code), Some(Cause::SignIn), "{code}");
    }
    for code in [
        15, 21, 51, 53, 54, 59, 64, 67, 121, 1201, 1222, 1231, 1232, 2250,
    ] {
        assert_eq!(windows(code), Some(Cause::Unreachable), "{code}");
    }
    assert_eq!(windows(5), Some(Cause::NotAllowed));
    assert_eq!(windows(2), Some(Cause::Gone));
    assert_eq!(windows(3), Some(Cause::Gone));
    // Anything else is left to its kind.
    assert_eq!(windows(32), None);
}

/// Linux: a share mounted for each user, with no key or one run out
/// (ENOKEY, EKEYEXPIRED, EKEYREVOKED, EKEYREJECTED), a host down
/// (EHOSTDOWN), a drive with no medium (ENOMEDIUM); the rest by their kind,
/// which Rust gives them: ENOENT and ENOTDIR not there, EACCES and EPERM no
/// permission, ENETUNREACH, EHOSTUNREACH, ETIMEDOUT, ESTALE not reached.
/// macOS: EAUTH and ENEEDAUTH a sign-in, EHOSTDOWN a host down.
#[test]
fn linux_and_macos_codes_say_why() {
    for code in 126..=129 {
        assert_eq!(linux(code), Some(Cause::SignIn), "{code}");
    }
    assert_eq!(linux(112), Some(Cause::Unreachable));
    assert_eq!(linux(123), Some(Cause::Unreachable));
    assert_eq!(linux(2), None);
    assert_eq!(macos(80), Some(Cause::SignIn));
    assert_eq!(macos(81), Some(Cause::SignIn));
    assert_eq!(macos(64), Some(Cause::Unreachable));
    assert_eq!(macos(2), None);
}

/// Where the code says nothing more, the kind does.
#[test]
fn kinds_say_why() {
    use io::ErrorKind as K;
    assert_eq!(by_kind(K::NotFound), Cause::Gone);
    assert_eq!(by_kind(K::NotADirectory), Cause::Gone);
    assert_eq!(by_kind(K::PermissionDenied), Cause::NotAllowed);
    for kind in [
        K::NetworkUnreachable,
        K::HostUnreachable,
        K::NetworkDown,
        K::TimedOut,
        K::StaleNetworkFileHandle,
        K::NotConnected,
    ] {
        assert_eq!(by_kind(kind), Cause::Unreachable, "{kind:?}");
    }
    assert_eq!(by_kind(K::InvalidData), Cause::NotAJob);
    assert_eq!(by_kind(K::Other), Cause::Unreadable);
}

/// On this system, an error read from a file with each code is told as the
/// table says: Windows gives a share not found the kind of a file not
/// found, and the code tells them apart.
#[test]
fn this_systems_errors_say_why() {
    let cause = |code| cause_of(&io::Error::from_raw_os_error(code));
    if cfg!(windows) {
        assert_eq!(cause(1326), Cause::SignIn);
        assert_eq!(cause(1219), Cause::SignIn);
        assert_eq!(cause(53), Cause::Unreachable);
        assert_eq!(cause(67), Cause::Unreachable);
        assert_eq!(cause(5), Cause::NotAllowed);
        assert_eq!(cause(2), Cause::Gone);
    } else if cfg!(target_os = "linux") {
        assert_eq!(cause(126), Cause::SignIn);
        assert_eq!(cause(113), Cause::Unreachable);
        assert_eq!(cause(13), Cause::NotAllowed);
        assert_eq!(cause(2), Cause::Gone);
    }
}

/// A job file not there: said to be no longer in its folder, the system's
/// words kept after, and nothing to try again.
#[test]
fn a_missing_file_says_it_is_no_longer_there() {
    let dir = scratch("missing-file");
    let failed = opened(&dir.join("part.camcraft"));
    assert_eq!(failed.cause, Cause::Gone);
    assert_eq!(failed.heading(), "Could not open part.camcraft");
    assert!(
        failed.advice.starts_with("It is no longer at ")
            && failed
                .advice
                .ends_with(". It may have been moved, renamed or deleted."),
        "{}",
        failed.advice
    );
    let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert!(failed.advice.contains(&folder), "{}", failed.advice);
    let system = failed.system.as_deref().unwrap();
    assert!(
        system.starts_with("The reason the system gave: "),
        "{system}"
    );
    assert!(system.contains("os error"), "{system}");
    assert!(!failed.retry);
}

/// A folder not there: the same, of the folder it was in.
#[test]
fn a_missing_folder_says_it_is_no_longer_there() {
    let dir = scratch("missing-folder");
    let failed = opened(&dir.join("gone").join("part.camcraft"));
    assert_eq!(failed.cause, Cause::Gone);
    assert!(failed.advice.contains("gone"), "{}", failed.advice);
}

/// A file read and not a job: its own words, as they were, made a sentence;
/// and a file that is not even text, words of its own.
#[test]
fn a_file_that_is_no_job_keeps_its_words() {
    let dir = scratch("no-job");
    let path = dir.join("notes.camcraft");
    std::fs::write(&path, "this is = not [a job").unwrap();
    let failed = opened(&path);
    assert_eq!(failed.cause, Cause::NotAJob);
    assert!(failed.advice.starts_with("Job "), "{}", failed.advice);
    assert!(failed.advice.contains("is not valid"), "{}", failed.advice);
    assert_eq!(failed.system, None);
    assert!(!failed.retry);

    let binary = dir.join("picture.camcraft");
    std::fs::write(&binary, [0xff, 0xfe, 0x00, 0x89]).unwrap();
    let failed = opened(&binary);
    assert_eq!(failed.cause, Cause::NotAJob);
    assert_eq!(
        failed.advice,
        "It is not a camcraft job. A job file is text, and this file is not."
    );
}

/// A share that will not take this computer's sign-in names the share,
/// server and share only, and says to sign in in the file manager; trying
/// again is offered. One that cannot be reached says so of it.
#[cfg(windows)]
#[test]
fn a_share_not_signed_in_to_says_to_sign_in() {
    let path = r"\\fileserver\cnc\jobs\tray.camcraft";
    let failed = failing_with(path, 1326);
    assert_eq!(failed.cause, Cause::SignIn);
    assert_eq!(failed.heading(), "Could not open tray.camcraft");
    assert_eq!(
        failed.advice,
        r"This computer is not signed in to \\fileserver\cnc. Open it in the file manager, sign in, then try again."
    );
    let system = failed.system.as_deref().unwrap();
    assert!(system.contains("(os error 1326)"), "{system}");
    assert!(failed.retry);

    let failed = failing_with(path, 53);
    assert_eq!(failed.cause, Cause::Unreachable);
    assert!(
        failed
            .advice
            .starts_with(r"\\fileserver\cnc could not be reached. "),
        "{}",
        failed.advice
    );
    assert!(failed.retry);

    // No permission on a share may be the wrong account: trying again is
    // offered; on a drive of this computer it is not.
    let failed = failing_with(path, 5);
    assert_eq!(failed.cause, Cause::NotAllowed);
    assert!(failed.retry);
    let failed = failing_with(r"C:\jobs\tray.camcraft", 5);
    assert_eq!(failed.advice, "This account is not allowed to read it.");
    assert!(!failed.retry);

    // A drive not there is named by its letter.
    let failed = failing_with(r"z:\jobs\tray.camcraft", 21);
    assert!(
        failed.advice.starts_with("Z: could not be reached. "),
        "{}",
        failed.advice
    );
}

/// Linux: a share mounted for each user, with no key, names the folder the
/// job is in, which is all that is known of the mount without asking.
#[cfg(target_os = "linux")]
#[test]
fn a_share_not_signed_in_to_says_to_sign_in() {
    let failed = failing_with("/mnt/cnc/jobs/tray.camcraft", 126);
    assert_eq!(failed.cause, Cause::SignIn);
    assert_eq!(
        failed.advice,
        "This computer is not signed in to /mnt/cnc/jobs. Open it in the file manager, sign in, then try again."
    );
    assert!(failed.retry);
}

/// The place named is the share or the drive on Windows, the folder
/// elsewhere.
#[test]
fn the_place_is_the_share_the_drive_or_the_folder() {
    if cfg!(windows) {
        assert_eq!(
            place(Path::new(r"\\srv\jobs\a\b\x.camcraft")),
            r"\\srv\jobs"
        );
        assert_eq!(
            place(Path::new(r"\\?\UNC\srv\jobs\a\x.camcraft")),
            r"\\srv\jobs"
        );
        assert_eq!(place(Path::new(r"D:\cnc\x.camcraft")), "D:");
    } else {
        assert_eq!(place(Path::new("/srv/jobs/x.camcraft")), "/srv/jobs");
    }
}

/// A failure is of the file however it is written.
#[test]
fn a_failure_is_of_its_file() {
    let dir = scratch("same");
    let failed = opened(&dir.join("part.camcraft"));
    assert!(failed.is_of(&dir.join("./part.camcraft")));
    assert!(!failed.is_of(&dir.join("other.camcraft")));
}

#[test]
fn words_are_made_a_sentence() {
    assert_eq!(
        sentence("job x is not valid: bad"),
        "Job x is not valid: bad."
    );
    assert_eq!(sentence("Already one."), "Already one.");
}
