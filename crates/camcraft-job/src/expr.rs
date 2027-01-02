//! Expressions a setting is worked out from: `tool_diameter * 0.4`,
//! `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)`,
//! `tool_type == 'ball end mill' ? tolerance * 4 : 1mm`.
//!
//! - Numbers, with a length unit after one if wanted (`2mm`, `0.1in`, `1cm`,
//!   `1m`, `1ft`). What a value is follows it through the arithmetic
//!   ([`Amount`]): a number with a unit written, or a length a name reads, is
//!   a length, worked out in millimetres; a number without one is bare. A
//!   bare number added to, taken from or compared with a length is taken in
//!   the job's unit ([`Expr::amount`]), and one put into a setting that is a
//!   length or a feed is in the job's unit too ([`Amount::for_setting`]). In
//!   a job in millimetres, so a number without a unit is millimetres, or
//!   whatever the setting itself is in (degrees, mm/min).
//! - Text in single or double quotes, compared with `==` and `!=`.
//! - `+ - * /`, `^` for a power, `( )`; `== != < <= > >=`; `&& || !`; and
//!   `condition ? then : else`.
//! - Functions, their arguments split by `;` (or `,`): `Math.min`,
//!   `Math.max` (also spelled `Math.minimum`, `Math.maximum`), `Math.abs`,
//!   `Math.sqrt`, `Math.floor`, `Math.ceil`, `Math.round`, `Math.floorto`,
//!   `Math.ceilto`, `Math.roundto` (to a step), `Math.sin`, `Math.cos`,
//!   `Math.tan`, `Math.asin`, `Math.acos`, `Math.atan` (in radians),
//!   `Math.pow`; and `Math.PI`, `true`, `false`.
//! - Any other name is a value the caller gives ([`Expr::number`]), as
//!   `tool_diameter` or `stepover`.
//!
//! [`unit::write_unit`] writes a formula again so that it comes to what it
//! did in another job's unit; [`rename`] renames a name it reads.

use std::fmt;

/// What part of an expression comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A number, and how much of a length it is.
    Number(Amount),
    /// Text, as a tool's type.
    Text(String),
    /// Whether a comparison holds.
    Bool(bool),
}

impl Value {
    /// A bare number: a count, an angle, a ratio.
    pub const fn plain(value: f64) -> Self {
        Self::Number(Amount::plain(value))
    }

    /// A length in millimetres, or a feed in mm/min.
    pub const fn length(mm: f64) -> Self {
        Self::Number(Amount::length(mm))
    }
}

/// A number and the power of length it is: 0 for a bare number (a count, an
/// angle, a ratio, or a length in the job's unit where it meets one), 1 for
/// a length in millimetres (or a feed in mm/min, the minutes being the same in
/// every unit), 2 for an area in square millimetres, -1 for one per
/// millimetre. A length times a length is an area and an area over a length
/// a length again, so `tool_diameter * tool_diameter / maximumStepdown` is a
/// length, as it reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Amount {
    /// The number: in millimetres to its power, or bare.
    pub value: f64,
    /// The power of length it is.
    pub power: i32,
}

impl Amount {
    /// A bare number.
    pub const fn plain(value: f64) -> Self {
        Self { value, power: 0 }
    }

    /// A length in millimetres.
    pub const fn length(mm: f64) -> Self {
        Self {
            value: mm,
            power: 1,
        }
    }

    /// What it puts into a setting, `measured` where the setting is a length
    /// or a feed, `unit` millimetres in the job's unit: a bare number in a
    /// length or a feed is in the job's unit (a feed, the job's unit a
    /// minute), and a length is what it is; in any other setting (degrees, a
    /// count) a bare number is what it is. Anything else measures something
    /// the setting does not, and is refused with what to write instead: an
    /// area or one over a length in a length, as `3/4in` is, which divides by
    /// four inches; and a length or a power of one in a count or an angle
    /// (decision 0143).
    pub fn for_setting(self, measured: bool, unit: f64) -> Result<f64, &'static str> {
        match (measured, self.power) {
            (true, 0) => Ok(self.value * unit),
            (true, 1) | (false, 0) => Ok(self.value),
            (true, ..0) => Err(
                "it divides by a length, so it is not a length itself: for three quarters of an \
                 inch, write 3/4 * 1in",
            ),
            (true, _) => Err(
                "it multiplies lengths together, so it is not a length itself: give only one of \
                 them a unit, or divide by a length",
            ),
            (false, 1) => Err(
                "it is a length, and this setting is a plain number: divide it by a length, as in \
                 tool_diameter / 1mm",
            ),
            (false, ..0) => Err(
                "it divides by a length, and this setting is a plain number: give the number \
                 divided a unit too, as in 10mm / tool_diameter",
            ),
            (false, _) => Err(
                "it multiplies lengths together, and this setting is a plain number: divide it by \
                 as many lengths",
            ),
        }
    }
}

/// Why an expression cannot be worked out, and where in it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message} (at character {at})")]
pub struct ExprError {
    /// What is wrong.
    pub message: String,
    /// Where, counting characters from one.
    pub at: usize,
}

/// An expression, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    node: Node,
    /// Whether a number in it is followed by a length unit.
    lengths: bool,
}

/// A part of an expression, and where it is written.
#[derive(Debug, Clone, PartialEq)]
struct Node {
    kind: Kind,
    span: Span,
}

/// Where a part of an expression is in its text, counting characters from
/// zero, each end past the last: its own text, and its text with the
/// brackets written round it, the same where there are none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    from: usize,
    to: usize,
    outer_from: usize,
    outer_to: usize,
}

impl Node {
    /// `kind`, written from `from` to `to`, with no brackets round it.
    fn new(kind: Kind, from: usize, to: usize) -> Self {
        Self {
            kind,
            span: Span {
                from,
                to,
                outer_from: from,
                outer_to: to,
            },
        }
    }
}

/// What a part of an expression is.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    /// A number, and whether a length unit was written after it, which it
    /// is then in millimetres.
    Number(f64, bool),
    Text(String),
    Name(String, usize),
    Unary(Unary, Box<Node>),
    Binary(Binary, Box<Node>, Box<Node>),
    Choose(Box<Node>, Box<Node>, Box<Node>),
    Call(String, Vec<Node>, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unary {
    Minus,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

/// Millimetres in each length unit a number may be followed by.
const UNITS: [(&str, f64); 5] = [
    ("mm", 1.0),
    ("cm", 10.0),
    ("m", 1000.0),
    ("in", camcraft_geom::MM_PER_INCH),
    ("ft", 12.0 * camcraft_geom::MM_PER_INCH),
];

impl Expr {
    /// Read `text`.
    pub fn parse(text: &str) -> Result<Self, ExprError> {
        let mut p = Parser {
            chars: text.chars().collect(),
            at: 0,
            lengths: false,
        };
        let node = p.choose()?;
        p.space();
        if p.at < p.chars.len() {
            return Err(p.error("expected an operator or the end"));
        }
        Ok(Self {
            node,
            lengths: p.lengths,
        })
    }

    /// Whether a number in it is followed by a length unit, as `2in` is: what
    /// it comes to is then millimetres, whatever is asking.
    pub fn has_lengths(&self) -> bool {
        self.lengths
    }

    /// Whether a number in it has no unit after it, so is read in the job's
    /// unit where it meets a length or goes into one.
    pub fn has_bare_numbers(&self) -> bool {
        fn bare(node: &Node) -> bool {
            match &node.kind {
                Kind::Number(_, unit) => !unit,
                Kind::Text(_) | Kind::Name(..) => false,
                Kind::Unary(_, n) => bare(n),
                Kind::Binary(_, a, b) => bare(a) || bare(b),
                Kind::Choose(a, b, c) => bare(a) || bare(b) || bare(c),
                Kind::Call(_, args, _) => args.iter().any(bare),
            }
        }
        bare(&self.node)
    }

    /// What it comes to, as a finite number, with each name's value from
    /// `value`: `None` for a name it does not know. A bare number is taken as
    /// millimetres where it meets a length, as in a job in millimetres.
    pub fn number(&self, value: &dyn Fn(&str) -> Option<Value>) -> Result<f64, ExprError> {
        self.amount(value, 1.0).map(|a| a.value)
    }

    /// What it comes to, as a finite number and the power of length it is,
    /// with each name's value from `value` (`None` for a name it does not
    /// know), and `unit` the millimetres in the job's unit: a bare number
    /// added to, taken from or compared with a length, or rounded with one
    /// to a step, is taken in that unit, and a length rounded to a whole
    /// number is rounded in it. In millimetres, `unit` 1, every number is
    /// what it was before any of this was known: what the job's unit changes
    /// is multiplied by one.
    pub fn amount(
        &self,
        value: &dyn Fn(&str) -> Option<Value>,
        unit: f64,
    ) -> Result<Amount, ExprError> {
        let cx = Cx { value, unit };
        match cx.eval(&self.node)? {
            Value::Number(n) if n.value.is_finite() => Ok(n),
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

    /// Each name it reads, where it is (counting characters from one), in
    /// the order written: not the words of the language (`true`, `false`,
    /// `Math.PI`), nor a function's name.
    pub fn names(&self) -> Vec<(&str, usize)> {
        let mut out = Vec::new();
        names_in(&self.node, &mut out);
        out
    }
}

/// Every name `node` reads, into `out`.
fn names_in<'n>(node: &'n Node, out: &mut Vec<(&'n str, usize)>) {
    match &node.kind {
        Kind::Name(name, at) => {
            if !is_word(name) {
                out.push((name, *at));
            }
        }
        Kind::Number(..) | Kind::Text(_) => {}
        Kind::Unary(_, n) => names_in(n, out),
        Kind::Binary(_, a, b) => {
            names_in(a, out);
            names_in(b, out);
        }
        Kind::Choose(a, b, c) => {
            names_in(a, out);
            names_in(b, out);
            names_in(c, out);
        }
        Kind::Call(_, args, _) => args.iter().for_each(|a| names_in(a, out)),
    }
}

/// The names the language itself gives a value.
const WORDS: [&str; 4] = ["true", "false", "Math.PI", "PI"];

/// Whether `name` is one the language gives a value itself.
fn is_word(name: &str) -> bool {
    WORDS.contains(&name)
}

/// Whether `name` is a word of the language or a unit, which no name a
/// person gives may be: `true`, `false`, `PI`, `Math` (whose functions are
/// `Math.` something), `mm`, `cm`, `m`, `in`, `ft`.
pub fn is_reserved(name: &str) -> bool {
    is_word(name) || name == "Math" || UNITS.iter().any(|(unit, _)| *unit == name)
}

/// Read `text` and work it out, as [`Expr::parse`] and [`Expr::number`].
pub fn evaluate(text: &str, value: &dyn Fn(&str) -> Option<Value>) -> Result<f64, ExprError> {
    Expr::parse(text)?.number(value)
}

/// `text` with every place it reads the name `from` reading `to` instead,
/// and nothing else in it changed: not text in quotes, not a function, not a
/// longer name `from` begins. `None` where `text` cannot be read, so where
/// it reads `from` cannot be told.
pub fn rename(text: &str, from: &str, to: &str) -> Option<String> {
    let expr = Expr::parse(text).ok()?;
    let mut chars: Vec<char> = text.chars().collect();
    let len = from.chars().count();
    let mut places: Vec<usize> = expr
        .names()
        .into_iter()
        .filter(|(name, _)| *name == from)
        .map(|(_, at)| at - 1)
        .collect();
    // From the last, so each place before it is where it was.
    places.sort_unstable();
    for start in places.into_iter().rev() {
        chars.splice(start..start + len, to.chars());
    }
    Some(chars.into_iter().collect())
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    /// Whether a number read so far was followed by a length unit.
    lengths: bool,
}

impl Parser {
    fn error(&self, message: impl Into<String>) -> ExprError {
        ExprError {
            message: message.into(),
            at: self.at + 1,
        }
    }

    fn space(&mut self) {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.space();
        self.chars.get(self.at).copied()
    }

    /// Take `token` if it comes next.
    fn eat(&mut self, token: &str) -> bool {
        self.space();
        let len = token.chars().count();
        let next = self.chars.get(self.at..self.at + len);
        if next.is_some_and(|s| s.iter().copied().eq(token.chars())) {
            self.at += len;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<(), ExprError> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{token}`")))
        }
    }

    /// `a ? b : c`, the loosest.
    fn choose(&mut self) -> Result<Node, ExprError> {
        let test = self.or()?;
        if !self.eat("?") {
            return Ok(test);
        }
        let then = self.choose()?;
        self.expect(":")?;
        let otherwise = self.choose()?;
        let (from, to) = (test.span.outer_from, otherwise.span.outer_to);
        Ok(Node::new(
            Kind::Choose(Box::new(test), Box::new(then), Box::new(otherwise)),
            from,
            to,
        ))
    }

    /// Operators of one tightness, left to right, each spelled as in `ops`.
    fn left(
        &mut self,
        ops: &[(&str, Binary)],
        next: fn(&mut Self) -> Result<Node, ExprError>,
    ) -> Result<Node, ExprError> {
        let mut node = next(self)?;
        'more: loop {
            for (token, op) in ops {
                if self.eat(token) {
                    let right = next(self)?;
                    let (from, to) = (node.span.outer_from, right.span.outer_to);
                    node = Node::new(Kind::Binary(*op, Box::new(node), Box::new(right)), from, to);
                    continue 'more;
                }
            }
            return Ok(node);
        }
    }

    fn or(&mut self) -> Result<Node, ExprError> {
        self.left(&[("||", Binary::Or)], Self::and)
    }

    fn and(&mut self) -> Result<Node, ExprError> {
        self.left(&[("&&", Binary::And)], Self::compare)
    }

    fn compare(&mut self) -> Result<Node, ExprError> {
        // Two characters before one, so `<=` is not read as `<`.
        self.left(
            &[
                ("==", Binary::Eq),
                ("!=", Binary::Ne),
                ("<=", Binary::Le),
                (">=", Binary::Ge),
                ("<", Binary::Lt),
                (">", Binary::Gt),
            ],
            Self::sum,
        )
    }

    fn sum(&mut self) -> Result<Node, ExprError> {
        self.left(&[("+", Binary::Add), ("-", Binary::Sub)], Self::product)
    }

    fn product(&mut self) -> Result<Node, ExprError> {
        self.left(&[("*", Binary::Mul), ("/", Binary::Div)], Self::unary)
    }

    fn unary(&mut self) -> Result<Node, ExprError> {
        self.space();
        let from = self.at;
        if self.eat("-") {
            let n = self.unary()?;
            let to = n.span.outer_to;
            return Ok(Node::new(Kind::Unary(Unary::Minus, Box::new(n)), from, to));
        }
        if self.eat("+") {
            return self.unary();
        }
        // Not `!=`, which only follows something.
        if self.peek() == Some('!') {
            self.at += 1;
            let n = self.unary()?;
            let to = n.span.outer_to;
            return Ok(Node::new(Kind::Unary(Unary::Not, Box::new(n)), from, to));
        }
        self.power()
    }

    /// `a ^ b`, right to left, binding tighter than a sign before it.
    fn power(&mut self) -> Result<Node, ExprError> {
        let base = self.primary()?;
        if self.eat("^") {
            let exponent = self.unary()?;
            let (from, to) = (base.span.outer_from, exponent.span.outer_to);
            return Ok(Node::new(
                Kind::Binary(Binary::Pow, Box::new(base), Box::new(exponent)),
                from,
                to,
            ));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<Node, ExprError> {
        match self.peek() {
            None => Err(self.error("expected a value")),
            Some('(') => {
                let open = self.at;
                self.at += 1;
                let mut inner = self.choose()?;
                self.expect(")")?;
                inner.span.outer_from = open;
                inner.span.outer_to = self.at;
                Ok(inner)
            }
            Some(q @ ('\'' | '"')) => {
                let start = self.at;
                self.at += 1;
                let mut text = String::new();
                loop {
                    match self.chars.get(self.at) {
                        Some(c) if *c == q => break,
                        Some(c) => text.push(*c),
                        None => {
                            self.at = start;
                            return Err(self.error("text left unclosed"));
                        }
                    }
                    self.at += 1;
                }
                self.at += 1;
                Ok(Node::new(Kind::Text(text), start, self.at))
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.number(),
            Some(c) if c.is_alphabetic() || c == '_' => self.name(),
            Some(c) => Err(self.error(format!("`{c}` was not expected here"))),
        }
    }

    fn number(&mut self) -> Result<Node, ExprError> {
        let start = self.at;
        let digits = |p: &mut Self| {
            while p.chars.get(p.at).is_some_and(char::is_ascii_digit) {
                p.at += 1;
            }
        };
        digits(self);
        if self.chars.get(self.at) == Some(&'.') {
            self.at += 1;
            digits(self);
        }
        // An exponent, as 1e-3: only where digits follow it, so `2e` is not one.
        if matches!(self.chars.get(self.at), Some('e' | 'E')) {
            let mut k = self.at + 1;
            if matches!(self.chars.get(k), Some('+' | '-')) {
                k += 1;
            }
            if self.chars.get(k).is_some_and(char::is_ascii_digit) {
                self.at = k;
                digits(self);
            }
        }
        let text: String = self
            .chars
            .get(start..self.at)
            .unwrap_or_default()
            .iter()
            .collect();
        let n: f64 = text.parse().map_err(|_| ExprError {
            message: format!("`{text}` is not a number"),
            at: start + 1,
        })?;
        let digits_end = self.at;
        Ok(match self.unit() {
            Some(mm) => Node::new(Kind::Number(n * mm, true), start, self.at),
            None => Node::new(Kind::Number(n, false), start, digits_end),
        })
    }

    /// The length unit after a number, as millimetres per one, if one is.
    fn unit(&mut self) -> Option<f64> {
        let word_end = |p: &Self, from: usize| {
            let mut k = from;
            while p
                .chars
                .get(k)
                .is_some_and(|c| c.is_alphanumeric() || *c == '_')
            {
                k += 1;
            }
            k
        };
        // A space between is allowed: a name cannot follow a number anyway.
        let mut from = self.at;
        while self.chars.get(from).is_some_and(|c| c.is_whitespace()) {
            from += 1;
        }
        let end = word_end(self, from);
        let word: String = self
            .chars
            .get(from..end)
            .unwrap_or_default()
            .iter()
            .collect();
        match UNITS.iter().find(|(name, _)| *name == word) {
            Some((_, mm)) => {
                self.at = end;
                self.lengths = true;
                Some(*mm)
            }
            None => None,
        }
    }

    fn name(&mut self) -> Result<Node, ExprError> {
        let start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
        {
            self.at += 1;
        }
        let name: String = self
            .chars
            .get(start..self.at)
            .unwrap_or_default()
            .iter()
            .collect();
        let end = self.at;
        if !self.eat("(") {
            return Ok(Node::new(Kind::Name(name, start + 1), start, end));
        }
        let mut args = Vec::new();
        if !self.eat(")") {
            loop {
                args.push(self.choose()?);
                if self.eat(";") || self.eat(",") {
                    continue;
                }
                self.expect(")")?;
                break;
            }
        }
        Ok(Node::new(Kind::Call(name, args, start + 1), start, self.at))
    }
}

/// The error for `node`, where it starts if that is known.
fn fault(message: impl Into<String>, at: usize) -> ExprError {
    ExprError {
        message: message.into(),
        at,
    }
}

fn number_of(v: &Value, at: usize) -> Result<Amount, ExprError> {
    match v {
        Value::Number(n) => Ok(*n),
        Value::Bool(b) => Ok(Amount::plain(f64::from(u8::from(*b)))),
        Value::Text(t) => Err(fault(format!("'{t}' is text, not a number"), at)),
    }
}

fn truth(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.value != 0.0,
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

/// What an expression is worked out with: each name's value, and the
/// millimetres in the job's unit.
struct Cx<'a> {
    value: &'a dyn Fn(&str) -> Option<Value>,
    unit: f64,
}

impl Cx<'_> {
    /// The job's unit to the power `power`, in millimetres to it.
    fn per(&self, power: i32) -> f64 {
        self.unit.powi(power)
    }

    /// `a` and `b` as numbers of one kind, and the power of length that is,
    /// to be added, compared or rounded one to the other: a bare number
    /// beside a length is in the job's unit. Two lengths of different powers
    /// are taken as they are, the first's power kept: nonsense, but worked
    /// out as it always was.
    fn common(&self, a: Amount, b: Amount) -> (f64, f64, i32) {
        match (a.power, b.power) {
            (p, q) if p == q => (a.value, b.value, p),
            (0, q) => (a.value * self.per(q), b.value, q),
            (p, 0) => (a.value, b.value * self.per(p), p),
            (p, _) => (a.value, b.value, p),
        }
    }

    /// `f` of `a`, which rounds: a length in the job's unit.
    fn in_unit(&self, a: Amount, f: fn(f64) -> f64) -> Amount {
        let k = self.per(a.power);
        Amount {
            value: f(a.value / k) * k,
            power: a.power,
        }
    }

    fn eval(&self, node: &Node) -> Result<Value, ExprError> {
        let num = |n: &Node| self.eval(n).and_then(|v| number_of(&v, start(n)));
        let both = |a: &Node, b: &Node| -> Result<(f64, f64, i32), ExprError> {
            let (x, y) = (num(a)?, num(b)?);
            Ok(self.common(x, y))
        };
        let number = |value: f64, power: i32| Value::Number(Amount { value, power });
        Ok(match &node.kind {
            Kind::Number(n, false) => Value::plain(*n),
            Kind::Number(mm, true) => Value::length(*mm),
            Kind::Text(t) => Value::Text(t.clone()),
            Kind::Name(name, at) => match name.as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                "Math.PI" | "PI" => Value::plain(std::f64::consts::PI),
                _ => (self.value)(name)
                    .ok_or_else(|| fault(format!("there is no value `{name}`"), *at))?,
            },
            Kind::Unary(Unary::Minus, n) => {
                let a = num(n)?;
                number(-a.value, a.power)
            }
            Kind::Unary(Unary::Not, n) => Value::Bool(!truth(&self.eval(n)?)),
            Kind::Choose(test, then, otherwise) => {
                if truth(&self.eval(test)?) {
                    self.eval(then)?
                } else {
                    self.eval(otherwise)?
                }
            }
            Kind::Binary(op, a, b) => match op {
                Binary::And => Value::Bool(truth(&self.eval(a)?) && truth(&self.eval(b)?)),
                Binary::Or => Value::Bool(truth(&self.eval(a)?) || truth(&self.eval(b)?)),
                Binary::Eq | Binary::Ne => {
                    // Exactly: numbers are equal only when they are the same.
                    #[allow(clippy::float_cmp)]
                    let same = match (self.eval(a)?, self.eval(b)?) {
                        (Value::Text(x), Value::Text(y)) => x == y,
                        (Value::Text(_), _) | (_, Value::Text(_)) => false,
                        (x, y) => {
                            let (x, y, _) = self.common(number_of(&x, 1)?, number_of(&y, 1)?);
                            x == y
                        }
                    };
                    Value::Bool(same == (*op == Binary::Eq))
                }
                Binary::Div => {
                    let (x, y) = (num(a)?, num(b)?);
                    if y.value == 0.0 {
                        return Err(fault("division by zero", start(b)));
                    }
                    number(x.value / y.value, x.power - y.power)
                }
                Binary::Add => {
                    let (x, y, power) = both(a, b)?;
                    number(x + y, power)
                }
                Binary::Sub => {
                    let (x, y, power) = both(a, b)?;
                    number(x - y, power)
                }
                Binary::Mul => {
                    let (x, y) = (num(a)?, num(b)?);
                    number(x.value * y.value, x.power + y.power)
                }
                Binary::Pow => Value::Number(raised(num(a)?, num(b)?)),
                Binary::Lt => {
                    let (x, y, _) = both(a, b)?;
                    Value::Bool(x < y)
                }
                Binary::Le => {
                    let (x, y, _) = both(a, b)?;
                    Value::Bool(x <= y)
                }
                Binary::Gt => {
                    let (x, y, _) = both(a, b)?;
                    Value::Bool(x > y)
                }
                Binary::Ge => {
                    let (x, y, _) = both(a, b)?;
                    Value::Bool(x >= y)
                }
            },
            Kind::Call(name, args, at) => self.call(name, args, *at)?,
        })
    }

    fn call(&self, name: &str, args: &[Node], at: usize) -> Result<Value, ExprError> {
        let nums = args
            .iter()
            .map(|a| self.eval(a).and_then(|v| number_of(&v, start(a))))
            .collect::<Result<Vec<Amount>, ExprError>>()?;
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
        let first = nums.first().copied().unwrap_or(Amount::plain(0.0));
        let second = nums.get(1).copied().unwrap_or(Amount::plain(0.0));
        // A bare number from a number, whatever it was given.
        let one = |f: fn(f64) -> f64| -> Result<Amount, ExprError> {
            want(1)?;
            Ok(Amount::plain(f(first.value)))
        };
        // A number of the same kind, rounded: a length in the job's unit.
        let rounded = |f: fn(f64) -> f64| -> Result<Amount, ExprError> {
            want(1)?;
            Ok(self.in_unit(first, f))
        };
        let to_step = |f: fn(f64) -> f64| -> Result<Amount, ExprError> {
            want(2)?;
            let (x, step, power) = self.common(first, second);
            if step <= 0.0 {
                return Err(fault(format!("{name}'s step must be more than zero"), at));
            }
            // By its reciprocal, a whole number for a decimal step: so 1.5875 is
            // 1587.5 thousandths, where dividing by 0.001 falls a hair short.
            let per = 1.0 / step;
            Ok(Amount {
                value: f(x * per) / per,
                power,
            })
        };
        let n = match short {
            "min" | "minimum" | "max" | "maximum" => {
                if nums.is_empty() {
                    return Err(fault(format!("{name} takes at least one value"), at));
                }
                let low = short.starts_with("min");
                nums.iter()
                    .copied()
                    .reduce(|a, b| {
                        let (x, y, power) = self.common(a, b);
                        Amount {
                            value: if low { x.min(y) } else { x.max(y) },
                            power,
                        }
                    })
                    .unwrap_or(Amount::plain(0.0))
            }
            "abs" => {
                want(1)?;
                Amount {
                    value: first.value.abs(),
                    power: first.power,
                }
            }
            "sqrt" => {
                if nums.first().is_some_and(|x| x.value < 0.0) {
                    return Err(fault("the square root of a negative number", at));
                }
                want(1)?;
                Amount {
                    value: first.value.sqrt(),
                    // The root of an area is a length; of a length, nothing
                    // a setting is, so bare.
                    power: if first.power % 2 == 0 {
                        first.power / 2
                    } else {
                        0
                    },
                }
            }
            "floor" => rounded(f64::floor)?,
            "ceil" => rounded(f64::ceil)?,
            "round" => rounded(f64::round)?,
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
                raised(first, second)
            }
            _ => return Err(fault(format!("there is no function `{name}`"), at)),
        };
        Ok(Value::Number(n))
    }
}

/// `base` to the power `exponent`, the exponent taken as the number it is: a
/// length to a power is a length to that power times its own where that is a
/// whole one (an area's square root is a length), and bare where it is not.
fn raised(base: Amount, exponent: Amount) -> Amount {
    let power = f64::from(base.power) * exponent.value;
    Amount {
        value: base.value.powf(exponent.value),
        #[allow(clippy::cast_possible_truncation)]
        power: if base.power != 0 && power.fract() == 0.0 && power.abs() <= 64.0 {
            power as i32
        } else {
            0
        },
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Text(t) => write!(f, "'{t}'"),
            Self::Bool(b) => write!(f, "{b}"),
        }
    }
}

impl fmt::Display for Amount {
    /// The number, with `mm` after a length, `mm^2` after an area.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.power {
            0 => write!(f, "{}", self.value),
            1 => write!(f, "{} mm", self.value),
            p => write!(f, "{} mm^{p}", self.value),
        }
    }
}

pub mod unit;

#[cfg(test)]
pub(crate) mod random;
#[cfg(test)]
pub(crate) mod reference;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
