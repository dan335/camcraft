//! What a row does and says beyond a click: a right-click selects it before
//! its menu opens, a + on it selects nothing, and the setup the view shows
//! is the strong one.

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
            themed(|ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric);
            }),
            doc,
        );
    h.run_steps(3);
    h
}

/// The lower of the rows labelled `label`: the copy's, under the first.
fn lower<'h>(h: &'h Harness<'_, Document>, label: &'h str) -> egui_kittest::Node<'h> {
    h.get_all_by_label(label)
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
}

/// The upper of the rows labelled `label`: the job's group, above a
/// layout's of the same name.
fn upper<'h>(h: &'h Harness<'_, Document>, label: &'h str) -> egui_kittest::Node<'h> {
    h.get_all_by_label(label)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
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
    upper(&h, "Models").click_secondary();
    h.run_steps(2);
    assert_eq!(h.state().selection, Selection::Models);
    assert_eq!(h.state().shown_setup(), Some("top copy"));
}

/// The setup the view shows is the strong one, not the setup in hand: none
/// while a model or a layout is shown, and the one shown still while the
/// job, a heading or an NC program is selected, which leave the view as it
/// was.
#[test]
fn the_setup_shown_is_strong() {
    let mut h = tree();
    let strong_ones = |h: &Harness<'_, Document>| -> Vec<&str> {
        ["top", "top copy"]
            .into_iter()
            .filter(|s| strong(h.state(), s))
            .collect()
    };
    assert_eq!(strong_ones(&h), ["top"]);
    lower(&h, "1. rough").click();
    h.run_steps(2);
    assert_eq!(strong_ones(&h), ["top copy"], "its operation selected");
    for (label, what) in [("sled_base", "a model"), ("block", "a layout")] {
        h.get_all_by_label(label)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap()
            .click();
        h.run_steps(2);
        assert!(h.state().active.is_some(), "a setup stays in hand");
        assert!(strong_ones(&h).is_empty(), "{what} shown");
    }
    let click = |h: &Harness<'_, Document>, label: &str| {
        h.query_all_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(label)
        })
        .next()
        .unwrap()
        .click();
    };
    click(&h, "top");
    h.run_steps(2);
    for label in ["Job", "Variables", "masso"] {
        click(&h, label);
        h.run_steps(2);
        assert_eq!(strong_ones(&h), ["top"], "{label} selected");
    }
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

/// Click at `at`, as a pointer would, without asking what is there.
fn click_at(h: &mut Harness<'_, Document>, at: egui::Pos2) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
    h.run_steps(2);
}

/// A layout's two groups are there when they hold nothing, as a new
/// layout's Models is, and fold and open as any group: folded, its rows go,
/// and the group's row stays.
#[test]
fn a_layouts_groups_show_empty_and_fold() {
    let mut h = tree();
    h.state_mut().add_layout();
    h.run_steps(2);
    assert_eq!(h.get_all_by_label("Stocks").count(), 2);
    assert_eq!(
        h.get_all_by_label("Models").count(),
        3,
        "the job's, the jig's layout's and the new one's, empty"
    );
    assert_eq!(h.get_all_by_label("block").count(), 2, "layout and stock");
    let stocks = h
        .get_all_by_label("Stocks")
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .rect();
    let selected = h.state().selection.clone();
    // The twisty, left of the group's name.
    let twisty = egui::pos2(stocks.left() - 8.0, stocks.center().y);
    click_at(&mut h, twisty);
    assert_eq!(
        h.get_all_by_label("block").count(),
        1,
        "the stock folded away"
    );
    assert_eq!(h.get_all_by_label("Stocks").count(), 2);
    assert_eq!(h.state().selection, selected, "folding selects nothing");
    click_at(&mut h, twisty);
    assert_eq!(h.get_all_by_label("block").count(), 2, "open again");
}
