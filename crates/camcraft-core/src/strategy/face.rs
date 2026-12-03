//! Facing: the stock's top cut flat, straight passes across it side by side,
//! level by level down to the bottom.
//!
//! # From the stock, not the model
//!
//! What is faced is the stock's footprint, grown by the stock offset all round
//! and by each side's padding on that side ([`faced_area`]), and nothing of the
//! model: every pass is a straight line across it, so nothing here needs the
//! part's geometry. A padding below nought faces less of its side, the passes
//! still running the pass extension past it, so it keeps the tool off nothing
//! standing there; one that leaves nothing across X or Y is refused, saying
//! which. Its bottom is the model's top unless another is asked
//! for; one asked for lower cuts into the part, and the verifier says so.
//!
//! # Coverage
//!
//! The outermost passes put the tool's centre on the faced area's edges, so the
//! tool reaches a radius past them, and the passes are spaced evenly, no more
//! than the stepover apart. Every pass's tool centre reaches the pass extension
//! off the area: at its default, half the tool and the tolerance, the tool
//! enters and leaves just clear of the stock, at any angle.
//!
//! # Direction, and the turns
//!
//! Both ways by default: back and forth without lifting. Climb or conventional
//! cut every pass the same way, and the linker brings the tool back between
//! them. Each level starts from the side the one above finished on.
//!
//! Both ways, the tool turns from the end of one pass into the next along a
//! half circle, tangent to both, its diameter the distance between them,
//! bulging away from the stock, at the cutting feed. The rule for where it
//! turns: the turn's farthest point is the pass extension off the area, so the
//! two passes end half their spacing short of it (where the area is grown by
//! the extension less half the spacing), and never inside the area, so where
//! the extension is less than half the spacing they end on its edge and the
//! turn reaches half the spacing off it. Along X or Y a pass on the edge has
//! cut its strip, the half spacing either side of it. At an angle the strip
//! runs on past where the pass's own line leaves the area, so no pass ends
//! before every point of its strip is within the tool's radius of it, and
//! every point of the area is still cut. Two neighbours reach their places
//! at different points: the turn starts where the one that reaches farther
//! does, the other run on along its own line to be level with it. The first
//! pass of a level starts, and its last ends, the full extension off the
//! area, where the tool comes and goes, as every pass cut one way does.

use std::f64::consts::PI;

use crate::job::FaceDirection;
use crate::path::toolpath::{Arc, Facts, Hand, Lay, MoveRole, Toolpath};
use crate::strategy::planar::{PlanarReport, levels};
use crate::strategy::{StrategyError, check};
use glam::{DVec2, DVec3, dvec2, dvec3};

/// How much further than the stock offset is faced past each side of the
/// stock's footprint, in the setup's X and Y, in millimetres: below nought,
/// that much less.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Padding {
    /// Past its left side, −X.
    pub left: f64,
    /// Past its right side, +X.
    pub right: f64,
    /// Past its front, −Y.
    pub front: f64,
    /// Past its back, +Y.
    pub back: f64,
}

/// Padding that leaves nothing of the stock to face across one of its axes.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error(
    "the padding on the {low} and {high}, {low_padding} and {high_padding} mm, with the stock \
     offset of {stock_offset} mm, leave nothing of the stock's {size:.3} mm across {axis} to face"
)]
pub struct NothingToFace {
    /// The axis, `X` or `Y`.
    pub axis: &'static str,
    /// Its low side's name, `left` or `front`.
    pub low: &'static str,
    /// Its high side's name, `right` or `back`.
    pub high: &'static str,
    /// The padding asked on the low side.
    pub low_padding: f64,
    /// The padding asked on the high side.
    pub high_padding: f64,
    /// The stock offset, all round.
    pub stock_offset: f64,
    /// The stock's footprint across that axis.
    pub size: f64,
}

/// The area faced, lower and upper corner: the stock's `footprint` grown by
/// `stock_offset` all round and by each side's `padding` on that side; refused
/// where that leaves nothing across X or Y.
pub fn faced_area(
    (lo, hi): (DVec2, DVec2),
    stock_offset: f64,
    padding: &Padding,
) -> Result<(DVec2, DVec2), StrategyError> {
    let low = lo - DVec2::splat(stock_offset) - dvec2(padding.left, padding.front);
    let high = hi + DVec2::splat(stock_offset) + dvec2(padding.right, padding.back);
    for (axis, low_side, high_side, a, b, size, left) in [
        (
            "X",
            "left",
            "right",
            padding.left,
            padding.right,
            hi.x - lo.x,
            high.x - low.x,
        ),
        (
            "Y",
            "front",
            "back",
            padding.front,
            padding.back,
            hi.y - lo.y,
            high.y - low.y,
        ),
    ] {
        if left.is_nan() || left <= 0.0 {
            return Err(Box::new(NothingToFace {
                axis,
                low: low_side,
                high: high_side,
                low_padding: a,
                high_padding: b,
                stock_offset,
                size,
            })
            .into());
        }
    }
    Ok((low, high))
}

/// How to face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceParams {
    /// The area faced, lower and upper corner: the stock's footprint, its
    /// offset and its padding ([`faced_area`]).
    pub area: (DVec2, DVec2),
    /// Pass direction in radians; zero runs along +X.
    pub angle: f64,
    /// Distance between passes, in millimetres.
    pub stepover: f64,
    /// How far off the area each pass's tool centre runs on to: the pass
    /// extension. More than the radius, the tool is clear of the area where it
    /// enters and leaves.
    pub extension: f64,
    /// The tool's radius.
    pub radius: f64,
    /// The levels cut, from the top down; the last is the bottom.
    pub levels: LevelsAsked,
    /// Which way the passes cut.
    pub direction: FaceDirection,
    /// Whether climbing has the material on the tool's right: a clockwise
    /// spindle.
    pub clockwise: bool,
    /// Cutting feed, in mm/min.
    pub feed: f64,
}

/// The levels facing cuts at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelsAsked {
    /// Highest level cut from.
    pub top: f64,
    /// The faced level.
    pub bottom: f64,
    /// Deepest a level may be below the one above.
    /// `None` cuts the bottom alone.
    pub stepdown: Option<f64>,
}

/// The passes facing `params.area`, at each level.
pub fn face(params: &FaceParams) -> Result<(Toolpath, PlanarReport), StrategyError> {
    check("stepover", params.stepover)?;
    check("feed", params.feed)?;
    check("tool radius", params.radius)?;
    if let Some(d) = params.levels.stepdown {
        check("stepdown", d)?;
    }
    // Each finite, and no less than the least it may be.
    for (name, value, least) in [
        ("pass extension", params.extension, 0.0),
        ("pass angle", params.angle, f64::NEG_INFINITY),
        ("top", params.levels.top, f64::NEG_INFINITY),
    ] {
        if !(value.is_finite() && value >= least) {
            return Err(StrategyError::BadParameter { name, value });
        }
    }

    let mut report = PlanarReport::default();
    let asked = params.levels;
    let zs = levels(asked.top, asked.bottom, asked.stepdown);
    let lines = passes(params);
    if zs.is_empty() {
        report.too_shallow = 1;
        return Ok((Toolpath::new(), report));
    }
    if lines.is_empty() {
        return Ok((Toolpath::new(), report));
    }
    report.areas = 1;
    report.rings = lines.len() as u64;
    report.levels = zs.len() as u64;

    let (u, v) = frame(params.angle);
    let point = |along: f64, line: &Line| u * along + v * line.across;
    let both_ways = params.direction == FaceDirection::BothWays;
    let mut path = Toolpath::new();
    // Both ways alternates at the end of every pass, from one level into the
    // next too, so each level starts where the one above finished.
    let mut turn = 0usize;
    for (k, &z) in zs.iter().enumerate() {
        let ascending = k % 2 == 0;
        let order: Vec<&Line> = if ascending {
            lines.iter().collect()
        } else {
            lines.iter().rev().collect()
        };
        // Whether the pass before turned into this one, and so is at its start.
        let mut turned = false;
        for (n, &line) in order.iter().enumerate() {
            // Going +u, the tool's right is -v; the side not yet cut is the
            // one the next passes are toward, +v while they ascend. Climbing
            // with a clockwise spindle has it on the right.
            let forward = match params.direction {
                FaceDirection::BothWays => turn.is_multiple_of(2),
                FaceDirection::Climb => params.clockwise != ascending,
                FaceDirection::Conventional => params.clockwise == ascending,
            };
            turn += 1;
            let (start, free_end) = if forward {
                line.reach
            } else {
                (line.reach.1, line.reach.0)
            };
            let next = order.get(n + 1).filter(|_| both_ways);
            // Both ways, a pass ends where it turns into the next, level with
            // it; the last of a level, and every pass cut one way, runs on the
            // full extension.
            let end = next.map_or(free_end, |next| turn_at(line, next, forward));
            // Unless the pass before turned into this one, the linker brings
            // the tool: onto each level, and to every pass cut one way.
            if !turned {
                path.link_to(
                    at(point(start, line), z),
                    params.feed,
                    pass_facts(params, z),
                )?;
            }
            path.feed_to(at(point(end, line), z), MoveRole::Cut, params.feed)?;
            report.passes += 1;
            turned = next.is_some();
            if let Some(next) = next {
                // A half circle from this pass's end to the next one's start,
                // tangent to both, bulging on the way this pass went.
                let ahead = if forward { u } else { -u };
                let over = v * (next.across - line.across);
                let sweep = if ahead.perp_dot(over) > 0.0 { PI } else { -PI };
                let centre = u * end + v * (line.across + next.across) / 2.0;
                let arc = Arc {
                    centre: at(centre, z),
                    axis: DVec3::Z,
                    sweep,
                };
                path.arc_to(at(point(end, next), z), arc, MoveRole::Cut, params.feed)?;
            }
        }
    }
    Ok((path, report))
}

/// Where a pass going +u when `forward`, else -u, turns into `next`, along
/// them: where the one of the two that reaches farther that way may end
/// ([`Line::turn`]).
fn turn_at(line: &Line, next: &Line, forward: bool) -> f64 {
    if forward {
        line.turn.1.max(next.turn.1)
    } else {
        line.turn.0.min(next.turn.0)
    }
}

/// What a pass faced at level `z` is: open, at that level, and, cut one way,
/// with the side not yet cut on the tool's right where it climbs with a
/// clockwise spindle or goes conventional with the other, else on its left.
/// Both ways, a level is one pass turning back and forth, the side not yet cut
/// on one hand then the other, and its side is not told.
fn pass_facts(params: &FaceParams, z: f64) -> Facts {
    let hand = match params.direction {
        FaceDirection::BothWays => None,
        d => Some(if (d == FaceDirection::Climb) == params.clockwise {
            Hand::Right
        } else {
            Hand::Left
        }),
    };
    Facts {
        closed: Some(false),
        lay: Some(Lay::AtLevel(z)),
        hand,
        ..Facts::none()
    }
}

fn at(p: DVec2, z: f64) -> DVec3 {
    dvec3(p.x, p.y, z)
}

/// The pass direction and the one across it, as unit vectors.
fn frame(angle: f64) -> (DVec2, DVec2) {
    let u = dvec2(angle.cos(), angle.sin());
    (u, u.perp())
}

/// One pass's line, in the pass frame: `p·v = across`, run along +u.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    /// Where it is across the passes, along v.
    across: f64,
    /// Its two ends along u where it runs the full extension off the area: the
    /// least and the greatest `p·u`.
    reach: (f64, f64),
    /// Where along u it may end at a turn: half the spacing less than the
    /// extension off the area, and never inside it, but never before every
    /// point of its strip, half the spacing either side of it, is within the
    /// tool's radius of it.
    turn: (f64, f64),
}

/// Each pass's line, ordered across from -v to +v: spaced evenly from one edge
/// of the area to the other, and running across the area grown by the
/// extension, so each end is that far off it whichever side the pass leaves
/// by; and where along it the pass may turn into a neighbour.
fn passes(params: &FaceParams) -> Vec<Line> {
    let (lo, hi) = params.area;
    if !(hi.x > lo.x && hi.y > lo.y) {
        return Vec::new();
    }
    let (u, v) = frame(params.angle);
    let corners = |grow: f64| {
        let (lo, hi) = (lo - DVec2::splat(grow), hi + DVec2::splat(grow));
        [
            dvec2(lo.x, lo.y),
            dvec2(hi.x, lo.y),
            dvec2(hi.x, hi.y),
            dvec2(lo.x, hi.y),
        ]
    };
    let across: Vec<f64> = corners(0.0).iter().map(|c| c.dot(v)).collect();
    let (v0, v1) = across
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &c| {
            (a.min(c), b.max(c))
        });
    let span = v1 - v0;
    // Bounded, so a tiny stepover cannot run away.
    let steps = (span / params.stepover - 1e-9).ceil().clamp(0.0, 100_000.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = steps as u32;
    let e = params.extension;
    let spacing = if steps == 0 {
        0.0
    } else {
        span / f64::from(steps)
    };
    let half = spacing / 2.0;
    let (area, grown) = (corners(0.0), corners(e));
    let turning = corners((e - half).max(0.0));
    (0..=steps)
        .filter_map(|i| {
            // The outermost exactly on the area's edges.
            let c = match i {
                _ if steps == 0 => v0 + span / 2.0,
                0 => v0,
                _ if i == steps => v1,
                _ => v0 + span * f64::from(i) / f64::from(steps),
            };
            let reach = crossing(&grown, u, v, c)?;
            // Where it may turn: on the area grown by the extension less half
            // the spacing, but no nearer than covers its strip. A point of the
            // strip `d` across from the line is cut while the pass ends no more
            // than `√(r² − d²)` short of it; along each straight piece of the
            // area's edge that need is convex in `d`, so its greatest is at the
            // strip's sides or at a corner of the area inside the strip.
            let short = |d: f64| (params.radius * params.radius - d * d).max(0.0).sqrt();
            let sides = [-half, half].into_iter().filter_map(|d| {
                crossing(&area, u, v, c + d).map(|(a, b)| (a + short(d), b - short(d)))
            });
            let corners_in = area
                .iter()
                .map(|p| (p.dot(v) - c, p.dot(u)))
                .filter(|&(d, _)| d.abs() <= half)
                .map(|(d, along)| (along + short(d), along - short(d)));
            let (lo, hi) = crossing(&turning, u, v, c)
                .into_iter()
                .chain(sides)
                .chain(corners_in)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| {
                    (lo.min(a), hi.max(b))
                });
            // With nothing found, which cannot be for a line across the area,
            // the full reach.
            let turn = if lo <= hi { (lo, hi) } else { reach };
            Some(Line {
                across: c,
                reach,
                turn,
            })
        })
        .collect()
}

/// Where the line `p·v = c` crosses the convex polygon `ring`, as the least and
/// greatest `p·u` on it.
fn crossing(ring: &[DVec2], u: DVec2, v: DVec2, c: f64) -> Option<(f64, f64)> {
    let mut hits = Vec::new();
    for (i, &p) in ring.iter().enumerate() {
        let q = *ring.get((i + 1) % ring.len())?;
        let (dp, dq) = (p.dot(v) - c, q.dot(v) - c);
        if (dp - dq).abs() < 1e-12 {
            // Along the line, or beside it: its ends are all it can add.
            if dp.abs() < 1e-12 {
                hits.extend([p.dot(u), q.dot(u)]);
            }
        } else if (dp <= 0.0) != (dq <= 0.0) || dp.abs() < 1e-12 || dq.abs() < 1e-12 {
            hits.push((p + (q - p) * (dp / (dp - dq))).dot(u));
        }
    }
    let lo = hits.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = hits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (lo <= hi).then_some((lo, hi))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
