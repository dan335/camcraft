//! Drilling: holes from picked round edges, and a plunge down each.
//!
//! A hole is picked by its rim, the round edge where it meets the top of the part.
//! Pick its bottom rim as well and it is drilled to there; otherwise it is drilled
//! to the bottom its caller gives for the rim: the hole's own, where its wall ends,
//! or the operation's bottom height
//! where that is set. Each hole is a pass of its own: a link to just
//! above it, plunges down (in pecks, when asked, backing out to clear chips between
//! them), and a retract. So the linker, simulator and checks treat a drilled hole
//! as they treat anything else, and a post that knows canned cycles can write each
//! hole as one line instead ([`Hole`] carries what it needs).

use glam::{DVec2, DVec3, dvec3};

use crate::path::toolpath::{Facts, Lay, MoveRole, Toolpath};
use crate::setup::features::Chain;
use crate::strategy::nesting::take_nearest;
use crate::strategy::{StrategyError, check};

/// How far above a hole's top a drill starts feeding, and backs out to between
/// pecks: the R plane of a canned cycle.
pub const RETRACT_GAP: f64 = 2.0;

/// How far above the bottom of the last peck the tool comes back down to at
/// the plunge feed, in millimetres.
const PECK_GAP: f64 = 0.5;

/// The most pecks down one hole.
const MOST_PECKS: u32 = 10_000;

/// One hole to drill, in the setup's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// Where its axis is.
    pub at: DVec2,
    /// The height it starts at: its rim.
    pub top: f64,
    /// The height the drill's tip goes down to.
    pub bottom: f64,
    /// Its radius, from the picked rim.
    pub radius: f64,
}

impl Hole {
    /// The height a drill feeds down from and backs out to: the R plane.
    pub fn retract(&self) -> f64 {
        self.top + RETRACT_GAP
    }
}

/// How each hole is drilled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillParams {
    /// Depth of each peck; the whole depth at once when `None`.
    pub peck: Option<f64>,
    /// Feed down into the hole, in mm/min.
    pub feed: f64,
    /// Feed back out, in mm/min.
    pub retract_feed: f64,
}

/// Why picked edges are not holes.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HoleError {
    /// Nothing was picked.
    #[error("pick the round edge at the top of each hole to drill")]
    NothingPicked,
    /// A picked edge is not round.
    #[error("edge {edge} of '{model}' is not round, so it is not a hole's rim")]
    NotRound {
        /// The model.
        model: String,
        /// Its number there.
        edge: u32,
    },
    /// A picked rim is not level, so its hole does not run straight down.
    #[error("the hole at edge {edge} of '{model}' is not vertical in this setup")]
    NotVertical {
        /// The model.
        model: String,
        /// Its number there.
        edge: u32,
    },
    /// A hole would be drilled upward, or not at all.
    #[error("the hole at ({x:.3}, {y:.3}) has its bottom at or above its top")]
    NoDepth {
        /// Where.
        x: f64,
        /// Where.
        y: f64,
    },
}

/// The holes picked rims make, in the order first picked: one per axis, from its
/// highest rim to its lowest, or, when the rims picked of it are all at one
/// height, as both edges of a counterbore's floor are, to the lowest `bottom`
/// gives for them.
///
/// `circle` gives each chain's circle, centre and radius, in the setup's frame;
/// `bottom`, how far down a hole picked by that rim alone goes; `tol` is how
/// close two rims' axes must be to be one hole's, and two rims' heights to be
/// one.
pub fn holes(
    chains: &[Chain],
    circle: impl Fn(&Chain) -> Option<(DVec3, f64)>,
    bottom: impl Fn(&Chain) -> f64,
    tol: f64,
) -> Result<Vec<Hole>, HoleError> {
    if chains.is_empty() {
        return Err(HoleError::NothingPicked);
    }
    // Each axis, with the heights of its rims, the widest radius, and the lowest
    // a rim of it alone goes down to.
    let mut axes: Vec<(DVec2, Vec<f64>, f64, f64)> = Vec::new();
    for chain in chains {
        let Some((centre, radius)) = circle(chain) else {
            return Err(HoleError::NotRound {
                model: chain.model.clone(),
                edge: chain.edge,
            });
        };
        let level = chain
            .points
            .iter()
            .all(|p| (p.z - centre.z).abs() <= tol.max(1e-6));
        if !level {
            return Err(HoleError::NotVertical {
                model: chain.model.clone(),
                edge: chain.edge,
            });
        }
        let at = centre.truncate();
        let down = bottom(chain);
        match axes.iter_mut().find(|(a, _, _, _)| a.distance(at) <= tol) {
            Some((_, zs, r, low)) => {
                zs.push(centre.z);
                *r = r.max(radius);
                *low = low.min(down);
            }
            None => axes.push((at, vec![centre.z], radius, down)),
        }
    }
    axes.into_iter()
        .map(|(at, zs, radius, bottom)| {
            let top = zs.iter().copied().fold(f64::MIN, f64::max);
            let low = zs.iter().copied().fold(f64::MAX, f64::min);
            let bottom = if top - low > tol.max(1e-6) {
                low
            } else {
                bottom
            };
            if bottom >= top {
                return Err(HoleError::NoDepth { x: at.x, y: at.y });
            }
            Ok(Hole {
                at,
                top,
                bottom,
                radius,
            })
        })
        .collect()
}

/// `holes` in drilling order: the first, then always the nearest not yet drilled.
/// Ties go to the earlier, so the order does not depend on anything but the holes.
pub fn nearest_first(holes: &[Hole]) -> Vec<Hole> {
    let mut left: Vec<Hole> = holes.to_vec();
    let mut out = Vec::with_capacity(left.len());
    let mut at = match left.first() {
        Some(h) => h.at,
        None => return out,
    };
    while let Some(h) = take_nearest(&mut left, |h| h.at.distance_squared(at)) {
        at = h.at;
        out.push(h);
    }
    out
}

/// What a drilling operation did, as a report: what was asked and what came
/// of it. A program is posted from the operation's path, the holes it holds,
/// never from this.
#[derive(Debug, Clone, PartialEq)]
pub struct DrillReport {
    /// The holes, in the order drilled.
    pub holes: Vec<Hole>,
    /// Those of [`holes`](Self::holes) not drilled, by their index there:
    /// where the rest of the tool could not go down them.
    pub undrilled: Vec<usize>,
    /// Depth of each peck, if it pecked.
    pub peck: Option<f64>,
    /// Seconds to pause at the bottom, if asked.
    pub dwell: Option<f64>,
    /// Feed down into each hole, in mm/min.
    pub feed: f64,
}

/// What the pass down the `i`-th hole drilled is: that hole, among the
/// operation's holes in the order they are drilled ([`DrillReport::holes`]),
/// neither over the part nor round it at a level. Its material is all round
/// it, so it has no side, and as a ring it is neither open nor closed: a hole
/// goes down and back up the same line, and is told neither. It starts clear
/// of the part, at its R plane ([`Hole::retract`]), [`RETRACT_GAP`] over its
/// rim, and feeds from there.
pub fn hole_facts(i: usize) -> Facts {
    Facts {
        lay: Some(Lay::Other),
        target: u32::try_from(i).ok(),
        starts_clear: Some(true),
        ..Facts::none()
    }
}

/// A plunge down each hole, in order, each a pass the linker joins, told
/// which hole it is ([`hole_facts`]).
pub fn drill(holes: &[Hole], params: &DrillParams) -> Result<Toolpath, StrategyError> {
    for (name, v) in [("feed", params.feed), ("retract feed", params.retract_feed)] {
        check(name, v)?;
    }
    if let Some(p) = params.peck {
        check("peck", p)?;
    }
    let mut path = Toolpath::new();
    for (i, h) in holes.iter().enumerate() {
        let (x, y) = (h.at.x, h.at.y);
        let r = h.retract();
        path.link_to(dvec3(x, y, r), params.feed, hole_facts(i))?;
        // As many pecks as the hole needs, and no more than so many.
        let pecks = params.peck.map_or(1.0, |p| ((h.top - h.bottom) / p).ceil());
        if pecks.is_nan() || pecks > f64::from(MOST_PECKS) {
            return Err(StrategyError::BadParameter {
                name: "peck",
                value: params.peck.unwrap_or(f64::NAN),
            });
        }
        let mut depth = h.top;
        for _ in 0..MOST_PECKS {
            depth = match params.peck {
                Some(p) => (depth - p).max(h.bottom),
                None => h.bottom,
            };
            path.feed_to(dvec3(x, y, depth), MoveRole::Plunge, params.feed)?;
            path.feed_to(dvec3(x, y, r), MoveRole::Retract, params.retract_feed)?;
            if depth <= h.bottom {
                break;
            }
            // Back down to just above the last peck, and on from there.
            path.feed_to(
                dvec3(x, y, (depth + PECK_GAP).min(r)),
                MoveRole::Plunge,
                params.feed,
            )?;
        }
    }
    Ok(path)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests;
