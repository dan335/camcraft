//! The variables' edits: added, set, renamed with what reads them, deleted
//! asking first, and each undone and redone under its own name.

use camcraft_core::job::{FixedBox, Place, StockSpec, StrategySpec, ToolSpec};

use super::*;
use crate::document::OpStatus;
use crate::document::tests::with_plate;

/// A job with a plate, a fixed box to cut it from and an adaptive operation:
/// `stock_height` and `target_height` its variables, the box's height
/// `stock_height`, the operation's stepdown `(stock_height - 1.2) / 2`.
fn owners_job(unit: LengthUnit) -> (Document, String) {
    let (mut doc, setup) = with_plate();
    doc.job.unit = unit;
    doc.job
        .variables
        .insert("stock_height".into(), Variable::Number(1.5));
    doc.job
        .variables
        .insert("target_height".into(), Variable::Number(0.75));
    doc.job.layouts[0].stocks[0].spec = StockSpec::FixedBox(FixedBox {
        size: [30.0, 30.0, 10.0],
        models: Vec::new(),
        place: [
            Place::Center {},
            Place::Center {},
            Place::Max { offset: 0.0 },
        ],
    });
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.2".into(), "stock_height".into());
    doc.job.tools.insert(
        "t".into(),
        ToolSpec {
            diameter: 6.0,
            ..ToolSpec::default()
        },
    );
    let i = doc
        .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
        .unwrap();
    doc.use_tool(&setup, i, "t".into(), None);
    doc.operation_mut(&setup, i)
        .unwrap()
        .expressions
        .insert("passes.stepdown".into(), "(stock_height - 1.2) / 2".into());
    doc.checkpoint();
    (doc, setup)
}

fn height(doc: &Document) -> f64 {
    match &doc.job.layouts[0].stocks[0].spec {
        StockSpec::FixedBox(b) => b.size[2],
        _ => f64::NAN,
    }
}

/// A variable is added at nought under a free name, selected, given a number
/// and then a formula, each an undo step named for it.
#[test]
fn a_variable_is_added_and_set() {
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    let name = doc.add_variable();
    assert_eq!(name, "variable_1");
    assert_eq!(doc.selection, Selection::Variable(name.clone()));
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("add variable variable_1"));
    doc.set_variable(&name, "2.5");
    assert_eq!(doc.job.variables[&name], Variable::Number(2.5));
    doc.set_variable(&name, "stock_height * 2");
    assert_eq!(
        doc.job.variables[&name],
        Variable::Formula("stock_height * 2".into())
    );
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("variable variable_1"));
    doc.undo();
    assert_eq!(doc.job.variables[&name], Variable::Number(0.0));
    doc.undo();
    assert!(!doc.job.variables.contains_key(&name));
    doc.redo();
    doc.redo();
    assert_eq!(
        doc.job.variables[&name],
        Variable::Formula("stock_height * 2".into())
    );
}

/// Renamed, every formula that reads it reads the new name, and every
/// setting comes to what it did; one undo takes all of it back.
#[test]
fn a_variable_renamed_renames_its_readers() {
    let (mut doc, setup) = owners_job(LengthUnit::Inch);
    let was = (
        height(&doc),
        doc.operation(&setup, 0).unwrap().passes.stepdown,
    );
    assert!((was.0 - 38.1).abs() < 1e-9, "1.5 in");
    doc.selection = Selection::Variable("stock_height".into());
    doc.rename_variable("stock_height", "h").unwrap();
    assert_eq!(doc.selection, Selection::Variable("h".into()));
    assert_eq!(doc.job.layouts[0].stocks[0].expressions["size.2"], "h");
    assert_eq!(
        doc.operation(&setup, 0).unwrap().expressions["passes.stepdown"],
        "(h - 1.2) / 2"
    );
    doc.checkpoint();
    assert!(
        doc.faults_of(&ExpressionOf::Stock {
            layout: "Layout 1".into(),
            stock: "Stock 1".into(),
        })
        .is_empty()
    );
    assert_eq!(
        (
            height(&doc),
            doc.operation(&setup, 0).unwrap().passes.stepdown
        ),
        was
    );
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename variable stock_height to h")
    );
    assert!(doc.rename_variable("h", "target_height").is_err(), "taken");
    assert!(doc.rename_variable("h", "2h").is_err());
    assert!(doc.variable_name_fault("h", "tool_diameter").is_some());
    assert!(doc.variable_name_fault("h", "h").is_none());
    doc.undo();
    assert_eq!(
        doc.job.layouts[0].stocks[0].expressions["size.2"],
        "stock_height"
    );
    doc.redo();
    assert_eq!(doc.job.layouts[0].stocks[0].expressions["size.2"], "h");
}

/// Deleting a variable formulas read asks first, naming each reader and
/// its setting; answered, it is gone, and they say they cannot be worked
/// out, keeping their numbers. One nothing reads goes at once.
#[test]
fn deleting_a_variable_that_is_read_asks_first() {
    let (mut doc, setup) = owners_job(LengthUnit::Inch);
    doc.ask_delete_variable("stock_height");
    let Some(Asking::DeleteVariable { name, readers }) = doc.asking.clone() else {
        panic!("not asked");
    };
    assert_eq!(name, "stock_height");
    let op = doc.operation(&setup, 0).unwrap().name.clone();
    assert_eq!(
        readers,
        [
            "stock 'Stock 1' of layout 'Layout 1', size.2".to_string(),
            format!("operation '{op}' of setup '{setup}', passes.stepdown"),
        ]
    );
    assert!(doc.job.variables.contains_key("stock_height"), "not yet");
    doc.asking = None;
    doc.delete_variable("stock_height");
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("delete variable stock_height")
    );
    let faults = doc.faults_of(&ExpressionOf::Stock {
        layout: "Layout 1".into(),
        stock: "Stock 1".into(),
    });
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].1.contains("stock_height"));
    assert!((height(&doc) - 38.1).abs() < 1e-9, "its last number");
    assert!(
        doc.cannot_generate(&setup, None)
            .is_some_and(|why| why.contains("stock 'Stock 1'")),
        "{:?}",
        doc.cannot_generate(&setup, None)
    );
    doc.undo();
    assert!(doc.job.variables.contains_key("stock_height"));
    doc.checkpoint();
    assert!(
        doc.faults_of(&ExpressionOf::Stock {
            layout: "Layout 1".into(),
            stock: "Stock 1".into(),
        })
        .is_empty()
    );

    doc.ask_delete_variable("target_height");
    assert_eq!(doc.asking, None, "nothing reads it");
    assert!(!doc.job.variables.contains_key("target_height"));
}

/// A formula that kept the unit from changing is held to only while the job
/// has it as it was: changed, or its variable deleted, it is not.
#[test]
fn a_refusal_lasts_while_its_formula_does() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.job
        .variables
        .insert("depth".into(), Variable::Formula("stock_height / 2".into()));
    let refused = UnitRefused {
        of: ExpressionOf::Variable("depth".into()),
        setting: String::new(),
        formula: "stock_height / 2".into(),
        line: String::new(),
    };
    assert!(doc.still_has(&refused));
    doc.job
        .variables
        .insert("depth".into(), Variable::Formula("stock_height / 3".into()));
    assert!(!doc.still_has(&refused), "fixed");
    let on_stock = UnitRefused {
        of: ExpressionOf::Stock {
            layout: "Layout 1".into(),
            stock: "Stock 1".into(),
        },
        setting: "size.2".into(),
        formula: "stock_height".into(),
        line: String::new(),
    };
    assert!(doc.still_has(&on_stock));
    doc.job.layouts[0].stocks[0].expressions.clear();
    assert!(!doc.still_has(&on_stock), "removed");
}

/// The job's unit changed is a step to undo, every formula comes to what it
/// did, and the log says how many now carry their unit, with one.
#[test]
fn the_unit_is_an_edit_that_keeps_what_formulas_come_to() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    assert!((height(&doc) - 1.5).abs() < 1e-9, "1.5 mm");
    doc.change_unit(LengthUnit::Inch).unwrap();
    doc.checkpoint();
    assert_eq!(doc.job.unit, LengthUnit::Inch);
    assert!((height(&doc) - 1.5).abs() < 1e-9, "still 1.5 mm");
    assert!(doc.undo_name().is_some());
    let said = &doc.log.last().unwrap().1;
    assert!(
        said.contains("now inches") && said.contains("carry their unit") && said.contains("1.2mm"),
        "{said}"
    );
    doc.undo();
    doc.checkpoint();
    assert_eq!(doc.job.unit, LengthUnit::Mm);
    assert!((height(&doc) - 1.5).abs() < 1e-9);
}

/// The owner's job end to end, on the example's small part: the stock's top
/// margin `stock_height`, the finish's clearance worked out from
/// `(stock_height - 1.2) / 2` and `target_height`, generated; then
/// `target_height` changed, which only the finish reads, takes out the
/// finish alone; and `stock_height` changed, which the stock reads, takes
/// out the whole setup: what reads a variable is generated again, and
/// nothing else.
#[test]
fn what_reads_a_variable_is_generated_again_and_nothing_else() {
    use camcraft_core::control::Control;
    use std::path::Path;

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    let text = text.replace("sled_base.step", "hinge_jig.step");
    let mut job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    job.variables
        .insert("stock_height".into(), Variable::Number(3.0));
    job.variables
        .insert("target_height".into(), Variable::Number(8.0));
    job.layouts[0].stocks[0]
        .expressions
        .insert("margin.2".into(), "stock_height".into());
    job.setups[0].operations[1].expressions.insert(
        "heights.clearance.offset".into(),
        "(stock_height - 1.2) / 2 + target_height".into(),
    );
    assert!(job.work_out_expressions().is_empty());
    let clearance = job.setups[0].operations[1].heights.clearance.offset;
    assert!((clearance - 8.9).abs() < 1e-9, "{clearance}");
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    let seq = doc.started("top", Control::new(2), &[]);
    let ran = crate::test_jobs::run_setup_zero(&doc.job, &dir);
    let scene = crate::view::scene::Scene::build(
        &doc.job,
        &doc.job.setups[0],
        doc.job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    doc.finished(seq, Ok((ran, scene)));
    let done = |s: OpStatus| matches!(s, OpStatus::Done | OpStatus::Warnings);
    assert!(done(doc.op_status("top", 0)) && done(doc.op_status("top", 1)));

    // Read by the finish alone: the roughing stands.
    doc.set_variable("target_height", "9");
    doc.work_out_expressions();
    let clearance = doc.job.setups[0].operations[1].heights.clearance.offset;
    assert!((clearance - 9.9).abs() < 1e-9, "{clearance}");
    assert!(
        done(doc.op_status("top", 0)),
        "the roughing reads nothing of it"
    );
    assert_eq!(doc.op_status("top", 1), OpStatus::Stale);
    doc.set_variable("target_height", "8");
    doc.work_out_expressions();
    assert!(done(doc.op_status("top", 1)), "as it was, as it stood");

    // Read by the stock: everything cut from it.
    doc.set_variable("stock_height", "4");
    doc.work_out_expressions();
    let StockSpec::AroundModels { margin, .. } = &doc.job.layouts[0].stocks[0].spec else {
        panic!("{:?}", doc.job.layouts[0].stocks[0].spec)
    };
    assert_eq!(margin[2], 4.0);
    assert_eq!(doc.op_status("top", 0), OpStatus::Stale);
    assert_eq!(doc.op_status("top", 1), OpStatus::Stale);
    assert_eq!(doc.status("top"), crate::document::Status::Stale);
}

/// A new job's formulas read bare numbers in the unit the app shows.
#[test]
fn a_new_job_takes_the_apps_unit() {
    let doc = Document::untitled(1, LengthUnit::Inch);
    assert_eq!(doc.job.unit, LengthUnit::Inch);
    assert!(!doc.dirty(), "as new");
}
