use super::*;

/// The values a test's expressions read: a quarter-inch ball, and a
/// tolerance.
fn values(name: &str) -> Option<Value> {
    Some(match name {
        "tool_diameter" => Value::length(6.35),
        "tool_fluteLength" => Value::length(19.05),
        "tool_cornerRadius" => Value::length(3.175),
        "tolerance" => Value::length(0.01),
        "tool_type" => Value::Text("ball end mill".into()),
        _ => return None,
    })
}

fn eval(text: &str) -> Result<f64, ExprError> {
    evaluate(text, &values)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// Expressions of the kind the default settings are written in, on the tool's
/// variables, are worked out.
#[test]
fn the_defaults_expressions_are_worked_out() {
    assert!(near(eval("tool_diameter * 0.4").unwrap(), 2.54));
    assert!(near(
        eval("Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)").unwrap(),
        14.2875
    ));
    assert!(near(eval("Math.min(tool_diameter; 12mm)").unwrap(), 6.35));
    assert!(near(eval("tolerance <= 0.02 ? 1mm : 3mm").unwrap(), 1.0));
    assert!(near(
        eval("tool_type == 'face mill' ? tool_diameter * 0.95 : tool_diameter * 0.4").unwrap(),
        2.54
    ));
    assert!(near(eval("(tool_diameter/2)^2").unwrap(), 3.175 * 3.175));
}

/// Numbers take a length unit, worked out in millimetres; and the usual
/// order holds: powers, then products, then sums, then comparisons.
#[test]
fn units_and_precedence() {
    assert!(near(eval("1in").unwrap(), 25.4));
    assert!(near(eval("0.5 in + 2mm").unwrap(), 14.7));
    assert!(near(eval("1cm").unwrap(), 10.0));
    assert!(near(eval("2 + 3 * 4").unwrap(), 14.0));
    assert!(near(eval("-2^2").unwrap(), -4.0));
    assert!(near(eval("2^3^2").unwrap(), 512.0), "right to left");
    assert!(near(eval("10 - 4 - 3").unwrap(), 3.0), "left to right");
    assert!(near(eval("1e-3 * 1000").unwrap(), 1.0));
    assert!(near(eval("Math.roundto(1.23456; 0.01)").unwrap(), 1.23));
    assert!(near(eval("Math.max(1, 5, 3)").unwrap(), 5.0), "commas too");
    assert!(near(eval("!(1 > 2) && 3 >= 3 ? 7 : 8").unwrap(), 7.0));
}

/// What cannot be worked out says why, and where.
#[test]
fn faults_say_what_and_where() {
    let e = eval("tool_diameter * spindle").unwrap_err();
    assert_eq!(e.at, 17);
    assert!(e.message.contains("spindle"), "{e}");
    assert!(eval("tool_diameter *").is_err());
    assert!(eval("(1 + 2").unwrap_err().message.contains(')'));
    assert!(eval("1 / 0").unwrap_err().message.contains("zero"));
    assert!(eval("Math.sqrt(-1)").is_err());
    assert!(
        eval("Math.nope(1)")
            .unwrap_err()
            .message
            .contains("Math.nope")
    );
    assert!(eval("tool_type").is_err(), "text is no number");
    assert!(eval("'open").is_err());
    assert!(eval("1 2").is_err());
    assert!(eval("").is_err());
}

/// What `text` comes to in a job whose unit is `unit` millimetres, reading
/// [`values`] and two variables a person gave as bare numbers,
/// `stock_height` 1.5 and `target_height` 0.75, and the length `board`,
/// given as `1.5in`.
fn amount(text: &str, unit: f64) -> Amount {
    let read = |name: &str| match name {
        "stock_height" => Some(Value::plain(1.5)),
        "target_height" => Some(Value::plain(0.75)),
        "board" => Some(Value::length(1.5 * 25.4)),
        "maximumStepdown" => Some(Value::length(12.7)),
        "tool_feedCutting" => Some(Value::length(1200.0)),
        _ => values(name),
    };
    Expr::parse(text).unwrap().amount(&read, unit).unwrap()
}

const INCH: f64 = 25.4;

/// The owner's own example, in a job in inches: bare numbers are inches
/// where they meet a length or go into one, a length written with its unit
/// is what it is, and two bare numbers over each other a count.
#[test]
fn bare_numbers_are_the_jobs_unit() {
    // (1.5 - 1.2) / 2 = 0.15, bare: 0.15 in, put into a length.
    let a = amount("(stock_height - 1.2) / 2", INCH);
    assert_eq!(a.power, 0);
    assert!(near(a.for_setting(true, INCH), 3.81), "{a:?}");
    // 1.5 in less 6 mm: a length, in millimetres.
    let a = amount("stock_height - 6mm", INCH);
    assert_eq!(a.power, 1);
    assert!(near(a.value, 1.5 * 25.4 - 6.0), "{a:?}");
    assert!(near(a.for_setting(true, INCH), 32.1));
    // Into a count, or an angle, a bare number is what it is.
    let a = amount("stock_height / target_height", INCH);
    assert_eq!((a.value, a.power), (2.0, 0));
    assert_eq!(a.for_setting(false, INCH), 2.0);
    assert_eq!(amount("45", INCH).for_setting(false, INCH), 45.0);
    // A feed bare is the job's unit a minute; a feed read is mm/min.
    assert!(near(amount("2 * 30", INCH).for_setting(true, INCH), 1524.0));
    assert!(near(
        amount("tool_feedCutting / 3", INCH).for_setting(true, INCH),
        400.0
    ));
    // A length a variable came to, written with its unit, minus a bare one.
    assert!(near(amount("board - 0.5", INCH).value, 25.4));
    // In millimetres the same text is millimetres.
    assert!(near(
        amount("(stock_height - 1.2) / 2", 1.0).for_setting(true, 1.0),
        0.15
    ));
}

/// A length times or over a bare number is a length; a length over a length
/// is bare; a length times a length an area, which over a length is a length
/// again; a bare number compared with a length, or a length's floor, in the
/// job's unit.
#[test]
fn what_a_value_is_follows_the_arithmetic() {
    let power = |text: &str| amount(text, INCH).power;
    assert_eq!(power("tool_diameter * 0.4"), 1);
    assert_eq!(power("0.4 * tool_diameter"), 1);
    assert_eq!(power("tool_diameter / 4"), 1);
    assert_eq!(power("tool_diameter / tool_cornerRadius"), 0);
    assert_eq!(power("tool_diameter * tool_diameter"), 2);
    assert_eq!(
        power(
            "Math.min(tool_diameter * tool_diameter * 0.25 / maximumStepdown; tool_diameter * 0.4)"
        ),
        1
    );
    assert_eq!(
        power("Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2))"),
        1
    );
    assert_eq!(power("100 / tool_diameter"), -1);
    assert_eq!(power("Math.sin(1)"), 0);
    assert_eq!(power("-tool_diameter"), 1);
    assert_eq!(power("Math.abs(-tool_diameter)"), 1);
    assert_eq!(power("true ? tool_diameter : 1"), 1);
    assert_eq!(power("stock_height * 1in"), 1);
    // A length to a power that is no whole one is bare.
    assert_eq!(power("tool_diameter ^ 0.5"), 0);
    assert_eq!(power("Math.pow(tool_diameter * tool_diameter; 0.5)"), 1);
    // A thousandth of an inch, a step, beside a length.
    let a = amount("Math.roundto(tool_diameter / 3; 0.001)", INCH);
    assert!(near(a.value, 83.0 * 0.0254), "{a:?}");
    assert!(near(amount("Math.min(tool_diameter; 1)", INCH).value, 6.35));
    assert!(near(amount("Math.max(tool_diameter; 1)", INCH).value, 25.4));
    // 1.5 in, floored in inches: one inch.
    assert!(near(amount("Math.floor(board)", INCH).value, 25.4));
    assert!(near(amount("Math.floor(board)", 1.0).value, 38.0));
    assert!(near(amount("Math.floor(stock_height)", INCH).value, 1.0));
    // 0.01 mm against 0.02 in.
    assert_eq!(amount("tolerance <= 0.02 ? 1 : 2", INCH).value, 1.0);
    assert_eq!(amount("tolerance <= 0.000001 ? 1 : 2", INCH).value, 2.0);
    assert_eq!(amount("tool_diameter == 0.25 ? 1 : 2", INCH).value, 1.0);
}

/// The names a formula reads, where each is, and nothing the language
/// gives itself or a function's name.
#[test]
fn the_names_read() {
    let e = Expr::parse("Math.min(x; y_2 * 2in) + PI + x ? 'x' : true").unwrap();
    assert_eq!(e.names(), [("x", 10), ("y_2", 13), ("x", 31)]);
    assert!(is_reserved("in") && is_reserved("Math") && is_reserved("true"));
    assert!(!is_reserved("x") && !is_reserved("inch"));
}

/// A name renamed where it is read, and nowhere else: not in text, not in a
/// longer name, not a function.
#[test]
fn a_name_renamed_where_it_is_read() {
    let r = |text: &str| rename(text, "h", "stock_height");
    assert_eq!(
        r("(h - 1.2) / 2 + hh * h").as_deref(),
        Some("(stock_height - 1.2) / 2 + hh * stock_height")
    );
    assert_eq!(
        r("'h' == 'h' ? h : 0").as_deref(),
        Some("'h' == 'h' ? stock_height : 0")
    );
    assert_eq!(
        r("Math.max(h;h)").as_deref(),
        Some("Math.max(stock_height;stock_height)")
    );
    assert_eq!(r("2 * x").as_deref(), Some("2 * x"));
    assert_eq!(r("h +"), None, "what cannot be read is not touched");
    // Back again, the same text.
    assert_eq!(
        rename("(stock_height - 1.2) / 2", "stock_height", "h").as_deref(),
        Some("(h - 1.2) / 2")
    );
}

/// The values [`reference`] reads: the same as [`values`], as it took them.
fn old_values(name: &str) -> Option<reference::Value> {
    Some(match values(name)? {
        Value::Number(a) => reference::Value::Number(a.value),
        Value::Text(t) => reference::Value::Text(t),
        Value::Bool(b) => reference::Value::Bool(b),
    })
}

/// `text` comes to exactly what the evaluator before a job had a unit made
/// of it, or fails the same way. Whether it came to a number.
fn same_as_before(text: &str) -> bool {
    let Ok(e) = Expr::parse(text) else {
        return false;
    };
    let now = e.amount(&values, 1.0).map(|a| a.value);
    let was = reference::number(&e, &old_values);
    match (&now, &was) {
        (Ok(a), Ok(b)) => assert_eq!(a.to_bits(), b.to_bits(), "{text}: {a} against {b}"),
        _ => assert_eq!(now, was, "{text}"),
    }
    now.is_ok()
}

/// In millimetres every formula comes to exactly what it did, bit for bit,
/// and fails where it did, saying the same: those of this file's tests,
/// those the defaults are written in, and some thousands made at random from
/// every part of the language, units, names, text, functions right and
/// wrong among them.
#[test]
fn in_millimetres_every_formula_is_what_it_was() {
    for text in [
        "tool_diameter * 0.4",
        "Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)",
        "Math.min(tool_diameter; 12mm)",
        "tolerance <= 0.02 ? 1mm : 3mm",
        "tool_type == 'face mill' ? tool_diameter * 0.95 : tool_diameter * 0.4",
        "(tool_diameter/2)^2",
        "0.5 in + 2mm",
        "Math.roundto(1.23456; 0.01)",
        "tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - \
         (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)",
        "Math.max((tool_diameter - 2 * tool_cornerRadius) * 0.7; tool_diameter * 0.05)",
        "Math.max(Math.min(tool_diameter * 0.1; 15mm); 2mm)",
        "tool_diameter / 2 + tolerance",
        "Math.floor(tool_diameter) + Math.ceilto(tool_diameter; 0.5) - Math.round(1.5in)",
    ] {
        assert!(same_as_before(text), "{text}");
    }
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let mut numbers = 0;
    for _ in 0..20_000 {
        let text = random.expression(4);
        numbers += usize::from(same_as_before(&text));
    }
    // Enough come to a number for the test to say something of them.
    assert!(numbers > 4000, "{numbers}");
}

/// A small generator of numbers, enough to write formulas at random the
/// same every run.
struct Random(u64);

impl Random {
    fn next(&mut self, below: usize) -> usize {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let n = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        usize::try_from(n >> 33).unwrap() % below
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.next(from.len())]
    }

    /// A formula, nested no deeper than `depth`.
    fn expression(&mut self, depth: u32) -> String {
        let leaf = depth == 0 || self.next(3) == 0;
        if leaf {
            return match self.next(4) {
                0 | 1 => {
                    let n =
                        self.pick(&["0", "1", "2", "0.5", "3.175", "1e-3", "25.4", "0.001", "7"]);
                    let unit = self.pick(&["", "", "", "mm", "in", " in", "cm", "ft"]);
                    format!("{n}{unit}")
                }
                2 => self
                    .pick(&[
                        "tool_diameter",
                        "tool_fluteLength",
                        "tool_cornerRadius",
                        "tolerance",
                        "tool_type",
                        "nonsense",
                        "true",
                        "false",
                        "Math.PI",
                    ])
                    .to_string(),
                _ => self.pick(&["'ball end mill'", "'x'", "''"]).to_string(),
            };
        }
        let d = depth - 1;
        match self.next(6) {
            0 => format!("{}{}", self.pick(&["-", "!", "+"]), self.expression(d)),
            1 | 2 => {
                let op = self.pick(&[
                    "+", "-", "*", "/", "^", "==", "!=", "<", "<=", ">", ">=", "&&", "||",
                ]);
                format!("{} {op} {}", self.expression(d), self.expression(d))
            }
            3 => format!(
                "{} ? {} : {}",
                self.expression(d),
                self.expression(d),
                self.expression(d)
            ),
            4 => {
                let f = self.pick(&[
                    "min", "max", "abs", "sqrt", "floor", "ceil", "round", "floorto", "ceilto",
                    "roundto", "sin", "cos", "tan", "asin", "acos", "atan", "pow", "nope",
                    "minimum",
                ]);
                let n = self.next(4);
                let sep = self.pick(&["; ", ", "]);
                let args: Vec<String> = (0..n).map(|_| self.expression(d)).collect();
                format!("Math.{f}({})", args.join(sep))
            }
            _ => format!("({})", self.expression(d)),
        }
    }
}
