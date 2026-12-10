//! What a row does beyond a click: a right-click selects it before its menu
//! opens, and a + on it selects nothing.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::*;

/// The tree of the rail jig with a copy of its setup, `top copy`, the setup
/// `top` selected and shown.
fn tree() -> Harness<'static, Document> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    doc.duplicate_setup("top");
    doc.select(Selection::Setup("top".into()));
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 800.0))
        .build_ui_state(
            |ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric);
            },
            doc,
        );
    h.run_steps(2);
    h
}

/// The lower of the rows labelled `label`: the copy's, under the first.
fn lower<'h>(h: &'h Harness<'_, Document>, label: &'h str) -> egui_kittest::Node<'h> {
    h.get_all_by_label(label)
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
}

/// A right-click on another setup's operation selects it, so the view shows
/// its setup and the panel that operation, and its menu opens on it.
#[test]
fn a_right_click_selects_its_row() {
    let mut h = tree();
    assert_eq!(h.state().shown_setup(), Some("top"));
    lower(&h, "1. rough").click_secondary();
    h.run_steps(2);
    assert_eq!(
        h.state().selection,
        Selection::Operation("top copy".into(), 0)
    );
    assert_eq!(h.state().shown_setup(), Some("top copy"));
    assert!(
        h.query_by_label("Turn off").is_some(),
        "its menu did not open"
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // A group's heading: selected, the view left as it was.
    h.get_by_label("Models").click_secondary();
    h.run_steps(2);
    assert_eq!(h.state().selection, Selection::Models);
    assert_eq!(h.state().shown_setup(), Some("top copy"));
}

/// A +, clicked, opens what it adds and leaves the selection and the view
/// as they were.
#[test]
fn a_plus_selects_nothing() {
    let mut h = tree();
    lower(&h, "add an operation").click();
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("3D").is_some(),
        "its menu did not open"
    );
    assert_eq!(h.state().selection, Selection::Setup("top".into()));
    assert_eq!(h.state().shown_setup(), Some("top"));
}
