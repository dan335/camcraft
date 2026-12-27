//! The start screen: a job that cannot be opened said once, and replaced or
//! taken away, run on the whole app a frame at a time.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::PathBuf;

/// A folder of the test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("camcraft-start-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A path under the home folder is shown from `~`; one beside it, whose
/// name only begins as the home folder's does, and one elsewhere, whole.
#[test]
fn a_path_under_home_is_shown_from_its_tilde() {
    use super::shown_from;
    let root = scratch("home");
    let home = root.join("me");
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(
        shown_from(&home.join("jobs").join("tray.camcraft"), Some(&home)),
        format!("~{sep}jobs{sep}tray.camcraft")
    );
    assert_eq!(shown_from(&home, Some(&home)), "~");
    let beside = root.join("meme").join("tray.camcraft");
    assert_eq!(
        shown_from(&beside, Some(&home)),
        beside.display().to_string()
    );
    assert_eq!(shown_from(&beside, None), beside.display().to_string());
    if cfg!(windows) {
        // Windows names a folder in either case.
        let upper = PathBuf::from(home.display().to_string().to_uppercase());
        assert_eq!(
            shown_from(&upper.join("jobs"), Some(&home)),
            format!("~{sep}jobs")
        );
    }
}

/// One file is one row, however the path to it was written: through `.`
/// and `..`, relative to the folder the app started in, and on Windows in
/// another case, with `/`, or as Windows gives a path it has resolved
/// (`\\?\`). Each is kept whole and plain, the latest first.
#[test]
fn one_file_written_several_ways_is_one_row() {
    use super::remember;
    let dir = scratch("one-row");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let job = dir.join("tray.camcraft");
    std::fs::write(&job, "").unwrap();
    let mut ways = vec![
        job.clone(),
        dir.join(".").join("tray.camcraft"),
        dir.join("sub").join("..").join("tray.camcraft"),
    ];
    if cfg!(windows) {
        let text = job.display().to_string();
        ways.push(PathBuf::from(text.to_uppercase()));
        ways.push(PathBuf::from(text.replace('\\', "/")));
        let resolved = job.canonicalize().unwrap();
        assert!(resolved.display().to_string().starts_with(r"\\?\"));
        ways.push(resolved);
    }
    let cwd = std::env::current_dir().unwrap();
    let mut recent = Vec::new();
    remember(&mut recent, &cwd.join("other.camcraft"));
    for way in &ways {
        remember(&mut recent, way);
        assert_eq!(recent.len(), 2, "{way:?} made a row of its own: {recent:?}");
        assert_eq!(
            camcraft_session::files::fs::named(&recent[0]),
            camcraft_session::files::fs::named(&job)
        );
        assert!(!recent[0].display().to_string().starts_with(r"\\?\"));
        assert!(!recent[0].display().to_string().contains(".."));
    }
    // A relative path is the file in the folder the app started in, kept
    // whole: the same row as that file written whole.
    remember(&mut recent, std::path::Path::new("other.camcraft"));
    assert_eq!(recent.len(), 2, "{recent:?}");
    assert_eq!(
        recent[0],
        camcraft_session::files::fs::tidy(&cwd.join("other.camcraft"))
    );
}

/// Files of one name in different folders are different rows, the latest
/// first; the list keeps ten; × takes a file off however it is written; a
/// list an earlier build kept with one file twice is read with it once,
/// where it came first.
#[test]
fn the_list_keeps_each_file_once() {
    use super::{forget, remember, tidied};
    let dir = scratch("list");
    let (a, b) = (
        dir.join("one").join("tray.camcraft"),
        dir.join("two").join("tray.camcraft"),
    );
    let mut recent = Vec::new();
    remember(&mut recent, &a);
    remember(&mut recent, &b);
    assert_eq!(recent, vec![b.clone(), a.clone()]);
    remember(&mut recent, &a);
    assert_eq!(recent, vec![a.clone(), b.clone()]);
    for i in 0..12 {
        remember(&mut recent, &dir.join(format!("{i}.camcraft")));
    }
    assert_eq!(recent.len(), super::super::RECENT);
    assert_eq!(recent[0], dir.join("11.camcraft"));

    let mut recent = vec![a.clone(), b.clone()];
    forget(
        &mut recent,
        &dir.join("one").join(".").join("tray.camcraft"),
    );
    assert_eq!(recent, vec![b.clone()]);

    let kept = vec![
        b.clone(),
        a.clone(),
        dir.join("two").join("..").join("two").join("tray.camcraft"),
    ];
    assert_eq!(tidied(&kept), vec![b, a]);
}

/// A folder too long for the row keeps its start and its last folders,
/// `…` between; a folder that fits is whole.
#[test]
fn a_long_folder_is_shortened_in_the_middle() {
    use super::shorten;
    let fits = |n: usize| move |s: &str| s.chars().count() <= n;
    let sep = std::path::MAIN_SEPARATOR;
    let (start, folder) = if cfg!(windows) {
        (
            r"\\nas\workshop\",
            r"\\nas\workshop\customers\spring orders\trays",
        )
    } else {
        ("/", "/mnt/workshop/customers/spring orders/trays")
    };
    assert_eq!(shorten(folder, &fits(200)), folder);
    let short = shorten(folder, &fits(folder.chars().count() - 1));
    assert!(short.starts_with(&format!("{start}…{sep}")), "{short}");
    assert!(
        short.ends_with(&format!("spring orders{sep}trays")),
        "{short}"
    );
    let shorter = shorten(folder, &fits(start.len() + 9));
    assert_eq!(shorter, format!("{start}…{sep}trays"));
    // Nothing fits: the last folder, after `…`.
    assert_eq!(shorten(folder, &fits(3)), format!("…{sep}trays"));
    let home = format!("~{sep}jobs{sep}2026{sep}trays");
    assert_eq!(shorten(&home, &fits(12)), format!("~{sep}…{sep}trays"));
}

/// Rows of one name are told apart by their folders: shortened where the
/// shortened folders differ, whole where they would read the same.
#[test]
fn rows_of_one_name_are_told_apart_by_their_folders() {
    use super::folders_of;
    let dir = scratch("apart");
    let tray = "tray.camcraft";
    let recent = vec![
        dir.join("customers")
            .join("alpha-orders")
            .join("jobs")
            .join(tray),
        dir.join("customers")
            .join("beta-orders")
            .join("jobs")
            .join(tray),
        dir.join("templates").join(tray),
        dir.join("customers")
            .join("alpha-orders")
            .join("jobs")
            .join("lid.camcraft"),
    ];
    // Room for a folder's start, `…` and its last folder (`C:\…\templates`,
    // `/…/templates`), not two of its folders.
    let fits = |s: &str| s.chars().count() <= 16;
    let shown = folders_of(&recent, None, &fits);
    let whole = |i: usize| super::shown_from(&super::folder_of(&recent[i]), None);
    // The first two would both read `…/jobs`: whole, to be wrapped.
    assert_eq!(shown[0], (whole(0), true));
    assert_eq!(shown[1], (whole(1), true));
    assert_ne!(shown[0].0, shown[1].0);
    // The third says its own last folder; the lid, of another name, may
    // read as the first tray's would have.
    assert!(
        !shown[2].1 && shown[2].0.ends_with("templates"),
        "{shown:?}"
    );
    assert!(!shown[3].1 && shown[3].0.ends_with("jobs"), "{shown:?}");
    // With room enough, each folder whole, and nothing to wrap past it.
    let all = folders_of(&recent, None, &|_: &str| true);
    assert!(all.iter().enumerate().all(|(i, f)| f.0 == whole(i) && f.1));
}

#[cfg(feature = "ui-snapshots")]
mod whole_app {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use eframe::egui;
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::super::super::App;
    use super::super::super::opening::OpenFailed;
    use super::scratch;

    /// The app with no job open, libraries of its own in `dir`.
    fn app(dir: &Path) -> Harness<'static, App> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1000.0, 760.0))
            .build_eframe(|cc| App::new(cc));
        h.state_mut().generate_by_itself_for_snapshot(false);
        h.state_mut()
            .own_libraries_for_snapshot(&dir.join("libraries"));
        h.run_steps(2);
        h
    }

    /// Open `path` as a click on its row does, and step until the answer
    /// has come and been drawn.
    fn open(h: &mut Harness<'static, App>, path: &Path) {
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path.to_path_buf());
        settle(h);
    }

    fn settle(h: &mut Harness<'static, App>) {
        let deadline = Instant::now() + Duration::from_secs(60);
        h.step();
        while h.state().busy().is_some() {
            assert!(Instant::now() < deadline, "the worker never answered");
            std::thread::sleep(Duration::from_millis(10));
            h.step();
        }
        h.run_steps(3);
    }

    /// What every alert in the window says.
    fn alerts(h: &Harness<'static, App>) -> Vec<String> {
        h.query_all_by_role(Role::Alert)
            .map(|n| n.accesskit_node().label().unwrap_or_default())
            .collect()
    }

    /// A job saved at `path`, as the app saves one.
    fn a_job_at(path: &Path) {
        let mut doc = crate::document::Document::untitled(1, camcraft_core::job::LengthUnit::Mm);
        doc.save_to(path).unwrap();
    }

    /// A job not there says so once, as an alert under its row; trying it
    /// again does not add a second message, another failure replaces it,
    /// and × takes it away. The row stays in the list throughout.
    #[test]
    fn a_failure_is_said_once_and_the_next_replaces_it() {
        let dir = scratch("once");
        let mut h = app(&dir);
        let (a, b) = (dir.join("tray.camcraft"), dir.join("lid.camcraft"));
        h.state_mut().recent = vec![a.clone()];
        open(&mut h, &a);
        let said = alerts(&h);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("Could not open tray.camcraft. It is no longer at "));
        open(&mut h, &a);
        assert_eq!(alerts(&h).len(), 1);
        open(&mut h, &b);
        let said = alerts(&h);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("Could not open lid.camcraft."),
            "{said:?}"
        );
        h.get_by_label("Dismiss").click();
        h.run_steps(2);
        assert!(alerts(&h).is_empty());
        assert!(h.state().opening.is_none());
        assert_eq!(h.state().recent, vec![a]);
    }

    /// A job that opens takes away what was said of it failing.
    #[test]
    fn opening_the_job_clears_its_failure() {
        let dir = scratch("clears");
        let mut h = app(&dir);
        let path = dir.join("tray.camcraft");
        open(&mut h, &path);
        assert_eq!(alerts(&h).len(), 1);
        a_job_at(&path);
        open(&mut h, &path);
        assert!(h.state().opening.is_none());
        assert_eq!(h.state().docs.len(), 1);
        assert!(alerts(&h).is_empty());
    }

    /// Where trying again may work, Try again opens the job again: here it
    /// fails another way, and that replaces the first message.
    #[test]
    fn try_again_opens_the_job_again() {
        let dir = scratch("again");
        let mut h = app(&dir);
        let path = dir.join("tray.camcraft");
        let refused = camcraft_session::SessionError::JobIo {
            path: path.display().to_string(),
            source: std::io::Error::new(std::io::ErrorKind::TimedOut, "timed out"),
        };
        h.state_mut().opening = Some(OpenFailed::new(path.clone(), &refused));
        h.run_steps(2);
        assert!(alerts(&h)[0].contains("could not be reached"));
        h.get_by_label("Try again").click();
        settle(&mut h);
        let said = alerts(&h);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("It is no longer at"), "{said:?}");
    }

    /// The keyboard reaches every row: Tab comes to a job's name, Enter
    /// opens it, and the next Tab comes to its ×, which Enter takes off the
    /// list.
    #[test]
    fn the_keyboard_opens_a_row_and_takes_one_off() {
        let dir = scratch("keys");
        let mut h = app(&dir);
        let (a, b) = (dir.join("tray.camcraft"), dir.join("lid.camcraft"));
        h.state_mut().recent = vec![a.clone(), b.clone()];
        h.run_steps(2);
        let focused = |h: &Harness<'static, App>| {
            h.query_by(|n| n.is_focused())
                .and_then(|n| n.accesskit_node().label())
                .unwrap_or_default()
        };
        let mut presses = 0;
        while focused(&h) != "lid.camcraft" {
            presses += 1;
            assert!(presses < 12, "Tab never came to the second row");
            h.key_press(egui::Key::Tab);
            h.run_steps(1);
        }
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert!(h.state().opening.as_ref().is_some_and(|f| f.is_of(&b)));
        // The failure scrolled into sight and the keyboard where it was.
        h.key_press(egui::Key::Tab);
        h.run_steps(1);
        assert_eq!(focused(&h), "Remove from the list");
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().recent, vec![a]);
    }

    /// A row's × takes it off the list, and only it.
    #[test]
    fn a_rows_cross_takes_it_off_the_list() {
        let dir = scratch("cross");
        let mut h = app(&dir);
        let (a, b) = (dir.join("tray.camcraft"), dir.join("lid.camcraft"));
        h.state_mut().recent = vec![a.clone(), b];
        h.run_steps(2);
        h.get_all_by_label("Remove from the list")
            .nth(1)
            .unwrap()
            .click();
        h.run_steps(2);
        assert_eq!(h.state().recent, vec![a]);
    }

    /// With a job open, the start screen is not there: the failure is said
    /// in a dialog over the job, as an alert, and Close puts it away.
    #[test]
    fn with_a_job_open_a_failure_is_a_dialog() {
        let dir = scratch("dialog");
        let mut h = app(&dir);
        let job = dir.join("tray.camcraft");
        a_job_at(&job);
        open(&mut h, &job);
        assert_eq!(h.state().docs.len(), 1);
        open(&mut h, &dir.join("lid.camcraft"));
        let said = alerts(&h);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("Could not open lid.camcraft."),
            "{said:?}"
        );
        h.get_by_label("Close").click();
        h.run_steps(2);
        assert!(h.state().opening.is_none());
        assert!(alerts(&h).is_empty());
    }
}
