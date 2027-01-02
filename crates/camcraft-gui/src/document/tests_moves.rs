//! The document's tests of things moved and copied from one place in the job
//! to another ([decision 0094]): each the job after, its one step to undo
//! and its name, undone and redone, and each refusal's words.
//!
//! [decision 0094]: ../../../../docs/decisions/0094-tree-groups-and-drag-and-drop.md

use camcraft_job::{Arranged, Operation, StockSpec, StrategySpec};

use super::moves::PLACE_WAITS;
use super::*;
use crate::document::with_plate;

/// A plate job, model "p" laid in "Layout 1" with its "Stock 1", and a second
/// layout, "Layout 2", with a "Stock 1" of its own and nothing laid in it.
fn two_layouts() -> Document {
    let (mut doc, _) = with_plate();
    doc.add_layout();
    doc.checkpoint();
    doc
}

/// What the job says is wrong of its layouts' sheets, if anything: a model
/// on a sheet its layout has not, or copies on no sheet. Its layouts are
/// read before its setups, which have no operations here.
fn sheets_wrong(doc: &Document) -> Option<String> {
    use camcraft_job::JobError;
    match doc.job.validate() {
        Err(e @ (JobError::UnknownSheet { .. } | JobError::OffSheet { .. })) => Some(e.to_string()),
        _ => None,
    }
}

fn stocks(doc: &Document, layout: &str) -> Vec<String> {
    doc.job
        .layout(layout)
        .unwrap()
        .stocks
        .iter()
        .map(|s| s.name.clone())
        .collect()
}

fn laid(doc: &Document, layout: &str) -> Vec<String> {
    doc.job
        .layout(layout)
        .unwrap()
        .parts
        .iter()
        .map(|p| p.model.clone())
        .collect()
}

/// A stock moved to another layout goes after its stocks under the next
/// name free there, is chosen, and is one step to undo named for the move;
/// a copy keeps its own where it is free, is named as a duplicate is where
/// it is not, and goes where it is dropped.
#[test]
fn a_stock_is_moved_or_copied_to_another_layout() {
    let mut doc = two_layouts();
    let name = doc
        .move_stock(("Layout 1", "Stock 1"), ("Layout 2", None), Carry::Move)
        .unwrap();
    assert_eq!(name, "Stock 2", "Layout 2 has a Stock 1 of its own");
    assert!(stocks(&doc, "Layout 1").is_empty());
    assert_eq!(stocks(&doc, "Layout 2"), ["Stock 1", "Stock 2"]);
    assert_eq!(
        doc.selection,
        Selection::Stock("Layout 2".into(), "Stock 2".into())
    );
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("move stock Stock 1 to layout Layout 2")
    );
    doc.undo();
    assert_eq!(stocks(&doc, "Layout 1"), ["Stock 1"]);
    assert_eq!(stocks(&doc, "Layout 2"), ["Stock 1"]);
    assert_eq!(
        doc.redo_name().as_deref(),
        Some("move stock Stock 1 to layout Layout 2")
    );
    doc.redo();
    assert_eq!(stocks(&doc, "Layout 2"), ["Stock 1", "Stock 2"]);
    doc.undo();

    let copy = doc
        .move_stock(("Layout 1", "Stock 1"), ("Layout 2", Some(0)), Carry::Copy)
        .unwrap();
    assert_eq!(copy, "Stock 1 copy");
    assert_eq!(stocks(&doc, "Layout 1"), ["Stock 1"], "a copy leaves it");
    assert_eq!(stocks(&doc, "Layout 2"), ["Stock 1 copy", "Stock 1"]);
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("copy stock Stock 1 to layout Layout 2")
    );
}

/// A box around or against a model the other layout does not lay could not
/// be around it there, and a sheet that lays models would leave them naming
/// a sheet their layout has not: both are refused, saying so, and nothing
/// changes. A sheet's copy lays none of them, and goes.
#[test]
fn a_stock_that_needs_its_models_stays() {
    let mut doc = two_layouts();
    doc.job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["p".into()],
        margin: [5.0; 3],
        below: 0.0,
    };
    doc.checkpoint();
    let before = doc.job.clone();
    assert_eq!(
        doc.move_stock(("Layout 1", "Stock 1"), ("Layout 2", None), Carry::Move),
        Err("it is around model 'p', which is not in layout 'Layout 2': lay it there first".into())
    );
    assert_eq!(doc.job, before);

    doc.job.layouts[0].stocks[0].spec = StockSpec::Arranged(Arranged::new([200.0, 100.0, 18.0]));
    doc.job.layouts[0].parts[0].put_on_sheet("Stock 1");
    doc.checkpoint();
    let before = doc.job.clone();
    assert_eq!(
        doc.move_stock(("Layout 1", "Stock 1"), ("Layout 2", None), Carry::Move),
        Err(
            "sheet 'Stock 1' lays model 'p' of layout 'Layout 1': take it off it first, or \
             copy the sheet"
                .into()
        )
    );
    assert_eq!(doc.job, before);
    assert!(
        doc.move_stock(("Layout 1", "Stock 1"), ("Layout 2", None), Carry::Copy)
            .is_ok()
    );
    let copy = doc.job.layout("Layout 2").unwrap();
    assert!(copy.sheet_parts("Stock 1 copy").next().is_none());
    assert_eq!(sheets_wrong(&doc), None);
}

/// A model laid in a layout, moved, stands in the other as it stood: its
/// transform goes with it, the first layout's stocks stop naming it, and a
/// setup that held only the first stops machining it and says so. A copy
/// stays laid in both. One step to undo each, named for it.
#[test]
fn a_laid_model_is_moved_or_copied_to_another_layout() {
    let mut doc = two_layouts();
    doc.job.layouts[0].parts[0].transform.position = [12.0, 3.0, 0.0];
    doc.job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["p".into()],
        margin: [5.0; 3],
        below: 0.0,
    };
    doc.job.setups[0].models = vec!["p".into()];
    doc.checkpoint();

    doc.move_laid(("Layout 1", 0), "Layout 2", Carry::Move)
        .unwrap();
    assert!(laid(&doc, "Layout 1").is_empty());
    assert_eq!(laid(&doc, "Layout 2"), ["p"]);
    let moved = &doc.job.layout("Layout 2").unwrap().parts[0];
    assert_eq!(moved.transform.position, [12.0, 3.0, 0.0]);
    assert_eq!(
        doc.job.layouts[0].stocks[0].spec.models(),
        Vec::<&str>::new(),
        "its old layout's stock no longer names it"
    );
    assert!(
        doc.job.setups[0].models.is_empty(),
        "the setup holds Layout 1 alone"
    );
    assert_eq!(doc.selection, Selection::Part("Layout 2".into(), 0));
    let (_, said) = doc.log.last().unwrap();
    assert_eq!(
        said,
        "Moved model 'p' from layout 'Layout 1' to layout 'Layout 2'. Setup 'Setup 1' cuts no \
         layout with it now, so no longer cuts it."
    );
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("move model p to layout Layout 2")
    );
    doc.undo();
    assert_eq!(laid(&doc, "Layout 1"), ["p"]);
    assert!(laid(&doc, "Layout 2").is_empty());
    assert_eq!(doc.job.setups[0].models, ["p"]);
    doc.redo();
    assert_eq!(laid(&doc, "Layout 2"), ["p"]);
    doc.undo();

    doc.move_laid(("Layout 1", 0), "Layout 2", Carry::Copy)
        .unwrap();
    assert_eq!(laid(&doc, "Layout 1"), ["p"]);
    assert_eq!(laid(&doc, "Layout 2"), ["p"]);
    assert_eq!(doc.job.setups[0].models, ["p"], "a copy takes nothing");
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("copy model p to layout Layout 2")
    );
    // Copied again, the layout lays it twice, the second set clear of the
    // first as Duplicate sets it (decision 0114).
    load_all(&mut doc);
    doc.move_laid(("Layout 1", 0), "Layout 2", Carry::Copy)
        .unwrap();
    assert_eq!(laid(&doc, "Layout 2"), ["p", "p"]);
    assert_eq!(doc.selection, Selection::Part("Layout 2".into(), 1));
    load_all(&mut doc);
    let (a, b) = (
        doc.part_model("Layout 2", 0).unwrap().bounds,
        doc.part_model("Layout 2", 1).unwrap().bounds,
    );
    let gap = b.min.x - a.max.x;
    assert!((10.0..11.0).contains(&gap), "{gap}");
}

/// A model on a sheet the other layout has not stands there where its
/// transform puts it, one copy, as when its sheet is removed, and the log
/// says so; the job can still be read.
#[test]
fn a_model_off_its_sheet_stands_where_its_transform_puts_it() {
    let mut doc = two_layouts();
    doc.job.layouts[0].stocks[0].spec = StockSpec::Arranged(Arranged::new([200.0, 100.0, 18.0]));
    doc.job.layouts[0].parts[0].put_on_sheet("Stock 1");
    doc.job.layouts[0].parts[0].copies = 4;
    doc.checkpoint();
    doc.move_laid(("Layout 1", 0), "Layout 2", Carry::Copy)
        .unwrap();
    let copy = &doc.job.layout("Layout 2").unwrap().parts[0];
    assert_eq!((copy.sheet.as_deref(), copy.copies), (None, 1));
    assert!(doc.log.last().unwrap().1.ends_with(
        "Layout 'Layout 2' has no sheet 'Stock 1': it stands where its transform puts it, one copy."
    ));
    assert_eq!(sheets_wrong(&doc), None);
}

/// A layout placed in a setup stands after its places, clear of its blocks
/// by the gap at a whole millimetre, the way up its file has it; the setup
/// is chosen; one step to undo, named for it. A setup that names what it
/// machines names the new layout's models too.
#[test]
fn a_layout_is_placed_in_a_setup() {
    let mut doc = two_layouts();
    doc.move_laid(("Layout 1", 0), "Layout 2", Carry::Copy)
        .unwrap();
    doc.job.setups[0].models = vec!["p".into()];
    doc.checkpoint();
    let setup = doc.job.setups[0].name.clone();
    assert_eq!(doc.place_layout(&setup, "Layout 2"), Ok(1));
    let places = &doc.job.setups[0].places;
    assert_eq!(places[1].layout, "Layout 2");
    assert_eq!(places[1].position[0].fract(), 0.0);
    let b: Vec<_> = doc.place_boxes(0).into_iter().map(Option::unwrap).collect();
    let gap = b[1].min.x - b[0].max.x;
    assert!(
        (camcraft_job::starting::GAP.mm..camcraft_job::starting::GAP.mm + 1.0).contains(&gap),
        "{gap} mm apart"
    );
    assert_eq!(doc.selection, Selection::Setup(setup.clone()));
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("place layout Layout 2 in setup Setup 1")
    );
    doc.undo();
    assert_eq!(doc.job.setups[0].places.len(), 1);
    doc.redo();
    assert_eq!(doc.job.setups[0].places.len(), 2);
}

/// While a model of the layout is loading, its blocks cannot be measured,
/// and placing it waits, saying so.
#[test]
fn placing_waits_for_the_models() {
    let mut doc = two_layouts();
    doc.models.remove("p");
    let setup = doc.job.setups[0].name.clone();
    assert_eq!(
        doc.place_layout(&setup, "Layout 2"),
        Err(PLACE_WAITS.to_string()),
        "Setup 1 stands Layout 1, whose model is not loaded"
    );
}

/// An operation moved within its setup goes to its new place and is
/// chosen; moved to another setup it leaves the first, and the NC programs'
/// lists of what they write of it; a copy is named as a duplicate is where
/// the name is taken. Each is one step to undo, named for it.
#[test]
fn an_operation_is_moved_or_copied() {
    let (mut doc, setup) = with_plate();
    let strategy = || StrategySpec::named("adaptive").unwrap();
    doc.job.setups[0].operations = vec![
        Operation::new("rough", strategy()),
        Operation::new("finish", strategy()),
    ];
    doc.duplicate_setup(&setup);
    let other = doc.job.setups[1].name.clone();
    doc.job.machines[0].programs[0].operations = Some(vec!["rough".into(), "finish".into()]);
    doc.checkpoint();
    let names = |doc: &Document, i: usize| -> Vec<String> {
        doc.job.setups[i]
            .operations
            .iter()
            .map(|o| o.name.clone())
            .collect()
    };

    assert!(doc.carry_operation((&setup, 0), (&setup, 1), Carry::Move));
    assert_eq!(names(&doc, 0), ["finish", "rough"]);
    assert_eq!(doc.selection, Selection::Operation(setup.clone(), 1));
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("move operation rough to place 2")
    );
    doc.undo();
    assert_eq!(names(&doc, 0), ["rough", "finish"]);

    assert!(doc.carry_operation((&setup, 0), (&other, 2), Carry::Move));
    assert_eq!(names(&doc, 0), ["finish"]);
    assert_eq!(names(&doc, 1), ["rough", "finish", "rough 2"]);
    assert_eq!(
        doc.job.machines[0].programs[0].operations,
        Some(vec!["finish".into()])
    );
    assert_eq!(doc.selection, Selection::Operation(other.clone(), 2));
    assert_eq!(
        doc.undo_name().as_deref(),
        Some(format!("move operation rough to setup {other}").as_str())
    );
    doc.undo();

    assert!(doc.carry_operation((&setup, 1), (&other, 0), Carry::Copy));
    assert_eq!(names(&doc, 0), ["rough", "finish"]);
    assert_eq!(names(&doc, 1), ["finish copy", "rough", "finish"]);
    assert_eq!(
        doc.undo_name().as_deref(),
        Some(format!("copy operation finish to setup {other}").as_str())
    );
    doc.undo();
    doc.redo();
    assert_eq!(names(&doc, 1), ["finish copy", "rough", "finish"]);
}

/// Setups, layouts and the job's models go to the place they are dropped
/// at, each one step to undo named for it.
#[test]
fn setups_layouts_and_models_are_put_in_order() {
    let (mut doc, setup) = with_plate();
    doc.add_setup();
    doc.add_layout();
    doc.duplicate_model("p");
    doc.checkpoint();

    assert!(doc.move_setup_to(&setup, 1));
    assert_eq!(doc.job.setups[1].name, setup);
    assert_eq!(
        doc.undo_name().as_deref(),
        Some(format!("move setup {setup} to place 2").as_str())
    );
    assert!(doc.move_layout_to("Layout 2", 0));
    assert_eq!(doc.job.layouts[0].name, "Layout 2");
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("move layout Layout 2 to place 1")
    );
    let copy = doc.job.models[1].name.clone();
    assert!(doc.move_model_to(&copy, 0));
    assert_eq!(doc.job.models[0].name, copy);
    assert_eq!(
        doc.undo_name().as_deref(),
        Some(format!("move model {copy} to place 1").as_str())
    );
    assert!(!doc.move_model_to(&copy, 0), "where it is already");
    doc.undo();
    doc.undo();
    doc.undo();
    assert_eq!(doc.job.setups[0].name, setup);
    assert_eq!(doc.job.layouts[0].name, "Layout 1");
    assert_eq!(doc.job.models[0].name, "p");
}

/// Two-sides with its bottom located on pins, which its top bores: the job,
/// and which operation of the top bores them.
fn on_pins() -> (Document, usize) {
    let doc = two_sides(|job| {
        job.setups[1].locate = camcraft_job::Locate::Pins(camcraft_job::Pins::default());
        job.keep_pin_holes();
    });
    let bores = doc.job.setups[0]
        .operations
        .iter()
        .position(|o| o.locates.as_deref() == Some(doc.job.setups[1].name.as_str()));
    (doc, bores.unwrap())
}

/// The one operation that bores a setup's pin holes has no copy, and stays in
/// its setup: each way of copying or carrying it says why and changes
/// nothing. It is still put in another order, and deleted, the setup on the
/// pins then located by the edges.
#[test]
fn what_bores_pin_holes_is_neither_copied_nor_carried() {
    let (mut doc, bores) = on_pins();
    let (top, bottom) = (
        doc.job.setups[0].name.clone(),
        doc.job.setups[1].name.clone(),
    );
    doc.checkpoint();
    let before = doc.job.clone();
    doc.select(Selection::Operation(top.clone(), bores));
    doc.duplicate_selected();
    assert_eq!(doc.job, before, "duplicated");
    let said = doc.log.last().unwrap().1.clone();
    assert!(said.contains("bores the holes for the pins"), "{said}");
    for (to, carry) in [
        (&top, Carry::Copy),
        (&bottom, Carry::Copy),
        (&bottom, Carry::Move),
    ] {
        assert!(!doc.carry_operation((&top, bores), (to, 0), carry));
        assert_eq!(doc.job, before, "{carry:?} to {to}");
    }

    let last = before.setups[0].operations.len() - 1;
    let to = if bores == 0 { last } else { 0 };
    assert!(doc.carry_operation((&top, bores), (&top, to), Carry::Move));
    assert_ne!(doc.job, before);
    doc.remove_operation(&top, to);
    doc.job.keep_pin_holes();
    assert!(
        doc.job.setups[0]
            .operations
            .iter()
            .all(|o| o.locates.is_none())
    );
    assert!(matches!(
        doc.job.setups[1].locate,
        camcraft_job::Locate::Edges
    ));
}
