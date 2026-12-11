//! Two readings side by side: a reading kept to compare with and the reading
//! now, or two operations, the first against the second ([decision 0059]).
//! Each figure that is a number is set out for both, with the difference,
//! the second less the first, and where the figure is a quantity, that as a
//! share of the first. Nothing judges: a difference is a number with its
//! sign.
//!
//! [decision 0059]: ../../../../docs/decisions/0059-two-cuts-side-by-side.md

use std::time::Instant;

use super::series::{Axis, Columns, FINE};
use super::summary::Summary;
use super::{Analysis, Picked};
use crate::ui::measure::Measure;
use crate::view::scene::{Scene, clock};

/// What a figure is, as it is written and differenced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Seconds, written `m:ss`.
    Time,
    /// Millimetres, long.
    Length,
    /// Millimetres, a chip's or a depth's.
    Fine,
    /// Cubic millimetres.
    Volume,
    /// A count.
    Count,
    /// A share, from 0 to 1, written as a percentage; its difference in
    /// points.
    Share,
}

impl Unit {
    /// Whether it is a quantity, whose difference is also given as a share
    /// of the first.
    pub fn quantity(self) -> bool {
        !matches!(self, Unit::Share)
    }

    /// `v` written, in `m`'s units; signed where `signed`. A figure that
    /// writes as nothing has no sign.
    pub fn write(self, v: f64, m: Measure, signed: bool) -> String {
        let a = v.abs();
        let body = match self {
            Unit::Time => clock(a),
            Unit::Length => match m {
                Measure::Metric if a >= 1000.0 => format!("{:.2} m", a / 1000.0),
                Measure::Imperial if m.show(a) >= 12.0 => format!("{:.1} ft", m.show(a) / 12.0),
                _ => m.length(a, 1),
            },
            Unit::Fine => m.length(a, 3),
            Unit::Volume => match m {
                Measure::Metric if a < 1000.0 => format!("{a:.0} mm³"),
                Measure::Metric => format!("{:.1} cm³", a / 1000.0),
                Measure::Imperial => format!("{:.3} in³", a / 16_387.064),
            },
            Unit::Count => format!("{a:.0}"),
            Unit::Share if signed => format!("{:.0} points", 100.0 * a),
            Unit::Share => format!("{:.0}%", 100.0 * a),
        };
        format!("{}{body}", sign(v, &body, signed))
    }
}

/// The sign `v`, written as `body`, takes: none where the body is nothing,
/// as a difference that rounds away is.
pub fn sign(v: f64, body: &str, signed: bool) -> &'static str {
    let something = body
        .chars()
        .take_while(|c| !c.is_alphabetic() && *c != '³')
        .any(|c| c.is_ascii_digit() && c != '0');
    match (something, v < 0.0, signed) {
        (false, _, _) => "",
        (true, true, _) => "-",
        (true, false, true) => "+",
        (true, false, false) => "",
    }
}

/// A difference as a share of the first, signed, as a whole percentage.
pub fn percent(share: f64) -> String {
    let body = format!("{:.0}%", 100.0 * share.abs());
    format!("{}{body}", sign(share, &body, true))
}

/// One figure, by name: a section it is under, what it is, and its value
/// where it has one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quantity {
    pub section: Section,
    pub label: &'static str,
    pub unit: Unit,
    pub value: Option<f64>,
}

/// Which block of the tab a figure is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// The figures.
    Figures,
    /// Whether the path makes sense.
    Sense,
}

/// Each figure of `s` that is a number, in the order the tab gives them.
pub fn quantities(s: &Summary) -> Vec<Quantity> {
    use Section::{Figures, Sense};
    use Unit::{Count, Fine, Length, Share, Time, Volume};
    let q = |section, label, unit, value: Option<f64>| Quantity {
        section,
        label,
        unit,
        value,
    };
    #[allow(clippy::cast_precision_loss)]
    let n = |c: usize| Some(c as f64);
    let share = |part: f64, whole: f64| (whole > 0.0).then(|| part / whole);
    let chips = s.chips.as_ref();
    let all = chips.map_or(0.0, |c| c.seconds.total());
    let e = s.entries;
    let t = &s.sense;
    let air_time: f64 = t.air.iter().map(|a| a.0).sum();
    let air_length: f64 = t.air.iter().map(|a| a.1).sum();
    let [right, left, both] = t.sides;
    let sided = right + left + both;
    let turns: usize = t.turns.iter().sum();
    let read = t.read > 0;
    let sense = |v: Option<f64>| v.filter(|_| read);
    // A figure is left out, `None`, where its measure applies to nothing
    // read: entries where none went down into material, lifts that could
    // have stayed down where none lifted, which side where nothing was asked
    // to cut one way, a finish's depth where nothing finishes a surface, the
    // entry feeds where nothing is fed at them.
    let entered = e.helix + e.ramp + e.straight > 0;
    let only = |applies: bool, v: Option<f64>| v.filter(|_| applies);
    vec![
        q(Figures, "time", Time, Some(s.time)),
        q(Figures, "at the feeds asked", Time, s.asked),
        q(Figures, "fed", Length, Some(s.fed)),
        q(Figures, "in the stock", Time, s.material),
        q(Figures, "in air", Time, s.air()),
        q(
            Figures,
            "thin",
            Share,
            chips.and_then(|c| share(c.seconds.below, all)),
        ),
        q(
            Figures,
            "in the window",
            Share,
            chips.and_then(|c| share(c.seconds.inside, all)),
        ),
        q(
            Figures,
            "thick",
            Share,
            chips.and_then(|c| share(c.seconds.above, all)),
        ),
        q(
            Figures,
            "largest chip",
            Fine,
            chips.and_then(|c| c.largest.map(|l| l.0)),
        ),
        q(Figures, "deepest", Fine, s.deepest),
        q(
            Figures,
            "full width",
            Length,
            s.deepest.map(|_| s.full_width),
        ),
        q(Figures, "down a helix", Count, only(entered, n(e.helix))),
        q(Figures, "down a ramp", Count, only(entered, n(e.ramp))),
        q(
            Figures,
            "straight down",
            Count,
            only(entered, n(e.straight)),
        ),
        q(Figures, "lifts", Count, n(s.lifts)),
        q(Figures, "removed", Volume, Some(s.removed)),
        q(Sense, "entries", Count, only(t.entries > 0, n(t.entries))),
        q(
            Sense,
            "under its body",
            Count,
            only(t.entries > 0, n(t.starved)),
        ),
        q(Sense, "fed in air", Time, sense(Some(air_time))),
        q(Sense, "fed in air, far", Length, sense(Some(air_length))),
        q(
            Sense,
            "fed down to meet",
            Time,
            only(t.entries > 0, Some(t.above_seconds)),
        ),
        q(Sense, "lifts", Count, sense(n(t.lifts))),
        q(
            Sense,
            "could stay down",
            Count,
            only(t.lifts > 0, n(t.needless)),
        ),
        q(
            Sense,
            "their time",
            Time,
            only(t.lifts > 0, Some(t.needless_seconds)),
        ),
        q(
            Sense,
            "climb",
            Share,
            only(t.directed > 0, share(right, sided)),
        ),
        q(
            Sense,
            "conventional",
            Share,
            only(t.directed > 0, share(left, sided)),
        ),
        q(
            Sense,
            "both sides",
            Share,
            only(t.directed > 0, share(both, sided)),
        ),
        q(
            Sense,
            "passes against",
            Count,
            only(t.directed > 0, n(t.against)),
        ),
        q(Sense, "turns back", Count, sense(n(turns))),
        q(Sense, "slowing", Time, sense(t.slowing)),
        q(
            Sense,
            "finish past half",
            Length,
            only(t.finishing > 0, Some(t.deeper_than_half.length)),
        ),
        q(
            Sense,
            "finish past bit",
            Length,
            only(t.finishing > 0, Some(t.deeper_than_bit.length)),
        ),
        q(
            Sense,
            "entry feeds",
            Share,
            only(t.entry_moves > 0, share(t.entry_feed, t.in_material)),
        ),
    ]
}

/// One figure for two readings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub section: Section,
    pub label: &'static str,
    pub unit: Unit,
    pub first: Option<f64>,
    pub second: Option<f64>,
}

impl Row {
    /// The second less the first, where both have it.
    pub fn difference(&self) -> Option<f64> {
        Some(self.second? - self.first?)
    }

    /// The difference as a share of the first, where it is a quantity and the
    /// first is not nothing.
    pub fn share(&self) -> Option<f64> {
        let first = self.first.filter(|f| f.abs() > 1e-12)?;
        self.unit.quantity().then_some(self.difference()? / first)
    }
}

/// Each figure of `first` and `second`, side by side.
pub fn rows(first: &Summary, second: &Summary) -> Vec<Row> {
    quantities(first)
        .into_iter()
        .zip(quantities(second))
        .map(|(a, b)| Row {
            section: a.section,
            label: a.label,
            unit: a.unit,
            first: a.value,
            second: b.value,
        })
        // One that applies to neither is left out; to one, the other shows a
        // dash.
        .filter(|r| r.first.is_some() || r.second.is_some())
        .collect()
}

/// A reading of the tab kept to compare others with: what it read and every
/// figure, and its graphs' columns, [`FINE`] of them over its own time, to
/// be gathered to whatever width they are drawn at.
#[derive(Debug, Clone)]
pub struct Kept {
    /// Its operations, by name, and the setup they are in.
    pub label: String,
    /// When it was kept.
    pub at: Instant,
    /// Its figures.
    pub summary: Summary,
    /// How long its operations take, in seconds.
    pub length: f64,
    /// Its graphs' columns over that time.
    pub fine: Columns,
}

impl Kept {
    /// Keep what `analysis` of `scene`, setup `setup`, reads now.
    pub fn of(analysis: &Analysis, scene: &Scene, setup: &str) -> Self {
        let names: Vec<String> = analysis
            .axis
            .sections
            .iter()
            .filter_map(|s| {
                scene
                    .ops
                    .get(s.op)
                    .map(|o| format!("{}. {}", s.op + 1, o.name))
            })
            .collect();
        Self::new(
            format!("{} in {setup}", names.join(", ")),
            analysis.summary.clone(),
            &analysis.axis,
            scene,
        )
    }

    /// Keep `summary`, what the operations on `axis` of `scene` come to,
    /// called `label`, with their graphs' columns.
    pub fn new(label: String, summary: Summary, axis: &Axis, scene: &Scene) -> Self {
        Self {
            label,
            at: Instant::now(),
            summary,
            length: axis.length,
            fine: Columns::of(scene, axis, FINE),
        }
    }
}

/// Whether two operations are read side by side: picked so, and exactly two
/// read.
pub fn side_by_side(picked: &Picked, count: usize) -> bool {
    picked.side_by_side && picked.ops(count).len() == 2
}
