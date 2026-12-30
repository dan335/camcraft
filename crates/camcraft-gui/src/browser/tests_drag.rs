//! Drag and drop in the tree, and the keyboard's way to the same ([decision
//! 0094]): each kind carried by the pointer and let go where it goes, a click
//! that is not a drag, Esc, a row that will not take it, Ctrl for a copy, and
//! each through its row's menu opened by Shift+F10.
//!
//! [decision 0094]: ../../../../docs/decisions/0094-tree-groups-and-drag-and-drop.md

use camcraft_job::{Operation, StrategySpec};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::*;
use crate::document::with_plate;

type H = Harness<'static, Document>;

/// A plate job: model `p` laid in `Layout 1` with its `Stock 1`; `Layout 2`
/// with a `Stock 1` of its own and nothing laid; `Setup 1` standing
/// `Layout 1` with `rough` and `finish`, and a copy of it. Each frame ends as
/// the app's does, the edits made named as steps to undo.
fn tree() -> H {
    let (mut doc, setup) = with_plate();
    doc.add_layout();
    let strategy = || StrategySpec::named("adaptive").unwrap();
    doc.job.setups[0].operations = vec![
        Operation::new("rough", strategy()),
        Operation::new("finish", strategy()),
    ];
    doc.duplicate_setup(&setup);
    doc.select(Selection::Setup(setup));
    doc.checkpoint();
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 900.0))
        .build_ui_state(
            themed(|ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric, &crate::test_jobs::no_libraries());
                doc.checkpoint();
            }),
            doc,
        );
    h.run_steps(3);
    h
}

fn setup_name(h: &H, i: usize) -> String {
    h.state().job.setups[i].name.clone()
}

/// The rows labelled `label`, top to bottom.
fn rows<'h>(h: &'h H, label: &'h str) -> Vec<egui::Rect> {
    let mut rects: Vec<egui::Rect> = h.get_all_by_label(label).map(|n| n.rect()).collect();
    rects.sort_by(|a, b| a.top().total_cmp(&b.top()));
    rects
}

/// Row `label`, the `n`th of that name from the top.
fn nth(h: &H, label: &str, n: usize) -> egui::Rect {
    rows(h, label)[n]
}

/// Press at `from`, move to `to` in steps, the pointer resting there for
/// `rest` frames, and let go there without the pointer leaving.
fn drag_rest(h: &mut H, from: egui::Pos2, to: egui::Pos2, rest: usize) {
    carry_to(h, from, to);
    h.run_steps(rest);
    let_go(h, to);
}

fn drag(h: &mut H, from: egui::Pos2, to: egui::Pos2) {
    drag_rest(h, from, to, 0);
}

/// Press at `from` and move to `to` in steps, still holding.
fn carry_to(h: &mut H, from: egui::Pos2, to: egui::Pos2) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for step in 1..=6_u8 {
        h.hover_at(from.lerp(to, f32::from(step) / 6.0));
        h.run_steps(1);
    }
}

fn let_go(h: &mut H, at: egui::Pos2) {
    let modifiers = h.ctx.input(|i| i.modifiers);
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers,
    });
    h.run_steps(2);
}

/// Just inside the top of `r`: before that row.
fn top_of(r: egui::Rect) -> egui::Pos2 {
    egui::pos2(r.center().x, r.top() + 2.0)
}

/// Just inside the foot of `r`: after that row.
fn foot_of(r: egui::Rect) -> egui::Pos2 {
    egui::pos2(r.center().x, r.bottom() - 2.0)
}

fn stocks(h: &H, layout: &str) -> Vec<String> {
    let l = h.state().job.layout(layout).unwrap();
    l.stocks.iter().map(|s| s.name.clone()).collect()
}

fn laid(h: &H, layout: &str) -> Vec<String> {
    let l = h.state().job.layout(layout).unwrap();
    l.models().map(str::to_string).collect()
}

fn ops(h: &H, i: usize) -> Vec<String> {
    let s = &h.state().job.setups[i];
    s.operations.iter().map(|o| o.name.clone()).collect()
}

/// The step to undo last, undone and then redone, checking the job comes
/// back between.
fn undo_redo(h: &mut H, name: &str) {
    let after = h.state().job.clone();
    assert_eq!(h.state().undo_name().as_deref(), Some(name));
    h.state_mut().undo();
    assert_ne!(h.state().job, after, "undone");
    h.state_mut().redo();
    assert_eq!(h.state().job, after, "redone");
}

fn last_note(h: &H) -> String {
    h.state()
        .log
        .last()
        .map(|(_, t)| t.clone())
        .unwrap_or_default()
}

// ---- the pointer -----------------------------------------------------------

/// A stock carried onto another layout's Stocks group goes to the end of
/// it, under the next name free there, chosen; one step to undo.
#[test]
fn a_stock_is_dragged_to_another_layouts_stocks() {
    let mut h = tree();
    let from = nth(&h, "Stock 1", 0).center();
    let onto = nth(&h, "Stocks", 1).center();
    drag(&mut h, from, onto);
    assert_eq!(stocks(&h, "Layout 1"), Vec::<String>::new());
    assert_eq!(stocks(&h, "Layout 2"), ["Stock 1", "Stock 2"]);
    assert_eq!(
        h.state().selection,
        Selection::Stock("Layout 2".into(), "Stock 2".into())
    );
    undo_redo(&mut h, "move stock Stock 1 to layout Layout 2");
}

/// Carried onto the top half of another layout's stock, it goes before it.
#[test]
fn a_stock_is_dragged_between_another_layouts_stocks() {
    let mut h = tree();
    let from = nth(&h, "Stock 1", 0).center();
    let onto = nth(&h, "Stock 1", 1);
    drag(&mut h, from, top_of(onto));
    assert_eq!(stocks(&h, "Layout 2"), ["Stock 2", "Stock 1"]);
}

/// Ctrl held, the stock is copied: the first stays, the copy keeps its name
/// where it is free and is named as a duplicate is where it is not.
#[test]
fn ctrl_copies_what_is_dragged() {
    let mut h = tree();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::CTRL));
    let from = nth(&h, "Stock 1", 0).center();
    let onto = nth(&h, "Stocks", 1).center();
    carry_to(&mut h, from, onto);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Copy
    );
    let_go(&mut h, onto);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(1);
    assert_eq!(stocks(&h, "Layout 1"), ["Stock 1"]);
    assert_eq!(stocks(&h, "Layout 2"), ["Stock 1", "Stock 1 copy"]);
    undo_redo(&mut h, "copy stock Stock 1 to layout Layout 2");
}

/// A model laid in one layout, carried onto another's Models group, is laid
/// there and taken from the first, its transform with it.
#[test]
fn a_laid_model_is_dragged_to_another_layouts_models() {
    let mut h = tree();
    let from = nth(&h, "p", 1).center();
    let onto = nth(&h, "Models", 2).center();
    drag(&mut h, from, onto);
    assert_eq!(laid(&h, "Layout 1"), Vec::<String>::new());
    assert_eq!(laid(&h, "Layout 2"), ["p"]);
    assert_eq!(h.state().selection, Selection::Part("Layout 2".into(), 0));
    undo_redo(&mut h, "move model p to layout Layout 2");
}

/// One of the job's models, carried onto a layout's row, is laid in it as
/// Add model lays it.
#[test]
fn a_model_of_the_job_is_dragged_into_a_layout() {
    let mut h = tree();
    let from = nth(&h, "p", 0).center();
    let onto = nth(&h, "Layout 2", 0).center();
    drag(&mut h, from, onto);
    assert_eq!(laid(&h, "Layout 2"), ["p"]);
    assert_eq!(laid(&h, "Layout 1"), ["p"], "it stays where it was laid");
    undo_redo(&mut h, "add model p to layout Layout 2");
}

/// A layout carried onto a setup is placed in it, clear of what it stands.
#[test]
fn a_layout_is_dragged_into_a_setup() {
    let mut h = tree();
    let setup = setup_name(&h, 0);
    let from = nth(&h, "Layout 2", 0).center();
    let onto = nth(&h, &setup, 0).center();
    drag(&mut h, from, onto);
    let places: Vec<&str> = h.state().job.setups[0]
        .places
        .iter()
        .map(|p| p.layout.as_str())
        .collect();
    assert_eq!(places, ["Layout 1", "Layout 2"]);
    undo_redo(&mut h, &format!("place layout Layout 2 in setup {setup}"));
}

/// An operation carried between rows of its own setup is put there; into
/// another setup, between its rows, it is moved there.
#[test]
fn an_operation_is_dragged_in_its_setup_and_to_another() {
    let mut h = tree();
    let from = nth(&h, "2. finish", 0).center();
    let onto = nth(&h, "1. rough", 0);
    drag(&mut h, from, top_of(onto));
    assert_eq!(ops(&h, 0), ["finish", "rough"]);
    undo_redo(&mut h, "move operation finish to place 1");

    let other = setup_name(&h, 1);
    let from = nth(&h, "1. finish", 0).center();
    let onto = nth(&h, "1. rough", 0);
    drag(&mut h, from, foot_of(onto));
    assert_eq!(ops(&h, 0), ["rough"]);
    assert_eq!(ops(&h, 1), ["rough", "finish 2", "finish"]);
    undo_redo(&mut h, &format!("move operation finish to setup {other}"));
}

/// A setup carried below another is put after it; a layout below another,
/// and one of the job's models below another, likewise.
#[test]
fn setups_layouts_and_models_are_dragged_into_order() {
    let mut h = tree();
    let (first, second) = (setup_name(&h, 0), setup_name(&h, 1));
    let from = nth(&h, &first, 0).center();
    let onto = nth(&h, &second, 0);
    drag(&mut h, from, foot_of(onto));
    assert_eq!(setup_name(&h, 0), second);
    undo_redo(&mut h, &format!("move setup {first} to place 2"));

    let from = nth(&h, "Layout 1", 0).center();
    let onto = nth(&h, "Layout 2", 0);
    drag(&mut h, from, foot_of(onto));
    let names: Vec<&str> = h
        .state()
        .job
        .layouts
        .iter()
        .map(|l| l.name.as_str())
        .collect();
    assert_eq!(names, ["Layout 2", "Layout 1"]);
    undo_redo(&mut h, "move layout Layout 1 to place 2");

    h.state_mut().duplicate_model("p");
    h.run_steps(2);
    let copy = h.state().job.models[1].name.clone();
    let from = nth(&h, &copy, 0).center();
    let onto = nth(&h, "p", 0);
    drag(&mut h, from, top_of(onto));
    assert_eq!(h.state().job.models[0].name, copy);
    undo_redo(&mut h, &format!("move model {copy} to place 1"));
}

/// A press and release without moving selects the row, as it always did,
/// and moves nothing.
#[test]
fn a_click_is_not_a_drag() {
    let mut h = tree();
    let before = h.state().job.clone();
    h.get_all_by_label("Stock 1").next().unwrap().click();
    h.run_steps(2);
    assert_eq!(h.state().job, before);
    assert_eq!(
        h.state().selection,
        Selection::Stock("Layout 1".into(), "Stock 1".into())
    );
}

/// Esc while carrying puts it down where it was: let go over a place that
/// would have taken it, nothing moves, and the selection is as it was.
#[test]
fn esc_cancels_a_drag() {
    let mut h = tree();
    let before = (h.state().job.clone(), h.state().selection.clone());
    let from = nth(&h, "Stock 1", 0).center();
    let onto = nth(&h, "Stocks", 1).center();
    carry_to(&mut h, from, onto);
    assert_eq!(h.state().selection, before.1, "not chosen until dropped");
    h.key_press(egui::Key::Escape);
    h.run_steps(1);
    let_go(&mut h, onto);
    assert_eq!(h.state().job, before.0);
}

/// A row that means nothing for what is carried lights nothing, the pointer
/// says not here, and letting go there moves nothing; one that will not
/// take it says why, and letting go there says it in the log.
#[test]
fn a_wrong_row_takes_nothing() {
    let mut h = tree();
    let before = h.state().job.clone();
    let from = nth(&h, "Stock 1", 0).center();
    let onto = nth(&h, "1. rough", 0).center();
    carry_to(&mut h, from, onto);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::NotAllowed
    );
    let_go(&mut h, onto);
    assert_eq!(h.state().job, before);

    // A stock among its own layout's: their order is kept, and said.
    h.state_mut().add_stock("Layout 2");
    h.run_steps(2);
    let from = nth(&h, "Stock 2", 0).center();
    let onto = nth(&h, "Stock 1", 1);
    drag(&mut h, from, top_of(onto));
    assert_eq!(stocks(&h, "Layout 2"), ["Stock 1", "Stock 2"]);
    assert_eq!(
        last_note(&h),
        format!("Nothing moved: {}.", drag::STOCKS_KEEP_ORDER)
    );
}

/// The job's model dropped on a layout that lays it already lays another
/// part of it there, set clear of the first as Duplicate sets one, and
/// chooses it (decision 0114).
#[test]
fn a_model_dropped_on_its_layout_lays_another_part() {
    let mut h = tree();
    let from = nth(&h, "p", 0).center();
    let onto = nth(&h, "Layout 1", 0).center();
    carry_to(&mut h, from, onto);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Grabbing
    );
    let_go(&mut h, onto);
    let parts = &h.state().job.layouts[0].parts;
    assert_eq!(
        parts.iter().map(|p| p.model.as_str()).collect::<Vec<_>>(),
        ["p", "p"]
    );
    assert!(
        parts[1].transform.position[0] > parts[0].transform.position[0] + 20.0,
        "the second part stands clear of the first along X"
    );
    assert_eq!(h.state().selection, Selection::Part("Layout 1".into(), 1));
}

/// A folded group carried over opens after a rest, and what is carried goes
/// into it.
#[test]
fn a_folded_group_opens_after_a_rest() {
    let mut h = tree();
    // Fold Layout 2's Stocks group by its arrow, left of its name.
    let group = nth(&h, "Stocks", 1);
    let arrow = egui::pos2(group.left() - 8.0, group.center().y);
    h.hover_at(arrow);
    h.run_steps(1);
    h.drag_at(arrow);
    h.run_steps(1);
    let_go(&mut h, arrow);
    assert_eq!(rows(&h, "Stock 1").len(), 1, "folded");

    let from = nth(&h, "Stock 1", 0).center();
    drag_rest(&mut h, from, group.center(), 4);
    assert_eq!(rows(&h, "Stock 1").len(), 1, "moved, the first one gone");
    assert_eq!(rows(&h, "Stock 2").len(), 1, "open: the moved one shows");
}

/// While a setup is generating, a drag is let go as the command it runs is,
/// which generating does not refuse: the operation is moved, and the run
/// under way is stopped from the first operation the move changed, as after
/// any edit, to be generated again.
#[test]
fn a_drag_while_generating_is_an_edit_like_any_other() {
    use camcraft_toolpath::control::Control;
    let mut h = tree();
    let setup = setup_name(&h, 0);
    h.state_mut().started(&setup, Control::new(2), &[]);
    h.run_steps(2);
    assert_eq!(h.state().status(&setup), crate::document::Status::Running);
    let from = nth(&h, "2. finish", 0).center();
    let onto = nth(&h, "1. rough", 0);
    drag(&mut h, from, top_of(onto));
    assert_eq!(ops(&h, 0), ["finish", "rough"]);
    h.state().stop_changed_runs();
    let stopped = h.state().setups[&setup]
        .running
        .as_ref()
        .map(|r| r.control.stopped_from());
    assert_eq!(stopped, Some(Some(0)), "stopped from the first it changed");
}

// ---- the keyboard ----------------------------------------------------------

/// Row `label`, the `n`th of that name from the top, given the keyboard,
/// its menu opened with Shift+F10, and then each of `path` chosen with the
/// arrows and Enter: the first among the menu's items, each after it in the
/// submenu the one before opens.
fn by_keys(h: &mut H, (label, n): (&str, usize), path: &[&str]) {
    let row = nth(h, label, n);
    h.get_all_by_label(label)
        .find(|node| node.rect() == row)
        .unwrap()
        .focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run_steps(2);
    for item in path {
        let mut found = false;
        for _ in 0..16 {
            if h.get_all_by_label(item).any(|node| node.is_focused()) {
                found = true;
                break;
            }
            h.key_press(egui::Key::ArrowDown);
            h.run_steps(1);
        }
        assert!(found, "the keys never reached {item} in {label}'s menu");
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    }
    h.run_steps(2);
}

/// Each drag has its way by the keyboard, in the row's menu: Move to and
/// Copy to, Lay in, Place in, Move up and Move down.
#[test]
fn each_drag_has_a_way_by_keys() {
    let mut h = tree();
    by_keys(&mut h, ("Stock 1", 0), &["Move to ⏵", "Layout 2"]);
    assert_eq!(stocks(&h, "Layout 2"), ["Stock 1", "Stock 2"]);
    undo_redo(&mut h, "move stock Stock 1 to layout Layout 2");

    by_keys(&mut h, ("Stock 2", 0), &["Copy to ⏵", "Layout 1"]);
    assert_eq!(stocks(&h, "Layout 1"), ["Stock 2"]);

    by_keys(&mut h, ("p", 1), &["Move to ⏵", "Layout 2"]);
    assert_eq!(laid(&h, "Layout 2"), ["p"]);

    by_keys(&mut h, ("p", 0), &["Lay in ⏵", "Layout 1"]);
    assert_eq!(laid(&h, "Layout 1"), ["p"]);

    // Placed once its models are, to stand clear of the setup's blocks.
    crate::document::load_all(h.state_mut());
    let setup = setup_name(&h, 0);
    by_keys(&mut h, ("Layout 2", 0), &["Place in ⏵", &setup]);
    assert_eq!(h.state().job.setups[0].places.len(), 2);

    by_keys(&mut h, ("Layout 1", 0), &["Move down"]);
    assert_eq!(h.state().job.layouts[0].name, "Layout 2");

    let other = setup_name(&h, 1);
    by_keys(&mut h, ("1. rough", 0), &["Copy to ⏵", &other]);
    assert_eq!(ops(&h, 1), ["rough", "finish", "rough copy"]);

    by_keys(&mut h, (&setup, 0), &["Move down"]);
    assert_eq!(setup_name(&h, 1), setup);

    h.state_mut().duplicate_model("p");
    h.run_steps(2);
    by_keys(&mut h, ("p", 0), &["Move down"]);
    assert_eq!(h.state().job.models[1].name, "p");
}
