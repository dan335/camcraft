//! A field's value as text: shown at rest, and given to edit; and the one
//! way each quantity is shown ([`way`]), in millimetres or inches.

use camcraft_core::job::LengthUnit;
use camcraft_core::job::quantity::Quantity;
use eframe::egui;

use super::read::Kind;

/// What Settings say of how numbers are shown and changed, for every field
/// to read ([`input`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Input {
    /// The most places a length shows in millimetres.
    pub mm_decimals: usize,
    /// The most places a length shows in inches.
    pub inch_decimals: usize,
    /// Whether a number field is changed by dragging it.
    pub drag: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            mm_decimals: 3,
            inch_decimals: 4,
            drag: true,
        }
    }
}

fn input_id() -> egui::Id {
    egui::Id::new("field: input")
}

/// Every field shows and changes numbers as `input` says, from now on.
pub fn set_input(ctx: &egui::Context, input: Input) {
    ctx.data_mut(|d| d.insert_temp(input_id(), input));
}

/// How fields show and change numbers ([`set_input`]).
pub fn input(ctx: &egui::Context) -> Input {
    ctx.data(|d| d.get_temp(input_id())).unwrap_or_default()
}

/// How a quantity is shown in one system of units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// The unit's symbol after the number.
    pub unit: &'static str,
    /// How much of what is kept one shown is: 25.4 for a length kept in
    /// millimetres and shown in inches.
    pub per: f64,
    /// What Up and Down, and each few points of a drag, add, in what is
    /// kept: a field may ask for finer.
    pub step: f64,
    /// The most places shown at rest; zeros after the last that counts are
    /// left off.
    pub decimals: usize,
    /// The unit that may be typed after a number in its field, as `2in` in
    /// a length's, converted to what is kept.
    pub typed: Option<Kind>,
}

/// Millimetres in an inch.
const INCH: f64 = 25.4;

/// Kilograms a cubic metre in a pound a cubic foot.
const LB_PER_FT3: f64 = 16.018_463_373_960_14;

/// Metres a minute in a foot a minute.
const FT_PER_MIN: f64 = 0.3048;

/// `imperial` where lengths are in inches, else `metric`.
fn pick<T>(inches: bool, metric: T, imperial: T) -> T {
    if inches { imperial } else { metric }
}

/// The one way `q` is shown where lengths are in `unit`, places as `input`
/// says for a length. Kept, each is in what the job file holds: lengths and
/// chip loads in mm, feeds in mm/min, surface speeds in m/min, accelerations
/// in mm/s², densities in kg/m³, power in kW.
///
/// A power stays in kilowatts in inches too: a spindle is sold and labelled
/// in kilowatts whatever unit the shop measures in, and a router's
/// horsepower on its box is a peak no spindle holds, so a field in
/// horsepower would invite the wrong number. A density has its imperial
/// form, pounds a cubic foot, which is how a timber's weight is given where
/// inches are.
pub fn way(q: Quantity, unit: LengthUnit, input: Input) -> Way {
    let inches = unit == LengthUnit::Inch;
    let way = |unit, per, step, decimals, typed| Way {
        unit,
        per,
        step,
        decimals,
        typed,
    };
    match q {
        Quantity::Length => way(
            pick(inches, "mm", "in"),
            pick(inches, 1.0, INCH),
            pick(inches, 0.1, 0.01 * INCH),
            pick(inches, input.mm_decimals, input.inch_decimals),
            Some(Kind::Length),
        ),
        Quantity::ChipLoad => way(
            pick(inches, "mm", "in"),
            pick(inches, 1.0, INCH),
            pick(inches, 0.001, 0.0001 * INCH),
            pick(inches, 4, 5),
            Some(Kind::Length),
        ),
        Quantity::Feed => way(
            pick(inches, "mm/min", "in/min"),
            pick(inches, 1.0, INCH),
            pick(inches, 10.0, INCH),
            pick(inches, 1, 2),
            Some(Kind::Feed),
        ),
        Quantity::Acceleration => way(
            pick(inches, "mm/s²", "in/s²"),
            pick(inches, 1.0, INCH),
            pick(inches, 10.0, INCH),
            pick(inches, 1, 2),
            None,
        ),
        Quantity::SurfaceSpeed => way(
            pick(inches, "m/min", "ft/min"),
            pick(inches, 1.0, FT_PER_MIN),
            pick(inches, 10.0, 10.0 * FT_PER_MIN),
            pick(inches, 1, 0),
            None,
        ),
        Quantity::Density => way(
            pick(inches, "kg/m³", "lb/ft³"),
            pick(inches, 1.0, LB_PER_FT3),
            pick(inches, 10.0, LB_PER_FT3),
            pick(inches, 0, 1),
            None,
        ),
        Quantity::Power => way("kW", 1.0, 0.1, 2, None),
        Quantity::Angle => way("°", 1.0, 1.0, 2, Some(Kind::Angle)),
        Quantity::Speed => way("rev/min", 1.0, 50.0, 0, None),
        Quantity::Time => way("s", 1.0, 0.1, 2, None),
        Quantity::Percent => way("%", 1.0, 1.0, 1, Some(Kind::Percent)),
        Quantity::Ratio => way("×", 1.0, 0.01, 4, None),
        Quantity::Count => way("", 1.0, 1.0, 0, None),
    }
}

/// `shown` at rest: to `decimals` places at most, but never fewer than
/// three significant figures, so a small value is not rounded to another
/// (a 0.05 mm tolerance is `0.00197 in`, not `0.002 in`, which is 0.0508
/// mm); the zeros after the last that counts left off, and no minus on a
/// nought.
pub fn at_rest(shown: f64, decimals: usize) -> String {
    if !shown.is_finite() {
        return shown.to_string();
    }
    let decimals = decimals.max(places_for_figures(shown, 3));
    let text = format!("{shown:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    };
    match text.as_str() {
        "-0" => "0".into(),
        _ => text.replacen('-', "\u{2212}", 1),
    }
}

/// The places `v` needs to show `figures` significant figures: none for a
/// nought or a value with that many before its point, at most twelve.
fn places_for_figures(v: f64, figures: i32) -> usize {
    if v == 0.0 {
        return 0;
    }
    // The power of ten of a finite, non-zero value: a small whole number.
    #[allow(clippy::cast_possible_truncation)]
    let power = v.abs().log10().floor() as i32;
    usize::try_from(figures - 1 - power).map_or(0, |p| p.min(12))
}

/// `shown` to edit: all its places, as the shortest text that reads back
/// to it, so leaving the field as it was changes nothing and an edit starts
/// from what is kept. Where it was `converted` from what is kept (a length
/// in inches), twelve significant figures: 6.35 mm is 0.25 in, not the
/// 0.24999999999999997 the division leaves.
pub fn to_edit(shown: f64, converted: bool) -> String {
    if !shown.is_finite() {
        return shown.to_string();
    }
    let full = shown.to_string();
    if !converted || significant(&full) <= 12 {
        return full;
    }
    // Twelve figures, read back to the shortest text for them.
    format!("{shown:.11e}")
        .parse::<f64>()
        .map_or(full, |v| v.to_string())
}

/// How many significant figures `text`, a number as Rust writes one, has.
fn significant(text: &str) -> usize {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.trim_start_matches('0').len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At rest a value is shown to its places at most, with no trailing
    /// zeros, and a nought without a minus.
    #[test]
    fn at_rest_trims() {
        assert_eq!(at_rest(6.35, 4), "6.35");
        assert_eq!(at_rest(15.0, 4), "15");
        assert_eq!(at_rest(0.033_333, 4), "0.0333");
        assert_eq!(at_rest(-2.5, 3), "\u{2212}2.5");
        assert_eq!(at_rest(-0.0, 3), "0");
        // Small, it keeps three figures rather than round to nought.
        assert_eq!(at_rest(-0.000_01, 3), "\u{2212}0.00001");
        assert_eq!(at_rest(1200.04, 1), "1200");
    }

    /// To edit, a value is all its places, or twelve figures where a unit
    /// left noise.
    #[test]
    fn to_edit_is_whole() {
        assert_eq!(to_edit(2.345, false), "2.345");
        assert_eq!(
            to_edit(1.058_333_333_333_333_3, false),
            "1.0583333333333333"
        );
        assert_eq!(to_edit(6.35 / 25.4, true), "0.25");
        assert_eq!(to_edit(0.1 + 0.2, true), "0.3");
        assert_eq!(to_edit(1219.2, true), "1219.2");
        assert_eq!(to_edit(-3.0, false), "-3");
    }

    /// A small value keeps three significant figures at rest, in either
    /// unit, so it is never shown as another: the tolerance, a chip load, a
    /// small stock to leave.
    #[test]
    fn a_small_value_keeps_three_figures() {
        let input = Input::default();
        let shown = |q, unit, mm: f64| {
            let w = way(q, unit, input);
            at_rest(mm / w.per, w.decimals)
        };
        let (mm, inch) = (LengthUnit::Mm, LengthUnit::Inch);
        assert_eq!(shown(Quantity::Length, mm, 0.05), "0.05");
        assert_eq!(shown(Quantity::Length, inch, 0.05), "0.00197");
        assert_eq!(shown(Quantity::ChipLoad, mm, 0.0127), "0.0127");
        assert_eq!(shown(Quantity::ChipLoad, inch, 0.0127), "0.0005");
        assert_eq!(shown(Quantity::ChipLoad, inch, 0.01), "0.000394");
        assert_eq!(shown(Quantity::Length, mm, 0.003), "0.003");
        assert_eq!(shown(Quantity::Length, mm, 0.0004), "0.0004");
        assert_eq!(shown(Quantity::Length, inch, 0.003), "0.000118");
        // A value with figures enough before its point keeps its places.
        assert_eq!(shown(Quantity::Length, mm, 12.3456), "12.346");
        assert_eq!(at_rest(18_000.4, 0), "18000");
    }

    /// Each quantity has one way in each system, places from Settings for a
    /// length, and its imperial unit where it has one.
    #[test]
    fn each_quantity_has_one_way_in_each_system() {
        let input = Input::default();
        let mm = |q| way(q, LengthUnit::Mm, input);
        let inch = |q| way(q, LengthUnit::Inch, input);
        assert_eq!(
            (mm(Quantity::Length).unit, mm(Quantity::Length).decimals),
            ("mm", 3)
        );
        assert_eq!(
            (inch(Quantity::Length).unit, inch(Quantity::Length).decimals),
            ("in", 4)
        );
        assert_eq!(inch(Quantity::Feed).unit, "in/min");
        assert_eq!(inch(Quantity::SurfaceSpeed).unit, "ft/min");
        assert_eq!(inch(Quantity::Density).unit, "lb/ft³");
        assert_eq!(
            inch(Quantity::Power).unit,
            "kW",
            "a spindle's power stays in kW"
        );
        assert_eq!(inch(Quantity::Angle), mm(Quantity::Angle));
        // An inch is 25.4 mm, a foot a minute 0.3048 m a minute, a pound a
        // cubic foot 16.018 kg/m³.
        assert!((inch(Quantity::Length).per - 25.4).abs() < 1e-12);
        assert!((inch(Quantity::SurfaceSpeed).per - 0.3048).abs() < 1e-12);
        assert!((inch(Quantity::Density).per - 16.018_463).abs() < 1e-6);
        // Inches trimmed as millimetres are: no padding to four places.
        assert_eq!(at_rest(0.25, inch(Quantity::Length).decimals), "0.25");
    }
}
