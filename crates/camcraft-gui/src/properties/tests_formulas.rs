//! Formulas typed into the panels' number fields: kept as their settings'
//! and worked out, plain arithmetic not kept, a number typed over one ending
//! it; every number field of a stock, a model, a setup and an operation able
//! to keep one; the variables' panel; and the owner's job end to end.

use camcraft_core::job::{
    ExpressionOf, FixedBox, LengthUnit, Place, StockSpec, StrategySpec, ToolSpec, Variable,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::*;
use crate::ui::measure::Measure;

/// No tools nor machines of the person's nor System ones.
fn no_machines() -> Libraries<'static> {
    static NONE: std::collections::BTreeMap<String, camcraft_core::job::Machine> =
        std::collections::BTreeMap::new();
    Libraries {
        tools: None,
        machines: Some(&NONE),
        system_machines: &[],
    }
}

/// The owner's job: a plate to cut from a fixed box, `stock_height` 1.5 and
/// `target_height` 0.75 its variables, in `unit`, and an adaptive operation
/// with a tool.
fn owners_job(unit: LengthUnit) -> (Document, String) {
    let (mut doc, setup) = crate::document::with_plate();
    doc.job.unit = unit;
    doc.job
        .variables
        .insert("stock_height".into(), Variable::Number(1.5));
    doc.job
        .variables
        .insert("target_height".into(), Variable::Number(0.75));
    doc.job.stocks[0].spec = StockSpec::FixedBox(FixedBox {
        size: [30.0, 30.0, 10.0],
        models: Vec::new(),
        place: [
            Place::Center {},
            Place::Center {},
            Place::Max { offset: 0.0 },
        ],
    });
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
    doc.checkpoint();
    (doc, setup)
}

/// The panel for `doc`'s selection, its formulas worked out each frame as the
/// app does, lengths shown in `m`.
fn panel(doc: Document, m: Measure) -> Harness<'static, Document> {
    let mut fonts = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 900.0))
        .build_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                doc.work_out_expressions();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    show(ui, doc, m, ViewPicks::default(), &no_machines());
                });
            },
            doc,
        );
    h.run();
    h
}

/// Type `text` into the `k`th number field drawn, then press Enter.
fn type_into(h: &mut Harness<'_, Document>, k: usize, text: &str) {
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .nth(k)
        .unwrap()
        .click();
    h.run();
    for c in text.chars() {
        h.get_all_by_role(egui::accesskit::Role::SpinButton)
            .nth(k)
            .unwrap()
            .type_text(&c.to_string());
        h.run();
    }
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
}

/// Every formula of `doc`'s, by whose and setting.
fn formulas(doc: &Document) -> Vec<(ExpressionOf, String, String)> {
    doc.job
        .formulas()
        .into_iter()
        .map(|(of, s, t)| (of, s.to_string(), t.to_string()))
        .collect()
}

/// What typing `text` into the first number field of `selection`'s panel
/// added to the job's formulas.
fn typed_formula(
    selection: Selection,
    tab: Option<usize>,
    text: &str,
) -> Vec<(ExpressionOf, String, String)> {
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    doc.selection = selection;
    let before = formulas(&doc);
    let mut h = panel(doc, Measure::Metric);
    if let Some(k) = tab {
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), k));
        h.run();
    }
    type_into(&mut h, 0, text);
    let doc = h.state();
    formulas(doc)
        .into_iter()
        .filter(|f| !before.contains(f))
        .collect()
}

/// A formula typed into a stock's, a model's, a setup's and an operation's
/// number field is kept as that setting's, and worked out; arithmetic is
/// not kept.
#[test]
fn a_formula_typed_into_a_field_is_kept() {
    let (doc, setup) = owners_job(LengthUnit::Inch);
    let stock = doc.job.stocks[0].name.clone();
    let added = typed_formula(Selection::Stock(stock.clone()), None, "stock_height * 2");
    assert_eq!(
        added,
        [(
            ExpressionOf::Stock(stock.clone()),
            "size.0".to_string(),
            "stock_height * 2".to_string()
        )]
    );
    // A box of the job's own, its size the first field.
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    let boxed = doc.add_box();
    doc.selection = Selection::Model(boxed.clone());
    let mut h = panel(doc, Measure::Metric);
    type_into(&mut h, 0, "stock_height");
    let m = h.state().job.model(&boxed).unwrap();
    assert_eq!(m.expressions["box.0"], "stock_height");
    assert!((m.box_size.unwrap()[0] - 38.1).abs() < 1e-9, "1.5 in");

    // A setup's work zero, moved so its offsets show.
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    doc.job.setups[0].origin =
        camcraft_core::job::Origin::stock_corner().with_offset([1.0, 0.0, 0.0]);
    doc.selection = Selection::Setup(setup.clone());
    let before = formulas(&doc);
    let mut h = panel(doc, Measure::Metric);
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 1_usize));
    h.run();
    type_into(&mut h, 0, "-target_height");
    let added: Vec<_> = formulas(h.state())
        .into_iter()
        .filter(|f| !before.contains(f))
        .collect();
    assert_eq!(
        added,
        [(
            ExpressionOf::Setup(setup.clone()),
            "origin.offset.0".to_string(),
            "-target_height".to_string()
        )]
    );
    assert!((h.state().job.setups[0].origin.offset()[0] + 19.05).abs() < 1e-9);

    // An operation's, on its Heights tab.
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    doc.selection = Selection::Operation(setup.clone(), 0);
    let before = formulas(&doc);
    let mut h = panel(doc, Measure::Metric);
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 2_usize));
    h.run();
    type_into(&mut h, 0, "(stock_height - 1.2) / 2");
    let added: Vec<_> = formulas(h.state())
        .into_iter()
        .filter(|f| !before.contains(f))
        .collect();
    assert_eq!(added.len(), 1, "{added:?}");
    assert_eq!(added[0].2, "(stock_height - 1.2) / 2");
    assert!(added[0].1.starts_with("heights."), "{added:?}");
    assert!(h.state().faults_of(&added[0].0).is_empty());

    // Arithmetic is a number, as ever.
    let stock_arith = typed_formula(Selection::Stock(stock), None, "2*3");
    assert!(stock_arith.is_empty(), "{stock_arith:?}");
}

/// A plain number typed over a field's formula ends the formula, and the
/// number stays.
#[test]
fn a_number_typed_over_a_formula_ends_it() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    let stock = doc.job.stocks[0].name.clone();
    doc.job.stocks[0]
        .expressions
        .insert("size.0".into(), "stock_height * 20".into());
    doc.selection = Selection::Stock(stock);
    let mut h = panel(doc, Measure::Metric);
    h.run();
    let size = |doc: &Document| match &doc.job.stocks[0].spec {
        StockSpec::FixedBox(b) => b.size[0],
        _ => f64::NAN,
    };
    assert!((size(h.state()) - 30.0).abs() < 1e-9);
    type_into(&mut h, 0, "42");
    assert!(h.state().job.stocks[0].expressions.is_empty());
    assert!((size(h.state()) - 42.0).abs() < 1e-9);
}

/// A field keeping a formula shows what it comes to in the unit the app
/// shows, whatever the job's unit; the formula's bare numbers are the job's.
#[test]
fn a_formulas_value_shows_in_the_apps_unit() {
    for (unit, m, shown) in [
        (LengthUnit::Inch, Measure::Metric, "38.1"),
        (LengthUnit::Mm, Measure::Imperial, "0.0591"),
    ] {
        let (mut doc, _) = owners_job(unit);
        let stock = doc.job.stocks[0].name.clone();
        doc.job.stocks[0]
            .expressions
            .insert("size.0".into(), "stock_height".into());
        doc.selection = Selection::Stock(stock);
        let mut h = panel(doc, m);
        h.run();
        let value = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .unwrap()
            .value()
            .unwrap_or_default();
        assert!(value.contains(shown), "{unit:?} shown {m:?}: {value}");
        assert_eq!(
            crate::ui::formulas::help(
                &h.state().job,
                camcraft_core::job::quantity::Scope::Stock,
                m
            )
            .unit,
            crate::ui::formulas::bare_unit(unit)
        );
    }
}

/// Every number field of a stock of each shape, a model of each kind, a
/// setup's tabs and every operation tab of every strategy may keep a
/// formula: none is drawn outside a row that says what setting it edits,
/// and none in one that cannot keep a formula for it, but a place in a list
/// of things (a sheet's part, a surface group), whose place moves.
#[test]
fn every_number_field_can_keep_a_formula() {
    use crate::ui::defaults::FORMULA_FIELDS;
    use crate::ui::typed::OUTSIDE;
    use camcraft_core::job::{Arranged, Finishing, Leads, Rotation, SheetPart, Tabs};
    let (mut doc, setup) = owners_job(LengthUnit::Mm);
    let boxed = doc.add_box();
    doc.job.setups[0].origin =
        camcraft_core::job::Origin::stock_corner().with_offset([1.0, 1.0, 1.0]);
    let stock = doc.job.stocks[0].name.clone();
    let mut h = panel(doc, Measure::Metric);
    let mut seen = 0;
    let mut wrong: Vec<String> = Vec::new();
    let check =
        |h: &mut Harness<'_, Document>, what: &str, wrong: &mut Vec<String>, seen: &mut usize| {
            // A sheet's drawing spins while it waits on its arrangement: a few
            // frames, not as many as it takes to stop.
            h.run_steps(2);
            FORMULA_FIELDS.with(|f| f.borrow_mut().clear());
            OUTSIDE.with(|o| *o.borrow_mut() = 0);
            h.run_steps(1);
            let outside = OUTSIDE.with(|o| *o.borrow());
            if outside > 0 {
                wrong.push(format!(
                    "{what}: {outside} number fields outside any setting's row"
                ));
            }
            let unable: Vec<(String, usize)> = FORMULA_FIELDS.with(|f| {
                f.borrow()
                    .iter()
                    .filter(|(path, _, targets)| {
                        let in_a_list = {
                            let keys: Vec<&str> = path.split('.').collect();
                            keys.iter()
                                .rev()
                                .skip(1)
                                .any(|k| k.parse::<usize>().is_ok())
                        };
                        targets.is_empty() && !in_a_list
                    })
                    .map(|(p, k, _)| (p.clone(), *k))
                    .collect()
            });
            if !unable.is_empty() {
                wrong.push(format!("{what}: {unable:?}"));
            }
            *seen += FORMULA_FIELDS.with(|f| f.borrow().len());
        };
    // Stocks of each shape.
    h.state_mut().selection = Selection::Stock(stock.clone());
    check(&mut h, "fixed box", &mut wrong, &mut seen);
    h.state_mut().job.stocks[0].spec = StockSpec::default();
    check(&mut h, "around models", &mut wrong, &mut seen);
    let mut sheet = Arranged::new([2440.0, 1220.0, 18.0]);
    sheet.rotation = Rotation::Step(15.0);
    sheet.parts = vec![SheetPart {
        rotation: Some(Rotation::Step(30.0)),
        ..SheetPart::of("p")
    }];
    h.state_mut().job.stocks[0].spec = StockSpec::Arranged(sheet);
    check(&mut h, "sheet", &mut wrong, &mut seen);
    // Models: a box, and a file moved.
    h.state_mut().selection = Selection::Model(boxed);
    check(&mut h, "box", &mut wrong, &mut seen);
    h.state_mut().selection = Selection::Model("p".into());
    check(&mut h, "model", &mut wrong, &mut seen);
    // A setup's tabs.
    h.state_mut().selection = Selection::Setup(setup.clone());
    for k in 0..2_usize {
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), k));
        check(&mut h, &format!("setup tab {k}"), &mut wrong, &mut seen);
    }
    // Every operation tab of every strategy, its optional groups given.
    let strategies: Vec<_> = crate::browser::operation_groups()
        .into_iter()
        .flat_map(|(_, sections)| sections.into_iter().flatten())
        .map(|(_, s)| s)
        .collect();
    for strategy in strategies {
        let name = strategy.name();
        let doc = h.state_mut();
        doc.job.setups[0].operations.clear();
        let i = doc.add_operation(&setup, strategy).unwrap();
        doc.use_tool(&setup, i, "t".into(), None);
        let op = doc.operation_mut(&setup, i).unwrap();
        op.passes.tabs = Some(Tabs::default());
        op.passes.finishing = Some(Finishing::default());
        op.linking.leads = Some(Leads::default());
        doc.selection = Selection::Operation(setup.clone(), i);
        for k in 0..5_usize {
            h.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
            check(&mut h, &format!("{name}, tab {k}"), &mut wrong, &mut seen);
        }
    }
    assert!(
        wrong.is_empty(),
        "number fields that cannot keep a formula:\n{}",
        wrong.join("\n")
    );
    assert!(seen > 200, "{seen} fields seen");
}

/// The variables' panel: one added, named, given a formula reading another,
/// what each comes to shown, and one that reads itself in red.
#[test]
fn the_variables_panel_edits_them_in_place() {
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    doc.job
        .variables
        .insert("loop".into(), Variable::Formula("loop + 1".into()));
    doc.job.variables.insert(
        "board".into(),
        Variable::Formula("stock_height * 1in".into()),
    );
    doc.selection = Selection::Variables;
    let mut h = panel(doc, Measure::Metric);
    assert!(
        h.query_by_label_contains("38.1 mm").is_some(),
        "board, a length"
    );
    assert!(
        h.query_by_label_contains("in a loop").is_some(),
        "loop's fault"
    );
    h.get_by_label("Add variable").click();
    h.run();
    h.run();
    assert!(h.state().job.variables.contains_key("variable_1"));
    assert_eq!(
        h.state().selection,
        Selection::Variable("variable_1".into())
    );
}

/// A variable's number and formula typed a key at a time are what was typed:
/// the point of "10.25" is not lost when "10." is read back from the job as
/// the number 10, which made it 1025, nor a formula's spaces when it is kept
/// without the one at its end.
#[test]
fn a_variable_typed_a_key_at_a_time_is_what_was_typed() {
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    // First by name, so theirs are the first two rows: a name's field and a
    // formula's each.
    for name in ["a", "b"] {
        doc.job
            .variables
            .insert(name.into(), Variable::Formula(String::new()));
    }
    doc.selection = Selection::Variables;
    let mut h = panel(doc, Measure::Imperial);
    for (k, text) in [(1, "10.25"), (3, "a + 1")] {
        h.get_all_by_role(egui::accesskit::Role::TextInput)
            .nth(k)
            .unwrap()
            .click();
        h.run();
        for c in text.chars() {
            h.get_all_by_role(egui::accesskit::Role::TextInput)
                .nth(k)
                .unwrap()
                .type_text(&c.to_string());
            h.run();
        }
    }
    h.run();
    let variables = &h.state().job.variables;
    assert_eq!(variables["a"], Variable::Number(10.25));
    assert_eq!(variables["b"], Variable::Formula("a + 1".into()));
}
