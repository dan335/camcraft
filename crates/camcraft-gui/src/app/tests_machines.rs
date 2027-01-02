//! The machine a job is cut on, as a person chooses it in the tree, in the
//! whole app a frame at a time: a new job is on the only machine there is, or
//! asks for one, and one can be made there and then.

use camcraft_job::Machine;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::App;
use crate::document::{Document, Selection};
use crate::machines::choice::CHOOSE_A_MACHINE;

/// The app with `machines` in a library of its own, and a new job open.
fn app(name: &str, machines: &[&str]) -> Harness<'static, App> {
    let dir = std::env::temp_dir().join("camcraft-machines").join(name);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|cc| App::new(cc));
    let app = h.state_mut();
    app.generate_by_itself_for_snapshot(false);
    app.own_libraries_for_snapshot(&dir);
    app.machines.edit_for_test(|lib| {
        for m in machines {
            lib.insert((*m).into(), Machine::posting("masso-inch"));
        }
    });
    app.new_job();
    h.run_steps(4);
    h
}

fn doc<'h>(h: &'h Harness<'_, App>) -> &'h Document {
    &h.state().docs[0]
}

/// Each machine of the job, by name.
fn machines(h: &Harness<'_, App>) -> Vec<String> {
    let all = doc(h).job.machines.iter();
    all.map(|m| m.name.clone()).collect()
}

/// Press the topmost button or row that says `text`, or the last drawn
/// where `last`, as a menu is drawn over what is under it.
pub(super) fn press(h: &mut Harness<'_, App>, text: &str, last: bool) {
    {
        let mut found = h.query_all_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(text)
        });
        let node = if last { found.last() } else { found.next() };
        node.unwrap_or_else(|| panic!("nothing says {text}"))
            .click();
    }
    h.run_steps(4);
}

/// Choose `post` in the New machine dialog, where none is chosen yet.
pub(super) fn choose_a_post(h: &mut Harness<'_, App>, post: &str) {
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Choose…")
    })
    .click();
    h.run_steps(4);
    press(h, post, true);
}

fn asks(h: &Harness<'_, App>) -> bool {
    h.query_all_by_label(CHOOSE_A_MACHINE).next().is_some()
}

/// The only machine there is: the job is on it from the start, follows it,
/// and has nothing to save or undo.
#[test]
fn a_new_job_is_on_the_only_machine() {
    let h = app("one", &["router"]);
    assert_eq!(machines(&h), ["router"]);
    assert!(!asks(&h));
    let doc = doc(&h);
    let machine = &doc.job.spec("router").unwrap();
    assert!(machine.id.is_some() && machine.post == "masso-inch");
    assert!(!doc.dirty(), "nothing to save");
    assert_eq!(doc.undo_name(), None);
}

/// Of several, none is taken: the tree asks, and the one chosen is used.
#[test]
fn a_new_job_asks_which_of_several_machines() {
    let mut h = app("two", &["mill", "router"]);
    assert_eq!(machines(&h), [""; 0]);
    press(&mut h, CHOOSE_A_MACHINE, false);
    press(&mut h, "router", true);
    assert_eq!(machines(&h), ["router"]);
    assert!(!asks(&h));
    assert!(doc(&h).job.machines[0].cuts("Setup 1"));
}

/// With no machine, one is made from the tree: a dialog asks what it is called
/// and what post processor it has, and nothing is made until both are said; the
/// job is then cut on it, and it is in the library.
#[test]
fn a_machine_is_made_for_the_job() {
    let mut h = app("none", &[]);
    press(&mut h, CHOOSE_A_MACHINE, false);
    press(&mut h, "New machine…", true);
    assert!(h.query_by_label("Create").is_some(), "the dialog asks");
    assert!(!h.state().machines.open, "over the job, not the library");
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("the name has the keyboard")
        .type_text("shop router");
    h.run_steps(4);
    press(&mut h, "Create", true);
    assert_eq!(machines(&h), [""; 0], "it has no post processor yet");
    choose_a_post(&mut h, "grbl");
    press(&mut h, "Create", true);
    assert_eq!(machines(&h), ["shop router"]);
    assert!(h.query_by_label("Create").is_none(), "and it is put away");
    let machine = &doc(&h).job.machines[0];
    assert!(machine.cuts("Setup 1") && machine.spec.post == "grbl");
    assert_eq!(machine.files, camcraft_job::Files::PerTool);
    let library = h.state().machines.followed().unwrap();
    assert_eq!(library["shop router"].id, machine.spec.id);

    // Asked for and put away: the job goes on asking.
    let mut h = app("put away", &[]);
    press(&mut h, CHOOSE_A_MACHINE, false);
    press(&mut h, "New machine…", true);
    press(&mut h, "Cancel", true);
    assert_eq!(machines(&h), [""; 0]);
    assert!(asks(&h));
}

/// The tree is machines, each with its setups under it, every one a row that
/// is selected and has a panel: a second machine is given a setup by its +.
#[test]
fn setups_are_put_on_machines() {
    let mut h = app("setups", &["mill", "router"]);
    let add = |h: &mut Harness<'_, App>, machine: &str| {
        press(h, "add a machine", false);
        press(h, machine, true);
    };
    add(&mut h, "mill");
    add(&mut h, "router");
    assert_eq!(machines(&h), ["mill", "router"]);
    assert_eq!(doc(&h).selection, Selection::Machine("router".into()));

    // The router's +, the lower of the two.
    press(&mut h, "add a setup to this machine", true);
    press(&mut h, "Setup 1", true);
    let row = Selection::Program("router".into(), "Setup 1".into());
    assert_eq!(doc(&h).selection, row);
    assert!(h.query_by_label("See it run on router").is_some());
    press(&mut h, "add a setup to this machine", true);
    press(&mut h, "New setup", true);
    let setups = |h: &Harness<'_, App>, i: usize| doc(h).job.machines[i].programs.len();
    assert_eq!((setups(&h, 0), setups(&h, 1)), (2, 2));
    doc(&h).job.check_machines().unwrap();

    // The mill's first setup is called by its file, which tells it from the
    // setup itself, and from the router's of the same setup.
    for (label, rows) in [("Setup 1", 1), ("Setup-1.nc", 1), ("Setup-1-router.nc", 1)] {
        let found = h.query_all_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(label)
        });
        assert_eq!(found.count(), rows, "{label}");
    }
    press(&mut h, "Setup-1.nc", false);
    let row = Selection::Program("mill".into(), "Setup 1".into());
    assert_eq!(doc(&h).selection, row);
    h.get_by_label("Go to Setup 1").click();
    h.run_steps(4);
    assert_eq!(doc(&h).selection, Selection::Setup("Setup 1".into()));
}

/// Press and let go at `at` within one frame, as a touchpad's tap may come or
/// any click while frames are slow.
fn tap(h: &mut Harness<'_, App>, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let events = &mut h.input_mut().events;
    events.extend([egui::Event::PointerMoved(at), button(true), button(false)]);
    h.step();
    h.run_steps(4);
}

/// Where the machine library lists machine `name`.
fn library_row(h: &Harness<'_, App>, name: &str) -> egui::Pos2 {
    let text = egui::accesskit::Role::Label;
    h.query_all_by(|n| n.role() == text && n.value().as_deref() == Some(name))
        .last()
        .unwrap_or_else(|| panic!("no row for {name}"))
        .rect()
        .center()
}

/// The machine library open on `mill`, its name being typed into, over what
/// it was.
fn naming_the_mill(name: &str, typed: &str) -> (Harness<'static, App>, egui::Pos2) {
    let mut h = app(name, &["mill", "router"]);
    h.state_mut().machines.open = true;
    h.run_steps(4);
    let mill = library_row(&h, "mill");
    tap(&mut h, mill);
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.value().as_deref() == Some("mill"))
        .expect("the machine's name")
        .click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text(typed.into()));
    h.run_steps(2);
    let router = library_row(&h, "router");
    (h, router)
}

/// What is typed for one machine is that machine's, however quickly another
/// is chosen in the library's list.
#[test]
fn what_is_typed_for_a_machine_stays_its_own() {
    let (mut h, router) = naming_the_mill("tapped", "lathe");
    tap(&mut h, router);
    let library = h.state().machines.library_for_snapshot();
    let names: Vec<&str> = library.keys().map(String::as_str).collect();
    assert_eq!(names, ["lathe", "router"]);
}
