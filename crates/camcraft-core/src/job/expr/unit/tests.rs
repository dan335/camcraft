use super::*;
use crate::job::expr::ExprError;
use crate::job::expr::random::Random;

const INCH: f64 = 25.4;

/// The values the formulas read, as a job had them: a quarter-inch ball,
/// the tolerance, a count, and two variables, `stock_height` given as `38`
/// (bare) and `board` as `1.5in` (a length).
fn value(name: &str) -> Option<Value> {
    Some(match name {
        "tool_diameter" => Value::length(6.35),
        "tool_fluteLength" => Value::length(19.05),
        "tool_cornerRadius" => Value::length(3.175),
        "tolerance" => Value::length(0.01),
        "tool_type" => Value::Text("ball end mill".into()),
        "tool_numberOfFlutes" => Value::plain(2.0),
        "stock_height" => Value::plain(38.0),
        "board" => Value::length(38.1),
        _ => return None,
    })
}

/// `text` written again in a job whose unit was `unit` millimetres, taken
/// as `want`, the variables made lengths where `made`.
fn written(text: &str, unit: f64, want: Option<i32>, made: bool) -> Written {
    let spelled = if unit == 1.0 { "mm" } else { "in" };
    let variable = |n: &str| matches!(n, "stock_height" | "board").then_some(made);
    let with = Unwritten {
        value: &value,
        power: &|_| None,
        unit,
        spelled,
        variable: &variable,
    };
    write_unit(text, &with, want).unwrap()
}

/// Its text, in a job in millimetres, put into a length.
fn into_length(text: &str, made: bool) -> String {
    written(text, 1.0, Some(1), made).text
}

/// Its text, in a job in millimetres, put into an angle or a count.
fn into_count(text: &str) -> String {
    written(text, 1.0, None, false).text
}

/// The owner's example: a bare number taken from a variable read as a
/// length gets the unit; the variable is left read by name where it
/// becomes a length, and multiplied by the unit where it does not.
#[test]
fn a_bare_number_gets_the_unit() {
    assert_eq!(into_length("stock_height - 6", true), "stock_height - 6mm");
    assert_eq!(
        into_length("stock_height - 6", false),
        "stock_height * 1mm - 6mm"
    );
    let w = written("stock_height - 6", 1.0, Some(1), true);
    assert_eq!(
        w.readings,
        [Reading {
            name: "stock_height".into(),
            length: Some(1)
        }]
    );
    // Leaving inches, a bare number is inches.
    assert_eq!(written("0.25", INCH, Some(1), false).text, "0.25in");
    assert_eq!(written("-0.25", INCH, Some(1), false).text, "-0.25in");
}

/// What never takes a bare amount in the job's unit is left as it is,
/// character for character, its spaces and brackets with it.
#[test]
fn what_reads_no_unit_is_left_as_it_is() {
    for text in [
        "tool_diameter * 0.4",
        "( tool_diameter*0.4 )",
        "Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)",
        "tool_type == 'ball end mill' ? tool_diameter * 0.95 : 2mm",
        "board - 1in",
    ] {
        assert_eq!(into_length(text, true), text);
        assert_eq!(into_count(text), text);
    }
    // A bare number into a count, an angle: what it is.
    for text in [
        "stock_height - 6",
        "45",
        "stock_height / tool_numberOfFlutes",
        "tool_diameter / tool_cornerRadius",
    ] {
        assert_eq!(into_count(text), text);
    }
    // A yes or no is no number, and is not made one.
    assert_eq!(
        into_length("tool_diameter < 2", true),
        "tool_diameter < 2mm"
    );
}

/// Through a function and both branches of a choice: into every part that
/// is bare; a quotient of bare things is multiplied by the unit whole.
#[test]
fn pushed_through_functions_and_choices() {
    assert_eq!(
        into_length("Math.max(3; stock_height / 2)", true),
        "Math.max(3mm; stock_height / 2)"
    );
    assert_eq!(
        into_length("Math.max(3; stock_height / 2)", false),
        "Math.max(3mm; stock_height * 1mm / 2)"
    );
    let w = written("Math.max(3; stock_height / 2)", 1.0, Some(1), true);
    assert_eq!(w.readings[0].length, Some(1), "read as a length, divided");
    assert_eq!(
        into_length("stock_height > 20 ? 6 : 3", true),
        "stock_height > 20 ? 6mm : 3mm"
    );
    assert_eq!(
        into_length("tool_diameter > 2 ? tool_diameter : 2", true),
        "tool_diameter > 2mm ? tool_diameter : 2mm"
    );
    assert_eq!(into_length("Math.abs(-3)", true), "Math.abs(-3mm)");
    assert_eq!(
        into_length("Math.min(tool_diameter; 3)", true),
        "Math.min(tool_diameter; 3mm)"
    );
    // A product or a quotient: into what is divided, or the side that is
    // not numbers alone; the left where both are.
    assert_eq!(
        into_length("(stock_height - 1.2) / 2", true),
        "(stock_height - 1.2mm) / 2"
    );
    assert_eq!(
        into_length("stock_height * 0.5", true),
        "stock_height * 0.5"
    );
    assert_eq!(
        into_length("2 * (stock_height - 1)", false),
        "2 * (stock_height * 1mm - 1mm)"
    );
    assert_eq!(
        into_length("2 * stock_height", false),
        "2 * (stock_height * 1mm)"
    );
    assert_eq!(into_length("300 * 2", true), "300mm * 2");
    assert_eq!(
        into_length("10 / stock_height", false),
        "10mm / stock_height"
    );
    // A product of bare things that both read names, a value a setting
    // gives bare, a rounding: multiplied by the unit whole.
    assert_eq!(
        into_length("stock_height * tool_numberOfFlutes", true),
        "(stock_height * tool_numberOfFlutes) * 1mm"
    );
    assert_eq!(
        into_length("tool_numberOfFlutes * 2", true),
        "(tool_numberOfFlutes * 2) * 1mm"
    );
    assert_eq!(
        into_length("(tool_numberOfFlutes * 2)", true),
        "(tool_numberOfFlutes * 2) * 1mm"
    );
    assert_eq!(
        into_length("tool_numberOfFlutes", true),
        "tool_numberOfFlutes * 1mm"
    );
    assert_eq!(
        into_length("Math.round(2.6)", true),
        "Math.round(2.6) * 1mm"
    );
}

/// A bare number beside a length is in the job's unit wherever the
/// formula goes: compared, rounded to a step, brought to the larger.
#[test]
fn a_bare_number_beside_a_length() {
    assert_eq!(
        into_count("Math.roundto(tool_diameter / 3; 0.001)"),
        "Math.roundto(tool_diameter / 3; 0.001mm)"
    );
    assert_eq!(
        into_count("tolerance <= 0.02 ? 1 : 2"),
        "tolerance <= 0.02mm ? 1 : 2"
    );
    assert_eq!(
        into_count("Math.max(1; 2; tool_diameter; 3)"),
        "Math.max(1mm; 2mm; tool_diameter; 3mm)"
    );
    assert_eq!(
        into_count("tool_diameter * tool_diameter + 4"),
        "tool_diameter * tool_diameter + 4 * (1mm * 1mm)"
    );
}

/// A length rounded to a whole number of the job's unit is rounded to a
/// whole number of the unit it was, in brackets where what is around it
/// binds tighter.
#[test]
fn a_length_rounded_in_the_unit() {
    assert_eq!(
        into_count("Math.floor(tool_diameter)"),
        "Math.floor(tool_diameter / 1mm) * 1mm"
    );
    assert_eq!(
        into_count("10 / Math.ceil(tool_diameter + 1)"),
        "10 / (Math.ceil((tool_diameter + 1mm) / 1mm) * 1mm)"
    );
    assert_eq!(
        written("Math.floor(board)", INCH, None, false).text,
        "Math.floor(board / 1in) * 1in"
    );
}

/// What a formula comes to: `text` read with [`value`], `stock_height` a
/// length of 38 of the job's unit `was` where it was made one.
fn amount(text: &str, unit: f64, made: Option<f64>) -> Result<Amount, ExprError> {
    let read = |n: &str| match (n, made) {
        ("stock_height", Some(was)) => Some(Value::length(38.0 * was)),
        _ => value(n),
    };
    Expr::parse(text)?.amount(&read, unit)
}

/// What a formula that came to `old` in a job in `unit` must come to, taken
/// as `want`: a bare amount taken as a length is that length.
fn kept(old: Amount, want: Option<i32>, unit: f64) -> Amount {
    match want {
        Some(q) if old.power == 0 => Amount {
            value: old.value * unit.powi(q),
            power: q,
        },
        _ => old,
    }
}

fn agree(a: Amount, b: Amount) -> bool {
    a.power == b.power
        && (a.value == b.value
            || (a.value - b.value).abs() <= 1e-9 * a.value.abs().max(b.value.abs()).max(1.0))
}

/// Thousands of formulas made at random, from every part of the language,
/// in either unit, put into a length or taken as they are, the variable
/// made a length or not: each written again comes, in the other unit, to
/// what it came to, and written back again, to that again. Those that
/// could not be worked out before have nothing to keep.
#[test]
fn every_formula_comes_to_what_it_did() {
    let names = [
        "tool_diameter",
        "tool_cornerRadius",
        "tolerance",
        "tool_type",
        "tool_numberOfFlutes",
        "stock_height",
        "board",
        "nonsense",
        "true",
        "Math.PI",
    ];
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    let (mut kept_count, mut differ) = (0, Vec::new());
    for _ in 0..20_000 {
        let text = random.expression_reading(4, &names);
        for (from, to) in [(1.0, INCH), (INCH, 1.0)] {
            for want in [None, Some(1)] {
                let Ok(old) = amount(&text, from, None) else {
                    continue;
                };
                for made in [false, true] {
                    let w = written(&text, from, want, made);
                    let wanted = w.readings.iter().all(|r| r.length == Some(1));
                    if made && (w.readings.is_empty() || !wanted) {
                        // Not every reading wants it as a length: it is not
                        // made one.
                        continue;
                    }
                    let now = amount(&w.text, to, made.then_some(from));
                    let should = kept(old, want, from);
                    match now {
                        Ok(now) if agree(should, now) => kept_count += 1,
                        now => {
                            differ.push(format!("{text} -> {}: {should:?} against {now:?}", w.text))
                        }
                    }
                    // Back again: the variable stays as it was made.
                    let with_back = |n: &str| {
                        matches!(n, "stock_height" | "board").then_some(made || n == "board")
                    };
                    let back_value = |n: &str| match n {
                        "stock_height" if made => Some(Value::length(38.0 * from)),
                        _ => value(n),
                    };
                    let back = write_unit(
                        &w.text,
                        &Unwritten {
                            value: &back_value,
                            power: &|_| None,
                            unit: to,
                            spelled: if to == 1.0 { "mm" } else { "in" },
                            variable: &with_back,
                        },
                        want,
                    )
                    .unwrap();
                    let again = amount(&back.text, from, made.then_some(from));
                    match (amount(&w.text, to, made.then_some(from)), again) {
                        (Ok(now), Ok(again)) if agree(kept(now, want, to), again) => {}
                        (now, again) => differ.push(format!(
                            "{text} -> {} -> {}: {now:?} against {again:?}",
                            w.text, back.text
                        )),
                    }
                }
            }
        }
    }
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
    println!("{kept_count} kept");
    assert!(kept_count > 20_000, "{kept_count}");
}
