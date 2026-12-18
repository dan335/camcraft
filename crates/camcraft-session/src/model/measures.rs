//! A model's measures as a person reads them: the rows the model's panel
//! shows and the lines the command line logs, already worded, in the job's
//! unit. A line is its row's label and value, joined by a colon, so the two
//! say the same.

use camcraft_core::job::LengthUnit;
use camcraft_geom::measure::{Corners, Measures};

use super::Model;

/// What a row of a model's measures is about, for its help.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureKind {
    /// The tightest rounded corner between two walls, or that there is none.
    WallCorners,
    /// How many corners between two walls have no rounding.
    SharpWallCorners,
    /// Where walls meet the floor.
    FloorCorners,
    /// The tightest hollow curve that is no corner, as a bowl's side.
    HollowCurve,
    /// The smallest hole, or that there is none.
    Holes,
    /// The deepest pocket, or that there is none.
    Pockets,
    /// How far below the top the lowest point is.
    LowestPoint,
    /// A model with nothing to measure.
    Nothing,
}

/// One thing a model measures, as a person reads it: a short label and what
/// it comes to, lengths in the job's unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureRow {
    /// What it is about.
    pub kind: MeasureKind,
    /// Its label: "Deepest pocket".
    pub label: &'static str,
    /// What it comes to: "12 mm deep, 5.75 mm wide".
    pub value: String,
}

impl MeasureRow {
    fn new(kind: MeasureKind, label: &'static str, value: impl Into<String>) -> Self {
        Self {
            kind,
            label,
            value: value.into(),
        }
    }

    /// The row as a line: its label, a colon, and its value.
    pub fn line(&self) -> String {
        format!("{}: {}", self.label, self.value)
    }
}

impl Model {
    /// What it measures for choosing a tool, a row for each thing, worded
    /// for a person and in `unit`, the job's ([`measure_rows`]). Worked out
    /// now where it has not been.
    pub fn measure_rows(&self, unit: LengthUnit) -> Vec<MeasureRow> {
        rows_of(self.measures(), unit)
    }

    /// [`Model::measure_rows`] as lines, each its label and its value.
    pub fn measure_lines(&self, unit: LengthUnit) -> Vec<String> {
        self.measure_rows(unit)
            .iter()
            .map(MeasureRow::line)
            .collect()
    }

    /// Whether its measures have been worked out.
    pub fn is_measured(&self) -> bool {
        self.measured.0.get().is_some()
    }

    /// [`Model::measure_rows`] where they have been worked out already,
    /// without working them out: `None` where they have not been. For the
    /// window, which works them out on another thread and must never wait.
    pub fn measured_rows(&self, unit: LengthUnit) -> Option<Vec<MeasureRow>> {
        self.measured.0.get().map(|m| rows_of(m.as_ref(), unit))
    }
}

/// The rows of `m`, or the one that says there is nothing to measure.
fn rows_of(m: Option<&Measures>, unit: LengthUnit) -> Vec<MeasureRow> {
    m.map_or_else(
        || {
            vec![MeasureRow::new(
                MeasureKind::Nothing,
                "Nothing to measure",
                "the model has no faces",
            )]
        },
        |m| measure_rows(m, unit),
    )
}

/// `m` as lines a person reads, each a row's label and value
/// ([`measure_rows`]).
pub fn measure_lines(m: &Measures, unit: LengthUnit) -> Vec<String> {
    measure_rows(m, unit).iter().map(MeasureRow::line).collect()
}

/// `m` as a person reads it, a row for each thing, lengths in `unit`. A
/// figure estimated from triangles, not read from an exact face, says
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
///
/// Each label is short, so a row reads in the model's panel beside the
/// others: "Tightest wall corner", not "Tightest corner between two walls".
pub fn measure_rows(m: &Measures, unit: LengthUnit) -> Vec<MeasureRow> {
    use MeasureKind as K;
    let length = |mm: f64, exact: bool| {
        let text = length_in(mm, unit);
        if exact { text } else { format!("about {text}") }
    };
    let mut out = Vec::new();

    let walls = &m.walls;
    match walls.smallest {
        Some(r) if walls.smallest_count > 1 => out.push(MeasureRow::new(
            K::WallCorners,
            "Tightest wall corner",
            format!(
                "radius {}, {} of them",
                length(r.radius, r.exact),
                walls.smallest_count
            ),
        )),
        Some(r) => out.push(MeasureRow::new(
            K::WallCorners,
            "Tightest wall corner",
            format!("radius {}", length(r.radius, r.exact)),
        )),
        None if walls.sharp == 0 => {
            out.push(MeasureRow::new(K::WallCorners, "Wall corners", "none"));
        }
        None => {}
    }
    if walls.sharp > 0 {
        out.push(MeasureRow::new(
            K::SharpWallCorners,
            "Sharp wall corners",
            walls.sharp.to_string(),
        ));
    }

    out.push(MeasureRow::new(
        K::FloorCorners,
        "Floor corners",
        floor(&m.feet, &length),
    ));
    if let Some(r) = m.hollows.smallest {
        out.push(MeasureRow::new(
            K::HollowCurve,
            "Tightest hollow curve",
            format!("radius {}", length(r.radius, r.exact)),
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
            MeasureRow::new(
                K::Holes,
                "Smallest hole",
                format!("{} across, {holes}, {through}", length(h.diameter, h.exact)),
            )
        }
        None => MeasureRow::new(K::Holes, "Holes", "none"),
    });

    out.push(match m.deepest {
        Some(p) => MeasureRow::new(
            K::Pockets,
            "Deepest pocket",
            format!(
                "{} deep, {} wide",
                length_in(p.depth, unit),
                length_in(p.width, unit)
            ),
        ),
        None => MeasureRow::new(K::Pockets, "Pockets", "none"),
    });
    out.push(MeasureRow::new(
        K::LowestPoint,
        "Lowest point",
        format!("{} below the top", length_in(m.below_top, unit)),
    ));
    out
}

/// How walls meet the floor, said of `feet`.
fn floor(feet: &Corners, length: &dyn Fn(f64, bool) -> String) -> String {
    match (feet.smallest, feet.sharp) {
        (None, 0) => "none".to_string(),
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
                "Tightest wall corner: radius 6 mm, 4 of them",
                "Floor corners: sharp",
                "Smallest hole: 6 mm across, 3 holes, none through",
                "Deepest pocket: 12 mm deep, 5.75 mm wide",
                "Lowest point: 12 mm below the top",
            ]
        );
        let lines = block.measure_lines(LengthUnit::Inch);
        assert_eq!(
            lines.first().map(String::as_str),
            Some("Tightest wall corner: radius 0.2362 in, 4 of them")
        );

        let ops_3d = crate::model::load_model(&fixture("ops_3d.step"), None, None, 0.05).unwrap();
        let lines = ops_3d.measure_lines(LengthUnit::Mm);
        assert_eq!(
            lines.get(..3),
            Some(
                &[
                    "Tightest wall corner: radius 5 mm".to_string(),
                    "Sharp wall corners: 3".to_string(),
                    "Floor corners: sharp in places, elsewhere rounded, radius 4 mm".to_string(),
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
                .is_some_and(|l| l.starts_with("Tightest wall corner: radius about ")),
            "{lines:#?}"
        );
    }

    /// The panel's rows and the command line's lines say the same: each line
    /// is a row's label and value. A model not yet measured has no rows to
    /// show until it is, and measuring it gives them.
    #[test]
    fn rows_are_the_lines_and_wait_until_measured() {
        let block = crate::model::load_model(&fixture("ops_block.step"), None, None, 0.05).unwrap();
        assert_eq!(block.measured_rows(LengthUnit::Mm), None);
        let rows = block.measure_rows(LengthUnit::Mm);
        assert_eq!(block.measured_rows(LengthUnit::Mm).as_ref(), Some(&rows));
        let lines: Vec<String> = rows.iter().map(MeasureRow::line).collect();
        assert_eq!(lines, block.measure_lines(LengthUnit::Mm));
        let kinds: Vec<MeasureKind> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [
                MeasureKind::WallCorners,
                MeasureKind::FloorCorners,
                MeasureKind::Holes,
                MeasureKind::Pockets,
                MeasureKind::LowestPoint,
            ]
        );
    }

    /// A bowl's curved side rises from its floor without reaching a wall: it
    /// is said as a hollow curve, the largest round end that fits it, not as
    /// where a wall meets the floor. The profile its side is revolved from is
    /// tightest at a radius of 28.04 mm, measured along the file's own curve;
    /// ogeom's mesh of it gave about 55.7.
    #[test]
    #[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
    fn a_bowls_side_is_a_hollow_curve() {
        let bowl = crate::model::load_model(&fixture("bowl_01.step"), None, None, 0.05).unwrap();
        let lines = bowl.measure_lines(LengthUnit::Mm);
        assert!(
            lines.iter().any(|l| l == "Floor corners: none"),
            "{lines:#?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Tightest hollow curve: radius about 28.0")),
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
