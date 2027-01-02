use toml::Table;

use super::*;
use crate::expr::reference;
use crate::settings::Number;
use crate::{
    Along, BoxOf, FixedBox, JOB_VERSION, JobError, LayoutPlace, LengthUnit, Origin, Place, Preset,
    StrategySpec, SurfaceAction, SurfaceGroup,
};

pub(super) fn tool() -> ToolSpec {
    toml::from_str("kind = \"flat\"\ndiameter = 6.0\nrpm = 18000\nflute_length = 20.0").unwrap()
}

/// An expression is worked out into its setting, reading the tool, and
/// again when the tool changes; one that cannot be leaves the setting as
/// it was and says why.
#[test]
fn a_setting_follows_its_expression() {
    let mut job = Job::default();
    job.tools.insert("t".into(), tool());
    let mut op = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    op.tool = Some("t".into());
    let mut say = |setting: &str, text: &str| {
        op.expressions.insert(setting.into(), text.into());
    };
    say("passes.stepover", "tool_diameter * 0.4");
    say(
        "passes.stepdown",
        "Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)",
    );
    // Reads the stepover once it is set: worked out in a later turn.
    say("linking.safe_distance", "stepover * 2");
    job.setups.push(Setup {
        operations: vec![op],
        ..Setup::new("top")
    });

    assert!(job.work_out_expressions().is_empty());
    let op = &job.setups[0].operations[0];
    assert!((op.passes.stepover - 2.4).abs() < 1e-12);
    assert_eq!(op.passes.stepdown, Some(15.0));
    assert!((op.linking.safe_distance - 4.8).abs() < 1e-12);

    job.tools.get_mut("t").unwrap().diameter = 10.0;
    assert!(job.work_out_expressions().is_empty());
    let op = &job.setups[0].operations[0];
    assert!((op.passes.stepover - 4.0).abs() < 1e-12);
    assert_eq!(op.passes.stepdown, Some(15.0), "the flutes now the less");

    let op = &mut job.setups[0].operations[0];
    op.expressions
        .insert("passes.stepover".into(), "tool_diameter * nonsense".into());
    op.expressions.insert("name".into(), "1".into());
    let faults = job.work_out_expressions();
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert!(
        faults
            .iter()
            .any(|f| f.setting == "passes.stepover" && f.message.contains("nonsense"))
    );
    let top = ExpressionOf::Operation {
        setup: "top".into(),
        index: 0,
    };
    assert!(faults.iter().all(|f| f.of == top), "{faults:?}");
    assert!((job.setups[0].operations[0].passes.stepover - 4.0).abs() < 1e-12);
}

/// A formula tried comes to what it would put in its setting, worked out
/// as the job works its own out (the operation only read): a bare number in
/// the job's unit, `None` where it waits for a tool, and why where it cannot be.
#[test]
fn a_formula_is_tried_before_it_is_kept() {
    let mut job = Job {
        unit: LengthUnit::Inch,
        variables: variables(&[("depth", "0.5")]),
        ..Job::default()
    };
    job.tools.insert("t".into(), tool());
    let mut op = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    op.tool = Some("t".into());
    let trial = job.trial(job.tools.get("t"));
    let tried = |setting: &str, text: &str| trial.formula(&op, setting, text);
    assert_eq!(tried("passes.stepdown", "depth"), Ok(Some(12.7)));
    assert_eq!(tried("passes.stepover", "tool_diameter / 2"), Ok(Some(3.0)));
    assert!(
        tried("passes.stepover", "depth +")
            .unwrap_err()
            .contains("character")
    );
    assert_eq!(
        tried("name", "depth"),
        Err("there is no number setting there".into())
    );
    let untooled = job.trial(None);
    assert_eq!(
        untooled.formula(&op, "passes.stepover", "tool_diameter"),
        Ok(None)
    );
    assert!(untooled.variables().contains_key("depth"));
}

/// A job's variables, numbers and formulas each, by name.
pub(super) fn variables(pairs: &[(&str, &str)]) -> BTreeMap<String, Variable> {
    pairs
        .iter()
        .map(|(name, v)| {
            let v = match v.parse::<f64>() {
                Ok(n) => Variable::Number(n),
                Err(_) => Variable::Formula((*v).to_string()),
            };
            ((*name).to_string(), v)
        })
        .collect()
}

/// What variable `name` came to, bare or a length, or why not.
fn value(values: &VariableValues, name: &str) -> Result<Amount, String> {
    values[name].clone()
}

/// Variables are worked out in the order their reading of each other needs,
/// whatever order their names come in, reading the tolerance too.
#[test]
fn variables_in_the_order_they_need() {
    let job = Job {
        variables: variables(&[
            ("a", "b * 2"),
            ("b", "c + 1"),
            ("c", "3"),
            ("d", "tolerance * 10"),
            ("e", "2in + a"),
        ]),
        ..Job::default()
    };
    let v = job.variable_values();
    assert_eq!(value(&v, "c"), Ok(Amount::plain(3.0)));
    assert_eq!(value(&v, "b"), Ok(Amount::plain(4.0)));
    assert_eq!(value(&v, "a"), Ok(Amount::plain(8.0)));
    let d = value(&v, "d").unwrap();
    assert_eq!(d.power, 1, "a length");
    assert!((d.value - 0.5).abs() < 1e-12);
    assert_eq!(value(&v, "e"), Ok(Amount::length(50.8 + 8.0)));
}

/// A loop is refused, each variable in it naming those in it; one that reads
/// one in it says that it reads what cannot be worked out; the rest are
/// worked out.
#[test]
fn a_loop_is_refused() {
    let job = Job {
        variables: variables(&[
            ("x", "y + 1"),
            ("y", "x * 2"),
            ("z", "x"),
            ("w", "w + 1"),
            ("ok", "5"),
        ]),
        ..Job::default()
    };
    let v = job.variable_values();
    for name in ["x", "y"] {
        let why = value(&v, name).unwrap_err();
        assert!(
            why.contains("loop") && why.contains("`x`") && why.contains("`y`"),
            "{why}"
        );
    }
    let why = value(&v, "w").unwrap_err();
    assert!(why.contains("loop") && why.contains("`w`"), "{why}");
    let why = value(&v, "z").unwrap_err();
    assert!(why.contains("reads `x`"), "{why}");
    assert_eq!(value(&v, "ok"), Ok(Amount::plain(5.0)));
}

/// A variable that reads one the job has not, or a tool's or an
/// operation's value, cannot be worked out; nor can one whose name cannot
/// be one, or whose formula cannot be read.
#[test]
fn a_variable_that_cannot_be() {
    let job = Job {
        variables: variables(&[
            ("missing", "nothing * 2"),
            ("tool", "tool_diameter / 2"),
            ("unread", "2 +"),
            ("in", "3"),
            ("tool_diameter", "3"),
        ]),
        ..Job::default()
    };
    let v = job.variable_values();
    assert!(value(&v, "missing").unwrap_err().contains("`nothing`"));
    assert!(value(&v, "tool").unwrap_err().contains("operation"));
    assert!(value(&v, "unread").is_err());
    assert!(
        value(&v, "in")
            .unwrap_err()
            .contains("cannot be a variable's name")
    );
    assert!(
        value(&v, "tool_diameter")
            .unwrap_err()
            .contains("cannot be a variable's name")
    );
    let mut job = job;
    let faults = job.work_out_expressions();
    assert_eq!(faults.len(), 5, "{faults:?}");
    assert!(
        faults
            .iter()
            .all(|f| matches!(f.of, ExpressionOf::Variable(_)) && f.setting.is_empty())
    );
}

/// What can be a variable's name, and what cannot, saying why.
#[test]
fn a_variables_name() {
    for good in [
        "x",
        "y",
        "stock_height",
        "target_height",
        "_a1",
        "X2",
        "inch",
        "mmm",
    ] {
        assert_eq!(variable_name_fault(good), None, "{good}");
    }
    for bad in [
        "",
        "2x",
        "my var",
        "a-b",
        "a.b",
        "é",
        "tool_diameter",
        "stepover",
        "tolerance",
        "in",
        "mm",
        "m",
        "cm",
        "ft",
        "true",
        "false",
        "Math",
        "PI",
    ] {
        assert!(variable_name_fault(bad).is_some(), "{bad}");
    }
}

/// The owner's job, in inches: x, y, stock_height and target_height, read by
/// a stock, a model, a setup and an operation, its heights among its
/// settings; and the same in millimetres, where a bare number is one.
pub(super) fn owners_job(unit: LengthUnit) -> Job {
    let mut job = Job {
        unit,
        variables: variables(&[
            ("x", "4"),
            ("y", "3"),
            ("stock_height", "1.5"),
            ("target_height", "0.75"),
        ]),
        ..Job::default()
    };
    job.tools.insert("t".into(), tool());
    let formulas = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(s, t)| ((*s).to_string(), (*t).to_string()))
            .collect()
    };
    job.models.push(ModelDef {
        name: "board".into(),
        path: String::new(),
        box_size: Some([1.0, 1.0, 1.0]),
        shape: None,
        body: None,
        units: None,
        expressions: formulas(&[("box.0", "x"), ("box.1", "y"), ("box.2", "target_height")]),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let mut layout = crate::Layout::new("blank");
    layout.parts.push(crate::LayoutPart {
        expressions: formulas(&[
            ("transform.position.0", "-x / 2"),
            ("transform.rotation.2", "90"),
        ]),
        ..crate::LayoutPart::of("board")
    });
    job.layouts.push(layout);
    job.layouts[0].stocks.push(StockDef {
        name: "blank".into(),
        material: None,
        expressions: formulas(&[
            ("size.0", "x + 0.5"),
            ("size.1", "y + 0.5"),
            ("size.2", "stock_height"),
            ("z.offset", "stock_height - target_height"),
        ]),
        spec: StockSpec::FixedBox(FixedBox {
            size: [1.0, 1.0, 1.0],
            models: Vec::new(),
            place: [
                Place::Center {},
                Place::Center {},
                Place::Max { offset: 0.0 },
            ],
        }),
    });
    let mut op = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    op.tool = Some("t".into());
    op.expressions
        .insert("passes.stepdown".into(), "(stock_height - 1.2) / 2".into());
    op.expressions
        .insert("heights.bottom.offset".into(), "-target_height".into());
    op.expressions.insert(
        "passes.rpm".into(),
        "stock_height / target_height * 9000".into(),
    );
    job.setups.push(Setup {
        // Zeroed on the stock's top, moved down to the target's.
        origin: Origin::BoxPoint {
            of: BoxOf::Stock,
            x: Along::Min,
            y: Along::Min,
            z: Along::Max,
            offset: [0.0; 3],
        },
        expressions: formulas(&[("origin.offset.2", "-(stock_height - target_height)")]),
        operations: vec![op],
        ..Setup::holding("top", "blank")
    });
    job
}

/// Each kind of thing keeps formulas, and has them worked out reading the
/// variables: in a job in inches, a bare number put into a length is
/// inches, into a speed or an angle what it is.
#[test]
fn each_kind_of_thing_keeps_formulas() {
    let mut job = owners_job(LengthUnit::Inch);
    let faults = job.work_out_expressions();
    assert!(faults.is_empty(), "{faults:?}");
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let m = &job.models[0];
    assert_eq!(m.box_size, Some([101.6, 76.2, 19.05]));
    let part = &job.layouts[0].parts[0];
    assert!(near(part.transform.position[0], -50.8));
    assert_eq!(part.transform.rotation[2], 90.0, "degrees, not inches");
    let StockSpec::FixedBox(b) = &job.layouts[0].stocks[0].spec else {
        panic!()
    };
    assert_eq!(b.size, [114.3, 88.9, 38.1]);
    assert_eq!(b.place[2], Place::Max { offset: 19.05 });
    let s = &job.setups[0];
    assert!(near(s.origin.offset()[2], -19.05));
    let op = &s.operations[0];
    assert_eq!(op.passes.stepdown, Some(3.81), "0.15 in");
    assert_eq!(op.heights.bottom.as_ref().unwrap().offset, -19.05);
    assert_eq!(op.passes.rpm, Some(18000), "a speed is what it is");

    // In millimetres the same formulas are millimetres.
    let mut job = owners_job(LengthUnit::Mm);
    assert!(job.work_out_expressions().is_empty());
    assert_eq!(job.models[0].box_size, Some([4.0, 3.0, 0.75]));
    assert_eq!(job.setups[0].operations[0].passes.stepdown, Some(0.15));
}

/// A shape's sizes keep formulas at `shape.<size>`, lengths in the job's
/// unit, as a box's do.
#[test]
fn a_shapes_sizes_keep_formulas() {
    let mut job = owners_job(LengthUnit::Inch);
    let m = &mut job.models[0];
    m.box_size = None;
    m.shape = Some(crate::Shape::Tube {
        outer: 1.0,
        inner: 0.5,
        height: 1.0,
    });
    m.expressions = [("shape.outer", "x"), ("shape.height", "target_height")]
        .iter()
        .map(|(s, t)| ((*s).to_string(), (*t).to_string()))
        .collect();
    let faults = job.work_out_expressions();
    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(
        job.models[0].shape,
        Some(crate::Shape::Tube {
            outer: 101.6,
            inner: 0.5,
            height: 19.05
        })
    );
}

/// A setting that is a whole number takes what its formula comes to, to the
/// nearest; one that comes to less than nought is refused.
#[test]
fn a_whole_number_setting() {
    let mut job = owners_job(LengthUnit::Inch);
    let mut bore = Operation::new("bore", StrategySpec::named("bore").unwrap());
    bore.tool = Some("t".into());
    bore.expressions.insert(
        "stepovers".into(),
        "stock_height / target_height + 0.4".into(),
    );
    job.setups[0].operations.push(bore);
    assert!(job.work_out_expressions().is_empty());
    let StrategySpec::Bore { stepovers, .. } = job.setups[0].operations[1].strategy else {
        panic!()
    };
    assert_eq!(stepovers, 2);
    job.setups[0].operations[1]
        .expressions
        .insert("stepovers".into(), "-x".into());
    let faults = job.work_out_expressions();
    assert_eq!(faults.len(), 1);
    assert!(faults[0].message.contains("less than zero"), "{faults:?}");
}

/// A formula that reads a variable the job has not, or one that cannot be
/// worked out, says so, where it is, and its setting keeps its number.
#[test]
fn faults_say_whose_and_where() {
    let mut job = owners_job(LengthUnit::Inch);
    assert!(job.work_out_expressions().is_empty());
    job.variables
        .insert("x".into(), Variable::Formula("x_nowhere * 2".into()));
    job.variables.remove("y");
    let faults = job.work_out_expressions();
    let of = |f: &ExpressionFault| (f.of.to_string(), f.setting.clone());
    let whose: Vec<_> = faults.iter().map(of).collect();
    assert!(
        whose.contains(&("variable 'x'".into(), String::new())),
        "{whose:?}"
    );
    assert!(whose.contains(&("model 'board'".into(), "box.0".into())));
    assert!(whose.contains(&("model 'board'".into(), "box.1".into())));
    assert!(whose.contains(&("stock 'blank' of layout 'blank'".into(), "size.0".into())));
    assert!(whose.contains(&(
        "model 'board' of layout 'blank'".into(),
        "transform.position.0".into()
    )));
    let reads_x = faults
        .iter()
        .find(|f| f.setting == "box.0")
        .unwrap()
        .message
        .clone();
    assert!(
        reads_x.contains("reads `x`") && reads_x.contains("x_nowhere"),
        "{reads_x}"
    );
    let no_y = &faults
        .iter()
        .find(|f| f.setting == "box.1")
        .unwrap()
        .message;
    assert!(no_y.contains("`y`"), "{no_y}");
    // Their settings keep what they last came to.
    assert_eq!(job.models[0].box_size, Some([101.6, 76.2, 19.05]));

    // A setup cut from them is refused, saying whose formula it is.
    let err = job.check_setup(0).unwrap_err();
    assert!(matches!(err, JobError::BadExpression { .. }), "{err}");
    assert!(err.to_string().contains("model 'board'"), "{err}");
    // An operation's says which, by name.
    let mut job = owners_job(LengthUnit::Inch);
    job.setups[0].operations[0]
        .expressions
        .insert("passes.stepover".into(), "nowhere".into());
    let faults = job.setup_expression_faults(0, &|_| true);
    assert_eq!(faults.len(), 1, "{faults:?}");
    let msg = JobError::BadExpression {
        of: "operation 'top/rough'".into(),
        setting: faults[0].setting.clone(),
        message: faults[0].message.clone(),
    }
    .to_string();
    assert!(
        msg.starts_with("operation 'top/rough': passes.stepover's"),
        "{msg}"
    );

    // A stock may not read a tool's value.
    let mut job = owners_job(LengthUnit::Inch);
    job.layouts[0].stocks[0]
        .expressions
        .insert("size.2".into(), "tool_diameter".into());
    let faults = job.work_out_expressions();
    assert!(faults[0].message.contains("operation's"), "{faults:?}");
}

/// A formula that divides by a length is refused in a length, its setting
/// left as it was, and says what to write instead: `3/4in` divides by four
/// inches, and was 0.0295 mm. A speed takes one, and a length, as it did.
#[test]
fn what_divides_by_a_length_is_refused_in_a_length() {
    let mut job = owners_job(LengthUnit::Mm);
    let op = &mut job.setups[0].operations[0];
    let before = op.clone();
    op.expressions = BTreeMap::from([("passes.stepover".to_string(), "3/4in".to_string())]);
    let worked = op.work_out_expressions(None, 0.01);
    assert_eq!(worked.faults.len(), 1);
    assert!(
        worked.faults[0].1.contains("3/4 * 1in"),
        "{:?}",
        worked.faults
    );
    assert_eq!(op.passes, before.passes);
    for (text, rpm) in [("180mm", 180), ("36000 / 2mm", 18000)] {
        op.expressions = BTreeMap::from([("passes.rpm".to_string(), text.to_string())]);
        let worked = op.work_out_expressions(None, 0.01);
        assert!(worked.faults.is_empty(), "{text}: {:?}", worked.faults);
        assert_eq!(op.passes.rpm, Some(rpm), "{text}");
    }
    // What each says to write is taken.
    for (setting, text, mm) in [
        ("passes.stepover", "3/4 * 1in", 19.05),
        ("passes.stepover", "2in * 3in / 1in", 152.4),
        ("passes.stepover", "2in / 1in", 2.0),
    ] {
        op.expressions = BTreeMap::from([(setting.to_string(), text.to_string())]);
        let worked = op.work_out_expressions(None, 0.01);
        assert!(worked.faults.is_empty(), "{text}: {:?}", worked.faults);
        assert!((op.passes.stepover - mm).abs() < 1e-9, "{text}");
    }
}

/// A variable that cannot be worked out and that nothing reads stops no
/// setup.
#[test]
fn a_variable_nothing_reads_stops_nothing() {
    let mut job = owners_job(LengthUnit::Mm);
    job.variables
        .insert("spare".into(), Variable::Formula("1 / 0".into()));
    let faults = job.work_out_expressions();
    assert_eq!(faults.len(), 1);
    assert!(job.setup_expression_faults(0, &|_| true).is_empty());
}

/// An operation's formulas that read no tool value are worked out with no
/// tool chosen; those that read one wait for one, saying nothing.
#[test]
fn without_a_tool_what_needs_none_is_worked_out() {
    let mut job = owners_job(LengthUnit::Mm);
    let op = &mut job.setups[0].operations[0];
    op.tool = None;
    let before = op.passes.stepover;
    op.expressions
        .insert("passes.stepover".into(), "tool_diameter * 0.4".into());
    op.passes.feed = 1200.0;
    let faults = job.work_out_expressions();
    assert!(faults.is_empty(), "{faults:?}");
    let op = &job.setups[0].operations[0];
    assert_eq!(op.passes.stepover, before, "waits for a tool");
    assert_eq!(op.linking.plunge_feed, 400.0, "the cutting feed's third");
    assert_eq!(op.passes.stepdown, Some(0.15), "a variable's");
}

/// Renaming a variable renames it where every formula reads it, and
/// nowhere else; each comes to what it did. A name that cannot be one, or
/// is one already, is refused.
#[test]
fn renaming_a_variable() {
    let mut job = owners_job(LengthUnit::Inch);
    job.variables.insert(
        "half".into(),
        Variable::Formula("stock_height / 2 + stock_heights".into()),
    );
    job.variables
        .insert("stock_heights".into(), Variable::Number(0.0));
    assert!(job.work_out_expressions().is_empty());
    let before = job.clone();
    let readers = job.readers_of("stock_height");
    assert_eq!(readers.len(), 6, "{readers:?}");

    job.rename_variable("stock_height", "h").unwrap();
    assert!(!job.variables.contains_key("stock_height"));
    assert_eq!(job.variables["h"], Variable::Number(1.5));
    assert_eq!(
        job.variables["half"],
        Variable::Formula("h / 2 + stock_heights".into())
    );
    assert_eq!(job.layouts[0].stocks[0].expressions["size.2"], "h");
    assert_eq!(
        job.layouts[0].stocks[0].expressions["z.offset"],
        "h - target_height"
    );
    assert_eq!(
        job.setups[0].expressions["origin.offset.2"],
        "-(h - target_height)"
    );
    assert_eq!(
        job.setups[0].operations[0].expressions["passes.stepdown"],
        "(h - 1.2) / 2"
    );
    assert!(job.readers_of("stock_height").is_empty());
    assert_eq!(job.readers_of("h").len(), 6);
    assert!(job.work_out_expressions().is_empty());
    // Every number as it was.
    let mut again = job.clone();
    again.rename_variable("h", "stock_height").unwrap();
    assert_eq!(again, before);

    for (from, to) in [
        ("nope", "a"),
        ("h", "x"),
        ("h", "2h"),
        ("h", "tool_diameter"),
    ] {
        let was = job.clone();
        assert!(job.rename_variable(from, to).is_err(), "{from} to {to}");
        assert_eq!(job, was);
    }
}

/// A job with variables, a unit and formulas on each kind of thing is
/// written and read back the same; one that leaves them out is in
/// millimetres with none.
#[test]
fn a_job_with_variables_round_trips() {
    let mut job = owners_job(LengthUnit::Inch);
    job.variables.insert("whole".into(), Variable::Number(10.0));
    job.work_out_expressions();
    let text = toml::to_string(&job).unwrap();
    assert!(text.contains("unit = \"inch\""), "{text}");
    assert!(text.contains("[variables]"), "{text}");
    let back: Job = toml::from_str(&text).unwrap();
    assert_eq!(back, job);
    // Written by hand, a whole number and a formula.
    let back: Job = toml::from_str(&format!(
        "version = {JOB_VERSION}\n[variables]\na = 10\nb = \"a / 4\"\n"
    ))
    .unwrap();
    assert_eq!(back.variables["a"], Variable::Number(10.0));
    assert_eq!(back.variables["b"], Variable::Formula("a / 4".into()));
    let plain: Job = toml::from_str(&format!("version = {JOB_VERSION}")).unwrap();
    assert_eq!(plain.unit, LengthUnit::Mm);
    assert!(plain.variables.is_empty());
    assert!(
        !toml::to_string(&plain).unwrap().contains("unit"),
        "millimetres is not written"
    );
}

/// A tool of `kind` and `more`, 6.35 across.
fn a_tool(kind: &str, more: &str) -> ToolSpec {
    toml::from_str(&format!(
        "kind = \"{kind}\"\ndiameter = 6.35\nrpm = 18000\n{more}"
    ))
    .unwrap()
}

/// The strategies, as the record of the format names them.
fn strategies() -> Vec<String> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("job-defaults")
        .join(format!("version-{JOB_VERSION}.txt"));
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix("- strategy: "))
        .unwrap();
    line.split(", ").map(str::to_string).collect()
}

/// `op`'s formulas worked out as they were before the job had a unit or
/// variables, word for word but for the evaluator, which is the one kept
/// for the purpose ([`reference`]).
fn as_before(op: &mut Operation, tool: &ToolSpec, tolerance: f64) {
    for _ in 0..ROUNDS {
        let Ok(mut table) = Table::try_from(&*op) else {
            return;
        };
        let read = |name: &str| {
            op.expression_value(name, Some(tool), tolerance)
                .map(|v| match v {
                    Value::Number(a) => reference::Value::Number(a.value),
                    Value::Text(t) => reference::Value::Text(t),
                    Value::Bool(b) => reference::Value::Bool(b),
                })
        };
        let mut wrote = false;
        for (setting, text) in &op.expressions {
            let Ok(e) = Expr::parse(text) else {
                continue;
            };
            let Ok(v) = reference::number(&e, &read) else {
                continue;
            };
            let value = (v * 1e9).round() / 1e9;
            let put_as = match number_kind::<Operation>(&table, setting, op.strategy.name()) {
                Some(Number::Real) => Toml::Float(value),
                #[allow(clippy::cast_possible_truncation)]
                Some(Number::Whole) if value >= 0.0 => Toml::Integer(value.round() as i64),
                _ => continue,
            };
            if at(&table, setting) != Some(&put_as) {
                put(&mut table, setting, Some(put_as));
                wrote = true;
            }
        }
        if !wrote {
            return;
        }
        let new: Operation = Toml::Table(table).try_into().unwrap();
        if new == *op {
            return;
        }
        *op = new;
    }
}

/// In a job in millimetres every new operation of every strategy, with
/// each kind of tool, with and without a preset, has its settings worked
/// out to exactly what they were before the job had a unit, a variable or
/// formulas beyond its operations, and faults nothing the old way did not
/// fault: the defaults' formulas and a preset's.
#[test]
fn in_millimetres_every_operation_is_what_it_was() {
    let tools = [
        a_tool("flat", "flute_length = 19.05"),
        a_tool("ball", ""),
        a_tool("bullnose", "corner = 1.0"),
        a_tool("cone", "angle = 90.0"),
        a_tool("drill", "angle = 118.0"),
        a_tool("thread-mill", "angle = 60.0\npitch = 1.75"),
    ];
    let preset: Preset =
        toml::from_str("name = \"p\"\nstepdown = 3.0\nfeed = 2400.0\nstepover = 1.5").unwrap();
    let mut compared = 0;
    for name in strategies() {
        for t in &tools {
            for p in [None, Some(&preset)] {
                let strategy = StrategySpec::named(&name).unwrap();
                let op = Operation::fresh("o", strategy, (Some("t".into()), Some(t), p));
                for tolerance in [0.01, 0.05] {
                    let mut was = op.clone();
                    as_before(&mut was, t, tolerance);
                    let mut job = Job {
                        tolerance,
                        ..Job::default()
                    };
                    job.tools.insert("t".into(), t.clone());
                    job.setups.push(Setup {
                        operations: vec![op.clone()],
                        ..Setup::new("s")
                    });
                    let faults = job.work_out_expressions();
                    let now = &job.setups[0].operations[0];
                    assert_eq!(*now, was, "{name} with a {:?}, {p:?}", t.kind);
                    // A fault now is one the old way could not work out.
                    for f in faults {
                        let text = &op.expressions[&f.setting];
                        let e = Expr::parse(text).unwrap();
                        let read = |n: &str| {
                            op.expression_value(n, Some(t), tolerance).map(|v| match v {
                                Value::Number(a) => reference::Value::Number(a.value),
                                Value::Text(x) => reference::Value::Text(x),
                                Value::Bool(b) => reference::Value::Bool(b),
                            })
                        };
                        assert!(reference::number(&e, &read).is_err(), "{name}: {f:?}");
                    }
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 300, "{compared}");
}

/// A surface group, or a setup's place, taken out takes its formulas with it,
/// and those of the ones after it stay with theirs.
#[test]
fn a_formula_stays_with_its_item_of_a_list() {
    let formulas = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        let owned = |(k, v): &(&str, &str)| ((*k).to_string(), (*v).to_string());
        pairs.iter().map(owned).collect()
    };
    let mut op = Operation::new("o", StrategySpec::Parallel { angle: 0.0 });
    let group = |radial: f64| SurfaceGroup {
        action: SurfaceAction::Avoid,
        radial,
        axial: 0.0,
        faces: Vec::new(),
    };
    op.surfaces.groups = vec![group(0.0), group(1.0), group(2.0)];
    op.expressions = formulas(&[
        ("passes.stepover", "s"),
        ("surfaces.group.0.radial", "a"),
        ("surfaces.group.1.radial", "b"),
        ("surfaces.group.2.axial", "c"),
    ]);
    op.remove_surface_group(1);
    assert_eq!(op.surfaces.groups, [group(0.0), group(2.0)]);
    assert_eq!(
        op.expressions,
        formulas(&[
            ("passes.stepover", "s"),
            ("surfaces.group.0.radial", "a"),
            ("surfaces.group.1.axial", "c"),
        ])
    );

    let mut setup = Setup::new("top");
    setup.places = vec![LayoutPlace::of("a"), LayoutPlace::of("b")];
    setup.expressions = formulas(&[("place.0.position.0", "x"), ("place.1.position.2", "y")]);
    setup.remove_place(0);
    assert_eq!(setup.places, [LayoutPlace::of("b")]);
    assert_eq!(setup.expressions, formulas(&[("place.0.position.2", "y")]));
}
