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

/// Each NC program of the job: its name and its machine.
fn programs(h: &Harness<'_, App>) -> Vec<(String, String)> {
    let all = doc(h).job.outputs.iter();
    all.map(|o| (o.name.clone(), o.machine.clone())).collect()
}

fn on(name: &str, machine: &str) -> (String, String) {
    (name.into(), machine.into())
}

/// Press the topmost button or row that says `text`, or the last drawn
/// where `last`, as a menu is drawn over what is under it.
fn press(h: &mut Harness<'_, App>, text: &str, last: bool) {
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

fn asks(h: &Harness<'_, App>) -> bool {
    h.query_all_by_label(CHOOSE_A_MACHINE).next().is_some()
}

/// The only machine there is: the job is on it from the start, follows it,
/// and has nothing to save or undo.
#[test]
fn a_new_job_is_on_the_only_machine() {
    let h = app("one", &["router"]);
    assert_eq!(programs(&h), [on("router", "router")]);
    assert!(!asks(&h));
    let doc = doc(&h);
    let machine = &doc.job.machines["router"];
    assert!(machine.id.is_some() && machine.post == "masso-inch");
    assert!(!doc.dirty(), "nothing to save");
    assert_eq!(doc.undo_name(), None);
}

/// Of several, none is taken: the tree asks, and the one chosen is used.
#[test]
fn a_new_job_asks_which_of_several_machines() {
    let mut h = app("two", &["mill", "router"]);
    assert_eq!(programs(&h), []);
    press(&mut h, CHOOSE_A_MACHINE, false);
    press(&mut h, "router", true);
    assert_eq!(programs(&h), [on("router", "router")]);
    assert!(!asks(&h));
    assert!(doc(&h).job.outputs[0].includes("Setup 1"));
}

/// With no machine, one is made from the tree: the machine library opens on
/// it, and the job uses it under the name it has once that is closed.
#[test]
fn a_machine_is_made_for_the_job() {
    let mut h = app("none", &[]);
    press(&mut h, CHOOSE_A_MACHINE, false);
    press(&mut h, "New machine…", true);
    assert!(h.state().machines.open);
    assert_eq!(programs(&h), [], "not while it is being made");
    h.state_mut().machines.edit_for_test(|lib| {
        let made = lib.remove("machine").unwrap();
        lib.insert("shop router".into(), made);
    });
    h.run_steps(2);
    press(&mut h, "Machines", false);
    assert!(!h.state().machines.open);
    assert_eq!(programs(&h), [on("shop router", "shop router")]);

    // Made and deleted again: the job goes on asking.
    let mut h = app("deleted", &[]);
    press(&mut h, CHOOSE_A_MACHINE, false);
    press(&mut h, "New machine…", true);
    h.state_mut().machines.edit_for_test(|lib| lib.clear());
    press(&mut h, "Machines", false);
    assert_eq!(programs(&h), []);
    assert!(asks(&h));
}

/// The tree is machines, each with its setups under it, every one a row that
/// is selected and has a panel: a second machine is given a setup by its +,
/// and one there already is selected, not added again.
#[test]
fn setups_are_put_on_machines() {
    let mut h = app("setups", &["mill", "router"]);
    let add = |h: &mut Harness<'_, App>, machine: &str| {
        press(h, "add a machine", false);
        press(h, machine, true);
    };
    add(&mut h, "mill");
    add(&mut h, "router");
    add(&mut h, "mill");
    assert_eq!(programs(&h), [on("mill", "mill"), on("router", "router")]);
    assert_eq!(doc(&h).selection, Selection::Output("mill".into()));

    // The router's +, the lower of the two.
    press(&mut h, "add a setup to this machine", true);
    press(&mut h, "Setup 1", true);
    let row = Selection::OutputSetup("router".into(), "Setup 1".into());
    assert_eq!(doc(&h).selection, row);
    assert!(h.query_by_label("See it run on router").is_some());
    press(&mut h, "add a setup to this machine", true);
    press(&mut h, "New setup", true);
    let setups = |h: &Harness<'_, App>, i: usize| doc(h).job.outputs[i].setups.len();
    assert_eq!((setups(&h, 0), setups(&h, 1)), (2, 2));
    doc(&h).job.check_outputs().unwrap();

    // The mill's first setup, clicked: its row, not the setup's own.
    let rows: Vec<egui::Rect> = h
        .get_all_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Setup 1")
        })
        .map(|n| n.rect())
        .collect();
    assert_eq!(rows.len(), 3, "in Setups, and under each machine");
    h.get_all_by(|n| {
        n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Setup 1")
    })
    .nth(1)
    .unwrap()
    .click();
    h.run_steps(4);
    let row = Selection::OutputSetup("mill".into(), "Setup 1".into());
    assert_eq!(doc(&h).selection, row);
    h.get_by_label("Go to Setup 1").click();
    h.run_steps(4);
    assert_eq!(doc(&h).selection, Selection::Setup("Setup 1".into()));
}
