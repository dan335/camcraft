//! The document's tests of several rows selected at once ([decision 0116]):
//! Ctrl and Shift clicks, what goes together, one undo for what is done to
//! them all, and rows gone dropping out.
//!
//! [decision 0116]: ../../../../docs/decisions/0116-several-rows-selected.md

use super::*;

/// The rail jig with two copies of its model, each put after it: `sled_base`,
/// `sled_base copy 2` and `sled_base copy`, in that order, the first
/// selected.
fn three_models() -> Document {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    doc.duplicate_model("sled_base").unwrap();
    doc.duplicate_model("sled_base").unwrap();
    doc.checkpoint();
    doc.select_alone(a());
    doc
}

fn model(name: &str) -> Selection {
    Selection::Model(name.into())
}

/// The three models' rows, in the tree's order.
const ROWS: [&str; 3] = ["sled_base", "sled_base copy 2", "sled_base copy"];

fn a() -> Selection {
    model(ROWS[0])
}

fn b() -> Selection {
    model(ROWS[1])
}

fn c() -> Selection {
    model(ROWS[2])
}

fn names(doc: &Document) -> Vec<String> {
    doc.job.models.iter().map(|m| m.name.clone()).collect()
}

/// A Ctrl click adds a row, the lead the row clicked; another takes one
/// out, the row clicked before leading again where it was the lead; the
/// one row left stays selected.
#[test]
fn a_ctrl_click_adds_a_row_or_takes_it_out() {
    let mut doc = three_models();
    doc.select_also(b());
    assert_eq!(doc.selection, b());
    assert_eq!(
        doc.selected(),
        [b(), a()]
    );
    assert!(doc.is_selected(&a()));
    assert!(!doc.is_selected(&c()));
    assert_eq!(doc.several_said().as_deref(), Some("2 models selected"));

    // Taken out, the lead: the one before it leads.
    doc.select_also(b());
    assert_eq!(doc.selected(), [a()]);
    assert_eq!(doc.several_said(), None);
    // The one left stays.
    doc.select_also(a());
    assert_eq!(doc.selected(), [a()]);
}

/// A Shift click selects every row from the one last clicked without Shift
/// to it, in the tree's order, whichever way; a second Shift click goes from
/// the same row.
#[test]
fn a_shift_click_selects_the_rows_between() {
    let mut doc = three_models();
    doc.select_through(c());
    assert_eq!(doc.selection, c());
    let mut all = doc.selected();
    all.sort_by_key(|s| format!("{s:?}"));
    let mut rows = vec![a(), b(), c()];
    rows.sort_by_key(|s| format!("{s:?}"));
    assert_eq!(all, rows);
    doc.select_through(b());
    assert_eq!(doc.selected(), [b(), a()], "from the same row as before");
    // From the bottom up.
    doc.select_alone(c());
    doc.select_through(b());
    assert_eq!(doc.selected(), [b(), c()]);
}

/// A Ctrl or Shift click on a row of another kind, or of the same kind
/// under another parent, starts a new selection there; a plain click, or
/// anything else that selects, leaves one row selected.
#[test]
fn another_kind_or_parent_starts_anew() {
    let mut doc = three_models();
    doc.select_also(c());
    doc.select_also(Selection::Operation("top".into(), 0));
    assert_eq!(doc.selected(), [Selection::Operation("top".into(), 0)]);
    doc.duplicate_setup("top");
    doc.select_alone(Selection::Operation("top".into(), 0));
    doc.select_through(Selection::Operation("top copy".into(), 1));
    assert_eq!(
        doc.selected(),
        [Selection::Operation("top copy".into(), 1)],
        "another setup's operations do not go with these"
    );
    doc.select_also(Selection::Operation("top copy".into(), 0));
    assert_eq!(doc.selected().len(), 2);
    // Anything else that selects lets the others go.
    doc.select(Selection::Setup("top".into()));
    assert_eq!(doc.selected(), [Selection::Setup("top".into())]);
    // And a plain click on the lead itself.
    doc.select_alone(a());
    doc.select_also(c());
    doc.select_alone(c());
    assert_eq!(doc.selected(), [c()]);
    // Escape: the lead alone.
    doc.select_also(a());
    doc.select_lead_alone();
    assert_eq!(doc.selected(), [a()]);
}

/// Delete on several deletes them all as one step to undo, named for how
/// many; one undo puts them all back, and redo takes them again.
#[test]
fn delete_on_several_is_one_step_to_undo() {
    let mut doc = three_models();
    doc.select_through(c());
    doc.delete_selected();
    assert!(names(&doc).is_empty(), "{:?}", names(&doc));
    assert_eq!(doc.undo_name().as_deref(), Some("delete 3 models"));
    assert_eq!(doc.selected().len(), 1, "one row selected after");
    doc.undo();
    assert_eq!(
        names(&doc),
        ROWS
    );
    doc.redo();
    assert!(names(&doc).is_empty());

    // Operations, known by their place: those after one taken out are
    // taken by what they were, not by where they come to stand.
    let mut doc = three_models();
    doc.duplicate_operation("top", 0);
    doc.duplicate_operation("top", 0);
    doc.checkpoint();
    let ops = |doc: &Document| -> Vec<String> {
        doc.job.setups[0]
            .operations
            .iter()
            .map(|o| o.name.clone())
            .collect()
    };
    let before = ops(&doc);
    assert_eq!(before.len(), 4, "{before:?}");
    doc.select_alone(Selection::Operation("top".into(), 0));
    doc.select_also(Selection::Operation("top".into(), 2));
    doc.select_also(Selection::Operation("top".into(), 3));
    doc.delete_selected();
    assert_eq!(ops(&doc), [before[1].clone()]);
    assert_eq!(doc.undo_name().as_deref(), Some("delete 3 operations"));
}

/// One that cannot be deleted, a layout a setup holds and no other, stops
/// none of the others, and why is said once in the log.
#[test]
fn a_refusal_stops_none_of_the_others() {
    let mut doc = three_models();
    let added = doc.add_layout();
    doc.checkpoint();
    doc.select_alone(Selection::Layout("block".into()));
    doc.select_also(Selection::Layout(added.clone()));
    let logged = doc.log.len();
    doc.delete_selected();
    let layouts: Vec<&str> = doc.job.layouts.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(layouts, ["block"]);
    assert_eq!(doc.undo_name().as_deref(), Some("delete 1 layout"));
    let said: Vec<&str> = doc.log[logged..]
        .iter()
        .filter(|(level, _)| *level == Level::Warn)
        .map(|(_, s)| s.as_str())
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Layout 'block' was not deleted"), "{said:?}");
}

/// Several duplicated are one step to undo, and several operations turned
/// off one too.
#[test]
fn duplicate_and_turn_off_on_several_are_one_step_each() {
    let mut doc = three_models();
    doc.select_also(c());
    doc.duplicate_selected();
    assert_eq!(names(&doc).len(), 5, "{:?}", names(&doc));
    assert_eq!(doc.undo_name().as_deref(), Some("duplicate 2 models"));

    doc.duplicate_operation("top", 0);
    doc.checkpoint();
    doc.select_alone(Selection::Operation("top".into(), 0));
    doc.select_also(Selection::Operation("top".into(), 1));
    doc.enable_selected(false);
    assert!(doc.job.setups[0].operations[..2].iter().all(|o| !o.enabled));
    assert_eq!(doc.undo_name().as_deref(), Some("turn off 2 operations"));
}

/// Rows gone from the job drop out of the selection, and an undo or a redo,
/// which may move rows known by their place, lets the others go.
#[test]
fn rows_gone_drop_out() {
    let mut doc = three_models();
    doc.select_also(c());
    doc.select_also(b());
    assert_eq!(doc.selected().len(), 3);
    doc.job.models.retain(|m| m.name != "sled_base copy");
    assert_eq!(
        doc.selected(),
        [b(), a()]
    );
    assert!(!doc.is_selected(&c()));

    let mut doc = three_models();
    doc.duplicate_model("sled_base");
    doc.checkpoint();
    doc.select_alone(a());
    doc.select_also(c());
    doc.undo();
    assert_eq!(doc.selected().len(), 1);
}
