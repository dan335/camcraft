//! Several rows selected in the tree ([decision 0116]): Ctrl and Shift
//! clicks select them, they all show selected, and the Delete key and their
//! menu's Delete act on them all as one step to undo.
//!
//! [decision 0116]: ../../../../docs/decisions/0116-several-rows-selected.md

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::*;

/// The tree of the rail jig with two copies of its model, the first
/// selected: `sled_base`, `sled_base copy 2` and `sled_base copy`, in that
/// order.
fn tree() -> Harness<'static, Document> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    doc.duplicate_model("sled_base").unwrap();
    doc.duplicate_model("sled_base").unwrap();
    doc.checkpoint();
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 900.0))
        .build_ui_state(
            themed(|ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric, &crate::test_jobs::no_libraries());
            }),
            doc,
        );
    h.run_steps(3);
    h
}

/// The job's own row of model `name`: the upper, the Models group being
/// above the layouts that lay it.
fn job_row(h: &Harness<'_, Document>, name: &str) -> egui::Pos2 {
    h.get_all_by_label(name)
        .map(|n| n.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap()
        .center()
}

/// A click at `at` with `held` held down, as a person holding Ctrl or Shift
/// clicks.
fn click_with(h: &mut Harness<'_, Document>, at: egui::Pos2, held: egui::Modifiers) {
    h.hover_at(at);
    h.run();
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(held));
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: held,
        });
        h.run();
    }
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
}

/// Whether the job's row of model `name` is drawn as selected: the
/// document's word for it, which the row's look follows (the look itself is
/// in the picture `tree_several_selected`).
fn shows_selected(h: &Harness<'_, Document>, name: &str) -> bool {
    h.state().is_selected(&model(name))
}

fn model(name: &str) -> Selection {
    Selection::Model(name.into())
}

/// A plain click selects one row; Ctrl adds one, every row selected showing
/// so; Shift selects the rows between; Ctrl on an operation starts anew.
#[test]
fn ctrl_and_shift_clicks_select_several_rows() {
    let mut h = tree();
    let at = job_row(&h, "sled_base");
    click_with(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(h.state().selected(), [model("sled_base")]);
    let at = job_row(&h, "sled_base copy");
    click_with(&mut h, at, egui::Modifiers::COMMAND);
    assert_eq!(
        h.state().selected(),
        [model("sled_base copy"), model("sled_base")]
    );
    assert!(shows_selected(&h, "sled_base") && shows_selected(&h, "sled_base copy"));
    assert!(!shows_selected(&h, "sled_base copy 2"));

    // Shift, from the row last clicked without it: the one between too.
    let at = job_row(&h, "sled_base");
    click_with(&mut h, at, egui::Modifiers::NONE);
    let at = job_row(&h, "sled_base copy");
    click_with(&mut h, at, egui::Modifiers::SHIFT);
    assert_eq!(h.state().selected().len(), 3);
    for name in ["sled_base", "sled_base copy 2", "sled_base copy"] {
        assert!(shows_selected(&h, name), "{name}");
    }

    // Ctrl on a row of another kind: it alone.
    let at = job_row(&h, "1. rough");
    click_with(&mut h, at, egui::Modifiers::COMMAND);
    assert_eq!(
        h.state().selected(),
        [Selection::Operation("top".into(), 0)]
    );
    assert!(!shows_selected(&h, "sled_base"));
}

/// The Delete key deletes every row selected, as one step to undo named
/// for how many; one undo puts them back.
#[test]
fn the_delete_key_deletes_every_row_selected_as_one_step() {
    let mut h = tree();
    let at = job_row(&h, "sled_base copy 2");
    click_with(&mut h, at, egui::Modifiers::NONE);
    let at = job_row(&h, "sled_base copy");
    click_with(&mut h, at, egui::Modifiers::SHIFT);
    assert_eq!(h.state().selected().len(), 2);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    let names: Vec<&str> = h
        .state()
        .job
        .models
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(names, ["sled_base"]);
    assert_eq!(h.state().undo_name().as_deref(), Some("delete 2 models"));
    h.state_mut().undo();
    assert_eq!(h.state().job.models.len(), 3);
}

/// The menu of a row among several selected: a right-click keeps them, and
/// its Delete deletes them all.
#[test]
fn a_menu_among_several_acts_on_them_all() {
    let mut h = tree();
    let at = job_row(&h, "sled_base copy 2");
    click_with(&mut h, at, egui::Modifiers::NONE);
    let at = job_row(&h, "sled_base copy");
    click_with(&mut h, at, egui::Modifiers::COMMAND);
    let at = job_row(&h, "sled_base copy 2");
    h.hover_at(at);
    h.run();
    h.get_all_by_label("sled_base copy 2")
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click_secondary();
    h.run_steps(2);
    assert_eq!(h.state().selection, model("sled_base copy 2"));
    assert_eq!(h.state().selected().len(), 2, "the right-click kept both");
    h.get_by_label("Delete").click();
    h.run_steps(2);
    assert_eq!(h.state().job.models.len(), 1);
    assert_eq!(h.state().undo_name().as_deref(), Some("delete 2 models"));
}
