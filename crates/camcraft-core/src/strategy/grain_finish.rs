//! Grain finishing ([decision 0067]): lines along the stock's grain, back and
//! forth, over the gentle ground, and round each steeper ring of ground a 3D
//! spiral of its own, as a bowl's inside is commonly cut with a bowl bit:
//! its bottom across in passes with the grain, then round along its walls,
//! the pass round running over the ends of the passes across.
//!
//! # How the pieces fit, in the order they happen
//!
//! - **The split** ([`slope::gentler_than`]): the ground gentler than the
//!   split angle, its edge a level line of the slope of the surface the
//!   tool's tip rides, over the area the 3D spiral cuts.
//! - **The gentle ground** is that, less every piece of it narrower
//!   than the tool: gentle ground the tool cannot pass across with room to
//!   spare between steep ground, or between it and the area's edge, as a
//!   bowl's narrow rim, is cut by the turns going round, along itself. And
//!   with every steep knoll: a steep piece with no hole that does not reach
//!   the area's edge goes round nothing, and the lines go over it.
//! - **The steep rings** are the rest of the steep ground, each one piece
//!   with one hole, the gentle ground it goes round. A steep piece that is no
//!   ring (a wall along one side only, a bank across from edge to edge, a
//!   ring with gentle ground on its slope as well as inside it) is refused,
//!   saying where: one spiral goes round one ring.
//! - **The lines** ([`parallel_strips`]): along the grain, a stepover times
//!   the split's cosine apart seen from above, so no more than a stepover
//!   apart along ground as steep as the split; strip by strip, so each pass
//!   goes on to its neighbour on the same side, never across what lies
//!   between two spans of one line; back and forth. The tool's centre runs
//!   to the split's edge and no further.
//! - **The turns** ([`spiral_3d_finish`]): each steep ring, the smallest
//!   first, a 3D spiral over it alone, which starts once round its inner
//!   border, the split's edge: over the lines' ends and the links between
//!   them, the turn along the edge never farther than a stepover from the
//!   line beside it, so the stepover holds across the seam with nothing
//!   reaching past it.
//!
//! # What it refuses
//!
//! Steep ground that is no ring ([`Refused::NotRing`]), in the report, the
//! whole operation cutting nothing; and, as a 3D spiral does, a ring whose
//! ground is no chain it can cut ([`spiral_3d::Refusal`]). The stock giving
//! no grain is the run's to refuse ([`Refused::NoGrain`]).
//!
//! [decision 0067]: ../../../../docs/decisions/0067-grain-finish.md

use camcraft_geom::contour::Region;
use glam::DVec2;

use crate::control::Watch;
use crate::cutter::surfaces::Seat;
use crate::cutter::tool::ToolProfile;
use crate::path::toolpath::Toolpath;
use crate::strategy::lay::{LayParams, LayReport};
use crate::strategy::parallel::{ParallelParams, parallel_strips};
use crate::strategy::spiral_3d::{Spiral3dParams, Spiral3dReport, spiral_3d_finish};
use crate::strategy::{StrategyError, check, slope};

/// How to lay out a grain finish.
#[derive(Debug, Clone, PartialEq)]
pub struct GrainFinishParams {
    /// The most two neighbouring passes are apart along the surface, lines
    /// or turns, in millimetres.
    pub stepover: f64,
    /// Chordal tolerance, in millimetres.
    pub tolerance: f64,
    /// Cutting feed, in mm/min.
    pub feed: f64,
    /// Largest Z drop, in millimetres, that may be cut rather than linked.
    pub max_cut_step: f64,
    /// The slope from level, in radians, below which the ground is cut by
    /// lines and above which by turns.
    pub split: f64,
    /// A unit vector along the stock's grain, seen from above.
    pub grain: DVec2,
    /// Whether the turns go anticlockwise round, seen from above.
    pub anticlockwise: bool,
    /// The lowest the surface goes: the operation's Bottom, where it is cut.
    pub bottom: f64,
    /// The most grid nodes the split's grid and each ring's ground may have.
    pub max_nodes: u32,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for GrainFinishParams {
    fn default() -> Self {
        let spiral = Spiral3dParams::default();
        Self {
            stepover: spiral.stepover,
            tolerance: spiral.tolerance,
            feed: spiral.feed,
            max_cut_step: spiral.max_cut_step,
            split: crate::job::GRAIN_SPLIT.to_radians(),
            grain: DVec2::X,
            anticlockwise: spiral.anticlockwise,
            bottom: spiral.bottom,
            max_nodes: spiral.max_nodes,
            watch: Watch::default(),
        }
    }
}

/// Why a grain finish cut nothing: said in the run's checks.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    /// The stock does not say which way its grain runs.
    NoGrain,
    /// The setup's places stand their layouts' grain different ways, as
    /// places turned differently do, so there is no one way to cut along it.
    GrainDiffers,
    /// A piece of the steep ground is no ring round gentler ground.
    NotRing {
        /// Where, seen from above: the piece's least and greatest corner.
        within: (DVec2, DVec2),
        /// The middle of its smallest edge, seen from above: its odd hole,
        /// where it has one.
        at: DVec2,
        /// How many edges the piece has: one where it is a wall along one
        /// side, or the whole area; three or more where gentle ground lies
        /// on its slope as well as inside it.
        edges: usize,
        /// The split, in degrees.
        split: f64,
    },
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.said(crate::say::Lengths::MM))
    }
}

impl Refused {
    /// Why, as a person reads it, its places said in `u`.
    pub fn said(&self, u: crate::say::Lengths) -> String {
        match self {
            Refused::NoGrain => {
                "Grain finish cuts along the grain, and the stock does not say which way its \
                 grain runs. Set the grain in the stock's material; a metal has none, so \
                 finish it with 3D spiral."
                    .into()
            }
            Refused::GrainDiffers => {
                "Grain finish cuts along the grain, and this setup's places stand the grain \
                 different ways, so no one way runs along it in all of them. Turn the places \
                 alike, or give each its own setup."
                    .into()
            }
            Refused::NotRing {
                within: (lo, hi),
                split,
                ..
            } => format!(
                "Grain finish cannot cut this with a split of {split:.1}°: the steep ground \
                 between {} and {} does not go all the way round one patch of gentler ground. \
                 Try another split angle, or a boundary that keeps to one wall.",
                format_args!("X{} Y{}", u.number(lo.x, 1), u.number(lo.y, 1)),
                format_args!("X{} Y{}", u.number(hi.x, 1), u.number(hi.y, 1))
            ),
        }
    }
}

/// What laying out a grain finish found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GrainFinishReport {
    /// Passes cut: the lines' and each ring's.
    pub passes: u64,
    /// What laying the lines found; its passes the lines'.
    pub lines: LayReport,
    /// Each steep ring's 3D spiral, in the order cut: one spiral for each
    /// separate piece of its ground.
    pub rings: Vec<Spiral3dReport>,
    /// Steep knolls the lines went over.
    pub knolls: u64,
    /// Why it cut nothing, where it refused.
    pub refused: Option<Refused>,
}

/// The grain finish over `area`, where the tool's centre may go: the lines,
/// then each ring's spiral, each pass after a [`MoveRole::Link`] for the
/// linker; or, where it refuses ([`Refused`]), no path and the report saying
/// why.
///
/// [`MoveRole::Link`]: crate::path::toolpath::MoveRole::Link
pub fn grain_finish(
    seat: &Seat<'_>,
    area: &Region,
    params: &GrainFinishParams,
) -> Result<(Toolpath, GrainFinishReport), StrategyError> {
    check("stepover", params.stepover)?;
    check("tolerance", params.tolerance)?;
    check("feed", params.feed)?;
    check("max_cut_step", params.max_cut_step)?;
    let level_to_upright = params.split > 0.0 && params.split < std::f64::consts::FRAC_PI_2;
    if !level_to_upright {
        return Err(StrategyError::BadParameter {
            name: "split",
            value: params.split,
        });
    }
    let mut report = GrainFinishReport::default();
    if area.is_empty() {
        return Ok((Toolpath::new(), report));
    }
    let (gentle, rings, knolls) = split(seat, area, params)?;
    report.knolls = knolls;
    let rings = match rings {
        Ok(rings) => rings,
        Err(refused) => {
            report.refused = Some(refused);
            return Ok((Toolpath::new(), report));
        }
    };
    params.watch.check()?;
    // The lines, a stepover apart along ground as steep as the split.
    let lines = ParallelParams {
        angle: params.grain.y.atan2(params.grain.x),
        feed: params.feed,
        lay: LayParams {
            seed: params.stepover * params.split.cos(),
            tolerance: params.tolerance,
            max_cut_step: params.max_cut_step,
        },
        watch: params.watch.part(0.1, 0.3),
    };
    let (mut path, lay) = parallel_strips(seat, &gentle, &lines)?;
    report.passes = lay.passes;
    report.lines = lay;
    let share = |k: usize| f64::from(u32::try_from(k).unwrap_or(u32::MAX));
    let count = share(rings.len().max(1));
    for (k, ring) in rings.iter().enumerate() {
        let spiral = Spiral3dParams {
            stepover: params.stepover,
            tolerance: params.tolerance,
            feed: params.feed,
            max_cut_step: params.max_cut_step,
            outward: true,
            anticlockwise: params.anticlockwise,
            bottom: params.bottom,
            max_nodes: params.max_nodes,
            watch: params.watch.part(
                0.3 + 0.7 * share(k) / count,
                0.3 + 0.7 * share(k + 1) / count,
            ),
            ..Default::default()
        };
        let (turns, r) = spiral_3d_finish(seat, ring, &spiral)?;
        path.append_path(&turns)?;
        report.passes += r.passes;
        report.rings.push(r);
    }
    Ok((path, report))
}

/// The gentle ground, knolls and all; the steep rings, the smallest first,
/// or why the steep ground is no rings; and how many knolls there were.
type Split = (Region, Result<Vec<Region>, Refused>, u64);

/// The gentle ground of `area` and its steep rings ([`Split`]).
fn split(
    seat: &Seat<'_>,
    area: &Region,
    params: &GrainFinishParams,
) -> Result<Split, StrategyError> {
    let radius = seat.tool().max_radius();
    // Offsets drawn to the tolerance, as an area's edge is ([`with_edge`]).
    //
    // [`with_edge`]: crate::strategy::with_edge
    let arc = 0.1 * params.tolerance;
    // Found a tool's radius past the area, so that what is narrower than the
    // tool is judged by the ground beyond the area's edge too: past the part,
    // where the tool falls, nothing is gentle; past a boundary drawn across
    // gentle ground, the ground goes on.
    let gentler = slope::gentler_than(
        seat,
        &area.offset(radius, arc),
        params.stepover,
        params.split,
        params.max_nodes,
        &params.watch.part(0.0, 0.1),
    )?;
    // Gentle ground narrower than the tool is the turns'.
    let gentle = gentler
        .offset(-radius, arc)
        .offset(radius, arc)
        .intersection(area)?;
    let steep = area.difference(&gentle)?;
    // Within a tolerance of the area's edge.
    let edge = area.difference(&area.offset(-params.tolerance, arc))?;
    let least = params.tolerance * params.tolerance;
    let mut rings = Vec::new();
    let mut knolls = Vec::new();
    let mut refused = None;
    for piece in steep.pieces() {
        let reaches = piece.intersection(&edge)?.area() > least;
        match piece.rings().len() {
            1 if !reaches => knolls.push(piece),
            2 => rings.push(piece),
            edges => {
                refused.get_or_insert(Refused::NotRing {
                    within: piece.bounds().unwrap_or_default(),
                    at: smallest_edge_middle(&piece),
                    edges,
                    split: params.split.to_degrees(),
                });
            }
        }
    }
    let knolled = u64::try_from(knolls.len()).unwrap_or(u64::MAX);
    let gentle = if knolls.is_empty() {
        gentle
    } else {
        knolls.push(gentle);
        Region::union_all(&knolls)?
    };
    rings.sort_by(|a, b| a.area().total_cmp(&b.area()));
    Ok((gentle, refused.map_or(Ok(rings), Err), knolled))
}

/// The middle of `piece`'s smallest edge, seen from above: where a refused
/// piece is said to be, its odd hole where it has one.
fn smallest_edge_middle(piece: &Region) -> DVec2 {
    piece
        .rings()
        .iter()
        .min_by(|a, b| a.signed_area().abs().total_cmp(&b.signed_area().abs()))
        .map(|r| {
            let p = r.points();
            let n = f64::from(u32::try_from(p.len().max(1)).unwrap_or(u32::MAX));
            p.iter().copied().sum::<DVec2>() / n
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests;
