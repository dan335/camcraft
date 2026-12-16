//! How the run's lines and the checks' notes say what they share: a point,
//! a figure in millimetres, the speeds a spindle turns at, the speeds a
//! figure is worked out at, and what a stock is made of.

use camcraft_core::job::Machine;
use glam::DVec3;

/// A point: `X… Y… Z…`, each to a thousandth of a millimetre.
pub(crate) fn xyz(p: DVec3) -> String {
    format!("X{:.3} Y{:.3} Z{:.3}", p.x, p.y, p.z)
}

/// `v` to `places` places with its trailing noughts dropped, and its point
/// where nothing is left after it: 2.50 is "2.5", 3.00 is "3".
pub(crate) fn trimmed(v: f64, places: usize) -> String {
    let text = format!("{v:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// `s` with its first letter a capital, to begin a sentence.
pub(crate) fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The speeds machine `def`'s spindle turns at, where it says them.
pub(crate) fn turns(def: &Machine) -> String {
    match (def.min_rpm, def.max_rpm) {
        (Some(least), Some(most)) => format!("{least} to {most} rev/min"),
        (None, Some(most)) => format!("{most} rev/min at most"),
        (Some(least), None) => format!("{least} rev/min at least"),
        (None, None) => String::new(),
    }
}

/// At what speeds figures are worked out: those `reached` on machine
/// `machine`, where there is one that says how it moves, else the feeds
/// asked.
pub(crate) fn speeds(reached: bool, machine: Option<&str>) -> String {
    match machine {
        Some(name) if reached => format!("at the speeds reached on machine '{name}'"),
        _ => "at the feeds asked".into(),
    }
}

/// What a stock is made of, `name`, saying where it was taken as the stock
/// does not say what it is made of (`kind_taken`) or its grade
/// (`grade_taken`).
pub(crate) fn made_of(name: &str, kind_taken: bool, grade_taken: bool) -> String {
    if kind_taken {
        format!("{name}, taken as the stock does not say what it is made of")
    } else if grade_taken {
        format!("{name}, taken as the stock does not say its grade")
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_is_said_without_its_trailing_noughts() {
        assert_eq!(trimmed(2.5, 2), "2.5");
        assert_eq!(trimmed(3.0, 3), "3");
        assert_eq!(trimmed(10.0, 0), "10");
        assert_eq!(trimmed(0.0126, 3), "0.013");
    }
}
