//! A field's value as text: shown at rest, and given to edit.

/// `shown` at rest: to `decimals` places at most, the zeros after the last
/// that counts left off, and no minus on a nought.
pub fn at_rest(shown: f64, decimals: usize) -> String {
    if !shown.is_finite() {
        return shown.to_string();
    }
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
        assert_eq!(at_rest(-0.000_01, 3), "0");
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
}
