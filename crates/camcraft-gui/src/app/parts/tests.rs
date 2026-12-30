//! The question asked of a STEP file of several parts, drawn headless: what
//! it lists, and what each of its buttons answers.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use camcraft_session::StepBody;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use glam::DVec3;

use super::{Asked, Choice, question};
use crate::app::App;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;

/// The bodies of a file of three parts, its second unnamed.
fn three() -> Vec<StepBody> {
    vec![
        StepBody {
            name: Some("Side".into()),
            faces: 6,
            min: DVec3::ZERO,
            max: DVec3::new(300.0, 18.0, 200.0),
        },
        StepBody {
            name: None,
            faces: 6,
            min: DVec3::ZERO,
            max: DVec3::new(264.0, 18.0, 200.0),
        },
        StepBody {
            name: Some("Back".into()),
            faces: 10,
            min: DVec3::ZERO,
            max: DVec3::new(300.0, 6.0, 250.0),
        },
    ]
}

/// The question about a file of three parts, its second unnamed, drawn: the
/// harness, and the answer once one is given.
fn asking() -> (Harness<'static>, Rc<Cell<Option<Choice>>>) {
    let bodies = three();
    let names: Vec<String> = ["Side", "shelf 2", "Back"].map(String::from).to_vec();
    let answer: Rc<Cell<Option<Choice>>> = Rc::default();
    let said = answer.clone();
    let mut fonts = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(520.0, 400.0))
        .build_ui(move |ui| {
            if !fonts {
                theme::apply(ui.ctx());
                fonts = true;
                return;
            }
            if let Some(c) = question(
                ui,
                Measure::Metric,
                Path::new("shelf.step"),
                &bodies,
                &names,
            ) {
                said.set(Some(c));
            }
        });
    h.run();
    (h, answer)
}

/// The question about a file of three parts, drawn until a button of it is
/// clicked: the answer.
fn answered(button: &str) -> Option<Choice> {
    let (mut h, answer) = asking();
    h.get_by_label("shelf.step holds 3 parts");
    for name in ["Side", "shelf 2", "Back"] {
        h.get_by_label(name);
    }
    assert!(answer.get().is_none(), "nothing answered until a click");
    h.get_by_label(button).click();
    h.run();
    answer.get()
}

/// Each button gives its answer.
#[test]
fn the_question_lists_the_parts_and_each_button_answers() {
    assert_eq!(answered("A model for each part"), Some(Choice::Parts));
    assert_eq!(answered("One model"), Some(Choice::Whole));
    assert_eq!(answered("Cancel"), Some(Choice::Cancel));
}

/// From the keyboard: Tab goes from one answer to the next, ringed where
/// the keyboard is, and Space or Enter gives it.
#[test]
fn the_answers_are_reached_by_tab_and_given_by_space_or_enter() {
    for (tabs, key, answer) in [
        (0, egui::Key::Space, Choice::Parts),
        (1, egui::Key::Enter, Choice::Whole),
        (2, egui::Key::Space, Choice::Cancel),
    ] {
        let (mut h, given) = asking();
        h.get_by_label("A model for each part").focus();
        h.run();
        for _ in 0..tabs {
            h.key_press(egui::Key::Tab);
            h.run();
        }
        h.key_press(key);
        h.run();
        assert_eq!(given.get(), Some(answer), "{tabs} tabs on");
    }
}

/// Escape cancels the question, as its Cancel does: the file is not added,
/// and the log says so.
#[test]
fn escape_cancels_the_question() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .build_eframe(|cc| App::new(cc));
    let dir = std::env::temp_dir().join("camcraft-parts-question");
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    let (mut doc, _) = crate::document::with_plate();
    doc.asked_missing = true;
    let id = doc.id;
    let app = h.state_mut();
    app.docs.push(doc);
    app.active = 0;
    app.asked.push_back(Asked {
        doc: id,
        path: "shelf.step".into(),
        into: crate::document::ModelsFor::Job,
        bodies: three(),
    });
    h.run_steps(3);
    h.get_by_label("shelf.step holds 3 parts");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label("shelf.step holds 3 parts").is_none());
    let app = h.state();
    assert!(app.asked.is_empty());
    let doc = &app.docs[0];
    assert_eq!(doc.job.models.len(), 1, "nothing added");
    assert!(
        doc.log
            .iter()
            .any(|(_, line)| line.contains("shelf.step was not added")),
        "said in the log"
    );
}

/// Escape stops a face-up waiting for its click, as a second press of its
/// button does, the keyboard on the button that started it.
#[test]
fn escape_stops_a_face_up_waiting() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .build_eframe(|cc| App::new(cc));
    let dir = std::env::temp_dir().join("camcraft-parts-escape");
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    let (mut doc, _) = crate::document::with_plate();
    doc.asked_missing = true;
    // Face up is on the part's panel: the model's has only its shape.
    doc.select(crate::document::Selection::Part("Layout 1".into(), 0));
    let id = doc.id;
    let app = h.state_mut();
    app.docs.push(doc);
    app.active = 0;
    h.run_steps(3);
    h.get_by_label("Face up…").focus();
    // Not until it is still: on a busy computer something may be working yet.
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(h.state().picking.armed(id).is_some(), "waiting for a click");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().picking.armed(id).is_none(), "stopped by Escape");
}

/// A STEP file of several parts chosen for a setup's fixtures, answered *A
/// model for each part*: each part a model of the job and a fixture of the
/// setup, laid in no layout, the last selected.
#[test]
fn parts_chosen_for_fixtures_become_fixtures() {
    use crate::document::{ModelsFor, Selection};
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .build_eframe(|cc| App::new(cc));
    let dir = std::env::temp_dir().join("camcraft-parts-fixtures");
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    let (mut doc, setup) = crate::document::with_plate();
    doc.asked_missing = true;
    let id = doc.id;
    let laid = |doc: &crate::document::Document| -> usize {
        doc.job.layouts.iter().map(|l| l.parts.len()).sum()
    };
    let parts = laid(&doc);
    let app = h.state_mut();
    app.docs.push(doc);
    app.active = 0;
    let asked = Asked {
        doc: id,
        path: "shelf.step".into(),
        into: ModelsFor::Fixtures(setup.clone()),
        bodies: three(),
    };
    app.add_asked(&asked, Choice::Parts);
    let doc = &app.docs[0];
    let fixtures: Vec<&str> = doc
        .setup(&setup)
        .unwrap()
        .fixtures
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(fixtures.len(), 3, "{fixtures:?}");
    assert_eq!(laid(doc), parts, "laid in no layout");
    assert_eq!(
        doc.selection,
        Selection::Fixture(setup.clone(), fixtures[2].to_string())
    );
}
