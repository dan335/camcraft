//! What is typed into a number field, worked out.
//!
//! A field takes arithmetic as well as a number: `11+15/16`, `(3/8)/2`,
//! `2*25.4`, and a whole number and a fraction as they are said, `11 15/16`.
//! It is read as an operation's expressions are ([`camcraft_core::job::expr`]),
//! with no names to give: the arithmetic alone, and the field shows what it
//! comes to.
//!
//! A number may be followed by a length unit (`2in`, `50mm`). Then what is
//! typed is a length, in millimetres whatever the field shows: a field for a
//! length shows it in its own unit, and a field for anything else (a speed, an
//! angle, a count) refuses it.
//!
//! What reads a name (`stock_height - 6mm`, `tool_diameter * 0.4`) is a
//! formula, not arithmetic: the field hands it to the row it is drawn in
//! ([`crate::ui::typed::row`]), which keeps it as its setting's where that
//! setting may have one ([`crate::ui::defaults::Defaults`]).

use camcraft_core::job::expr::Expr;

/// What was typed, worked out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Typed {
    /// A number in whatever the field shows.
    Plain(f64),
    /// A length in millimetres: a unit was written.
    Millimetres(f64),
}

/// What `text` comes to; `None` when it is no arithmetic, or comes to no
/// finite number.
pub fn worked_out(text: &str) -> Option<Typed> {
    // The minus sign a field may show is not the one a keyboard types.
    let text = text.replace('\u{2212}', "-");
    // A number as it has always been typed, `1e3` among them.
    if let Ok(v) = text.trim().parse::<f64>() {
        return v.is_finite().then_some(Typed::Plain(v));
    }
    if let Some(mixed) = whole_and_fraction(&text) {
        return Some(Typed::Plain(mixed));
    }
    let expr = Expr::parse(&text).ok()?;
    let value = expr.number(&|_| None).ok()?;
    Some(if expr.has_lengths() {
        Typed::Millimetres(value)
    } else {
        Typed::Plain(value)
    })
}

/// What is typed into a field that is not a length: arithmetic alone. A
/// length unit is not taken, since the field would show millimetres as its
/// own unit.
#[cfg(test)]
pub fn plain(text: &str) -> Option<f64> {
    match worked_out(text)? {
        Typed::Plain(v) => Some(v),
        Typed::Millimetres(_) => None,
    }
}

/// Whether `text` is a formula: it reads a name, as no arithmetic does.
pub fn is_formula(text: &str) -> bool {
    let text = text.replace('\u{2212}', "-");
    Expr::parse(&text).is_ok_and(|e| !e.names().is_empty())
}

/// What a field makes of what was typed into it, before its range is held
/// to it.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    /// A number in what the field shows.
    Shown(f64),
    /// A length in millimetres, a unit written: only a length's field
    /// takes one.
    Millimetres(f64),
    /// A formula: it reads a name.
    Formula(String),
    /// Nothing the field can take, and why.
    Refused(&'static str),
}

/// What `text` is, typed into a field.
pub fn read(text: &str) -> Read {
    match worked_out(text) {
        Some(Typed::Plain(v)) => Read::Shown(v),
        Some(Typed::Millimetres(mm)) => Read::Millimetres(mm),
        None if is_formula(text) => Read::Formula(text.trim().replace('\u{2212}', "-")),
        None if text.trim().is_empty() => Read::Refused("a number is wanted"),
        None => Read::Refused("not a number"),
    }
}

/// A whole number, a space and a fraction, `11 15/16` or `-1 1/2`, as one
/// number: the fraction further from nought the way the whole number goes.
fn whole_and_fraction(text: &str) -> Option<f64> {
    let text = text.trim();
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text),
    };
    let (whole, fraction) = rest.split_once(char::is_whitespace)?;
    let (over, under) = fraction.trim().split_once('/')?;
    let digits = |s: &str| {
        let s = s.trim();
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<f64>().ok())
            .flatten()
    };
    let (whole, over, under) = (digits(whole)?, digits(over)?, digits(under)?);
    if under == 0.0 {
        return None;
    }
    let value = whole + over / under;
    Some(if negative { -value } else { value })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// Arithmetic typed into a field is worked out, and a plain number is
    /// itself.
    #[test]
    fn arithmetic_is_worked_out() {
        assert_eq!(plain("11+15/16"), Some(11.9375));
        assert_eq!(plain(" 11 + 15 / 16 "), Some(11.9375));
        assert_eq!(plain("(3/8)/2"), Some(0.1875));
        assert_eq!(plain("2*25.4"), Some(50.8));
        assert_eq!(plain("12.5"), Some(12.5));
        assert_eq!(plain("-3"), Some(-3.0));
        assert_eq!(plain("\u{2212}3"), Some(-3.0), "the minus a field shows");
        assert_eq!(plain("15/16"), Some(0.9375));
        assert_eq!(plain("1e3"), Some(1000.0), "as a number was always typed");
        assert_eq!(plain("inf"), None);
    }

    /// A whole number and a fraction, as a tape measure is read.
    #[test]
    fn a_whole_number_and_a_fraction_are_one_number() {
        assert_eq!(plain("11 15/16"), Some(11.9375));
        assert_eq!(plain("0 1/2"), Some(0.5));
        assert_eq!(plain("-1 1/2"), Some(-1.5));
        assert_eq!(plain("1 1/0"), None, "nothing is over nought");
        assert_eq!(plain("1 2"), None);
    }

    /// What is no arithmetic, or comes to no number, is not taken.
    #[test]
    fn what_is_not_arithmetic_is_not_taken() {
        for text in ["", "abc", "1+", "1/0", "tool_diameter * 2", "'a' == 'a'"] {
            assert_eq!(plain(text), None, "{text:?}");
        }
    }

    /// A number with a length unit is millimetres, which only a field for a
    /// length takes.
    #[test]
    fn a_length_unit_makes_it_millimetres() {
        assert_eq!(worked_out("2in"), Some(Typed::Millimetres(50.8)));
        assert_eq!(worked_out("1in + 5mm"), Some(Typed::Millimetres(30.4)));
        assert_eq!(worked_out("50"), Some(Typed::Plain(50.0)));
        assert_eq!(plain("2in"), None, "not a length's field");
    }

    /// What is typed is a number, a length, a formula, or refused with why.
    #[test]
    fn what_is_typed_is_read_as_one_thing() {
        assert_eq!(read("2.5"), Read::Shown(2.5));
        assert_eq!(read("1in"), Read::Millimetres(25.4));
        assert_eq!(
            read(" tool_diameter * 0.4 "),
            Read::Formula("tool_diameter * 0.4".into())
        );
        assert_eq!(read("abc+"), Read::Refused("not a number"));
        assert_eq!(read("  "), Read::Refused("a number is wanted"));
    }
}
