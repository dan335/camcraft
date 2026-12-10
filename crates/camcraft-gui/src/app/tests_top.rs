//! The line under the menu bar: the jobs' tabs, and at its right end the
//! tool library, the machine library and Settings, each a button that opens
//! its window and, pressed again, closes it. Run on the whole app, as a
//! person clicks, with a job open, with none, and in a narrow window.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::App;

/// The app `width` points wide with `jobs` new jobs open, libraries of its
/// own.
fn app(name: &str, width: f32, jobs: usize) -> Harness<'static, App> {
    let dir = std::env::temp_dir().join("camcraft-top-line").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, 800.0))
        .build_eframe(|cc| App::new(cc));
    h.state_mut().generate_by_itself_for_snapshot(false);
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    for _ in 0..jobs {
        h.state_mut().new_job();
    }
    h.run_steps(3);
    h
}

/// The button saying `text`, of the line under the menu bar.
fn button<'h>(h: &'h Harness<'_, App>, text: &'h str) -> egui_kittest::Node<'h> {
    h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(text))
}

/// Which of the three windows are open: tools, machines, settings.
fn open(h: &Harness<'_, App>) -> [bool; 3] {
    let app = h.state();
    [app.tools.open, app.machines.open, app.settings_open]
}

/// Each button opens its window, lit while it is, and closes it pressed
/// again; the others stay as they are.
fn each_opens_and_closes(h: &mut Harness<'_, App>) {
    for (k, text) in ["Tools", "Machines", "Settings"].into_iter().enumerate() {
        button(h, text).click();
        h.run_steps(3);
        let mut want = [false; 3];
        want[k] = true;
        assert_eq!(open(h), want, "{text} pressed");
        button(h, text).click();
        h.run_steps(3);
        assert_eq!(open(h), [false; 3], "{text} pressed again");
    }
}

#[test]
fn with_a_job_open() {
    let mut h = app("job", 1400.0, 1);
    each_opens_and_closes(&mut h);
}

#[test]
fn on_the_start_screen() {
    let mut h = app("none", 1400.0, 0);
    assert!(h.state().docs.is_empty());
    each_opens_and_closes(&mut h);
}

/// Six jobs in a window too narrow for their tabs: the three buttons stay
/// whole at the right, in a row, the tabs giving way under them.
#[test]
fn in_a_narrow_window() {
    let width = 640.0;
    let mut h = app("narrow", width, 6);
    let rects: Vec<egui::Rect> = ["Tools", "Machines", "Settings"]
        .iter()
        .map(|t| button(&h, t).rect())
        .collect();
    for pair in rects.windows(2) {
        assert!(pair[0].right() <= pair[1].left(), "{rects:?} out of order");
    }
    let last = rects[2];
    assert!(
        last.right() <= width && rects[0].left() > width / 2.0,
        "{rects:?}"
    );
    each_opens_and_closes(&mut h);
}

/// The View menu no longer opens the libraries or Settings.
#[test]
fn the_view_menu_has_no_libraries() {
    let mut h = app("view", 1400.0, 1);
    button(&h, "View").click();
    h.run_steps(3);
    let says = |h: &Harness<'_, App>, text: &str| {
        h.query_all_by(|n| n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text))
            .count()
    };
    assert_eq!(says(&h, "Checks"), 1, "View is not open");
    for gone in ["Tool library", "Machine library"] {
        assert_eq!(says(&h, gone), 0, "{gone} is still in View");
    }
}
