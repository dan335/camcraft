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

/// Each window, opened from the line of tabs, stays above the dock across
/// the foot of the window, so the dock's line, and what it says the setup
/// is, are never covered.
#[test]
fn the_windows_stay_above_the_dock() {
    let mut h = app("above-dock", 1400.0, 1);
    let ids = [
        ("Tools", egui::Id::new("camcraft-tool-manager")),
        ("Machines", crate::machines::MachineManager::window_id()),
        ("Settings", crate::settings::Settings::window_id()),
    ];
    for (text, id) in ids {
        button(&h, text).click();
        h.run_steps(4);
        let dock = h
            .ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("dock-rect")))
            .expect("the dock is drawn");
        let window = h
            .ctx
            .memory(|m| m.area_rect(id))
            .unwrap_or_else(|| panic!("{text}'s window is not open"));
        assert!(
            window.bottom() <= dock.top() + 0.5,
            "{text}'s window {window:?} runs over the dock {dock:?}"
        );
        button(&h, text).click();
        h.run_steps(3);
    }
}

/// The menu bar is File and Edit: what View held is on the line of tabs, the
/// tree's rows and the panels, the theme in Settings; what Add held is on the
/// tree's +'s.
#[test]
fn the_menu_bar_is_file_and_edit() {
    use egui_kittest::kittest::NodeT as _;
    let h = app("bar", 1400.0, 1);
    let bar: Vec<String> = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::Button)
        .filter(|n| n.rect().top() < 28.0)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(bar, ["File", "Edit"]);
}

/// Right-click the button saying `row` and click `item` in its menu. The
/// right-click selects the row, so its panel may have a button saying `item`
/// too: the menu's is the one nearest the row.
fn from_menu(h: &mut Harness<'_, App>, row: &str, item: &str) {
    let at = button(h, row).rect().center();
    button(h, row).click_secondary();
    h.run_steps(3);
    h.query_all_by(|n| {
        n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(item)
    })
    .min_by(|a, b| {
        let d = |n: &egui_kittest::Node<'_>| n.rect().center().distance(at);
        d(a).total_cmp(&d(b))
    })
    .unwrap()
    .click();
    h.run_steps(3);
}

/// The job's log opens from the Job row's menu, and from the Job panel's
/// Log button, lit while it is open and closing it pressed again.
#[test]
fn the_log_from_the_job() {
    let mut h = app("log", 1400.0, 1);
    from_menu(&mut h, "Job", "Log");
    assert!(h.state().log_open, "the Job row's menu");
    h.state_mut().log_open = false;
    button(&h, "Job").click();
    h.run_steps(3);
    // The panel's, not the window's title.
    button(&h, "Log").click();
    h.run_steps(3);
    assert!(h.state().log_open, "the Job panel's button");
    button(&h, "Log").click();
    h.run_steps(3);
    assert!(!h.state().log_open, "pressed again");
}

/// With no job open, the app's own log has a button beside Settings where
/// it has anything in it, and none where it has nothing.
#[test]
fn the_apps_log_on_the_start_screen() {
    let mut h = app("app-log", 1400.0, 0);
    let log = |h: &Harness<'_, App>| {
        h.query_all_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Log")
        })
        .count()
    };
    assert_eq!(log(&h), 0, "nothing in it");
    h.state_mut().log.push((
        crate::document::Level::Warn,
        "a file could not be read".into(),
    ));
    h.run_steps(3);
    assert_eq!(log(&h), 1);
    button(&h, "Log").click();
    h.run_steps(3);
    assert!(h.state().log_open);
}

/// The shared folder not there, on the start screen: one card says so for as
/// long as it is, and looks again when asked. A warning or a failure is a card
/// of its own until it is taken away, and stays in the Log.
#[test]
fn the_start_screen_says_what_is_wrong() {
    let mut h = app("missing", 1400.0, 0);
    let folder = std::env::temp_dir()
        .join("camcraft-top-line")
        .join("no such folder");
    h.state_mut().folder_for_snapshot(&folder, false);
    for (level, text) in [
        (crate::document::Level::Info, "copied a file"),
        (crate::document::Level::Error, "a file could not be read"),
    ] {
        h.state_mut().log.push((level, text.into()));
    }
    h.run_steps(3);
    let shown = |h: &Harness<'_, App>, text: &str| {
        // A label, and not the lines of text it holds.
        h.query_all_by(|n| {
            n.role() == egui::accesskit::Role::Label && n.value().is_some_and(|v| v.contains(text))
        })
        .count()
    };
    assert_eq!(shown(&h, "Shared folder not found"), 1);
    assert_eq!(shown(&h, "still not there"), 0);
    assert_eq!(shown(&h, "copied a file"), 0, "only for the record");
    assert_eq!(shown(&h, "A file could not be read."), 1, "a sentence");
    button(&h, "Try again").click();
    h.run_steps(3);
    assert_eq!(shown(&h, "still not there"), 1);
    button(&h, "Dismiss").click();
    h.run_steps(3);
    assert_eq!(shown(&h, "A file could not be read."), 0);
    assert_eq!(h.state().log.len(), 2, "the Log keeps it");
    assert_eq!(shown(&h, "Shared folder not found"), 1);
    h.state_mut().folder_for_snapshot(&folder, true);
    h.run_steps(3);
    assert_eq!(shown(&h, "Shared folder not found"), 0, "it is back");
}

/// The shared folder found gone with a job open: said once, in that job's
/// Log, which opens. One seen on the start screen is not said again.
#[test]
fn the_shared_folder_gone_over_a_job() {
    for (jobs, said) in [(1, 1), (0, 0)] {
        let mut h = app("gone-over-a-job", 1400.0, jobs);
        let folder = std::env::temp_dir()
            .join("camcraft-top-line")
            .join("no such folder");
        h.state_mut().folder_for_snapshot(&folder, false);
        h.run_steps(3);
        if jobs == 0 {
            h.state_mut().new_job();
        }
        h.run_steps(5);
        let app = h.state();
        let lines = app.docs[0]
            .log
            .iter()
            .filter(|(_, t)| t.contains("Shared folder not found"))
            .count();
        assert_eq!((lines, app.log_open), (said, said == 1), "{jobs} jobs open");
    }
}

/// A setup's checks open from its menu in the tree, which shows it, and
/// from its panel's Checks button beside where it stands.
#[test]
fn the_checks_from_a_setup() {
    let mut h = app("checks", 1400.0, 1);
    let setup = h.state().docs[0].job.setups[0].name.clone();
    h.state_mut().docs[0].select(crate::document::Selection::Job);
    h.run_steps(3);
    from_menu(&mut h, &setup, "Checks");
    assert!(h.state().checks_open, "the setup's menu");
    assert_eq!(
        h.state().docs[0].selection,
        crate::document::Selection::Setup(setup.clone())
    );
    h.state_mut().checks_open = false;
    h.run_steps(3);
    assert!(
        h.query_all_by(|n| n.value().as_deref() == Some("not generated"))
            .count()
            >= 1,
        "where it stands is not said on its panel"
    );
    button(&h, "Checks").click();
    h.run_steps(3);
    assert!(h.state().checks_open, "the panel's button");
    button(&h, "Checks").click();
    h.run_steps(3);
    assert!(!h.state().checks_open, "pressed again");
}

/// A setup whose checks warned: its dot in the tree opens them. One not
/// generated: its dot does nothing.
#[test]
fn a_warned_setups_dot_opens_its_checks() {
    use camcraft_session::checks::{Finding, Group, Level};
    let mut h = super::tests_job::app("dot", camcraft_job::LengthUnit::Mm);
    let setup = h.state().docs[0].job.setups[0].name.clone();
    h.run_steps(3);
    let dot = |h: &Harness<'_, App>| {
        let row = button(h, &setup).rect();
        // The status column is 14 points wide, 4 after the row's reach.
        egui::pos2(row.right() + 4.0 + 7.0, row.center().y)
    };
    let at = dot(&h);
    h.hover_at(at);
    h.step();
    click_at(&mut h, at);
    assert!(
        !h.state().checks_open,
        "a dot of nothing to read opened them"
    );
    super::tests_job::generated(&mut h);
    let state = h.state_mut().docs[0].setups.get_mut(&setup).unwrap();
    state.ran.as_mut().unwrap().ran.checks.groups.push(Group {
        op: None,
        title: setup.clone(),
        findings: vec![Finding {
            level: Level::Warn,
            code: "CC000",
            message: "worth a look".into(),
            detail: String::new(),
            at_move: None,
        }],
    });
    assert_eq!(
        h.state().docs[0].status(&setup),
        crate::document::Status::Warnings
    );
    h.run_steps(3);
    let at = dot(&h);
    h.hover_at(at);
    h.step();
    click_at(&mut h, at);
    assert!(h.state().checks_open, "the warned dot did not open them");
}

/// Press and let go the primary button at `at`, a frame each.
fn click_at(h: &mut Harness<'_, App>, at: egui::Pos2) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(2);
}
