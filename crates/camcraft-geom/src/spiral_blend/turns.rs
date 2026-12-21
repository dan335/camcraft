//! A band's turns, as they are kept: the levels of its blend whose lines are
//! the turns, no two neighbours farther apart than the stepover anywhere,
//! and what the ways of finding them share ([`super::slope`] finds them).

use glam::DVec3;

use super::SpiralBand;
use crate::isoline::IsoLine;
use crate::trigrid::TriSurface;

/// How near the stepover a step's widest gap is closed in on, as a share of
/// it.
pub const WITHIN: f64 = 0.01;

/// How many turns a band holds at the most.
pub(super) const MAX_TURNS: usize = 20_000;

/// Triangles whose smallest angle is less than this, in radians, are not
/// asked their gradient where a better shaped one is crossed: 20°.
pub(super) const SHAPED: f64 = 0.349;

/// Where a band's turns end.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    /// On its far border, where the blend is one: the border as a line.
    Border(IsoLine),
    /// Round its peak, where what is left inside the last turn is narrower
    /// than a stepover across.
    Peak,
}

/// A band's turns ([`super::slope_turns`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turns {
    /// The blend's level at each knot of the count of turns, `per_turn` a
    /// turn, the first the start border's.
    pub levels: Vec<f64>,
    /// Each whole turn's lines: one closed line each, where all is well.
    pub lines: Vec<Vec<IsoLine>>,
    /// How many lines were drawn to find the levels.
    pub drawn: u32,
    /// On a disc, how far the farthest vertex inside the last turn is from
    /// it.
    pub left: f64,
    /// Whether the turns stopped short of their end: the blend has no
    /// slope to count them by, or they are more than a band holds.
    pub stuck: bool,
    /// How many levels there are to a turn: the knots of the count of
    /// turns, `lines` holding only the whole turns'.
    pub per_turn: usize,
}

/// The points of `lines`, each closed.
pub(super) fn points(lines: &[IsoLine]) -> Vec<Vec<DVec3>> {
    lines
        .iter()
        .map(|l| l.points.iter().map(|m| m.at).collect())
        .collect()
}

/// How far the farthest of `band`'s vertices above `level` is from `line`,
/// the line at that level; asked only where the peak, `peak`, is within a
/// stepover of the line, and otherwise infinite.
pub(super) fn left_inside(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    (level, line): (f64, &[Vec<DVec3>]),
    (peak, stepover): (u32, f64),
) -> f64 {
    let near = super::Near::new(line, 0.5 * stepover);
    let Some(top) = surface.point(peak) else {
        return f64::INFINITY;
    };
    if near.distance(top) > stepover {
        return f64::INFINITY;
    }
    band.nodes
        .iter()
        .filter(|&&n| d.get(n as usize).is_some_and(|&v| v > level))
        .filter_map(|&n| surface.point(n))
        .map(|p| near.distance(p))
        .fold(0.0, f64::max)
}
