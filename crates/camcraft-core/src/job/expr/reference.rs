//! The evaluator as it was before a job had a unit of its own and a value
//! knew whether it was a length, kept word for word but for this head and
//! a number's flag for a unit written after it, which it passes over, and
//! a part's kind read beside where it is written: what
//! [`super::Expr::number`] is held to, so a job in millimetres works every
//! expression out to exactly what it did.

use super::{Binary, Expr, ExprError, Kind, Node, Unary};

/// What part of an expression came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A number: a length in millimetres, or the setting's own unit.
    Number(f64),
    /// Text, as a tool's type.
    Text(String),
    /// Whether a comparison holds.
    Bool(bool),
}

/// What `expr` came to, as `Expr::number` worked it out.
pub fn number(expr: &Expr, value: &dyn Fn(&str) -> Option<Value>) -> Result<f64, ExprError> {
    match eval(&expr.node, value)? {
        Value::Number(n) if n.is_finite() => Ok(n),
        Value::Number(_) => Err(ExprError {
            message: "it comes to no finite number".into(),
            at: 1,
        }),
        Value::Text(_) | Value::Bool(_) => Err(ExprError {
            message: "it comes to text or a yes or no, not a number".into(),
            at: 1,
        }),
    }
}

/// The error for `node`, where it starts if that is known.
fn fault(message: impl Into<String>, at: usize) -> ExprError {
    ExprError {
        message: message.into(),
        at,
    }
}

fn number_of(v: &Value, at: usize) -> Result<f64, ExprError> {
    match v {
        Value::Number(n) => Ok(*n),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::Text(t) => Err(fault(format!("'{t}' is text, not a number"), at)),
    }
}

fn truth(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => *n != 0.0,
        Value::Text(t) => !t.is_empty(),
    }
}

/// Where `node` starts, as far as it says.
fn start(node: &Node) -> usize {
    match &node.kind {
        Kind::Name(_, at) | Kind::Call(_, _, at) => *at,
        Kind::Unary(_, n) | Kind::Binary(_, n, _) | Kind::Choose(n, _, _) => start(n),
        Kind::Number(..) | Kind::Text(_) => 1,
    }
}

fn eval(node: &Node, value: &dyn Fn(&str) -> Option<Value>) -> Result<Value, ExprError> {
    let num = |n: &Node| eval(n, value).and_then(|v| number_of(&v, start(n)));
    Ok(match &node.kind {
        Kind::Number(n, _) => Value::Number(*n),
        Kind::Text(t) => Value::Text(t.clone()),
        Kind::Name(name, at) => match name.as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "Math.PI" | "PI" => Value::Number(std::f64::consts::PI),
            _ => value(name).ok_or_else(|| fault(format!("there is no value `{name}`"), *at))?,
        },
        Kind::Unary(Unary::Minus, n) => Value::Number(-num(n)?),
        Kind::Unary(Unary::Not, n) => Value::Bool(!truth(&eval(n, value)?)),
        Kind::Choose(test, then, otherwise) => {
            if truth(&eval(test, value)?) {
                eval(then, value)?
            } else {
                eval(otherwise, value)?
            }
        }
        Kind::Binary(op, a, b) => match op {
            Binary::And => Value::Bool(truth(&eval(a, value)?) && truth(&eval(b, value)?)),
            Binary::Or => Value::Bool(truth(&eval(a, value)?) || truth(&eval(b, value)?)),
            Binary::Eq | Binary::Ne => {
                // Exactly: numbers are equal only when they are the same.
                #[allow(clippy::float_cmp)]
                let same = match (eval(a, value)?, eval(b, value)?) {
                    (Value::Text(x), Value::Text(y)) => x == y,
                    (Value::Text(_), _) | (_, Value::Text(_)) => false,
                    (x, y) => number_of(&x, 1)? == number_of(&y, 1)?,
                };
                Value::Bool(same == (*op == Binary::Eq))
            }
            Binary::Div => {
                let (x, y) = (num(a)?, num(b)?);
                if y == 0.0 {
                    return Err(fault("division by zero", start(b)));
                }
                Value::Number(x / y)
            }
            Binary::Add => Value::Number(num(a)? + num(b)?),
            Binary::Sub => Value::Number(num(a)? - num(b)?),
            Binary::Mul => Value::Number(num(a)? * num(b)?),
            Binary::Pow => Value::Number(num(a)?.powf(num(b)?)),
            Binary::Lt => Value::Bool(num(a)? < num(b)?),
            Binary::Le => Value::Bool(num(a)? <= num(b)?),
            Binary::Gt => Value::Bool(num(a)? > num(b)?),
            Binary::Ge => Value::Bool(num(a)? >= num(b)?),
        },
        Kind::Call(name, args, at) => call(name, args, *at, value)?,
    })
}

fn call(
    name: &str,
    args: &[Node],
    at: usize,
    value: &dyn Fn(&str) -> Option<Value>,
) -> Result<Value, ExprError> {
    let nums = args
        .iter()
        .map(|a| eval(a, value).and_then(|v| number_of(&v, start(a))))
        .collect::<Result<Vec<f64>, ExprError>>()?;
    let short = name.strip_prefix("Math.").unwrap_or(name);
    let want = |n: usize| -> Result<(), ExprError> {
        if nums.len() == n {
            Ok(())
        } else {
            Err(fault(
                format!("{name} takes {n} value(s), not {}", nums.len()),
                at,
            ))
        }
    };
    let one = |f: fn(f64) -> f64| -> Result<f64, ExprError> {
        want(1)?;
        Ok(f(nums.first().copied().unwrap_or_default()))
    };
    let to_step = |f: fn(f64) -> f64| -> Result<f64, ExprError> {
        want(2)?;
        let (x, step) = (
            nums.first().copied().unwrap_or_default(),
            nums.get(1).copied().unwrap_or_default(),
        );
        if step <= 0.0 {
            return Err(fault(format!("{name}'s step must be more than zero"), at));
        }
        // By its reciprocal, a whole number for a decimal step: so 1.5875 is
        // 1587.5 thousandths, where dividing by 0.001 falls a hair short.
        let per = 1.0 / step;
        Ok(f(x * per) / per)
    };
    let n = match short {
        "min" | "minimum" | "max" | "maximum" => {
            if nums.is_empty() {
                return Err(fault(format!("{name} takes at least one value"), at));
            }
            let low = short.starts_with("min");
            nums.iter()
                .copied()
                .reduce(|a, b| if low { a.min(b) } else { a.max(b) })
                .unwrap_or_default()
        }
        "abs" => one(f64::abs)?,
        "sqrt" => {
            if nums.first().is_some_and(|x| *x < 0.0) {
                return Err(fault("the square root of a negative number", at));
            }
            one(f64::sqrt)?
        }
        "floor" => one(f64::floor)?,
        "ceil" => one(f64::ceil)?,
        "round" => one(f64::round)?,
        "floorto" => to_step(f64::floor)?,
        "ceilto" => to_step(f64::ceil)?,
        "roundto" => to_step(f64::round)?,
        "sin" => one(f64::sin)?,
        "cos" => one(f64::cos)?,
        "tan" => one(f64::tan)?,
        "asin" => one(f64::asin)?,
        "acos" => one(f64::acos)?,
        "atan" => one(f64::atan)?,
        "pow" => {
            want(2)?;
            nums.first()
                .copied()
                .unwrap_or_default()
                .powf(nums.get(1).copied().unwrap_or_default())
        }
        _ => return Err(fault(format!("there is no function `{name}`"), at)),
    };
    Ok(Value::Number(n))
}
