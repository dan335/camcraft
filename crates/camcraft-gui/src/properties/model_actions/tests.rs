//! A model's actions, drawn headless in its panel: Face up… waits for a click
//! and a second click on it stops the waiting, by pointer or by keyboard.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::document::{Document, Selection};
use crate::picking::slots::Slot;
use crate::properties::{PropAction, ViewPicks, show};
use crate::ui::measure::Measure;
use crate::ui::theme;
use camcraft_session::library::follow::Libraries;

/// No tools nor machines: these tests are not about them.
fn no_machines() -> Libraries<'static> {
    static NONE: std::collections::BTreeMap<String, camcraft_core::job::Machine> =
        std::collections::BTreeMap::new();
    Libraries {
        tools: None,
        machines: Some(&NONE),
        system_machines: &[],
    }
}

/// The job, and the slot armed as the app would have it.
type Panel = Harness<'static, (Document, Option<Slot>)>;

/// The plate's panel, picking as the app would arm and disarm it: what it
/// asked for, and the harness.
fn panel() -> (Panel, Rc<RefCell<Vec<PropAction>>>) {
    let (doc, _) = crate::document::with_plate();
    panel_of(doc, "p")
}

/// As [`panel`], of model `name` of `doc`.
fn panel_of(mut doc: Document, name: &str) -> (Panel, Rc<RefCell<Vec<PropAction>>>) {
    doc.selection = Selection::Model(name.into());
    let asked: Rc<RefCell<Vec<PropAction>>> = Rc::default();
    let (said, mut fonts) = (asked.clone(), false);
    let h = Harness::builder()
        .with_size(egui::vec2(500.0, 900.0))
        .build_ui_state(
            move |ui, (doc, armed): &mut (Document, Option<Slot>)| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                let picks = ViewPicks {
                    armed: armed.as_ref(),
                    shown: None,
                };
                let panel = show(ui, doc, Measure::Metric, picks, &no_machines());
                for a in panel.actions {
                    match &a {
                        PropAction::Arm(slot) => *armed = Some(slot.clone()),
                        PropAction::Disarm => *armed = None,
                        _ => continue,
                    }
                    said.borrow_mut().push(a);
                }
            },
            (doc, None),
        );
    (h, asked)
}

/// Face up… and Face down… each wait for a click on a face of the model, and
/// a second click on the one waiting stops it. An STL offers no split.
#[test]
fn face_up_waits_for_a_click_and_a_second_click_stops_it() {
    let (mut h, asked) = panel();
    h.run();
    h.run();
    let up = Slot::FaceUp {
        model: "p".into(),
        down: false,
    };
    h.get_by_label("Face up…").click();
    h.run();
    assert_eq!(h.state().1, Some(up.clone()));
    h.get_by_label("Face up…").click();
    h.run();
    assert_eq!(h.state().1, None);
    h.get_by_label("Face down…").click();
    h.run();
    assert_eq!(
        h.state().1,
        Some(Slot::FaceUp {
            model: "p".into(),
            down: true,
        })
    );
    assert_eq!(asked.borrow().first(), Some(&PropAction::Arm(up)));
    assert!(
        h.query_by_label_contains("Split into").is_none(),
        "an STL has no parts"
    );
}

/// From the keyboard: the button takes the focus and Enter presses it.
#[test]
fn face_up_is_started_and_stopped_from_the_keyboard() {
    let (mut h, _) = panel();
    h.run();
    h.run();
    for armed in [true, false] {
        h.get_by_label("Face up…").focus();
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state().1.is_some(), armed);
    }
}

/// Tab goes from Face up… to Face down… to Split into its parts, each ringed
/// where the keyboard is; Space presses them as Enter does.
#[test]
fn tab_reaches_each_action_and_space_presses_it() {
    let (mut h, _) = panel_of(crate::document::with_pins("pins", None), "pins");
    h.run();
    h.run();
    let focused = |h: &Panel| {
        h.query_all_by(|n| n.is_focused())
            .map(|n| n.accesskit_node().label().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    h.get_by_label("Face up…").focus();
    h.run();
    for next in ["Face down…", "Split into its 5 parts"] {
        h.key_press(egui::Key::Tab);
        h.run();
        assert_eq!(focused(&h), [next]);
    }
    h.get_by_label("Face down…").focus();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert_eq!(
        h.state().1,
        Some(Slot::FaceUp {
            model: "pins".into(),
            down: true,
        })
    );
    h.get_by_label("Split into its 5 parts").focus();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    h.run();
    assert_eq!(h.state().0.job.models.len(), 5, "split from the keyboard");
}
