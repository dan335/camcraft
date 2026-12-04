//! Facing: the stock's top cut flat, straight passes across it side by side,
//! level by level down to the bottom.
//!
//! # From the stock, not the model
//!
//! What is faced is the stock's footprint, grown by the stock offset all round
//! and by each side's padding on that side ([`faced_area`]), and nothing of the
//! model: every pass is a straight line across it, so nothing here needs the
//! part's geometry. Padding that leaves nothing across X or Y is refused,
//! saying which. Its bottom is the model's top unless another is asked for;
//! one asked for lower cuts into the part, and the verifier says so.
//!
//! # Held sides
//!
//! A side padded below nought is held: the cutter goes to the area's edge
//! there and no further, so what the padding holds back stays standing, as
//! beside a fence or a clamp, whatever the passes' angle. The tool's centre
//! keeps a radius in from each held side ([`Keep`]); the other sides are free,
//! and everything below holds on them as it does without padding.
//!
//! - The passes span the area a radius in from each held side, so one running
//!   along a held side is a radius in from it, and each is cut off where it
//!   comes a radius from a held side it crosses.
//! - Two neighbours that end on a held side, or whose turn would cross one,
//!   each run on as far as they may and are joined straight across, which
//!   stays where the centre may go as that is convex: along a held side, that
//!   cuts its edge.
//!   Joined so only every other gap between passes, a held side the passes
//!   cross is then cut along, a radius in from it, end to end, past each free
//!   side it meets by the extension: without it a cusp is left between passes
//!   that are not joined there.
//! - A corner between two held sides keeps a fillet of the tool's radius,
//!   which no cutter of it can reach.
//! - A level starts where a pass ends on a free side, the tool coming down
//!   off the stock, the first of: the start the levels' alternation asks,
//!   its other end, the other outermost pass's either end. Where no pass ends
//!   on a free side, as along X with left and right held, it starts as asked,
//!   in material, and the linker ramps into it along the pass. The cuts along
//!   held sides come last, so each takes what the passes left at its edge
//!   rather than a full slot.
//! - Two held sides nearer than the tool is wide are refused.
//!
//! # Coverage
//!
//! The outermost passes put the tool's centre on the faced area's edges, so the
//! tool reaches a radius past them, and the passes are spaced evenly, no more
//! than the stepover apart. Every pass's tool centre reaches the pass extension
//! off the area: at its default, half the tool and the tolerance, the tool
//! enters and leaves just clear of the stock, at any angle.
//!
//! One rule holds for every end of every pass, at a turn or not: no pass ends
//! before it is done, off the area and every point of its strip, the half
//! spacing either side of it, within the tool's radius of it. Along X or Y a
//! pass on the edge has cut its strip. At an angle the strip runs on past
//! where the pass's own line leaves the area, so a pass ended there, as one
//! with no extension would be, leaves the far side of its strip; it runs on
//! as far as that needs, whatever the extension.
//!
//! # Direction, and the turns
//!
//! Both ways by default: back and forth without lifting. Climb or conventional
//! cut every pass the same way, and the linker brings the tool back between
//! them. Each level starts from the side the one above finished on.
//!
//! Both ways, the tool turns from the end of one pass into the next at the
//! cutting feed, tangent to both, bulging away from the stock, and no further
//! off the area than the pass extension, or half the passes' spacing where
//! that is more, a turn needing that much room. Each pass ends no nearer the
//! area than half the spacing short of that reach, nor before it is done.
//! Along X or Y the turn is a half circle, its diameter the distance between
//! the passes, its farthest point the reach off the area, the two passes
//! ending level, half their spacing short of it. At an angle two neighbours
//! reach those places at different points along their lines, and a half
//! circle, which needs its ends level, would carry the shorter on past its
//! place and stand off the area by up to half the spacing more than asked. So
//! the turn is two arcs of one radius, out of the one pass and into the
//! other, and the straight between them: each arc's centre is kept to the
//! area grown by the reach less the radius, so the straight runs along the
//! reach, square to the side the passes leave by, and each pass ends where
//! its arc needs it to. The radius is the most, up to half the spacing, that
//! leaves neither pass ending nearer than its place; at half the spacing the
//! two arcs are the half circle.
//! The first pass of a level starts, and its last ends, the full extension
//! off the area, where the tool comes and goes, as every pass cut one way
//! does.

use std::f64::consts::PI;

use crate::job::FaceDirection;
use crate::path::toolpath::{Arc, Facts, Hand, Lay, MoveRole, Toolpath};
use crate::strategy::planar::{PlanarReport, levels};
use crate::strategy::{StrategyError, check};
use glam::{DVec2, DVec3, dvec2, dvec3};

/// How much further than the stock offset is faced past each side of the
/// stock's footprint, in the setup's X and Y, in millimetres: below nought,
/// that much less, the side held ([`Held`]).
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
    /// The sides of the area the cutter goes no further than.
    pub held: Held,
}

/// The sides of the faced area held: those padded below nought, which the
/// cutter goes no further than, so what is held back stays standing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    /// Its left side, −X.
    pub left: bool,
    /// Its right side, +X.
    pub right: bool,
    /// Its front, −Y.
    pub front: bool,
    /// Its back, +Y.
    pub back: bool,
}

impl Held {
    /// The sides `padding` puts below nought.
    pub fn of(padding: &Padding) -> Self {
        Held {
            left: padding.left < 0.0,
            right: padding.right < 0.0,
            front: padding.front < 0.0,
            back: padding.back < 0.0,
        }
    }

    /// Whether any side is held.
    pub fn any(&self) -> bool {
        self.left || self.right || self.front || self.back
    }
}

/// An area too narrow between two held sides for the tool to face it while
/// going past neither.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error(
    "the faced area is {width:.3} mm across {axis}, less than the tool's {diameter:.3} mm, and \
     both its {low} and {high} are held by negative padding: the tool cannot face between them \
     without cutting past one; free one of them"
)]
pub struct HeldTooNarrow {
    /// The axis, `X` or `Y`.
    pub axis: &'static str,
    /// Its low side's name, `left` or `front`.
    pub low: &'static str,
    /// Its high side's name, `right` or `back`.
    pub high: &'static str,
    /// The faced area across that axis.
    pub width: f64,
    /// The tool's diameter.
    pub diameter: f64,
}

/// Where the tool's centre may go, seen from above: a radius in from each held
/// side of the area, anywhere past a free one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Keep {
    lo: DVec2,
    hi: DVec2,
}

impl Keep {
    fn of(params: &FaceParams) -> Self {
        let (lo, hi) = params.area;
        let (r, h) = (params.radius, params.held);
        let side = |held: bool, at: f64, free: f64| if held { at } else { free };
        Keep {
            lo: dvec2(
                side(h.left, lo.x + r, f64::NEG_INFINITY),
                side(h.front, lo.y + r, f64::NEG_INFINITY),
            ),
            hi: dvec2(
                side(h.right, hi.x - r, f64::INFINITY),
                side(h.back, hi.y - r, f64::INFINITY),
            ),
        }
    }

    /// The stretch of the line `p·v = c`, as `p·u`, where the centre may go:
    /// `None` where it may go nowhere on it.
    fn along(&self, u: DVec2, v: DVec2, c: f64) -> Option<(f64, f64)> {
        let (mut a, mut b) = (f64::NEG_INFINITY, f64::INFINITY);
        for (du, dv, low, high) in [
            (u.x, v.x, self.lo.x, self.hi.x),
            (u.y, v.y, self.lo.y, self.hi.y),
        ] {
            let at = dv * c;
            if du.abs() < 1e-12 {
                if at < low - 1e-9 || at > high + 1e-9 {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((low - at) / du, (high - at) / du);
            let (t0, t1) = if du > 0.0 { (t0, t1) } else { (t1, t0) };
            a = a.max(t0);
            b = b.min(t1);
        }
        (a <= b + 1e-9).then_some((a, b.max(a)))
    }

    /// Whether the box `(lo, hi)` lies where the centre may go.
    fn holds(&self, (lo, hi): (DVec2, DVec2)) -> bool {
        lo.x >= self.lo.x - 1e-9
            && hi.x <= self.hi.x + 1e-9
            && lo.y >= self.lo.y - 1e-9
            && hi.y <= self.hi.y + 1e-9
    }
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
    let lines = passes(params)?;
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
    let keep = Keep::of(params);
    let turning = Turning {
        area: params.area,
        extension: params.extension,
        frame: (u, v),
    };
    let point = |along: f64, line: &Line| u * along + v * line.across;
    let both_ways = params.direction == FaceDirection::BothWays;
    let edges = edges(params, &keep, u);
    let mut path = Toolpath::new();
    // Both ways alternates at the end of every pass, from one level into the
    // next too, so each level starts where the one above finished, unless
    // that is on a held side and another start is not.
    let mut turn = 0usize;
    for (k, &z) in zs.iter().enumerate() {
        let (ascending, first_forward) = if both_ways {
            level_start(&lines, k % 2 == 0, turn.is_multiple_of(2))
        } else {
            (k % 2 == 0, true)
        };
        let order: Vec<&Line> = if ascending {
            lines.iter().collect()
        } else {
            lines.iter().rev().collect()
        };
        // Whether the pass before joined this one, and so is at its start.
        let mut joined = false;
        for (n, &line) in order.iter().enumerate() {
            // Going +u, the tool's right is -v; the side not yet cut is the
            // one the next passes are toward, +v while they ascend. Climbing
            // with a clockwise spindle has it on the right.
            let forward = match params.direction {
                FaceDirection::BothWays => first_forward != (n % 2 == 1),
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
            // Both ways, a pass ends where it joins the next; the last of a
            // level, and every pass cut one way, runs on the full extension,
            // or as far as a held side lets it.
            let join = next.map(|next| join(line, next, forward, &keep, &turning));
            let end = join.map_or(free_end, |j| j.end);
            // Unless the pass before joined this one, the linker brings the
            // tool: onto each level, and to every pass cut one way.
            if !joined {
                path.link_to(
                    at(point(start, line), z),
                    params.feed,
                    pass_facts(params, z),
                )?;
            }
            path.feed_to(at(point(end, line), z), MoveRole::Cut, params.feed)?;
            report.passes += 1;
            joined = next.is_some();
            let (Some(next), Some(join)) = (next, join) else {
                continue;
            };
            let onto = at(point(join.next_start, next), z);
            match join.round {
                Some(Round::Half) => {
                    // A half circle from this pass's end to the next one's
                    // start, level with it, tangent to both, bulging on the
                    // way this pass went.
                    let ahead = if forward { u } else { -u };
                    let over = v * (next.across - line.across);
                    let sweep = if ahead.perp_dot(over) > 0.0 { PI } else { -PI };
                    let centre = u * end + v * (line.across + next.across) / 2.0;
                    let arc = Arc {
                        centre: at(centre, z),
                        axis: DVec3::Z,
                        sweep,
                    };
                    path.arc_to(onto, arc, MoveRole::Cut, params.feed)?;
                }
                Some(Round::Along(turn)) => {
                    // Out of this pass along an arc, straight along the
                    // extension, and into the next along another.
                    let (centre, sweep) = turn.out;
                    let out = Arc {
                        centre: at(centre, z),
                        axis: DVec3::Z,
                        sweep,
                    };
                    path.arc_to(at(turn.along.0, z), out, MoveRole::Cut, params.feed)?;
                    path.feed_to(at(turn.along.1, z), MoveRole::Cut, params.feed)?;
                    let (centre, sweep) = turn.into;
                    let into = Arc {
                        centre: at(centre, z),
                        axis: DVec3::Z,
                        sweep,
                    };
                    path.arc_to(onto, into, MoveRole::Cut, params.feed)?;
                }
                None => {
                    // Straight across, where the centre may go: along a held
                    // side a radius in from it, cutting its edge clean.
                    path.feed_to(onto, MoveRole::Cut, params.feed)?;
                }
            }
        }
        // Each held side the passes cross, cut along a radius in from it, so
        // its edge is cut clean between every two passes, not only those
        // joined along it.
        let mut left: Vec<&Edge> = edges.iter().collect();
        while let Some((i, (from, to))) = next_edge(&left, path.end(), params) {
            left.swap_remove(i);
            path.link_to(at(from, z), params.feed, pass_facts(params, z))?;
            path.feed_to(at(to, z), MoveRole::Cut, params.feed)?;
            report.passes += 1;
        }
    }
    Ok((path, report))
}

/// How a level cut both ways starts: ascending or not, its first pass forward
/// or not. The `ascending` and `forward` asked for, unless its first pass
/// would start on a held side, the tool coming down in material, and another
/// start would not; then the first of those.
fn level_start(lines: &[Line], ascending: bool, forward: bool) -> (bool, bool) {
    let free_start = |asc: bool, fwd: bool| {
        let first = if asc { lines.first() } else { lines.last() };
        first.is_some_and(|l| !if fwd { l.reach_held.0 } else { l.reach_held.1 })
    };
    [
        (ascending, forward),
        (ascending, !forward),
        (!ascending, forward),
        (!ascending, !forward),
    ]
    .into_iter()
    .find(|&(a, f)| free_start(a, f))
    .unwrap_or((ascending, forward))
}

/// How a pass joins the next: where along it the pass ends, where along the
/// next it starts, and the turn between, `None` straight across.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Join {
    end: f64,
    next_start: f64,
    round: Option<Round>,
}

/// A round turn from one pass into the next.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Round {
    /// One half circle, the two ends level, its diameter their spacing.
    Half,
    /// Two arcs and the straight between them.
    Along(Along),
}

/// A turn out of a pass along an arc, straight on, and into the next along
/// another arc of the same radius and the same hand.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Along {
    /// The first arc's centre and sweep, from the pass's end.
    out: (DVec2, f64),
    /// Where the straight starts and ends.
    along: (DVec2, DVec2),
    /// The second arc's centre and sweep, to the next pass's start.
    into: (DVec2, f64),
}

/// What a turn is fitted to: the faced area, the pass extension and the
/// passes' frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turning {
    area: (DVec2, DVec2),
    extension: f64,
    frame: (DVec2, DVec2),
}

/// The four corners of `area` grown by `grow` all round, anticlockwise.
fn ring((lo, hi): (DVec2, DVec2), grow: f64) -> [DVec2; 4] {
    let (lo, hi) = (lo - DVec2::splat(grow), hi + DVec2::splat(grow));
    [
        dvec2(lo.x, lo.y),
        dvec2(hi.x, lo.y),
        dvec2(hi.x, hi.y),
        dvec2(lo.x, hi.y),
    ]
}

/// How a pass going +u when `forward`, else −u, joins `next`. Where neither
/// ends on a held side, round ([`round`]), where the turn stays where the
/// centre may go; otherwise each runs on as far as it may, the full extension
/// or to a held side, and the tool goes straight across, which stays there
/// too, as it is convex.
fn join(line: &Line, next: &Line, forward: bool, keep: &Keep, turning: &Turning) -> Join {
    let end = |l: &Line| if forward { l.reach.1 } else { l.reach.0 };
    let held = if forward {
        line.turn_held.1 || next.turn_held.1
    } else {
        line.turn_held.0 || next.turn_held.0
    };
    if !held && let Some(turn) = round(line, next, forward, turning) {
        let on = |l: &Line, at: f64| at >= l.keep.0 - 1e-9 && at <= l.keep.1 + 1e-9;
        if on(line, turn.end) && on(next, turn.next_start) && keep.holds(turn.bounds) {
            return Join {
                end: turn.end,
                next_start: turn.next_start,
                round: Some(turn.round),
            };
        }
    }
    Join {
        end: end(line),
        next_start: end(next),
        round: None,
    }
}

/// A round turn worked out: where it leaves the one pass and meets the next,
/// along u, its shape, and the box it lies in.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    end: f64,
    next_start: f64,
    round: Round,
    bounds: (DVec2, DVec2),
}

/// The round turn from `line`, going +u when `forward`, else −u, into `next`:
/// tangent to both, all of it within the reach of the turns off the area, and
/// each pass ended no nearer than its [`Line::turn`].
///
/// The reach is the pass extension, or half the passes' spacing where that is
/// more, a turn needing that much room. The turn is two arcs of one radius,
/// one out of each pass, and the straight between them; each arc's centre is
/// kept to the area grown by the reach less the radius, so the whole turn
/// stays within the reach, and each pass ends where its arc's centre comes to
/// that: the straight then runs along the reach, square to the side of the
/// area the passes leave by, at any angle. The radius is the most, up to half
/// the spacing, that leaves each pass ended no nearer than its turn place. At
/// half the spacing both centres are the one point, on the line midway
/// between, and the turn is one half circle with its ends level, as along X
/// or Y; at an angle two neighbours' places are not level and ask for a
/// smaller one. `None` where none will do, which the area's shape does not
/// allow.
fn round(line: &Line, next: &Line, forward: bool, turning: &Turning) -> Option<Turn> {
    let (u, v) = turning.frame;
    let spacing = next.across - line.across;
    let half = spacing.abs() / 2.0;
    // Across, the way from this pass to the next.
    let side = spacing.signum();
    let reach = turning.extension.max(half);
    let (done, done_next) = if forward {
        (line.turn.1, next.turn.1)
    } else {
        (line.turn.0, next.turn.0)
    };
    let beyond = |at: f64, done: f64| {
        if forward {
            at >= done - 1e-9
        } else {
            at <= done + 1e-9
        }
    };
    // Where along u each arc's centre, `across` from the line, meets the area
    // grown by the reach less the radius, `radius` or, `None`, half the
    // spacing, both centres then on the line midway; `None` where that is
    // short of where either pass may end.
    let places = |radius: Option<f64>| {
        let grown = ring(turning.area, reach - radius.unwrap_or(half));
        let at = |across: f64| {
            crossing(&grown, u, v, across).map(|(lo, hi)| if forward { hi } else { lo })
        };
        let (a, b) = match radius {
            None => {
                let middle = at((line.across + next.across) / 2.0)?;
                (middle, middle)
            }
            Some(radius) => (
                at(line.across + side * radius)?,
                at(next.across - side * radius)?,
            ),
        };
        (beyond(a, done) && beyond(b, done_next)).then_some((a, b))
    };
    let ahead = if forward { u } else { -u };
    let w = v * side;
    // Turning to the side of `w`: anticlockwise where that is on the left.
    let hand = if ahead.perp_dot(w) > 0.0 { 1.0 } else { -1.0 };
    if let Some((level, _)) = places(None) {
        let centre = u * level + v * (line.across + next.across) / 2.0;
        let bounds = arc_bounds(centre, half, -w, hand * PI);
        return Some(Turn {
            end: level,
            next_start: level,
            round: Round::Half,
            bounds,
        });
    }
    // The largest radius that will do, found to well under a micron.
    let (mut fits, mut not) = (0.0, half);
    for _ in 0..48 {
        let mid = (fits + not) / 2.0;
        if places(Some(mid)).is_some() {
            fits = mid;
        } else {
            not = mid;
        }
    }
    let radius = fits;
    let (a, b) = places(Some(radius)).filter(|_| radius > 1e-6)?;
    let (end, start) = (u * a + v * line.across, u * b + v * next.across);
    let (c1, c2) = (end + w * radius, start - w * radius);
    let straight = (c2 - c1).try_normalize()?;
    // On a circle turning by `hand`, the point where the tool goes `d`.
    let on = |c: DVec2, d: DVec2| c - d.perp() * hand * radius;
    let along = (on(c1, straight), on(c2, straight));
    let sweep = |from: DVec2, to: DVec2| {
        let turn = from.perp_dot(to).atan2(from.dot(to));
        if turn * hand < 0.0 {
            turn + hand * 2.0 * PI
        } else {
            turn
        }
    };
    let (out, into) = (sweep(ahead, straight), sweep(straight, -ahead));
    let (lo1, hi1) = arc_bounds(c1, radius, end - c1, out);
    let (lo2, hi2) = arc_bounds(c2, radius, along.1 - c2, into);
    Some(Turn {
        end: a,
        next_start: b,
        round: Round::Along(Along {
            out: (c1, out),
            along,
            into: (c2, into),
        }),
        bounds: (lo1.min(lo2), hi1.max(hi2)),
    })
}

/// The box the arc about `centre` of `radius` lies in, from the point `from`
/// the centre turning `sweep` radians, anticlockwise where positive.
fn arc_bounds(centre: DVec2, radius: f64, from: DVec2, sweep: f64) -> (DVec2, DVec2) {
    let start = from.y.atan2(from.x);
    let point = |t: f64| centre + dvec2(t.cos(), t.sin()) * radius;
    let (a, b) = (point(start), point(start + sweep));
    let (mut lo, mut hi) = (a.min(b), a.max(b));
    // Each way along X and Y the arc passes through.
    for k in 0..4 {
        let t = f64::from(k) * PI / 2.0;
        let gone = ((t - start) * sweep.signum()).rem_euclid(2.0 * PI);
        if gone <= sweep.abs() {
            let p = point(t);
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    (lo, hi)
}

/// A held side the passes cross, cut along a radius in from it: its two ends,
/// whether the tool comes and goes off the stock at each (past a free side),
/// and the way out of the area across it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Edge {
    ends: (DVec2, DVec2),
    free: (bool, bool),
    out: DVec2,
}

/// The held sides the passes cross, each cut along where the centre may go a
/// radius in from it, run the extension past each free side it meets and to
/// where the centre may go at each held one. A held side the passes run along
/// is cut by the outermost of them.
fn edges(params: &FaceParams, keep: &Keep, u: DVec2) -> Vec<Edge> {
    let (lo, hi) = params.area;
    let (h, e) = (params.held, params.extension);
    // Along X, across from front to back, and along Y, from left to right.
    let span =
        |held_lo: bool, keep_lo: f64, free_lo: f64, held_hi: bool, keep_hi: f64, free_hi: f64| {
            let a = if held_lo { keep_lo } else { free_lo };
            let b = if held_hi { keep_hi } else { free_hi };
            (a < b - 1e-9).then_some((a, b, !held_lo, !held_hi))
        };
    let along_y = span(h.front, keep.lo.y, lo.y - e, h.back, keep.hi.y, hi.y + e);
    let along_x = span(h.left, keep.lo.x, lo.x - e, h.right, keep.hi.x, hi.x + e);
    let mut out = Vec::new();
    // A side along Y is crossed unless the passes run along Y.
    if u.x.abs() > 1e-9
        && let Some((a, b, fa, fb)) = along_y
    {
        for (held, x, way) in [(h.left, keep.lo.x, -1.0), (h.right, keep.hi.x, 1.0)] {
            if held {
                out.push(Edge {
                    ends: (dvec2(x, a), dvec2(x, b)),
                    free: (fa, fb),
                    out: dvec2(way, 0.0),
                });
            }
        }
    }
    if u.y.abs() > 1e-9
        && let Some((a, b, fa, fb)) = along_x
    {
        for (held, y, way) in [(h.front, keep.lo.y, -1.0), (h.back, keep.hi.y, 1.0)] {
            if held {
                out.push(Edge {
                    ends: (dvec2(a, y), dvec2(b, y)),
                    free: (fa, fb),
                    out: dvec2(0.0, way),
                });
            }
        }
    }
    out
}

/// The next of `left` to cut after the tool's `here`, and which way: cut one
/// way, with the side not yet cut, the held side's, on the hand climbing or
/// conventional asks; both ways, from whichever end is off the stock, if
/// either is, and is nearer. The one starting nearest, off the stock first.
fn next_edge(
    left: &[&Edge],
    here: Option<DVec3>,
    params: &FaceParams,
) -> Option<(usize, (DVec2, DVec2))> {
    let here = here.map_or(DVec2::ZERO, DVec3::truncate);
    let ways = left.iter().enumerate().flat_map(|(i, e)| {
        let forward = (e.ends.0, e.ends.1, e.free.0);
        let back = (e.ends.1, e.ends.0, e.free.1);
        let hand = |(a, b, _): &(DVec2, DVec2, bool)| {
            // The side not yet cut, the edge's, on the tool's right?
            let d = *b - *a;
            dvec2(d.y, -d.x).dot(e.out) > 0.0
        };
        let wanted = match params.direction {
            FaceDirection::BothWays => None,
            d => Some((d == FaceDirection::Climb) == params.clockwise),
        };
        [forward, back]
            .into_iter()
            .filter(move |w| wanted.is_none_or(|right| hand(w) == right))
            .map(move |w| (i, w))
    });
    ways.min_by(|(_, a), (_, b)| {
        (!a.2)
            .cmp(&!b.2)
            .then(a.0.distance(here).total_cmp(&b.0.distance(here)))
    })
    .map(|(i, (a, b, _))| (i, (a, b)))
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
    /// Its two ends along u where it runs the full extension off the area, or
    /// on to where it is done if that is further: the least and the greatest
    /// `p·u`.
    reach: (f64, f64),
    /// The nearest each end may be at a turn: half the spacing short of the
    /// reach of the turns, the extension or half the spacing if that is more,
    /// and no nearer than where it is done, off the area and every point of
    /// its strip, half the spacing either side of it, within the tool's radius
    /// of the pass.
    turn: (f64, f64),
    /// Where along it the centre may go ([`Keep`]): `reach` and `turn` are
    /// kept to it.
    keep: (f64, f64),
    /// Whether each end of `reach` was cut off at a held side.
    reach_held: (bool, bool),
    /// Whether each end of `turn` was.
    turn_held: (bool, bool),
}

/// Each pass's line, ordered across from -v to +v: spaced evenly from one edge
/// of the area to the other, a radius in from a held one, and running across
/// the area grown by the extension, so each end is that far off it whichever
/// side the pass leaves by, or cut off a radius in from a held side; and where
/// along it the pass may turn into a neighbour. Refused where two held sides
/// are nearer than the tool is wide.
fn passes(params: &FaceParams) -> Result<Vec<Line>, StrategyError> {
    let (lo, hi) = params.area;
    if !(hi.x > lo.x && hi.y > lo.y) {
        return Ok(Vec::new());
    }
    let (u, v) = frame(params.angle);
    let corners = |grow: f64| ring((lo, hi), grow);
    let keep = Keep::of(params);
    // The passes span what the centre must cover: the area, a radius in from
    // each held side.
    let spanned = if params.held.any() {
        let (qlo, qhi) = inner(params)?;
        [
            dvec2(qlo.x, qlo.y),
            dvec2(qhi.x, qlo.y),
            dvec2(qhi.x, qhi.y),
            dvec2(qlo.x, qhi.y),
        ]
    } else {
        corners(0.0)
    };
    let across: Vec<f64> = spanned.iter().map(|c| c.dot(v)).collect();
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
    // Half the spacing short of the turns' reach ([`round`]).
    let turning = corners(e.max(half) - half);
    Ok((0..=steps)
        .filter_map(|i| {
            // The outermost exactly on the area's edges.
            let c = match i {
                _ if steps == 0 => v0 + span / 2.0,
                0 => v0,
                _ if i == steps => v1,
                _ => v0 + span * f64::from(i) / f64::from(steps),
            };
            let full = crossing(&grown, u, v, c)?;
            // Where it is done: off the area, and no nearer than covers its
            // strip. A point of the strip `d` across from the line is cut
            // while the pass ends no more than `√(r² − d²)` short of it; along
            // each straight piece of the area's edge that need is convex in
            // `d`, so its greatest is at the strip's sides or at a corner of
            // the area inside the strip.
            let short = |d: f64| (params.radius * params.radius - d * d).max(0.0).sqrt();
            let sides = [-half, half].into_iter().filter_map(|d| {
                crossing(&area, u, v, c + d).map(|(a, b)| (a + short(d), b - short(d)))
            });
            let corners_in = area
                .iter()
                .map(|p| (p.dot(v) - c, p.dot(u)))
                .filter(|&(d, _)| d.abs() <= half)
                .map(|(d, along)| (along + short(d), along - short(d)));
            let (lo, hi) = crossing(&area, u, v, c)
                .into_iter()
                .chain(sides)
                .chain(corners_in)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| {
                    (lo.min(a), hi.max(b))
                });
            // With nothing found, which cannot be for a line across the area,
            // the full reach.
            let done = if lo <= hi { (lo, hi) } else { full };
            // Never short of where it is done, one rule for every end: run the
            // full extension, or end at a turn, or further where that is.
            let beyond = |(p, q): (f64, f64)| (p.min(done.0), q.max(done.1));
            let reach = beyond(full);
            let turn = crossing(&turning, u, v, c).map_or(done, beyond);
            // Each kept to where the centre may go: cut off at a held side.
            let (a, b) = keep.along(u, v, c)?;
            let kept = |(p, q): (f64, f64)| ((p.max(a), q.min(b)), (p < a, q > b));
            let ((reach, reach_held), (turn, turn_held)) = (kept(reach), kept(turn));
            // A line a held side leaves no length of, as one through a corner
            // between two may, is left out: the sides' own cuts reach there.
            (!params.held.any() || reach.1 - reach.0 > 1e-9).then_some(Line {
                across: c,
                reach,
                turn,
                keep: (a, b),
                reach_held,
                turn_held,
            })
        })
        .collect())
}

/// What the passes must span: the area, a radius in from each held side.
/// Where one held side is less than a radius from the free side across from
/// it, a pass a radius in from the held side alone covers all between; two
/// held sides nearer than the tool is wide are refused.
fn inner(params: &FaceParams) -> Result<(DVec2, DVec2), StrategyError> {
    let (lo, hi) = params.area;
    let (r, h) = (params.radius, params.held);
    let axis = |name, low, high, (held_lo, held_hi): (bool, bool), a: f64, b: f64| {
        let (p, q) = (
            if held_lo { a + r } else { a },
            if held_hi { b - r } else { b },
        );
        match (p <= q, held_lo, held_hi) {
            (true, ..) => Ok((p, q)),
            (false, true, true) => Err(StrategyError::from(Box::new(HeldTooNarrow {
                axis: name,
                low,
                high,
                width: b - a,
                diameter: 2.0 * r,
            }))),
            (false, true, false) => Ok((p, p)),
            (false, ..) => Ok((q, q)),
        }
    };
    let (x0, x1) = axis("X", "left", "right", (h.left, h.right), lo.x, hi.x)?;
    let (y0, y1) = axis("Y", "front", "back", (h.front, h.back), lo.y, hi.y)?;
    Ok((dvec2(x0, y0), dvec2(x1, y1)))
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
