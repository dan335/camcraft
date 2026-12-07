//! The chip a bit wants: thick enough not to rub, thin enough not to tear or
//! break, by the bit's diameter and the kind of material it cuts
//! ([decision 0054], [decision 0061]); in a metal, by its grade and what the
//! tool is made of too ([decision 0083]).
//!
//! One small table for wood, boards and plastics, here, and one for metals,
//! [`super::metal`], so that a later stage can put a user's own window for a
//! bit and a material in their place.
//!
//! [decision 0054]: ../../../../docs/decisions/0054-the-chip-a-tooth-takes.md
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use super::metal::{self, Metal};
use crate::job::{Grade, MaterialKind, ToolMaterial};

/// One kind of material's chart: `(diameter, least, most)` a row, all in
/// millimetres, at most one diameter deep, in order of diameter.
pub(super) type Chart = [(f64, f64, f64); 4];

/// A bit maker's published chip-load chart for solid carbide two-flute
/// spiral bits in hardwood, cutting at most one diameter deep. The chart
/// gives 1/8 in 0.003–0.005 in, 1/4 in 0.005–0.007, 3/8 in 0.006–0.008, 1/2 in
/// 0.007–0.009, here in millimetres to the hundredth.
pub(super) const HARDWOOD: Chart = [
    (3.175, 0.08, 0.13),
    (6.35, 0.13, 0.18),
    (9.525, 0.15, 0.20),
    (12.7, 0.18, 0.23),
];

/// The same maker's chart for the same series of bits in softwood: 1/8 in
/// 0.006–0.008 in, 1/4 in 0.007–0.009, 3/8 in 0.008–0.010, 1/2 in
/// 0.009–0.011.
pub(super) const SOFTWOOD: Chart = [
    (3.175, 0.15, 0.20),
    (6.35, 0.18, 0.23),
    (9.525, 0.20, 0.25),
    (12.7, 0.23, 0.28),
];

/// The same maker's chart for the same series of bits in MDF: 1/8 in
/// 0.005–0.007 in, 1/4 in 0.006–0.008, 3/8 in 0.007–0.009, 1/2 in
/// 0.008–0.010.
pub(super) const MDF: Chart = [
    (3.175, 0.13, 0.18),
    (6.35, 0.15, 0.20),
    (9.525, 0.18, 0.23),
    (12.7, 0.20, 0.25),
];

/// The same maker's chart for plywood, which gives no row for that series:
/// its two-flute straight bits in plywood, 1/8 in 0.003–0.005 in, 1/4 in
/// 0.005–0.007, 3/8 in 0.006–0.008, 1/2 in 0.007–0.009, the same figures as
/// its spirals in hardwood. Charts that give both put plywood at or a little
/// above hardwood.
pub(super) const PLYWOOD: Chart = HARDWOOD;

/// The same maker's chart for its two-flute spirals made for hard plastics:
/// 1/8 in 0.002–0.004 in, 1/4 in 0.004–0.006, 3/8 in 0.004–0.006, 1/2 in
/// 0.006–0.008.
pub(super) const HARD_PLASTIC: Chart = [
    (3.175, 0.05, 0.10),
    (6.35, 0.10, 0.15),
    (9.525, 0.10, 0.15),
    (12.7, 0.15, 0.20),
];

/// The chart for `kind`: none for a kind no chart on the same footing was
/// found for, and for a metal, whose figures are [`super::metal`]'s.
pub(super) fn chart(kind: MaterialKind) -> Option<&'static Chart> {
    match kind {
        MaterialKind::Softwood => Some(&SOFTWOOD),
        MaterialKind::Hardwood => Some(&HARDWOOD),
        MaterialKind::Plywood => Some(&PLYWOOD),
        MaterialKind::Mdf => Some(&MDF),
        MaterialKind::HardPlastic => Some(&HARD_PLASTIC),
        MaterialKind::SoftPlastic
        | MaterialKind::Steel
        | MaterialKind::Aluminium
        | MaterialKind::Brass => None,
    }
}

/// The thinnest the least chip is taken to be for any bit in wood, a board
/// or a plastic, in millimetres: three times a new carbide edge's rounding
/// of 10–15 µm (a review of edge preparation in wood cutting, Torkghashghaei
/// et al. 2023), under which an edge rubs more than it cuts. A judgement,
/// not a measured limit: none is published for wood.
pub(super) const THINNEST: f64 = 0.03;

/// The wood charts' rule for cutting deeper than a diameter: the chip load
/// at two diameters deep is cut by a quarter, and at three by half, of the
/// most. `(depth in diameters, share of the most)`, straight between, and no
/// less than half past three.
const DEEPER: [(f64, f64); 3] = [(1.0, 1.0), (2.0, 0.75), (3.0, 0.5)];

/// How deep a full-width cut, a slot, may go in wood, a board or a plastic,
/// in diameters, before its chips pack in it: practice gives an upcut bit
/// one diameter and a downcut bit half of one (bit makers' guides to upcut,
/// downcut and compression bits). A job does not say which way a bit's
/// flutes lift its chips, so the stricter, a downcut's, is the rule.
pub const SLOT_DEPTH: f64 = 0.5;

/// How deep a full-width cut may go in `kind` of material, in diameters:
/// [`SLOT_DEPTH`], or in a metal [`metal::slot_depth`].
pub fn slot_depth(kind: MaterialKind) -> f64 {
    if kind.is_metal() {
        metal::slot_depth(kind)
    } else {
        SLOT_DEPTH
    }
}

/// How the most is cut deeper than its chart's depth, in `kind` of material:
/// `(depth in diameters, share of the most)` rows.
fn deeper(kind: MaterialKind) -> &'static [(f64, f64)] {
    if kind.is_metal() {
        metal::deeper(kind)
    } else {
        &DEEPER
    }
}

/// The grade and the tool's material a window in `kind` of material is read
/// for, `grade` and `tool` as a job gives them: a steel that does not say
/// its grade taken as mild, and a tool cutting a metal that does not say
/// what it is made of taken as carbide. A wood's, a board's and a plastic's
/// charts are for carbide bits and read neither: none for both.
pub fn taken(
    kind: MaterialKind,
    grade: Option<Grade>,
    tool: Option<ToolMaterial>,
) -> (Option<Grade>, Option<ToolMaterial>) {
    if kind.is_metal() {
        (
            grade
                .filter(|g| g.kind() == kind)
                .or_else(|| kind.unsaid_grade()),
            Some(tool.unwrap_or(ToolMaterial::Carbide)),
        )
    } else {
        (None, None)
    }
}

/// Where a chip stands against a bit's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum State {
    /// Thinner than the window: the edge rubs, heats and dulls.
    Below,
    /// Within it.
    Inside,
    /// Thicker than it: tear-out, and a load the bit may not take.
    Above,
}

impl State {
    /// Its name, as a report says it.
    pub fn name(self) -> &'static str {
        match self {
            State::Below => "below",
            State::Inside => "inside",
            State::Above => "above",
        }
    }
}

/// The chips a bit of one diameter wants in one kind of material, in
/// millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// The kind of material whose chart it is.
    pub kind: MaterialKind,
    /// The grade whose figures it is, as taken ([`taken`]): a steel's, and
    /// none for any other kind.
    pub grade: Option<Grade>,
    /// What the tool it is for is made of, as taken ([`taken`]): for a
    /// metal, and none for any other kind, whose charts are for carbide.
    pub tool: Option<ToolMaterial>,
    /// The bit's diameter.
    pub diameter: f64,
    /// The thinnest chip that cuts rather than rubs.
    pub least: f64,
    /// The thickest chip, cutting no deeper than its chart does.
    pub most: f64,
}

impl Window {
    /// The window for a bit `diameter` across in `kind` of material, of
    /// `grade` where it is a steel, the bit made of `tool` where it cuts a
    /// metal, each taken as [`taken`] says where it is not given.
    ///
    /// In wood, a board or a plastic, its chart's, straight between its
    /// rows, and along its first two or last two rows past its ends, the
    /// least no thinner than [`THINNEST`] and the most no thinner than the
    /// least. In a metal, from the thinnest chip any of its sources gives
    /// such a tool at that diameter ([`metal::ForTool::least`]), no thinner
    /// than [`metal::THINNEST`], to the thickest any gives
    /// ([`metal::ForTool::most`]), no thinner than the least; where a single
    /// source gives it, from [`metal::THINNEST`] to its figure. None where
    /// no chart was found.
    pub fn for_bit(
        kind: MaterialKind,
        grade: Option<Grade>,
        tool: Option<ToolMaterial>,
        diameter: f64,
    ) -> Option<Self> {
        let (grade, tool) = taken(kind, grade, tool);
        let (least, most) = match tool {
            Some(made_of) => {
                let wants = Metal::of(kind, grade)?.for_tool(made_of);
                let most = wants.most(diameter)?;
                // One source gives one figure, a chip it recommends, and no
                // second says how much lighter a tool cuts well: from the
                // thinnest an edge cuts to it.
                let least = match wants.sources {
                    [_] => metal::THINNEST,
                    _ => wants.least(diameter)?.max(metal::THINNEST),
                };
                (least, most)
            }
            None => {
                let chart = chart(kind)?;
                let least = along(&chart.map(|(d, least, _)| (d, least)), diameter).max(THINNEST);
                (least, along(&chart.map(|(d, _, most)| (d, most)), diameter))
            }
        };
        Some(Self {
            kind,
            grade,
            tool,
            diameter,
            least,
            most: most.max(least),
        })
    }

    /// The name of the material it is for, as a person says it: a steel by
    /// its grade ("mild steel"), any other by its kind.
    pub fn material(&self) -> &'static str {
        crate::job::named(self.kind, self.grade)
    }

    /// The thickest chip cutting `depth` millimetres deep: the most, cut as
    /// the chart says past the depth it is for.
    pub fn most_at(&self, depth: f64) -> f64 {
        let deep = if self.diameter > 0.0 {
            depth / self.diameter
        } else {
            0.0
        };
        let rows = deeper(self.kind);
        let share = match (rows.first(), rows.last()) {
            (Some(&(d0, s0)), _) if deep <= d0 => s0,
            (_, Some(&(d1, s1))) if deep >= d1 => s1,
            _ => along(rows, deep),
        };
        (self.most * share).max(self.least)
    }

    /// Where a chip `chip` thick, known to within `known`
    /// ([`chip_known`](super::chip_known)), cutting `depth` deep, stands: out
    /// of the window only by more than it is known to.
    pub fn state(&self, chip: f64, depth: f64, known: f64) -> State {
        if chip < self.least - known {
            State::Below
        } else if chip > self.most_at(depth) + known {
            State::Above
        } else {
            State::Inside
        }
    }
}

/// The value at `x` of the line through `rows`, `(x, value)` in order of `x`,
/// straight between them and along the first two or last two past the ends.
pub(super) fn along(rows: &[(f64, f64)], x: f64) -> f64 {
    let at = rows
        .windows(2)
        .position(|w| matches!(w, [_, b] if x <= b.0))
        .unwrap_or(rows.len().saturating_sub(2));
    match rows.get(at..at + 2) {
        Some(&[(x0, y0), (x1, y1)]) if x1 > x0 => y0 + (y1 - y0) * (x - x0) / (x1 - x0),
        _ => rows.first().map_or(0.0, |r| r.1),
    }
}
