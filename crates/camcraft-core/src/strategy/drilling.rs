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
//!
//! Pecks are as asked ([`DrillParams::peck`]), each backing out of the hole, or
//! chosen for each hole by how deep it is ([`DrillParams::by_depth`],
//! [decision 0083] stage 7): none to [`PLAIN_DEPTH`] diameters deep, pecks that
//! back off [`CHIP_BREAK`] to break the chip without leaving the hole to
//! [`CHIP_BREAK_DEPTH`], and pecks that back out of it past that.
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use glam::{DVec2, DVec3, dvec3};

use crate::path::rate::{Rate, RatedPath};
use crate::path::toolpath::{Facts, FeedKind, Lay, MoveRole, Toolpath};
use crate::setup::features::Chain;
use crate::strategy::nesting::take_nearest;
use crate::strategy::{StrategyError, check};

/// How far above a hole's top a drill starts feeding, and backs out to between
/// pecks: the R plane of a canned cycle.
pub const RETRACT_GAP: f64 = 2.0;

/// How far above the bottom of the last peck the tool comes back down to,
/// after backing out of the hole, before it feeds again, in millimetres: in
/// what controls' peck cycles leave (one control's is 0.25 mm unless set),
/// and enough over the bottom for chips fallen back into the hole.
pub const PECK_GAP: f64 = 0.5;

/// The most pecks down one hole.
const MOST_PECKS: u32 = 10_000;

/// How deep a hole is drilled at once, with no pecks, where pecks are chosen
/// by its depth: three diameters, where a machining trade association says
/// to start pulling out (3 to 4) and below which a university lab's figures
/// hold (decision 0083, stage 7).
pub const PLAIN_DEPTH: f64 = 3.0;

/// How deep a hole is drilled with pecks that only break the chip, backing
/// off [`CHIP_BREAK`] and staying in the hole, where pecks are chosen by its
/// depth: five diameters. Deeper, each peck backs out of the hole to clear
/// its chips.
pub const CHIP_BREAK_DEPTH: f64 = 5.0;

/// How far a peck that breaks the chip backs off before going on down, in
/// millimetres: between what controls' chip-breaking cycles back off
/// (0.25 mm to 2.5 mm), short, as only stopping the feed breaks the chip.
pub const CHIP_BREAK: f64 = 0.5;

/// How deep each peck goes where pecks are chosen by a hole's depth and the
/// operation gives no depth: one diameter, the least a trade association
/// gives after the first peck, a university lab's with flood coolant and a
/// tool maker's for carbide in pre-hardened steel.
pub const PECK_DIAMETERS: f64 = 1.0;

/// How far past its point a new drilling operation takes a drill out of a
/// hole through, in millimetres, so the whole of its diameter is out:
/// camcraft's own figure, no handbook giving one (decision 0083, stage 7).
pub const BREAK_THROUGH: f64 = 1.0;

/// One hole to drill, in the setup's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// Where its axis is.
    pub at: DVec2,
    /// The height it starts at: its rim.
    pub top: f64,
    /// The height the drill starts drilling from: its rim, or the top of the
    /// stock over it where stock is left over the rim
    /// (`run::operation::drilled_from_the_stock`). Its R plane is
    /// [`RETRACT_GAP`] over this, and its pecks are counted down from it.
    pub start: f64,
    /// The height the drill's tip goes down to.
    pub bottom: f64,
    /// Its radius, from the picked rim.
    pub radius: f64,
    /// Whether it opens at its bottom, its wall ending at a face that looks
    /// down, out of the part: a hole through, which a drill breaks out of.
    pub through: bool,
}

impl Hole {
    /// The height a drill feeds down from and backs out to: the R plane,
    /// [`RETRACT_GAP`] over where it starts.
    pub fn retract(&self) -> f64 {
        self.start + RETRACT_GAP
    }

    /// How deep it is drilled from where it starts, in millimetres.
    pub fn depth(&self) -> f64 {
        self.start - self.bottom
    }
}

/// How each hole is drilled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillParams {
    /// Depth of each peck, backing out of the hole between; the whole depth
    /// at once when `None`. Where pecks are chosen by depth, the depth of
    /// each, one [`PECK_DIAMETERS`] where `None`.
    pub peck: Option<f64>,
    /// Pecks chosen for each hole by its depth in diameters of the tool, this
    /// across: see the module. `None` pecks every hole as `peck` says.
    pub by_depth: Option<f64>,
}

/// The feeds a hole is drilled at, each as the path says a feed: how it is
/// worked out in a strategy's own path, in mm/min once feeds are written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillFeeds<F = f64> {
    /// Down into the hole.
    pub down: F,
    /// Back out.
    pub out: F,
}

impl DrillFeeds<Rate> {
    /// As the operation gives them.
    pub const SET: Self = Self {
        down: Rate::PLUNGE,
        out: Rate::RETRACT,
    };
}

/// How one hole is pecked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pecks {
    /// Down to its bottom at once.
    None,
    /// Down this far at a time, backing off [`CHIP_BREAK`] between to break
    /// the chip, staying in the hole.
    BreakChip(f64),
    /// Down this far at a time, backing out of the hole between, to the R
    /// plane, to clear its chips, and back down to [`PECK_GAP`] over the
    /// last peck as the second says, to feed on from there.
    Out(f64, Back),
}

/// How a peck that backs out of the hole comes back down it, to just above
/// where it had drilled to: through a hole already drilled, so through air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    /// At the feed down into the hole, as pecks asked by their depth alone
    /// always have.
    Fed,
    /// At rapid, as a peck cycle comes back down, where pecks are chosen by
    /// each hole's depth: at a metal's feeds a fed return is minutes of air.
    Rapid,
}

impl DrillParams {
    /// Whether every figure it gives is usable: finite and more than
    /// nothing.
    fn check(&self) -> Result<(), StrategyError> {
        if let Some(p) = self.peck {
            check("peck", p)?;
        }
        if let Some(d) = self.by_depth {
            check("tool diameter", d)?;
        }
        Ok(())
    }

    /// How `hole` is pecked.
    pub fn pecks(&self, hole: &Hole) -> Pecks {
        let Some(d) = self.by_depth else {
            return self.peck.map_or(Pecks::None, |p| Pecks::Out(p, Back::Fed));
        };
        let deep = hole.depth() / d;
        let step = self.peck.unwrap_or(PECK_DIAMETERS * d);
        if deep <= PLAIN_DEPTH + 1e-9 {
            Pecks::None
        } else if deep <= CHIP_BREAK_DEPTH + 1e-9 {
            Pecks::BreakChip(step)
        } else {
            Pecks::Out(step, Back::Rapid)
        }
    }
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

/// One hole's axis as its picked rims gather on it ([`holes`]).
struct Axis {
    /// Where it is.
    at: DVec2,
    /// The heights of its rims.
    heights: Vec<f64>,
    /// The widest of their radii.
    radius: f64,
    /// How far down each rim of it alone goes, and whether it opens there.
    downs: Vec<(f64, bool)>,
}

/// The holes picked rims make, in the order first picked: one per axis, from its
/// highest rim to its lowest, or, when the rims picked of it are all at one
/// height, as both edges of a counterbore's floor are, to the lowest `bottom`
/// gives for them.
///
/// `circle` gives each chain's circle, centre and radius, in the setup's frame;
/// `bottom`, how far down a hole picked by that rim alone goes, and whether
/// it opens there ([`Hole::through`]); `tol` is how close two rims' axes must
/// be to be one hole's, and two rims' heights to be one. A hole picked by
/// rims at two heights opens at its lowest where the wall run down from a rim
/// of it ends there and opens.
pub fn holes(
    chains: &[Chain],
    circle: impl Fn(&Chain) -> Option<(DVec3, f64)>,
    bottom: impl Fn(&Chain) -> (f64, bool),
    tol: f64,
) -> Result<Vec<Hole>, HoleError> {
    if chains.is_empty() {
        return Err(HoleError::NothingPicked);
    }
    let mut axes: Vec<Axis> = Vec::new();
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
        match axes.iter_mut().find(|a| a.at.distance(at) <= tol) {
            Some(axis) => {
                axis.heights.push(centre.z);
                axis.radius = axis.radius.max(radius);
                axis.downs.push(down);
            }
            None => axes.push(Axis {
                at,
                heights: vec![centre.z],
                radius,
                downs: vec![down],
            }),
        }
    }
    let near = tol.max(1e-6);
    axes.into_iter()
        .map(
            |Axis {
                 at,
                 heights: zs,
                 radius,
                 downs,
             }| {
                let top = zs.iter().copied().fold(f64::MIN, f64::max);
                let low = zs.iter().copied().fold(f64::MAX, f64::min);
                let (bottom, through) = if top - low > near {
                    let opens = downs
                        .iter()
                        .any(|&(z, opens)| opens && (z - low).abs() <= near);
                    (low, opens)
                } else {
                    // The lowest a rim alone goes, the first where two agree.
                    downs
                        .iter()
                        .copied()
                        .reduce(|a, b| if b.0 < a.0 { b } else { a })
                        .unwrap_or((low, false))
                };
                if bottom >= top {
                    return Err(HoleError::NoDepth { x: at.x, y: at.y });
                }
                Ok(Hole {
                    at,
                    top,
                    start: top,
                    bottom,
                    radius,
                    through,
                })
            },
        )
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
    /// Depth of each peck, if it pecked, or the depth of each where pecks
    /// are chosen by depth and it was given.
    pub peck: Option<f64>,
    /// Whether pecks were chosen for each hole by its depth.
    pub peck_by_depth: bool,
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

/// The moves at which the holes of `path`, a drilling's, reach their
/// bottoms, by their index in it, in order: in each pass told it is a hole
/// ([`hole_facts`]), the first of its moves to reach the lowest it goes.
pub fn hole_bottoms(path: &Toolpath) -> Vec<usize> {
    let moves = path.moves();
    path.spans()
        .iter()
        .filter(|s| s.facts.target.is_some() && s.facts.lay == Some(Lay::Other))
        .filter_map(|s| {
            let body = moves.get(s.body.clone())?;
            let low = body.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            let k = body.iter().position(|m| m.to.z <= low)?;
            Some(s.body.start + k)
        })
        .collect()
}

/// A plunge down each hole, in order, each a pass the linker joins, told
/// which hole it is ([`hole_facts`]).
pub fn drill(holes: &[Hole], params: &DrillParams) -> Result<RatedPath, StrategyError> {
    params.check()?;
    let mut path = RatedPath::new();
    for (i, h) in holes.iter().enumerate() {
        drill_hole(&mut path, i, h, params.pecks(h), DrillFeeds::SET)?;
    }
    Ok(path)
}

/// The pass down `h`, the `i`-th hole drilled, onto the end of `path`,
/// pecked as `pecks` says, at `feeds`: a link to its R plane
/// ([`hole_facts`]), down to its bottom, and back out to its R plane.
pub fn drill_hole<F: FeedKind>(
    path: &mut Toolpath<F>,
    i: usize,
    h: &Hole,
    pecks: Pecks,
    feeds: DrillFeeds<F>,
) -> Result<(), StrategyError> {
    let (x, y) = (h.at.x, h.at.y);
    let r = h.retract();
    let (step, back) = match pecks {
        Pecks::None => (None, None),
        Pecks::BreakChip(p) => (Some(p), None),
        Pecks::Out(p, back) => (Some(p), Some(back)),
    };
    let count = match step {
        Some(p) => pecks_down(h.depth(), p)?,
        None => 1,
    };
    path.link_to(dvec3(x, y, r), feeds.down, hole_facts(i))?;
    // Each peck's depth from its number, so nothing drifts: the `k`-th a
    // whole `k` pecks down, the last to the bottom.
    for k in 1..=count {
        let depth = match step {
            Some(p) if k < count => h.start - f64::from(k) * p,
            _ => h.bottom,
        };
        path.feed_to(dvec3(x, y, depth), MoveRole::Plunge, feeds.down)?;
        if k == count {
            path.feed_to(dvec3(x, y, r), MoveRole::Retract, feeds.out)?;
            break;
        }
        let over = (depth + PECK_GAP).min(r);
        match back {
            // Out of the hole, then back down the hole already drilled to
            // just above the last peck, and on from there.
            Some(back) => {
                path.feed_to(dvec3(x, y, r), MoveRole::Retract, feeds.out)?;
                match back {
                    Back::Fed => {
                        path.feed_to(dvec3(x, y, over), MoveRole::Plunge, feeds.down)?;
                    }
                    Back::Rapid => path.rapid_to(dvec3(x, y, over))?,
                }
            }
            // Off the bottom enough to break the chip, staying in the hole,
            // and on down from there.
            None => path.feed_to(
                dvec3(x, y, (depth + CHIP_BREAK).min(r)),
                MoveRole::Retract,
                feeds.out,
            )?,
        }
    }
    Ok(())
}

/// How far short of a whole peck the last may come and be no peck of its
/// own, in millimetres: a nanometre, the drift of dividing a depth by a peck
/// that divides it but is not exact in binary (0.6 into 6).
const SLIVER: f64 = 1e-9;

/// How many pecks `peck` deep, more than nothing, a hole `depth` deep
/// takes: a whole peck each but the last, which goes to the bottom, a
/// remainder under [`SLIVER`] folded into the peck before it. No more than
/// [`MOST_PECKS`].
fn pecks_down(depth: f64, peck: f64) -> Result<u32, StrategyError> {
    check("peck", peck)?;
    let refused = StrategyError::BadParameter {
        name: "peck",
        value: peck,
    };
    let whole = (depth / peck).ceil();
    if whole.is_nan() {
        return Err(refused);
    }
    // At least one; past the most, as many as a `u32` holds, refused below.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = whole.max(1.0) as u32;
    let count = if count > 1 && depth - f64::from(count - 1) * peck <= SLIVER {
        count - 1
    } else {
        count
    };
    if count > MOST_PECKS {
        return Err(refused);
    }
    Ok(count)
}

/// The height at which a point `angle` degrees across, its tip at the
/// bottom, is `across` wide: how deep below the surface a drill goes to make
/// a spot that wide, `(across / 2) / tan(angle / 2)`. `None` for an angle not
/// strictly between nought and 180°.
pub fn point_depth(across: f64, angle: f64) -> Option<f64> {
    let half = angle.to_radians() / 2.0;
    (half > 0.0 && half < std::f64::consts::FRAC_PI_2 && across.is_finite() && across >= 0.0)
        .then(|| across / 2.0 / half.tan())
}

/// How far below a hole's far face a drill `diameter` across with a point of
/// `angle` degrees goes to bring its whole diameter out, and `margin` past
/// that: its point's length ([`point_depth`] of its diameter), none for a
/// flat end (no angle), and the margin.
pub fn break_through_depth(diameter: f64, angle: Option<f64>, margin: f64) -> f64 {
    angle.and_then(|a| point_depth(diameter, a)).unwrap_or(0.0) + margin
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests;
