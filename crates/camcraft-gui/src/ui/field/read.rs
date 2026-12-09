//! What is typed into a number field, worked out.
//!
//! A field takes arithmetic as well as a number: `11+15/16`, `(3/8)/2`,
//! `2*25.4`, and a whole number and a fraction as they are said, `11 15/16`.
//! It is read as an operation's expressions are ([`camcraft_core::job::expr`]),
//! with no names to give: the arithmetic alone, and the field shows what it
//! comes to.
//!
//! A number may be followed by its unit ([`Kind`]): a length's (`2in`,
//! `50mm`, `1ft`, also `cm` and `m`), a feed's (`40 in/min`, `1000 mm/min`),
//! an angle's (`45°`, `45 deg`) or a percentage's (`40%`). A field takes the
//! unit of its own kind, converted to what it shows, and refuses any other
//! with why. A plain number may have a decimal comma, `0,5`; arithmetic may
//! not, the comma there parting a function's arguments.
//!
//! What reads a name (`stock_height - 6mm`, `tool_diameter * 0.4`) is a
//! formula, not arithmetic: the field hands it to the row it is drawn in
//! ([`crate::ui::typed::row`]), which keeps it as its setting's where that
//! setting may have one ([`crate::ui::defaults::Defaults`]).

use camcraft_core::job::expr::Expr;

/// The kind of unit typed after a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A length's: `mm`, `cm`, `m`, `in`, `ft`.
    Length,
    /// A feed's: `mm/min`, `in/min`.
    Feed,
    /// An angle's: `°`, `deg`.
    Angle,
    /// A percentage's: `%`.
    Percent,
}

impl Kind {
    /// Why its unit is refused in a field of another kind.
    pub fn not_here(self) -> &'static str {
        match self {
            Self::Length => "a length unit is not taken here",
            Self::Feed => "a feed's unit is not taken here",
            Self::Angle => "an angle's unit is not taken here",
            Self::Percent => "a percentage is not taken here",
        }
    }
}

/// A unit written after a number, and what one of it is in what its kind
/// keeps: millimetres, mm/min, degrees, percent.
const SUFFIXES: &[(&str, Kind, f64)] = &[
    ("mm/min", Kind::Feed, 1.0),
    ("in/min", Kind::Feed, 25.4),
    ("°", Kind::Angle, 1.0),
    ("deg", Kind::Angle, 1.0),
    ("%", Kind::Percent, 1.0),
];

/// `text` without a feed's, an angle's or a percentage's unit at its end,
/// and that unit: what a length unit is, the arithmetic reads itself.
fn suffixed(text: &str) -> Option<(&str, Kind, f64)> {
    let trimmed = text.trim_end();
    SUFFIXES.iter().find_map(|(suffix, kind, per)| {
        let at = trimmed.len().checked_sub(suffix.len())?;
        let (number, unit) = (trimmed.get(..at)?, trimmed.get(at..)?);
        (unit.eq_ignore_ascii_case(suffix) && !number.trim().is_empty())
            .then_some((number, *kind, *per))
    })
}

/// `text` with a decimal comma read as a point, where it is a plain number
/// with one, a length unit after it or not: `0,5`, `-12,25`, `2,5mm`.
fn decimal_comma(text: &str) -> Option<String> {
    let t = text.trim();
    let (whole, rest) = t.split_once(',')?;
    let digits_from = usize::from(whole.starts_with('-'));
    let whole_ok =
        whole.len() > digits_from && whole.bytes().skip(digits_from).all(|b| b.is_ascii_digit());
    let places = rest.bytes().take_while(u8::is_ascii_digit).count();
    let unit = rest.get(places..)?.trim();
    let unit_ok = unit.is_empty() || unit.bytes().all(|b| b.is_ascii_alphabetic());
    (whole_ok && places > 0 && unit_ok).then(|| format!("{whole}.{}", &rest[..places]) + unit)
}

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
    let text = decimal_comma(&text).unwrap_or(text);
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
    /// A number with its unit, of a kind not a length's: in mm/min, degrees
    /// or percent. Only a field of that kind takes one.
    Unit(Kind, f64),
    /// A formula: it reads a name.
    Formula(String),
    /// Nothing the field can take, and why.
    Refused(&'static str),
}

/// What `text` is, typed into a field.
pub fn read(text: &str) -> Read {
    if let Some((number, kind, per)) = suffixed(text) {
        return match worked_out(number) {
            Some(Typed::Plain(v)) => Read::Unit(kind, v * per),
            Some(Typed::Millimetres(_)) => Read::Refused("two units are one too many"),
            None => Read::Refused("not a number"),
        };
    }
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

    /// Each kind's unit is read, converted to what its kind keeps; any
    /// length unit is millimetres.
    #[test]
    fn a_unit_of_each_kind_is_read() {
        assert_eq!(read("1000 mm/min"), Read::Unit(Kind::Feed, 1000.0));
        assert_eq!(read("40in/min"), Read::Unit(Kind::Feed, 1016.0));
        assert_eq!(read("45°"), Read::Unit(Kind::Angle, 45.0));
        assert_eq!(read("45 deg"), Read::Unit(Kind::Angle, 45.0));
        assert_eq!(read("90/2 DEG"), Read::Unit(Kind::Angle, 45.0));
        assert_eq!(read("40%"), Read::Unit(Kind::Percent, 40.0));
        assert_eq!(read("2cm"), Read::Millimetres(20.0));
        assert_eq!(read("1m"), Read::Millimetres(1000.0));
        assert!(matches!(read("1ft"), Read::Millimetres(f) if (f - 304.8).abs() < 1e-9));
        assert_eq!(read("%"), Read::Refused("not a number"));
        assert_eq!(read("2in°"), Read::Refused("two units are one too many"));
    }

    /// A plain number's decimal comma is a point; in arithmetic it is not.
    #[test]
    fn a_decimal_comma_is_read_in_a_plain_number() {
        assert_eq!(read("0,5"), Read::Shown(0.5));
        assert_eq!(read("-12,25"), Read::Shown(-12.25));
        assert_eq!(read("2,5mm"), Read::Millimetres(2.5));
        assert_eq!(read("12,5°"), Read::Unit(Kind::Angle, 12.5));
        assert_ne!(read("min(1,5)"), Read::Shown(1.5));
        assert_ne!(read("1,5,5"), Read::Shown(1.5));
    }
}
