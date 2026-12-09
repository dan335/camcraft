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

use super::{Choice, question};
use crate::ui::measure::Measure;
use crate::ui::theme;

/// The question about a file of three parts, its second unnamed, drawn until
/// a button of it is clicked: the answer.
fn answered(button: &str) -> Option<Choice> {
    let bodies = vec![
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
    ];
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
