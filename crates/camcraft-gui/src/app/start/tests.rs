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
