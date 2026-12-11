//! A model's measures as a person reads them: the lines the model's panel
//! shows and the command line logs, already worded, in the job's unit.

use camcraft_core::job::LengthUnit;
use camcraft_geom::measure::{Corners, Measures};

use super::Model;

impl Model {
    /// What it measures for choosing a tool, a line for each thing, worded
    /// for a person and in `unit`, the job's ([`measure_lines`]). Worked out now
    /// where it has not been.
    pub fn measure_lines(&self, unit: LengthUnit) -> Vec<String> {
        self.measures().map_or_else(
            || vec!["Nothing to measure: the model has no faces".to_string()],
            |m| measure_lines(m, unit),
        )
    }
}

/// `m` as a person reads it, a line for each thing, lengths in `unit`.
/// A figure estimated from triangles, not read from an exact face, says
/// "about". Only what helps choose a tool is said:
///
/// - the tightest corner between two walls, which a tool must be no wider
///   than to cut fully, and how many corners there are with no rounding;
/// - where walls meet the floor: sharp, which needs a flat end, or rounded,
///   which a round end of that radius or less fits;
/// - a hollow curve that is no corner, as a bowl's side, only where there is
///   one: the largest round end that fits it;
/// - the smallest hole, how many there are and whether they go through;
/// - the deepest pocket, how deep and how wide;
/// - how far below the top the lowest point is, which says how far a tool
///   must reach.
pub fn measure_lines(m: &Measures, unit: LengthUnit) -> Vec<String> {
    let length = |mm: f64, exact: bool| {
        let text = length_in(mm, unit);
        if exact { text } else { format!("about {text}") }
    };
    let mut out = Vec::new();

    let walls = &m.walls;
    match walls.smallest {
        Some(r) if walls.smallest_count > 1 => out.push(format!(
            "Tightest corner between two walls: radius {}, {} of them",
            length(r.radius, r.exact),
            walls.smallest_count
        )),
        Some(r) => out.push(format!(
            "Tightest corner between two walls: radius {}",
            length(r.radius, r.exact)
        )),
        None if walls.sharp == 0 => out.push("Corners between two walls: none".to_string()),
        None => {}
    }
    if walls.sharp > 0 {
        out.push(format!("Sharp corners between two walls: {}", walls.sharp));
    }

    out.push(format!(
        "Where walls meet the floor: {}",
        floor(&m.feet, &length)
    ));
    if let Some(r) = m.hollows.smallest {
        out.push(format!(
            "Tightest hollow curve: radius {}",
            length(r.radius, r.exact)
        ));
    }

    out.push(match m.holes.smallest {
        Some(h) => {
            let through = match (m.holes.count, m.holes.through) {
                (1, 0) => "not through".to_string(),
                (1, _) => "through".to_string(),
                (_, 0) => "none through".to_string(),
                (n, t) if t == n => "all through".to_string(),
                (_, t) => format!("{t} through"),
            };
            let holes = if m.holes.count == 1 {
                "1 hole".to_string()
            } else {
                format!("{} holes", m.holes.count)
            };
            format!(
                "Smallest hole: {} across, {holes}, {through}",
                length(h.diameter, h.exact)
            )
        }
        None => "Holes: none".to_string(),
    });

    out.push(match m.deepest {
        Some(p) => format!(
            "Deepest pocket: {} deep, {} wide",
            length_in(p.depth, unit),
            length_in(p.width, unit)
        ),
        None => "Pockets: none".to_string(),
    });
    out.push(format!(
        "Lowest point: {} below the top",
        length_in(m.below_top, unit)
    ));
    out
}

/// How walls meet the floor, said of `feet`.
fn floor(feet: &Corners, length: &dyn Fn(f64, bool) -> String) -> String {
    match (feet.smallest, feet.sharp) {
        (None, 0) => "no corner".to_string(),
        (None, _) => "sharp".to_string(),
        (Some(r), 0) => format!("rounded, radius {}", length(r.radius, r.exact)),
        (Some(r), _) => format!(
            "sharp in places, elsewhere rounded, radius {}",
            length(r.radius, r.exact)
        ),
    }
}

/// `mm` in `unit`, with its unit: millimetres to two places and inches to
/// four, the zeros after the last that counts left off.
fn length_in(mm: f64, unit: LengthUnit) -> String {
    let (value, places, symbol) = match unit {
        LengthUnit::Mm => (mm, 2, "mm"),
        LengthUnit::Inch => (mm / camcraft_geom::MM_PER_INCH, 4, "in"),
    };
    let text = format!("{value:.places$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let text = if text == "-0" { "0" } else { text };
    format!("{text} {symbol}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::test_support::fixture;
    use std::path::Path;

    /// The lines a person reads of the repository's parts, word for word:
    /// exact where read from exact faces, "about" where estimated, in the
    /// job's unit.
    #[test]
    fn a_models_measures_read_as_a_person_says_them() {
        let block = crate::model::load_model(&fixture("ops_block.step"), None, None, 0.05).unwrap();
        assert_eq!(
            block.measure_lines(LengthUnit::Mm),
            [
                "Tightest corner between two walls: radius 6 mm, 4 of them",
                "Where walls meet the floor: sharp",
                "Smallest hole: 6 mm across, 3 holes, none through",
                "Deepest pocket: 12 mm deep, 5.75 mm wide",
                "Lowest point: 12 mm below the top",
            ]
        );
        let lines = block.measure_lines(LengthUnit::Inch);
        assert_eq!(
            lines.first().map(String::as_str),
            Some("Tightest corner between two walls: radius 0.2362 in, 4 of them")
        );

        let ops_3d = crate::model::load_model(&fixture("ops_3d.step"), None, None, 0.05).unwrap();
        let lines = ops_3d.measure_lines(LengthUnit::Mm);
        assert_eq!(
            lines.get(..3),
            Some(
                &[
                    "Tightest corner between two walls: radius 5 mm".to_string(),
                    "Sharp corners between two walls: 3".to_string(),
                    "Where walls meet the floor: sharp in places, elsewhere rounded, radius 4 mm"
                        .to_string(),
                ][..]
            ),
            "{lines:#?}"
        );

        let stl = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/boss-pocket.stl");
        let oval = crate::model::load_model(
            &stl,
            Some(camcraft_import::stl::Units::Millimetres),
            None,
            0.05,
        )
        .unwrap();
        let lines = oval.measure_lines(LengthUnit::Mm);
        assert!(
            lines
                .first()
                .is_some_and(|l| l.starts_with("Tightest corner between two walls: radius about ")),
            "{lines:#?}"
        );
    }

    /// A bowl's curved side rises from its floor without reaching a wall: it
    /// is said as a hollow curve, the largest round end that fits it, not as
    /// where a wall meets the floor.
    #[test]
    #[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
    fn a_bowls_side_is_a_hollow_curve() {
        let bowl = crate::model::load_model(&fixture("bowl_01.step"), None, None, 0.05).unwrap();
        let lines = bowl.measure_lines(LengthUnit::Mm);
        assert!(
            lines
                .iter()
                .any(|l| l == "Where walls meet the floor: no corner"),
            "{lines:#?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Tightest hollow curve: radius about 55.7")),
            "{lines:#?}"
        );
    }

    /// Lengths read as a person writes them, in either unit.
    #[test]
    fn lengths_read_in_the_jobs_unit() {
        assert_eq!(length_in(6.0, LengthUnit::Mm), "6 mm");
        assert_eq!(length_in(5.75, LengthUnit::Mm), "5.75 mm");
        assert_eq!(length_in(55.717, LengthUnit::Mm), "55.72 mm");
        assert_eq!(length_in(3.175, LengthUnit::Inch), "0.125 in");
        assert_eq!(length_in(0.0, LengthUnit::Inch), "0 in");
    }
}
