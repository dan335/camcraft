//! The machine a job is cut on, as a person chooses it in the tree, in the
//! whole app a frame at a time: a new job is on the only machine there is, or
//! asks for one, and one can be made there and then.

use camcraft_job::Machine;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::App;
use crate::document::Document;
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
