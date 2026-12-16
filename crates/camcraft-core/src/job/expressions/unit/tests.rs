use std::collections::BTreeSet;

use toml::{Table, Value as Toml};

use super::*;
use crate::job::expr::random::Random;
use crate::job::expressions::tests::{owners_job, tool, variables};
use crate::job::{FixedBox, ModelDef, Operation, Place, Setup, StockDef, StockSpec, StrategySpec};

use LengthUnit::{Inch, Mm};

/// A job in `unit` with the variables `vars`, numbers or formulas each, and
/// one adaptive operation on a 6 mm tool keeping `formulas`, its settings
/// worked out.
fn job_with(unit: LengthUnit, vars: &[(&str, &str)], formulas: &[(&str, &str)]) -> Job {
    let mut job = Job {
        unit,
        variables: variables(vars),
        ..Job::default()
    };
    job.tools.insert("t".into(), tool());
    let mut op = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    op.tool = Some("t".into());
    for (setting, text) in formulas {
        op.expressions.insert((*setting).into(), (*text).into());
    }
    job.setups.push(Setup {
        operations: vec![op],
        ..Setup::new("top")
    });
    let _ = job.work_out_expressions();
    job
}

/// The operation's formula for `setting`.
fn formula<'a>(job: &'a Job, setting: &str) -> &'a str {
    &job.setups[0].operations[0].expressions[setting]
}

/// Variable `name` as the job has it.
fn variable(job: &Job, name: &str) -> Variable {
    job.variables[name].clone()
}

/// Every setting of `job` with its formulas worked out, as its file has it,
/// leaving out its unit, its variables and its formulas; and the formulas
/// that cannot be worked out, by whose they are and their setting.
fn settings(job: &Job) -> (Table, BTreeSet<(ExpressionOf, String)>) {
    let mut job = job.clone();
    let faults = job
        .work_out_expressions()
        .into_iter()
        .map(|f| (f.of, f.setting))
        .collect();
    let mut t = Table::try_from(&job).unwrap();
    t.remove("unit");
    t.remove("variables");
    fn strip(v: &mut Toml) {
        match v {
            Toml::Table(t) => {
                t.remove("expressions");
                t.iter_mut().for_each(|(_, v)| strip(v));
            }
            Toml::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = Toml::Table(t);
    strip(&mut v);
    let Toml::Table(t) = v else { panic!() };
    (t, faults)
}

/// Where `a` and `b` first hold something different, `at` where they are,
/// and what each holds there: `None` where they hold the same, exactly.
fn differ(a: &Toml, b: &Toml, at: &str) -> Option<String> {
    match (a, b) {
        (Toml::Table(x), Toml::Table(y)) => {
            if x.len() != y.len() {
                let keys = |t: &Table| t.keys().cloned().collect::<Vec<_>>();
                return Some(format!("{at}: {:?} against {:?}", keys(x), keys(y)));
            }
            x.iter().find_map(|(k, v)| match y.get(k) {
                Some(w) => differ(v, w, &format!("{at}.{k}")),
                None => Some(format!("{at}.{k}: only before")),
            })
        }
        (Toml::Array(x), Toml::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (v, w))| differ(v, w, &format!("{at}.{i}"))),
        _ => (a != b).then(|| format!("{at}: {a} against {b}")),
    }
}

/// Every setting `after` works out to is what `before` worked out to, and
/// the same formulas cannot be worked out; and each variable comes to what
/// it did, or, made a length, to that length.
fn assert_kept(before: &Job, after: &Job) {
    let (a, fa) = settings(before);
    let (b, fb) = settings(after);
    // Every number exactly: nothing a program is made from moves.
    if let Some(d) = differ(&Toml::Table(a), &Toml::Table(b), "") {
        panic!("{d}");
    }
    assert_eq!(fa, fb);
    let (was, now) = (before.variable_values(), after.variable_values());
    for (name, w) in &was {
        match (w, &now[name]) {
            (Ok(w), Ok(n)) => assert!(
                agree(*w, *n) || agree(kept(*w, Some(n.power), before.unit.millimetres()), *n),
                "{name}: {w:?} against {n:?}"
            ),
            (Err(_), Err(_)) => {}
            (w, n) => panic!("{name}: {w:?} against {n:?}"),
        }
    }
}

/// The owner's example: a bare number taken from a variable read as a
/// length gets the unit the job was in, and the variable becomes that
/// length; everything comes to what it did; and back again, nothing is
/// written.
#[test]
fn the_owners_example() {
    let mut job = job_with(
        Mm,
        &[("stock_height", "38")],
        &[("passes.stepdown", "stock_height - 6")],
    );
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(job.unit, Inch);
    assert_eq!(
        variable(&job, "stock_height"),
        Variable::Formula("38mm".into())
    );
    assert_eq!(formula(&job, "passes.stepdown"), "stock_height - 6mm");
    assert_eq!(change.variables, ["stock_height"]);
    let top = ExpressionOf::Operation {
        setup: "top".into(),
        index: 0,
    };
    assert_eq!(
        change.rewritten,
        [
            Rewrite {
                of: ExpressionOf::Variable("stock_height".into()),
                setting: String::new(),
                before: "38".into(),
                after: "38mm".into(),
                checked: true,
            },
            Rewrite {
                of: top,
                setting: "passes.stepdown".into(),
                before: "stock_height - 6".into(),
                after: "stock_height - 6mm".into(),
                checked: true,
            }
        ]
    );
    assert!(change.unchecked.is_empty() && change.unkept.is_empty());
    assert_kept(&before, &job);
    assert_eq!(job.setups[0].operations[0].passes.stepdown, Some(32.0));

    let back = job.change_unit(Mm);
    assert!(back.made() && back.rewritten.is_empty(), "{back:#?}");
    assert_eq!(job.unit, Mm);
    assert_kept(&before, &job);
}

/// What reads nothing in the job's unit is left as it is: a formula of the
/// tool, a bare number put into an angle, a speed or a count; a job with
/// only those has its unit changed and nothing else.
#[test]
fn what_reads_no_unit_is_left_as_it_is() {
    let mut job = job_with(
        Mm,
        &[("flutes", "2")],
        &[
            ("passes.stepover", "tool_diameter * 0.4"),
            ("passes.rpm", "flutes * 9000"),
        ],
    );
    let mut bore = Operation::new("bore", StrategySpec::named("bore").unwrap());
    bore.tool = Some("t".into());
    bore.expressions
        .insert("stepovers".into(), "flutes + 1".into());
    job.setups[0].operations.push(bore);
    job.models.push(ModelDef {
        name: "board".into(),
        path: String::new(),
        box_size: Some([10.0, 10.0, 10.0]),
        shape: None,
        body: None,
        units: None,
        expressions: Default::default(),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let mut layout = crate::job::Layout::new("l");
    layout.parts.push(crate::job::LayoutPart {
        expressions: [(
            "transform.rotation.2".to_string(),
            "90 / flutes".to_string(),
        )]
        .into(),
        ..crate::job::LayoutPart::of("board")
    });
    job.layouts.push(layout);
    assert!(job.work_out_expressions().is_empty());
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made() && change.rewritten.is_empty(), "{change:#?}");
    assert_eq!(
        job,
        Job {
            unit: Inch,
            ..before.clone()
        }
    );
}

/// The owner's own formula: a quotient takes the unit in what is divided,
/// so the variable becomes a length.
#[test]
fn the_owners_quotient() {
    let mut job = job_with(
        Mm,
        &[("stock_height", "38")],
        &[("passes.stepdown", "(stock_height - 1.2) / 2")],
    );
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(
        formula(&job, "passes.stepdown"),
        "(stock_height - 1.2mm) / 2"
    );
    assert_eq!(
        variable(&job, "stock_height"),
        Variable::Formula("38mm".into())
    );
    assert_kept(&before, &job);
    assert_eq!(job.setups[0].operations[0].passes.stepdown, Some(18.4));
    let back = job.change_unit(Mm);
    assert!(back.made() && back.rewritten.is_empty());
    assert_kept(&before, &job);
}

/// Through a function and a quotient into every part that is bare, the
/// variable read as a length and so made one.
#[test]
fn through_functions() {
    let mut job = job_with(
        Mm,
        &[("stock_height", "38")],
        &[("passes.stepdown", "Math.max(3; stock_height / 2)")],
    );
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(
        formula(&job, "passes.stepdown"),
        "Math.max(3mm; stock_height / 2)"
    );
    assert_eq!(
        variable(&job, "stock_height"),
        Variable::Formula("38mm".into())
    );
    assert_eq!(change.variables, ["stock_height"]);
    assert_kept(&before, &job);
    assert_eq!(job.setups[0].operations[0].passes.stepdown, Some(19.0));
    let back = job.change_unit(Mm);
    assert!(back.made() && back.rewritten.is_empty());
}

/// Into both branches of a choice; the variable compared with a bare
/// number is read as it is, so it stays a number.
#[test]
fn through_a_choice() {
    let mut job = job_with(
        Mm,
        &[("stock_height", "38")],
        &[("linking.safe_distance", "stock_height > 20 ? 6 : 3")],
    );
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(
        formula(&job, "linking.safe_distance"),
        "stock_height > 20 ? 6mm : 3mm"
    );
    assert_eq!(variable(&job, "stock_height"), Variable::Number(38.0));
    assert!(change.variables.is_empty());
    assert_kept(&before, &job);
    assert_eq!(job.setups[0].operations[0].linking.safe_distance, 6.0);
}

/// A feed's bare number is the job's unit a minute: it gets the unit.
#[test]
fn a_feed() {
    let mut job = job_with(
        Mm,
        &[],
        &[("passes.feed", "1500"), ("linking.plunge_feed", "300 * 2")],
    );
    let before = job.clone();
    assert!(job.change_unit(Inch).made());
    assert_eq!(formula(&job, "passes.feed"), "1500mm");
    assert_eq!(formula(&job, "linking.plunge_feed"), "300mm * 2");
    assert_kept(&before, &job);

    let mut job = job_with(Inch, &[], &[("passes.feed", "60")]);
    let before = job.clone();
    assert!(job.change_unit(Mm).made());
    assert_eq!(formula(&job, "passes.feed"), "60in");
    assert_kept(&before, &job);
    assert!((job.setups[0].operations[0].passes.feed - 1524.0).abs() < 1e-9);
}

/// A variable read as a length by one formula and as a ratio by another
/// stays a number, and the reading that wants a length multiplies it by the
/// unit.
#[test]
fn a_variable_read_both_ways() {
    let mut job = job_with(
        Mm,
        &[("depth", "3")],
        &[
            ("passes.stepdown", "depth"),
            ("passes.stepover", "tool_diameter * depth / 10"),
        ],
    );
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(variable(&job, "depth"), Variable::Number(3.0));
    assert_eq!(formula(&job, "passes.stepdown"), "depth * 1mm");
    assert_eq!(
        formula(&job, "passes.stepover"),
        "tool_diameter * depth / 10"
    );
    assert_kept(&before, &job);
}

/// How each variable is read is what changing the unit finds, and asking
/// changes nothing: one read as a length by all, one as a number, one both
/// ways, one by none, and one read as a length through another.
#[test]
fn how_each_variable_is_read() {
    let job = job_with(
        Mm,
        &[
            ("stock_height", "38"),
            ("flutes", "2"),
            ("depth", "3"),
            ("spare", "1"),
            ("half", "stock_height / 2"),
        ],
        &[
            ("passes.stepdown", "half"),
            ("passes.rpm", "flutes * 9000"),
            ("linking.safe_distance", "depth"),
            ("passes.stepover", "tool_diameter * depth / 10"),
        ],
    );
    let before = job.clone();
    let r = job.variable_readings();
    assert_eq!(r["half"], Reading::Length);
    assert_eq!(r["stock_height"], Reading::Length, "through half");
    assert_eq!(r["flutes"], Reading::Number);
    assert_eq!(r["depth"], Reading::Both);
    assert_eq!(r["spare"], Reading::Unread);
    assert_eq!(job, before, "asking changes nothing");
}

/// A variable read through another: the one read as a length becomes one,
/// its formula's bare amounts given the unit, and so the one it reads.
#[test]
fn a_variable_read_through_another() {
    let mut job = job_with(
        Mm,
        &[("h", "38"), ("cut", "h - 6")],
        &[("passes.stepdown", "cut")],
    );
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(variable(&job, "cut"), Variable::Formula("h - 6mm".into()));
    assert_eq!(variable(&job, "h"), Variable::Formula("38mm".into()));
    assert_eq!(formula(&job, "passes.stepdown"), "cut");
    assert_eq!(change.variables, ["h"]);
    assert_kept(&before, &job);

    // `h` read also as a speed's factor: it stays a number, and `cut`, read
    // as a length still, multiplies it by the unit.
    let mut job = job_with(
        Mm,
        &[("h", "38"), ("cut", "h - 6")],
        &[("passes.stepdown", "cut"), ("passes.rpm", "h * 400")],
    );
    let before = job.clone();
    assert!(job.change_unit(Inch).made());
    assert_eq!(variable(&job, "h"), Variable::Number(38.0));
    assert_eq!(
        variable(&job, "cut"),
        Variable::Formula("h * 1mm - 6mm".into())
    );
    assert_kept(&before, &job);
}

/// A formula that could not be worked out before has nothing to keep: it is
/// written by the same rule and listed as unchecked, as is one that waits
/// for a tool.
#[test]
fn a_fault_is_written_unchecked() {
    let mut job = job_with(
        Mm,
        &[("stock_height", "38")],
        &[("passes.stepdown", "stock_height - 6 + nonsense")],
    );
    let mut waiting = Operation::new("finish", StrategySpec::named("adaptive").unwrap());
    waiting.expressions.insert(
        "passes.stepover".into(),
        "Math.max(tool_diameter; 1)".into(),
    );
    job.setups[0].operations.push(waiting);
    let change = job.change_unit(Inch);
    assert!(change.made(), "{change:#?}");
    assert_eq!(
        formula(&job, "passes.stepdown"),
        "stock_height - 6mm + nonsense"
    );
    assert_eq!(
        job.setups[0].operations[1].expressions["passes.stepover"],
        "Math.max(tool_diameter; 1mm)"
    );
    // The first operation's fault, and the second's formulas, its defaults'
    // among them, which wait for a tool.
    let rough = ExpressionOf::Operation {
        setup: "top".into(),
        index: 0,
    };
    let finish = ExpressionOf::Operation {
        setup: "top".into(),
        index: 1,
    };
    let unchecked = |of: &ExpressionOf| -> Vec<&str> {
        change
            .unchecked
            .iter()
            .filter(|(o, _)| o == of)
            .map(|(_, s)| s.as_str())
            .collect()
    };
    assert_eq!(unchecked(&rough), ["passes.stepdown"]);
    assert!(unchecked(&finish).contains(&"passes.stepover"));
    assert!(
        change
            .rewritten
            .iter()
            .any(|r| r.of == rough && r.setting == "passes.stepdown" && !r.checked)
    );
}

/// Where writing the unit in would move what a formula comes to, as here
/// where a sum compared with a length falls the other side of it by
/// rounding alone, the job is left exactly as it was and the change says
/// which and what it would have come to.
#[test]
fn what_would_move_is_refused() {
    let mut job = job_with(
        Inch,
        &[("a", "0.1"), ("b", "0.2")],
        &[("passes.stepdown", "a + b > 7.62mm ? 1 : 2")],
    );
    let before = job.clone();
    let change = job.change_unit(Mm);
    assert!(!change.made());
    assert_eq!(job, before, "left as it was");
    let [u] = change.unkept.as_slice() else {
        panic!("{change:#?}")
    };
    assert_eq!(u.setting, "passes.stepdown");
    assert_eq!(u.after, "a + b > 7.62mm ? 1in : 2in");
    assert_eq!(u.was, Amount::length(25.4));
    assert_eq!(u.would_be, Ok(Amount::length(50.8)));
}

/// Changing to the unit the job has does nothing.
#[test]
fn to_the_same_unit_nothing() {
    let mut job = owners_job(Inch);
    let before = job.clone();
    let change = job.change_unit(Inch);
    assert!(change.made() && change.rewritten.is_empty() && change.unchecked.is_empty());
    assert_eq!(job, before);
}

/// The owner's job, read by a stock, a model, a setup and an operation, in
/// either unit: everything comes to what it did, and back again.
#[test]
fn the_owners_job_both_ways() {
    for (from, to) in [(Inch, Mm), (Mm, Inch)] {
        let mut job = owners_job(from);
        assert!(job.work_out_expressions().is_empty());
        let before = job.clone();
        let change = job.change_unit(to);
        assert!(change.made(), "{change:#?}");
        assert!(!change.rewritten.is_empty());
        assert_kept(&before, &job);
        assert!(job.change_unit(from).made());
        assert_kept(&before, &job);
    }
}

/// A job with no formulas and no variables is the same file but for its
/// unit, and back again the same file.
#[test]
fn a_job_without_formulas_is_the_same_file() {
    let mut job: Job =
        toml::from_str(include_str!("../../../../../../examples/rail-jig.camcraft")).unwrap();
    assert!(!job.has_expressions());
    let before = toml::to_string(&job).unwrap();
    let change = job.change_unit(Inch);
    assert!(change.made() && change.rewritten.is_empty());
    let after = toml::to_string(&job).unwrap();
    let added: Vec<&str> = after
        .lines()
        .filter(|l| !before.lines().any(|b| b == *l))
        .collect();
    assert_eq!(added, ["unit = \"inch\""]);
    assert_eq!(after.lines().count(), before.lines().count() + 1);
    assert!(job.change_unit(Mm).made());
    assert_eq!(toml::to_string(&job).unwrap(), before);
}

/// Jobs made at random: variables given as numbers or as formulas of those
/// before them, and formulas made at random from every part of the language
/// on an operation's lengths, feeds, speed and stepovers, a stock's size and
/// a model's turn, in either unit. Changed to the other unit, every setting
/// works out to what it did and every variable comes to what it did, or the
/// change is refused and the job left as it was; and changed back, the same.
#[test]
fn every_job_comes_to_what_it_did() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let numbers = ["38", "0.75", "1.5", "6", "0.25", "-2", "12.7"];
    let (mut made, mut refused, mut rewritten) = (0, 0, 0);
    for round in 0..400 {
        let unit = if round % 2 == 0 { Mm } else { Inch };
        let mut names: Vec<&str> = vec!["tolerance", "nonsense", "true", "Math.PI"];
        let mut vars: Vec<(String, String)> = Vec::new();
        for i in 0..4 {
            let name = ["v0", "v1", "v2", "v3"][i];
            let text = if random.next(2) == 0 {
                random.pick(&numbers).to_string()
            } else {
                random.expression_reading(2, &names)
            };
            vars.push((name.to_string(), text));
            names.push(name);
        }
        let vars: Vec<(&str, &str)> = vars.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        let mut readers = names.clone();
        readers.extend([
            "tool_diameter",
            "tool_cornerRadius",
            "tool_numberOfFlutes",
            "stepover",
        ]);
        let settings = [
            "passes.stepdown",
            "linking.safe_distance",
            "passes.feed",
            "passes.rpm",
        ];
        let mut formulas: Vec<(&str, String)> = Vec::new();
        for s in settings {
            if random.next(3) != 0 {
                formulas.push((s, random.expression_reading(3, &readers)));
            }
        }
        let formulas: Vec<(&str, &str)> = formulas.iter().map(|(s, t)| (*s, t.as_str())).collect();
        let mut job = job_with(unit, &vars, &[]);
        job.setups[0].operations[0].expressions.extend(
            formulas
                .iter()
                .map(|(s, t)| ((*s).to_string(), (*t).to_string())),
        );
        let mut bore = Operation::new("bore", StrategySpec::named("bore").unwrap());
        bore.tool = Some("t".into());
        bore.expressions
            .insert("stepovers".into(), random.expression_reading(2, &readers));
        job.setups[0].operations.push(bore);
        let mut layout = crate::job::Layout::new("l");
        layout.stocks.push(StockDef {
            name: "blank".into(),
            material: None,
            expressions: [("size.0".to_string(), random.expression_reading(3, &names))].into(),
            spec: StockSpec::FixedBox(FixedBox {
                size: [100.0, 100.0, 20.0],
                models: Vec::new(),
                place: [
                    Place::Center {},
                    Place::Center {},
                    Place::Max { offset: 0.0 },
                ],
            }),
        });
        job.models.push(ModelDef {
            name: "board".into(),
            path: String::new(),
            box_size: Some([10.0, 10.0, 10.0]),
            shape: None,
            body: None,
            units: None,
            expressions: Default::default(),
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        });
        layout.parts.push(crate::job::LayoutPart {
            expressions: [(
                "transform.rotation.2".to_string(),
                random.expression_reading(2, &names),
            )]
            .into(),
            ..crate::job::LayoutPart::of("board")
        });
        job.layouts.push(layout);
        let _ = job.work_out_expressions();
        let before = job.clone();
        let change = job.change_unit(if unit == Mm { Inch } else { Mm });
        if !change.made() {
            refused += 1;
            assert_eq!(job, before, "a refused change leaves the job as it was");
            continue;
        }
        made += 1;
        rewritten += change.rewritten.len();
        assert_kept(&before, &job);
        let back = job.change_unit(unit);
        if back.made() {
            assert_kept(&before, &job);
        } else {
            refused += 1;
        }
    }
    // What is refused is a sum falling the other side of a comparison by
    // rounding alone: rare.
    println!("{made} made, {refused} refused, {rewritten} formulas written again");
    assert!(made > 380 && refused < 8, "{made} made, {refused} refused");
    assert!(rewritten > 400, "{rewritten} rewritten");
}
