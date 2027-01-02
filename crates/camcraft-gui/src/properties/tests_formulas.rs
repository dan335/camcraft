//! Formulas typed into the panels' number fields: kept as their settings'
//! and worked out, plain arithmetic not kept, a number typed over one ending
//! it; every number field of a stock, a model, a setup and an operation able
//! to keep one; the variables' panel; and the owner's job end to end.

use camcraft_job::{
    ExpressionOf, FixedBox, LengthUnit, Place, StockSpec, StrategySpec, ToolKind, ToolSpec,
    Variable,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use camcraft_ui::measure::Measure;

/// No tools nor machines of the person's.
fn no_machines() -> Libraries<'static> {
    static NONE: std::collections::BTreeMap<String, camcraft_job::Machine> =
        std::collections::BTreeMap::new();
    Libraries {
        tools: None,
        machines: Some(&NONE),
    }
}

/// The owner's job: a plate to cut from a fixed box, `stock_height` 1.5 and
/// `target_height` 0.75 its variables, in `unit`, and an adaptive operation
/// with a tool.
pub(super) fn owners_job(unit: LengthUnit) -> (Document, String) {
    let (mut doc, setup) = crate::document::with_plate();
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
pub(super) fn panel(doc: Document, m: Measure) -> Harness<'static, Document> {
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
                    show(
                        ui,
                        doc,
                        m,
                        ViewPicks::default(),
                        &no_machines(),
                        crate::properties::Open::default(),
                    );
                });
            },
            doc,
        );
    // Not until it is still: a sheet waiting on its arrangement never is.
    h.run_steps(4);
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
    doc.select(selection);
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
    let stock = doc.job.layouts[0].stocks[0].name.clone();
    let added = typed_formula(
        Selection::Stock("Layout 1".into(), stock.clone()),
        None,
        "stock_height * 2",
    );
    assert_eq!(
        added,
        [(
            ExpressionOf::Stock {
                layout: "Layout 1".into(),
                stock: stock.clone()
            },
            "size.0".to_string(),
            "stock_height * 2".to_string()
        )]
    );
    // A box of the job's own, its size the first field.
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    let boxed = doc.add_box();
    doc.select(Selection::Model(boxed.clone()));
    let mut h = panel(doc, Measure::Metric);
    type_into(&mut h, 0, "stock_height");
    let m = h.state().job.model(&boxed).unwrap();
    assert_eq!(m.expressions["box.0"], "stock_height");
    assert!((m.box_size.unwrap()[0] - 38.1).abs() < 1e-9, "1.5 in");

    // A shape's sizes, as a box's: a tube's inner diameter, its second.
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    let tube = doc.add_shape(camcraft_job::Shape::ALL[1]);
    doc.select(Selection::Model(tube.clone()));
    let mut h = panel(doc, Measure::Metric);
    type_into(&mut h, 1, "stock_height / 2");
    let m = h.state().job.model(&tube).unwrap();
    assert_eq!(m.expressions["shape.inner"], "stock_height / 2");
    let (key, inner) = m.shape.unwrap().sizes()[1];
    assert_eq!(key, "inner");
    assert!(
        (inner - 19.05).abs() < 1e-9,
        "0.75 in, from a stock 1.5 in high"
    );

    // A setup's work zero, moved so its offsets show.
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    doc.job.setups[0].origin = camcraft_job::Origin::stock_corner().with_offset([1.0, 0.0, 0.0]);
    doc.select(Selection::Setup(setup.clone()));
    let before = formulas(&doc);
    let mut h = panel(doc, Measure::Metric);
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 2_usize));
    h.run();
    // After its one place's position, X, Y and Z, which take numbers only.
    type_into(&mut h, 3, "-target_height");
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
    doc.select(Selection::Operation(setup.clone(), 0));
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
    let stock_arith = typed_formula(Selection::Stock("Layout 1".into(), stock), None, "2*3");
    assert!(stock_arith.is_empty(), "{stock_arith:?}");
}

/// A plain number typed over a field's formula ends the formula, and the
/// number stays.
#[test]
fn a_number_typed_over_a_formula_ends_it() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    let stock = doc.job.layouts[0].stocks[0].name.clone();
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.0".into(), "stock_height * 20".into());
    doc.select(Selection::Stock("Layout 1".into(), stock));
    let mut h = panel(doc, Measure::Metric);
    h.run();
    let size = |doc: &Document| match &doc.job.layouts[0].stocks[0].spec {
        StockSpec::FixedBox(b) => b.size[0],
        _ => f64::NAN,
    };
    assert!((size(h.state()) - 30.0).abs() < 1e-9);
    type_into(&mut h, 0, "42");
    assert!(h.state().job.layouts[0].stocks[0].expressions.is_empty());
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
        let stock = doc.job.layouts[0].stocks[0].name.clone();
        doc.job.layouts[0].stocks[0]
            .expressions
            .insert("size.0".into(), "stock_height".into());
        doc.select(Selection::Stock("Layout 1".into(), stock));
        let mut h = panel(doc, m);
        h.run();
        let value = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .unwrap()
            .value()
            .unwrap_or_default();
        assert!(value.contains(shown), "{unit:?} shown {m:?}: {value}");
    }
}

/// The number fields that keep no formula, by their setting's last word,
/// and why: none may be missing from here that is not on it.
const KEEP_NONE: &[(&str, &str)] = &[
    // A sheet's part and a surface group are named by their place in a list,
    // which moves when one before them is taken out.
    ("a place in a list keeps no formula", "its place moves"),
    // A chip load, a feed per revolution, a surface speed: shown worked out
    // from a feed or a spindle speed, which keeps the formula.
    (
        camcraft_ui::field::DERIVED,
        "what it is worked out from keeps it",
    ),
];

/// The number fields drawn on `h`'s panel as it stands: a few frames for
/// it to settle, then one drawn.
pub(super) fn drawn<S>(h: &mut Harness<'_, S>) -> Vec<camcraft_ui::typed::Field> {
    use camcraft_ui::typed::FIELDS;
    // A sheet's drawing spins while it waits on its arrangement: a few
    // frames, not as many as it takes to stop.
    h.run_steps(2);
    FIELDS.with(|f| f.borrow_mut().clear());
    h.run_steps(1);
    FIELDS.with(|f| f.borrow().clone())
}

/// Each of a job's panels in turn, `look` given each as it shows with what
/// it is and where what it shows is in the job file (`stock.0`): a stock
/// of each shape, the box `boxed` and the model `p`, `setup`'s tabs, and
/// every operation tab of every strategy, its optional groups given.
pub(super) fn every_panel(
    h: &mut Harness<'_, Document>,
    (setup, boxed): (&str, &str),
    look: &mut dyn FnMut(&mut Harness<'_, Document>, &str, &str),
) {
    use camcraft_job::{Arranged, Finishing, Leads, Rotation};
    let stock = h.state().job.layouts[0].stocks[0].name.clone();
    // Models and their parts: a box, and a file moved, each as it stands
    // before any sheet places it.
    for name in [boxed, "p"] {
        let k = h
            .state()
            .job
            .models
            .iter()
            .position(|m| m.name == name)
            .unwrap();
        h.state_mut().select(Selection::Model(name.into()));
        look(h, name, &format!("model.{k}"));
        let k = h.state().job.layouts[0]
            .parts
            .iter()
            .position(|p| p.model == name)
            .unwrap();
        h.state_mut().select(Selection::Part("Layout 1".into(), k));
        look(h, &format!("part {name}"), &format!("layout.0.part.{k}"));
    }
    // Stocks of each shape.
    h.state_mut()
        .select(Selection::Stock("Layout 1".into(), stock.clone()));
    look(h, "fixed box", "layout.0.stock.0");
    h.state_mut().job.layouts[0].stocks[0].spec = StockSpec::default();
    look(h, "around models", "layout.0.stock.0");
    let mut sheet = Arranged::new([2440.0, 1220.0, 18.0]);
    sheet.rotation = Rotation::Step(15.0);
    h.state_mut().job.layouts[0].stocks[0].spec = StockSpec::Arranged(sheet);
    // The plate its one part, turned by a step of its own.
    let at = h.state().job.layouts[0]
        .parts
        .iter()
        .position(|p| p.model == "p")
        .unwrap();
    {
        let part = &mut h.state_mut().job.layouts[0].parts[at];
        part.put_on_sheet(&stock);
        part.turns = Some(Rotation::Step(30.0));
    }
    look(h, "sheet", "layout.0.stock.0");
    h.state_mut().select(Selection::Part("Layout 1".into(), 0));
    look(h, "part on a sheet", &format!("layout.0.part.{at}"));
    // A setup's tabs.
    h.state_mut().select(Selection::Setup(setup.into()));
    for k in 0..3_usize {
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), k));
        look(h, &format!("setup tab {k}"), "setup.0");
    }
    // Every operation tab of every strategy, its optional groups given.
    let strategies: Vec<_> = crate::browser::operation_groups()
        .into_iter()
        .flat_map(|(_, sections)| sections.into_iter().flatten())
        .map(|(_, s)| s)
        .collect();
    // A V-bit and a thread mill beside the job's end mill, for what cuts
    // with nothing else.
    let tools = &mut h.state_mut().job.tools;
    tools.insert(
        "vee".into(),
        ToolSpec {
            kind: ToolKind::Cone,
            diameter: 12.0,
            angle: Some(90.0),
            ..ToolSpec::default()
        },
    );
    tools.insert(
        "thread".into(),
        ToolSpec {
            kind: ToolKind::ThreadMill,
            diameter: 6.0,
            pitch: Some(1.0),
            ..ToolSpec::default()
        },
    );
    for strategy in strategies {
        let name = strategy.name();
        let tool = match name {
            "thread" => "thread",
            "engrave" | "chamfer-2d" => "vee",
            _ => "t",
        };
        let doc = h.state_mut();
        doc.job.setups[0].operations.clear();
        let i = doc.add_operation(setup, strategy).unwrap();
        doc.use_tool(setup, i, tool.into(), None);
        let op = doc.operation_mut(setup, i).unwrap();
        op.passes.finishing = Some(Finishing::default());
        op.linking.leads = Some(Leads::default());
        doc.select(Selection::Operation(setup.into(), i));
        for k in 0..5_usize {
            h.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
            look(
                h,
                &format!("{name}, tab {k}"),
                &format!("setup.0.operation.{i}"),
            );
        }
    }
}

/// Every number field of a stock of each shape, a model of each kind, a
/// setup's tabs and every operation tab of every strategy names the setting
/// it edits, and may keep a formula for it, but those on [`KEEP_NONE`]; no
/// two fields of a row name the same, so each keeps its own.
#[test]
fn every_number_field_can_keep_a_formula() {
    let (mut doc, setup) = owners_job(LengthUnit::Mm);
    let boxed = doc.add_box();
    doc.job.setups[0].origin = camcraft_job::Origin::stock_corner().with_offset([1.0, 1.0, 1.0]);
    let mut h = panel(doc, Measure::Metric);
    let mut seen = 0;
    let mut wrong: Vec<String> = Vec::new();
    every_panel(&mut h, (&setup, &boxed), &mut |h, what, _| {
        let fields = drawn(h);
        let mut named: Vec<(Option<String>, String)> = Vec::new();
        for f in &fields {
            let (row, why_not) = (&f.row, &f.why_not);
            let Some(setting) = &f.setting else {
                wrong.push(format!("{what}: a number field names no setting"));
                continue;
            };
            if let Some(why) = why_not
                && !KEEP_NONE.iter().any(|(said, _)| why == said)
            {
                wrong.push(format!("{what}: {setting}: {why}"));
            }
            let key = (row.clone(), setting.clone());
            if why_not.is_none() && named.contains(&key) {
                wrong.push(format!("{what}: two fields of row {row:?} name {setting}"));
            }
            if why_not.is_none() {
                named.push(key);
            }
        }
        seen += fields.len();
    });
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "number fields that cannot keep a formula:
{}",
        wrong.join(
            "
"
        )
    );
    assert!(seen > 200, "{seen} fields seen");
}

/// The variables' panel: what each comes to and how many formulas read it
/// shown, one that reads itself in red, and one added.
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
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.2".into(), "board".into());
    doc.select(Selection::Variables);
    let mut h = panel(doc, Measure::Metric);
    assert!(
        h.query_by_label_contains("38.1 mm  ·  read by 1 formula")
            .is_some(),
        "board, a length, and the stock's size reads it"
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

/// A plain number every formula reads as a length shows with the job's
/// unit, in the panel and in the tree; one no formula reads shows bare (one
/// read as a plain number too: camcraft-job's `how_each_variable_is_read`); and what
/// each is stays as it was.
#[test]
fn a_variable_read_as_a_length_shows_its_unit() {
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    doc.job.variables = [
        ("depth".to_string(), Variable::Number(0.5)),
        ("copies".to_string(), Variable::Number(3.0)),
    ]
    .into();
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.2".into(), "depth".into());
    let before = doc.job.variables.clone();
    doc.select(Selection::Variables);
    let h = panel(doc, Measure::Imperial);
    assert!(
        h.query_by_label_contains("comes to 0.5 in").is_some(),
        "depth, read as a length"
    );
    assert!(
        h.query_by_label_contains("comes to 3  ·").is_some(),
        "copies, read by none"
    );
    assert_eq!(h.state().job.variables, before);
    let job = &h.state().job;
    let r = job.variable_readings();
    let shown = |name: &str| {
        let a = job.variable_values()[name].clone().unwrap();
        camcraft_ui::formulas::variable_amount_text(job, r.get(name).copied(), a, Measure::Imperial)
    };
    assert_eq!(shown("depth"), "0.5 in", "as the tree shows it");
    assert_eq!(shown("copies"), "3");
}

/// Type `text` a key at a time into whatever field has the keyboard.
fn keys(h: &mut Harness<'_, Document>, text: &str) {
    for c in text.chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
        h.run();
    }
}

/// What the node with the keyboard reads as: its value, or its label.
fn with_keyboard(h: &Harness<'_, Document>) -> String {
    h.query_all_by(|n| n.is_focused())
        .next()
        .map(|n| {
            let node = n.accesskit_node();
            node.value()
                .filter(|v| !v.is_empty())
                .or_else(|| node.label())
                .unwrap_or_default()
        })
        .unwrap_or_else(|| "nothing".into())
}

/// A variable's value is taken on Enter, not as it is typed: plain arithmetic
/// as its number, a formula only where it can be worked out; one reading a
/// name no variable has, or itself, is refused and the variable keeps its
/// value.
#[test]
fn a_variables_value_is_taken_when_entered() {
    let (mut doc, _) = owners_job(LengthUnit::Inch);
    // First by name, so theirs are the first two rows: a name's field and a
    // value's each.
    for name in ["a", "b"] {
        doc.job.variables.insert(name.into(), Variable::Number(0.0));
    }
    doc.select(Selection::Variables);
    let mut h = panel(doc, Measure::Imperial);
    let value_of = |h: &mut Harness<'_, Document>, k: usize, text: &str| {
        // Out of any field first, so the fields are in their places.
        for _ in 0..2 {
            h.key_press(egui::Key::Escape);
            h.run();
        }
        h.get_all_by_role(egui::accesskit::Role::TextInput)
            .nth(k)
            .unwrap()
            .click();
        h.run();
        keys(h, text);
    };
    value_of(&mut h, 1, "2 * 5.125");
    assert_eq!(
        h.state().job.variables["a"],
        Variable::Number(0.0),
        "nothing until Enter"
    );
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().job.variables["a"], Variable::Number(10.25));
    // The list offers no name for `a`, one typed whole.
    value_of(&mut h, 3, "a + 1");
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().job.variables["b"],
        Variable::Formula("a + 1".into())
    );
    for (typed, why) in [
        ("nope + 1", "there is no variable 'nope'"),
        ("b * 2", "cannot read itself"),
    ] {
        value_of(&mut h, 3, typed);
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(
            h.state().job.variables["b"],
            Variable::Formula("a + 1".into()),
            "{typed}"
        );
        assert!(h.query_by_label_contains(why).is_some(), "{typed}: {why}");
        h.key_press(egui::Key::Escape);
        h.run();
    }
}

/// Tab goes from a variable's name to its value to the next name, past the
/// ×, and on after the last to Add variable, which puts the keyboard in the
/// new one's name.
#[test]
fn the_variables_panel_goes_by_tab() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.job.variables.clear();
    doc.job.variables.insert("a".into(), Variable::Number(1.0));
    doc.job.variables.insert("b".into(), Variable::Number(2.0));
    doc.select(Selection::Variables);
    let mut h = panel(doc, Measure::Metric);
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .next()
        .unwrap()
        .click();
    h.run();
    let mut went = vec![with_keyboard(&h)];
    for _ in 0..4 {
        h.key_press(egui::Key::Tab);
        h.run();
        went.push(with_keyboard(&h));
    }
    assert_eq!(went, ["a", "1", "b", "2", "Add variable"]);
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert!(h.state().job.variables.contains_key("variable_1"));
    assert_eq!(with_keyboard(&h), "variable_1");
}

/// The fixed box's size along X, in millimetres.
fn size_x(doc: &Document) -> f64 {
    match &doc.job.layouts[0].stocks[0].spec {
        StockSpec::FixedBox(b) => b.size[0],
        _ => f64::NAN,
    }
}

/// The owner's job in millimetres with its stock's panel open, and the
/// keyboard in its first number field, the box's size along X (30 mm).
fn in_the_stocks_first_field() -> Harness<'static, Document> {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.selection = Selection::Stock(
        doc.job.layouts[0].name.clone(),
        doc.job.layouts[0].stocks[0].name.clone(),
    );
    let mut h = panel(doc, Measure::Metric);
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .unwrap()
        .click();
    h.run();
    h
}

/// A formula typed is not in the job until it is taken: while it is typed
/// the field is open with what it comes to under it, Up does nothing to it,
/// and Enter keeps it.
#[test]
fn a_formula_is_not_in_the_job_until_it_is_taken() {
    let mut h = in_the_stocks_first_field();
    keys(&mut h, "stock_height * 20");
    assert!(h.state().job.layouts[0].stocks[0].expressions.is_empty());
    assert!((size_x(h.state()) - 30.0).abs() < 1e-9);
    assert!(
        h.query_by_label_contains("comes to 30 mm").is_some(),
        "what it comes to now"
    );
    assert!(
        h.query_by_label_contains("a number without a unit is millimetres")
            .is_some()
    );
    h.key_press(egui::Key::ArrowUp);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert_eq!(
        h.state().job.layouts[0].stocks[0].expressions["size.0"],
        "stock_height * 20",
        "Up did nothing to the formula"
    );
}

/// The names a formula may read are listed as it is typed, narrowed as
/// letters are: Down chooses the next, Enter puts it in, and then Enter
/// takes the field. Escape closes the list first, and puts the field back
/// on the next press.
#[test]
fn the_name_list_goes_by_keyboard() {
    let mut h = in_the_stocks_first_field();
    // Both variables have "_h" in them, stock_height first.
    keys(&mut h, "_h");
    assert!(h.query_by_label_contains("stock_height").is_some());
    assert!(h.query_by_label_contains("target_height").is_some());
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    keys(&mut h, " / 3");
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert_eq!(
        h.state().job.layouts[0].stocks[0].expressions["size.0"],
        "target_height / 3"
    );
    // Escape: the list closed, the text left; then the field put back.
    keys(&mut h, "sto");
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(with_keyboard(&h), "sto", "the list closed, the text kept");
    assert!(h.query_by_label_contains("stock_height").is_none());
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(with_keyboard(&h), "target_height / 3");
}

/// A formula reading a name no variable has is refused, the setting kept,
/// and why said; Make it… asks the variable's value, makes it, and the
/// field keeps the formula.
#[test]
fn a_name_no_variable_has_is_refused_and_can_be_made() {
    let mut h = in_the_stocks_first_field();
    keys(&mut h, "stock_hieght * 2");
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(h.state().job.layouts[0].stocks[0].expressions.is_empty());
    assert!((size_x(h.state()) - 30.0).abs() < 1e-9);
    assert!(
        h.query_by_label_contains("there is no variable 'stock_hieght'")
            .is_some()
    );
    h.get_by_label_contains("Make it").click();
    h.run();
    h.run();
    assert!(
        h.query_by_label_contains("Make variable stock_hieght")
            .is_some()
    );
    // The value has the keyboard.
    keys(&mut h, "12");
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    h.run();
    let doc = h.state();
    assert_eq!(doc.job.variables["stock_hieght"], Variable::Number(12.0));
    assert_eq!(
        doc.job.layouts[0].stocks[0].expressions["size.0"],
        "stock_hieght * 2"
    );
    assert!((size_x(doc) - 24.0).abs() < 1e-9, "{}", size_x(doc));
}

/// The field's menu by the keyboard: Shift+F10 opens it with its first
/// item, Make a variable from this…, which Enter chooses; its popup offers
/// a name for the setting, and Enter makes it, a length with its unit, the
/// field then reading it.
#[test]
fn a_variable_is_made_from_a_field_by_the_keyboard() {
    let mut h = in_the_stocks_first_field();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run();
    h.run();
    assert_eq!(with_keyboard(&h), "Make a variable from this…");
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert!(h.query_by_label_contains("Its value: 30mm").is_some());
    assert_eq!(with_keyboard(&h), "size");
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    let doc = h.state();
    assert_eq!(doc.job.variables["size"], Variable::Formula("30mm".into()));
    assert_eq!(doc.job.layouts[0].stocks[0].expressions["size.0"], "size");
}

/// A right-click opens the field's menu at the pointer: Remove the formula
/// ends it and keeps its value.
#[test]
fn the_menu_removes_a_formula_keeping_its_value() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.0".into(), "stock_height * 20".into());
    doc.selection = Selection::Stock(
        doc.job.layouts[0].name.clone(),
        doc.job.layouts[0].stocks[0].name.clone(),
    );
    let mut h = panel(doc, Measure::Metric);
    h.run();
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .unwrap()
        .click_secondary();
    h.run();
    h.run();
    h.get_by_label_contains("Remove the formula (keep 30")
        .click();
    h.run();
    h.run();
    assert!(h.state().job.layouts[0].stocks[0].expressions.is_empty());
    assert!((size_x(h.state()) - 30.0).abs() < 1e-9);
}

/// A formula kept that cannot be worked out leaves its field showing the
/// number it last came to, marked, with why.
#[test]
fn a_held_formula_that_cannot_be_worked_out_says_why() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.0".into(), "gone * 2".into());
    doc.selection = Selection::Stock(
        doc.job.layouts[0].name.clone(),
        doc.job.layouts[0].stocks[0].name.clone(),
    );
    let mut h = panel(doc, Measure::Metric);
    h.run();
    let shown = h
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .unwrap()
        .value()
        .unwrap_or_default();
    assert!(shown.contains("30"), "{shown}");
    assert!(
        h.query_by_label_contains("its formula cannot be worked out")
            .is_some()
    );
}

/// A field keeping a formula does not drag: a drag across it changes
/// nothing.
#[test]
fn a_field_with_a_formula_does_not_drag() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.0".into(), "stock_height * 20".into());
    doc.selection = Selection::Stock(
        doc.job.layouts[0].name.clone(),
        doc.job.layouts[0].stocks[0].name.clone(),
    );
    let mut h = panel(doc, Measure::Metric);
    h.run();
    let at = h
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .unwrap()
        .rect()
        .center();
    let press = |h: &mut Harness<'_, Document>, pos: egui::Pos2, pressed: bool| {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    };
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run();
    press(&mut h, at, true);
    for dx in [10.0, 40.0, 80.0] {
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(at + egui::vec2(dx, 0.0)));
        h.run();
    }
    press(&mut h, at + egui::vec2(80.0, 0.0), false);
    assert!((size_x(h.state()) - 30.0).abs() < 1e-9);
    assert_eq!(
        h.state().job.layouts[0].stocks[0].expressions["size.0"],
        "stock_height * 20"
    );
}

/// Hovered, a field keeping a formula shows the formula and what each name
/// it reads comes to, in place of its row's help.
#[test]
fn a_formulas_hover_says_what_it_reads() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    doc.job.layouts[0].stocks[0]
        .expressions
        .insert("size.0".into(), "stock_height * 20".into());
    doc.selection = Selection::Stock(
        doc.job.layouts[0].name.clone(),
        doc.job.layouts[0].stocks[0].name.clone(),
    );
    let mut h = panel(doc, Measure::Metric);
    h.run();
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .unwrap()
        .hover();
    h.run_steps(60);
    assert!(h.query_by_label_contains("stock_height = 1.5").is_some());
    assert!(h.query_by_label("stock_height * 20").is_some());
}

/// Choose `to` for the shape of the stock shown, now `from`.
fn shape(h: &mut Harness<'_, Document>, from: &str, to: &str) {
    use egui::accesskit::Role;
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(from))
        .click();
    h.run_steps(4);
    h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(to))
        .last()
        .unwrap_or_else(|| panic!("no {to} to choose"))
        .click();
    h.run_steps(4);
}

/// A sheet made a box lays nothing, and its models' copies and turns go with
/// it, the formulas of them too: a job that says how many copies of a model
/// on no sheet does not run. A model the layout holds twice goes on no sheet.
#[test]
fn a_sheet_made_a_box_leaves_a_job_that_runs() {
    use camcraft_job::{Arranged, LayoutPart, Rotation};
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    let stock = doc.job.layouts[0].stocks[0].name.clone();
    doc.job.layouts[0].stocks[0].spec = StockSpec::Arranged(Arranged::new([400.0, 200.0, 18.0]));
    let part = &mut doc.job.layouts[0].parts[0];
    part.put_on_sheet(&stock);
    part.copies = 4;
    part.turns = Some(Rotation::Step(30.0));
    part.expressions.insert("copies".into(), "2 * 2".into());
    doc.select(Selection::Stock("Layout 1".into(), stock));
    let mut h = panel(doc, Measure::Metric);
    shape(&mut h, "arranged sheet", "around models");
    let part = &h.state().job.layouts[0].parts[0];
    assert_eq!(*part, LayoutPart::of("p"));
    h.state().job.check_common().unwrap();

    let again = LayoutPart::of("p");
    h.state_mut().job.layouts[0].parts.push(again);
    h.run_steps(2);
    shape(&mut h, "around models", "arranged sheet");
    let job = &h.state().job;
    assert!(job.layouts[0].parts.iter().all(|p| p.sheet.is_none()));
    job.check_common().unwrap();
}

/// Every row of the tree that has a panel.
fn every_row(doc: &Document) -> Vec<Selection> {
    let job = &doc.job;
    let mut rows = vec![Selection::Job, Selection::Variables];
    rows.extend(job.variables.keys().cloned().map(Selection::Variable));
    rows.extend(job.models.iter().map(|m| Selection::Model(m.name.clone())));
    for l in &job.layouts {
        rows.push(Selection::Layout(l.name.clone()));
        rows.extend(
            l.stocks
                .iter()
                .map(|s| Selection::Stock(l.name.clone(), s.name.clone())),
        );
        rows.extend((0..l.parts.len()).map(|k| Selection::Part(l.name.clone(), k)));
    }
    for s in &job.setups {
        rows.push(Selection::Setup(s.name.clone()));
        rows.extend((0..s.operations.len()).map(|i| Selection::Operation(s.name.clone(), i)));
        rows.extend(
            s.fixtures
                .iter()
                .map(|f| Selection::Fixture(s.name.clone(), f.name.clone())),
        );
    }
    for m in &job.machines {
        rows.push(Selection::Machine(m.name.clone()));
        rows.extend(
            m.programs
                .iter()
                .map(|p| Selection::Program(m.name.clone(), p.setup.clone())),
        );
    }
    rows
}

/// Showing `doc`'s every panel, on each of its tabs, leaves the job as it is:
/// it is not unsaved, nor out of date, for having been looked at.
fn looking_changes_nothing(mut doc: Document, name: &str) {
    doc.work_out_expressions();
    let rows = every_row(&doc);
    let before = doc.job.clone();
    let mut h = panel(doc, Measure::Metric);
    for row in rows {
        let tabs = match &row {
            Selection::Setup(_) => 3,
            Selection::Operation(..) => 5,
            _ => 1,
        };
        h.state_mut().select(row.clone());
        for k in 0..tabs {
            for id in ["setup-tab", "operation-tab"] {
                h.ctx
                    .data_mut(|d| d.insert_temp::<usize>(egui::Id::new(id), k));
            }
            h.run_steps(3);
            assert!(h.state().job == before, "{name}: {row:?}, tab {k}");
        }
    }
}

/// Every job the repository holds, and a job of each strategy giving what
/// the strategy would take by itself.
#[test]
fn looking_at_a_panel_changes_no_job() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for folder in ["fixtures/jobs", "examples"] {
        for file in std::fs::read_dir(root.join(folder)).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "camcraft") {
                let job = camcraft_session::read_job(&path).unwrap();
                let name = path.display().to_string();
                looking_changes_nothing(Document::opened(1, Some(path), job), &name);
            }
        }
    }
    let (mut doc, setup) = owners_job(LengthUnit::Mm);
    let strategies = crate::browser::operation_groups()
        .into_iter()
        .flat_map(|(_, sections)| sections.into_iter().flatten());
    for (_, strategy) in strategies {
        let entry = strategy.uses().entries.first().copied();
        let i = doc.add_operation(&setup, strategy).unwrap();
        doc.use_tool(&setup, i, "t".into(), None);
        let op = doc.operation_mut(&setup, i).unwrap();
        op.linking.entry = entry;
        op.passes.finishing = Some(camcraft_job::Finishing {
            passes: Some(1),
            ..Default::default()
        });
    }
    looking_changes_nothing(doc, "every strategy");
}

/// How many finishing passes there are, by a formula that comes to one, the
/// default, is still by the formula once its panel has shown.
#[test]
fn a_formula_that_comes_to_the_default_is_kept() {
    let (mut doc, setup) = owners_job(LengthUnit::Mm);
    doc.job.variables.insert("n".into(), Variable::Number(1.0));
    let i = doc
        .add_operation(&setup, StrategySpec::named("pocket").unwrap())
        .unwrap();
    doc.use_tool(&setup, i, "t".into(), None);
    let op = doc.operation_mut(&setup, i).unwrap();
    op.passes.finishing = Some(camcraft_job::Finishing::default());
    op.expressions
        .insert("passes.finishing.passes".into(), "n".into());
    doc.select(Selection::Operation(setup.clone(), i));
    let mut h = panel(doc, Measure::Metric);
    for k in 0..5_usize {
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
        h.run_steps(3);
    }
    h.state_mut()
        .job
        .variables
        .insert("n".into(), Variable::Number(3.0));
    h.run_steps(3);
    let op = &h.state().setup(&setup).unwrap().operations[i];
    assert_eq!(op.passes.finishing.and_then(|f| f.passes), Some(3));
}

/// Type `text` over the number field at `setting`, then press Enter.
fn type_at(h: &mut Harness<'_, Document>, setting: &str, text: &str) {
    let k = drawn(h)
        .iter()
        .position(|f| f.setting.as_deref() == Some(setting))
        .unwrap_or_else(|| panic!("no field for {setting}"));
    // Out of any field first: clicked with the keyboard in it already, one
    // is typed into where it was clicked.
    h.key_press(egui::Key::Escape);
    h.run();
    type_into(h, k, text);
}

/// The floor's stock to leave follows the wall's while both are set alike,
/// formula and all, and keeps a formula of its own.
#[test]
fn the_floor_follows_the_walls_formula_but_keeps_its_own() {
    const WALL: &str = "passes.stock_to_leave.radial";
    const FLOOR: &str = "passes.stock_to_leave.axial";
    let with = |floor: Option<&str>| {
        let (mut doc, setup) = owners_job(LengthUnit::Mm);
        doc.job
            .variables
            .insert("leave".into(), Variable::Number(0.5));
        let i = doc
            .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
            .unwrap();
        doc.use_tool(&setup, i, "t".into(), None);
        let op = doc.operation_mut(&setup, i).unwrap();
        op.passes.stock_to_leave = camcraft_job::StockToLeave {
            radial: 0.5,
            axial: 0.5,
        };
        if let Some(text) = floor {
            op.expressions.insert(FLOOR.into(), text.into());
        }
        doc.select(Selection::Operation(setup, i));
        let h = panel(doc, Measure::Metric);
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
        (h, i)
    };
    let left = |h: &Harness<'_, Document>, i: usize| {
        let op = &h.state().job.setups[0].operations[i];
        let of = |k: &str| op.expressions.get(k).cloned();
        let l = op.passes.stock_to_leave;
        ((l.radial, of(WALL)), (l.axial, of(FLOOR)))
    };

    let (mut h, i) = with(Some("leave"));
    type_at(&mut h, WALL, "0.3");
    assert_eq!(left(&h, i), ((0.3, None), (0.5, Some("leave".into()))));

    let (mut h, i) = with(None);
    type_at(&mut h, WALL, "leave * 2");
    let doubled = (1.0, Some("leave * 2".to_string()));
    assert_eq!(left(&h, i), (doubled.clone(), doubled));
    type_at(&mut h, WALL, "0.3");
    assert_eq!(left(&h, i), ((0.3, None), (0.3, None)));
}

/// Scales that differ, as an undo may make them again, show as three numbers,
/// whatever was shown before.
#[test]
fn uneven_scales_never_show_as_one() {
    let (mut doc, _) = owners_job(LengthUnit::Mm);
    let layout = doc.job.layouts[0].name.clone();
    doc.select(Selection::Part(layout, 0));
    let mut h = panel(doc, Measure::Metric);
    let scales = |h: &mut Harness<'_, Document>| {
        let fields = drawn(h);
        fields
            .iter()
            .filter(|f| f.setting.as_deref().is_some_and(|s| s.contains("scale")))
            .count()
    };
    assert_eq!(scales(&mut h), 1);
    h.state_mut().job.layouts[0].parts[0].transform.scale = [1.0, 2.0, 1.0];
    assert_eq!(scales(&mut h), 3);
}
