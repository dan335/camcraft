//! A formula written again so that it comes to what it did once the job's
//! unit is another ([`write_unit`]): each bare amount it takes in the job's
//! unit is given that unit in writing, and a length it rounds to a whole
//! number of the job's unit is rounded to a whole number of that unit, so
//! nothing in it reads the job's unit any more. What
//! [`crate::job::Job::change_unit`] does to each formula of a job.
//!
//! Where a bare amount is taken in the job's unit (added to, taken from,
//! compared or rounded to a step with a length, or put whole into a setting
//! that is a length or a feed), the unit is pushed down into it:
//!
//! - a number written without a unit gets the unit: `6` becomes `6mm`;
//! - through `+`, `-`, a minus sign, `Math.min`, `Math.max`, `Math.abs` and
//!   both branches of `? :`, into every part that is bare;
//! - through a quotient into what is divided, never the divisor:
//!   `(stock_height - 1.2) / 2` becomes `(stock_height - 1.2mm) / 2`; through
//!   a product into the side that is not numbers alone where the other is
//!   (`stock_height * 0.5`, `2 * (depth - 1)`), the left where both are; each
//!   only where that side takes it without being multiplied by it whole;
//! - a variable's name is a reading of it wanted as a length
//!   ([`Reading`]): left as it is where the variable becomes a length,
//!   multiplied by the unit (`depth * 1mm`) where it does not;
//! - anything else bare (a product of two sides that read names, a power, a
//!   rounding, a function, a comparison, a value a setting gives) is
//!   multiplied by the unit: `(a * b) * 1mm`.
//!
//! What it cannot tell, as a part that reads a tool not yet chosen, it
//! leaves as it is but for numbers written bare in a place it is pushed
//! into. Nothing else in the text changes: a formula with nothing to write
//! comes back character for character.

use super::{Amount, Binary, Cx, Expr, Kind, Node, Unary, Value, is_word, raised};

/// What a formula is written again with: the job as it was.
pub struct Unwritten<'a> {
    /// Each name's value, as the job was: `None` where it has none now, as
    /// a tool not chosen or a variable that cannot be worked out.
    pub value: &'a dyn Fn(&str) -> Option<Value>,
    /// The power of length a name is that has no value now, where that is
    /// known all the same (a tool's diameter is a length): `None` where not.
    pub power: &'a dyn Fn(&str) -> Option<i32>,
    /// Millimetres in the job's unit, as it was.
    pub unit: f64,
    /// That unit as a formula writes it: `mm` or `in`.
    pub spelled: &'a str,
    /// For a variable's name, whether the variable is now a length, so a
    /// reading of it wanted as a length is left as it is: `None` for a name
    /// that is no variable's.
    pub variable: &'a dyn Fn(&str) -> Option<bool>,
}

/// A variable read in a formula, and the power of length it was wanted
/// as there, if it was bare and wanted as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// The variable's name.
    pub name: String,
    /// The power of length the reading wants it as: `None` where it reads
    /// it as it is.
    pub length: Option<i32>,
}

/// A formula written again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// Its text: the same, character for character, where nothing in it
    /// reads the job's unit.
    pub text: String,
    /// Each variable it reads, in the order written.
    pub readings: Vec<Reading>,
}

/// `text` written so that it comes to what it came to in the job's unit as
/// `with` gives it, whatever the job's unit is after, `want` the power of
/// length it is taken as where it comes to a bare number (1 for a formula
/// put into a length or a feed, or a variable every reading of which wants
/// it as a length; `None` where it is taken as it is). `None` where `text`
/// cannot be read.
pub fn write_unit(text: &str, with: &Unwritten<'_>, want: Option<i32>) -> Option<Written> {
    let expr = Expr::parse(text).ok()?;
    let mut w = Writer {
        chars: text.chars().collect(),
        with,
        readings: Vec::new(),
    };
    let root = &expr.node;
    // A formula that comes to a yes or no comes to no number, and is not
    // made one.
    let cx = Cx {
        value: with.value,
        unit: with.unit,
    };
    let want = want.filter(|_| !matches!(cx.eval(root), Ok(Value::Bool(_))));
    let piece = w.write(root, want, true);
    let text = format!(
        "{}{}{}",
        w.slice(0, root.span.outer_from),
        piece.text,
        w.slice(root.span.outer_to, w.chars.len())
    );
    Some(Written {
        text,
        readings: w.readings,
    })
}

/// A part's text written again, and whether it stands alone, so a `* 1mm`
/// after it multiplies all of it: a number, a name, a function, text, or
/// anything in brackets.
struct Piece {
    text: String,
    whole: bool,
}

struct Writer<'a> {
    chars: Vec<char>,
    with: &'a Unwritten<'a>,
    readings: Vec<Reading>,
}

impl Writer<'_> {
    fn slice(&self, from: usize, to: usize) -> String {
        self.chars
            .get(from..to)
            .unwrap_or_default()
            .iter()
            .collect()
    }

    /// The power of length `node` comes to, as the job was: worked out where
    /// it can be, and where it cannot, from what its parts are.
    fn power(&self, node: &Node) -> Option<i32> {
        let cx = Cx {
            value: self.with.value,
            unit: self.with.unit,
        };
        match cx.eval(node) {
            Ok(Value::Number(a)) => Some(a.power),
            Ok(Value::Bool(_)) => Some(0),
            Ok(Value::Text(_)) => None,
            Err(_) => self.power_of_parts(node, &cx),
        }
    }

    /// The power of length `node` would come to, from its parts', where it
    /// cannot be worked out: `None` where that cannot be told.
    fn power_of_parts(&self, node: &Node, cx: &Cx<'_>) -> Option<i32> {
        let p = |n: &Node| self.power(n);
        match &node.kind {
            Kind::Number(_, unit) => Some(i32::from(*unit)),
            Kind::Text(_) => None,
            Kind::Name(name, _) if is_word(name) => Some(0),
            Kind::Name(name, _) => match (self.with.value)(name) {
                Some(Value::Number(a)) => Some(a.power),
                Some(Value::Bool(_)) => Some(0),
                Some(Value::Text(_)) => None,
                None => (self.with.power)(name),
            },
            Kind::Unary(Unary::Minus, n) => p(n),
            Kind::Unary(Unary::Not, _) => Some(0),
            Kind::Binary(op, a, b) => match op {
                Binary::Add | Binary::Sub => alike(p(a), p(b)),
                Binary::Mul => Some(p(a)? + p(b)?),
                Binary::Div => Some(p(a)? - p(b)?),
                Binary::Pow => raised_power(p(a), b, cx),
                _ => Some(0),
            },
            Kind::Choose(test, then, otherwise) => match cx.eval(test) {
                Ok(v) if super::truth(&v) => p(then),
                Ok(_) => p(otherwise),
                Err(_) => Some(p(then)?).filter(|t| p(otherwise) == Some(*t)),
            },
            Kind::Call(name, args, _) => {
                let first = args.first().and_then(p);
                match short(name) {
                    "min" | "minimum" | "max" | "maximum" => {
                        args.iter().map(p).reduce(alike).flatten()
                    }
                    "abs" | "floor" | "ceil" | "round" if args.len() == 1 => first,
                    "floorto" | "ceilto" | "roundto" if args.len() == 2 => {
                        alike(first, args.get(1).and_then(p))
                    }
                    "sqrt" if args.len() == 1 => first.map(|f| if f % 2 == 0 { f / 2 } else { 0 }),
                    "sin" | "cos" | "tan" | "asin" | "acos" | "atan" => Some(0),
                    "pow" if args.len() == 2 => raised_power(first, args.get(1)?, cx),
                    _ => None,
                }
            }
        }
    }

    /// What each of `a` and `b`, brought to one kind, is taken as: a bare
    /// one beside a length is in the job's unit, to the length's power.
    fn beside(&self, a: &Node, b: &Node) -> (Option<i32>, Option<i32>) {
        match (self.power(a), self.power(b)) {
            (Some(0), Some(q)) if q != 0 => (Some(q), None),
            (Some(p), Some(0)) if p != 0 => (None, Some(p)),
            _ => (None, None),
        }
    }

    /// What each of `args` of `Math.min` or `Math.max` is taken as: each
    /// bare one in the job's unit to the power of the first that is not
    /// bare, as they are brought together one by one.
    fn among(&self, args: &[Node]) -> Vec<Option<i32>> {
        let powers: Vec<Option<i32>> = args.iter().map(|a| self.power(a)).collect();
        let first = powers
            .iter()
            .find(|p| **p != Some(0))
            .copied()
            .flatten()
            .filter(|p| *p != 0);
        powers
            .iter()
            .map(|p| first.filter(|_| *p == Some(0)))
            .collect()
    }

    /// Which side of a product or a quotient `a` `op` `b`, bare, taken as
    /// the power of length `q`, takes the unit without being multiplied by
    /// it whole: of a quotient, what is divided, never the divisor; of a
    /// product, the side that is not numbers alone where the other is, the
    /// left where both are. `None` where neither does, or both sides read
    /// names, so the product is multiplied by the unit whole.
    fn side(&self, op: Binary, a: &Node, b: &Node, q: i32) -> Option<usize> {
        let takes = |n: &Node| self.takes(n, q);
        match op {
            Binary::Div => takes(a).then_some(0),
            _ => match (numbers_alone(a), numbers_alone(b)) {
                (true, true) if takes(a) => Some(0),
                (true, _) => takes(b).then_some(1),
                (false, true) => takes(a).then_some(0),
                (false, false) => None,
            },
        }
    }

    /// Whether `node`, bare, takes the unit to the power `q` pushed into it
    /// without being multiplied by it whole: a number written bare (to the
    /// power 1), a variable's name, a sum or a choice or `Math.min`,
    /// `Math.max`, `Math.abs` of which a part does, a product or quotient
    /// a side of which does.
    fn takes(&self, node: &Node, q: i32) -> bool {
        if self.power(node) != Some(0) {
            return false;
        }
        match &node.kind {
            Kind::Number(_, false) => q == 1,
            Kind::Name(name, _) => !is_word(name) && (self.with.variable)(name).is_some(),
            Kind::Unary(Unary::Minus, n) => self.takes(n, q),
            Kind::Binary(Binary::Add | Binary::Sub, a, b) => self.takes(a, q) || self.takes(b, q),
            Kind::Binary(op @ (Binary::Mul | Binary::Div), a, b) => {
                self.side(*op, a, b, q).is_some()
            }
            Kind::Choose(_, then, otherwise) => self.takes(then, q) || self.takes(otherwise, q),
            Kind::Call(name, args, _) => {
                matches!(short(name), "min" | "minimum" | "max" | "maximum" | "abs")
                    && args.iter().any(|a| self.takes(a, q))
            }
            _ => false,
        }
    }

    /// `node` written again, taken where it is bare as the power of length
    /// `want` is, and `loose` where a `* 1mm` written after it multiplies
    /// it alone, as at the top, in a sum or a function's brackets.
    fn write(&mut self, node: &Node, want: Option<i32>, loose: bool) -> Piece {
        let power = self.power(node);
        // Pushed down where it may be bare; a length is what it is.
        let push = want.filter(|_| power.is_none_or(|p| p == 0));
        // Made a length, where it is surely bare.
        let make = push.filter(|_| power == Some(0));
        match &node.kind {
            Kind::Number(_, false) => match push {
                Some(1) => self.unit_written(node),
                Some(q) => self.times_unit(self.copy(node), q, loose),
                None => self.copy(node),
            },
            Kind::Number(_, true) | Kind::Text(_) => self.copy(node),
            Kind::Name(name, _) => {
                let variable = if is_word(name) {
                    None
                } else {
                    (self.with.variable)(name)
                };
                if let Some(made) = variable {
                    self.readings.push(Reading {
                        name: name.clone(),
                        length: make,
                    });
                    if made {
                        return self.copy(node);
                    }
                }
                self.made(self.copy(node), make, loose)
            }
            Kind::Unary(Unary::Minus, n) => self.rebuilt(node, &[(n, push, loose)]),
            Kind::Unary(Unary::Not, n) => {
                let piece = self.rebuilt(node, &[(n, None, false)]);
                self.made(piece, make, loose)
            }
            Kind::Binary(op, a, b) => {
                let (wants, looser) = match op {
                    Binary::Add | Binary::Sub => {
                        let wants = if push.is_some() {
                            (push, push)
                        } else {
                            self.beside(a, b)
                        };
                        return self.rebuilt(node, &[(a, wants.0, true), (b, wants.1, true)]);
                    }
                    Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge | Binary::Eq | Binary::Ne => {
                        (self.beside(a, b), (true, true))
                    }
                    Binary::And | Binary::Or => ((None, None), (true, true)),
                    Binary::Mul | Binary::Div => {
                        // Into the side that takes it, where one does.
                        let side = make.and_then(|q| Some((q, self.side(*op, a, b, q)?)));
                        if let Some((q, side)) = side {
                            let wants = if side == 0 {
                                (Some(q), None)
                            } else {
                                (None, Some(q))
                            };
                            return self.rebuilt(node, &[(a, wants.0, true), (b, wants.1, false)]);
                        }
                        ((None, None), (true, false))
                    }
                    Binary::Pow => ((None, None), (false, false)),
                };
                let piece = self.rebuilt(node, &[(a, wants.0, looser.0), (b, wants.1, looser.1)]);
                self.made(piece, make, loose)
            }
            // Into each branch, whichever is taken now: each is taken as the
            // whole is where it is.
            Kind::Choose(test, then, otherwise) => self.rebuilt(
                node,
                &[
                    (test, None, true),
                    (then, want, true),
                    (otherwise, want, true),
                ],
            ),
            Kind::Call(name, args, _) => self.call(node, name, args, push, make, loose),
        }
    }

    /// A function `name` of `args`, written again as [`Self::write`] does.
    fn call(
        &mut self,
        node: &Node,
        name: &str,
        args: &[Node],
        push: Option<i32>,
        make: Option<i32>,
        loose: bool,
    ) -> Piece {
        let each = |wants: Vec<Option<i32>>| -> Vec<(&Node, Option<i32>, bool)> {
            args.iter().zip(wants).map(|(a, w)| (a, w, true)).collect()
        };
        match short(name) {
            "min" | "minimum" | "max" | "maximum" => {
                let wants = if push.is_some() {
                    vec![push; args.len()]
                } else {
                    self.among(args)
                };
                self.rebuilt(node, &each(wants))
            }
            "abs" => self.rebuilt(node, &each(vec![push; args.len()])),
            "floorto" | "ceilto" | "roundto" if let [x, step] = args => {
                let (x, step) = self.beside(x, step);
                let piece = self.rebuilt(node, &each(vec![x, step]));
                self.made(piece, make, loose)
            }
            "floor" | "ceil" | "round" if let [arg] = args => {
                match self.power(arg).filter(|p| *p != 0) {
                    // A length rounded to a whole number of the job's unit:
                    // to a whole number of the unit it was, written so.
                    Some(k) => {
                        let inner = self.write(arg, None, true);
                        let over =
                            format!("{}{}", bracketed(inner), per_unit(self.with.spelled, -k));
                        let text = format!(
                            "{}{over}{}",
                            self.slice(node.span.outer_from, arg.span.outer_from),
                            self.slice(arg.span.outer_to, node.span.outer_to)
                        );
                        self.times_unit(Piece { text, whole: true }, k, loose)
                    }
                    None => {
                        let piece = self.rebuilt(node, &each(vec![None]));
                        self.made(piece, make, loose)
                    }
                }
            }
            _ => {
                let piece = self.rebuilt(node, &each(vec![None; args.len()]));
                self.made(piece, make, loose)
            }
        }
    }

    /// `node` as it is written, its brackets with it.
    fn copy(&self, node: &Node) -> Piece {
        Piece {
            text: self.slice(node.span.outer_from, node.span.outer_to),
            whole: whole(node),
        }
    }

    /// `node`, a number written bare, with the unit written after it.
    fn unit_written(&self, node: &Node) -> Piece {
        let s = node.span;
        Piece {
            text: format!(
                "{}{}{}",
                self.slice(s.outer_from, s.to),
                self.with.spelled,
                self.slice(s.to, s.outer_to)
            ),
            whole: true,
        }
    }

    /// `node` with each of `parts`, in the order written, written again as
    /// it wants, and the text between them as it is.
    fn rebuilt(&mut self, node: &Node, parts: &[(&Node, Option<i32>, bool)]) -> Piece {
        let mut text = String::new();
        let mut at = node.span.outer_from;
        for (part, want, loose) in parts {
            text.push_str(&self.slice(at, part.span.outer_from));
            text.push_str(&self.write(part, *want, *loose).text);
            at = part.span.outer_to;
        }
        text.push_str(&self.slice(at, node.span.outer_to));
        Piece {
            text,
            whole: whole(node),
        }
    }

    /// `piece` made a length to the power `make`, where it is to be one.
    fn made(&self, piece: Piece, make: Option<i32>, loose: bool) -> Piece {
        match make {
            Some(q) => self.times_unit(piece, q, loose),
            None => piece,
        }
    }

    /// `piece` times the unit to the power `q`, in brackets where it is
    /// not `loose`.
    fn times_unit(&self, piece: Piece, q: i32, loose: bool) -> Piece {
        let text = format!("{}{}", bracketed(piece), per_unit(self.with.spelled, q));
        if loose {
            Piece { text, whole: false }
        } else {
            Piece {
                text: format!("({text})"),
                whole: true,
            }
        }
    }
}

/// Whether `node`, as written, stands alone: a number, a name, a function,
/// text, or anything in brackets.
fn whole(node: &Node) -> bool {
    node.span.outer_from != node.span.from
        || matches!(
            node.kind,
            Kind::Number(..) | Kind::Name(..) | Kind::Text(_) | Kind::Call(..)
        )
}

/// Whether `node` is numbers alone: it reads no name but the language's own
/// words.
fn numbers_alone(node: &Node) -> bool {
    match &node.kind {
        Kind::Number(..) | Kind::Text(_) => true,
        Kind::Name(name, _) => is_word(name),
        Kind::Unary(_, n) => numbers_alone(n),
        Kind::Binary(_, a, b) => numbers_alone(a) && numbers_alone(b),
        Kind::Choose(a, b, c) => numbers_alone(a) && numbers_alone(b) && numbers_alone(c),
        Kind::Call(_, args, _) => args.iter().all(numbers_alone),
    }
}

/// `piece`'s text, in brackets where it does not stand alone.
fn bracketed(piece: Piece) -> String {
    if piece.whole {
        piece.text
    } else {
        format!("({})", piece.text)
    }
}

/// ` * 1mm` for the power 1, ` * (1mm * 1mm)` for 2, ` / 1mm` for -1: what
/// multiplies a number by `unit` to the power `q`.
fn per_unit(unit: &str, q: i32) -> String {
    let one = format!("1{unit}");
    let n = usize::try_from(q.unsigned_abs()).unwrap_or(1);
    let term = if n == 1 {
        one
    } else {
        format!("({})", vec![one; n].join(" * "))
    };
    if q < 0 {
        format!(" / {term}")
    } else {
        format!(" * {term}")
    }
}

/// A function's name without `Math.`.
fn short(name: &str) -> &str {
    name.strip_prefix("Math.").unwrap_or(name)
}

/// The power of length two values added come to, as [`Cx::common`] keeps
/// it: `None` where that cannot be told.
fn alike(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    match (a, b) {
        (Some(p), Some(q)) if p == q => Some(p),
        (Some(0), Some(q)) => Some(q),
        (Some(p), _) if p != 0 => Some(p),
        _ => None,
    }
}

/// The power of length `base`'s power raised to `exponent` comes to.
fn raised_power(base: Option<i32>, exponent: &Node, cx: &Cx<'_>) -> Option<i32> {
    match base? {
        0 => Some(0),
        p => match cx.eval(exponent) {
            Ok(Value::Number(e)) => Some(
                raised(
                    Amount {
                        value: 1.0,
                        power: p,
                    },
                    e,
                )
                .power,
            ),
            _ => None,
        },
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
