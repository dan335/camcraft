//! The rings cut into the path, in the tree's order, each the way it cuts.
//!
//! # The rule
//!
//! The regions each ring bounds nest, and are cut region by region, the
//! nearest next ([`Nested`]). Each line lies on one side of its region
//! ([`Side`]): round its outside, the region inside it, or round a hole of
//! it, the region outside it. A line is cut before its region's children
//! where the cut goes on into its region ([`before_children`]): from the
//! boundary in (outside in), the rings round a region's outside, then what
//! is inside them, then the rings round its holes; from the middle out
//! (inside out), the other way, so the two families are not cut by turns
//! (decision 0041). A field measured out from inner edges grows every ring
//! out from a hole, so every line of it is a hole's, and inside out is its
//! own order. Each line is cut toward the side still to finish, its field's
//! higher side where its field's lines are cut before their children.
//!
//! From the boundary in, the field's first rings climb the flank beside the
//! part from the cut at the Bottom, with nothing under the tool. Cut so, each
//! would be under material the rings above it have yet to take: the rings
//! wholly on the flank are cut first instead, from the top down, and the
//! field's from where the last of them ends. Which they are is told by the
//! surface, which marks the flank as it builds it, not by a drop: a ring
//! point there is where the tool's side touches the wall, and a drop there
//! comes out either way by rounding. From the middle out, the field
//! comes down the flank last, from the top, as it is.
//!
//! Rings that are no region's, cut one after another (the band into a far
//! edge, the rings round a spine), are one node's sequence ([`Pass::Sequence`]), listed from the
//! boundary in, cut in that order from the boundary in and the other way
//! from the middle out.
//!
//! Climbing with a clockwise spindle has the material the cutter meets on
//! the tool's right (decision 0096): on a wall, the wall, whichever side is
//! still to finish, so round a hollow and round a boss alike; on level
//! ground, the side still to finish ([`Cut::reverses`]). Both ways, as
//! before it, cuts each line toward the side still to finish as climbing
//! there would, and starts an open pass at whichever end is nearer. Each
//! closed ring starts where it crosses
//! the line out from where the first started, so the seam where each steps
//! to the next is straight seen from above. Where strips break the ground
//! into zones (decision 0039), each zone's tree is cut whole before the
//! next's, on the one seam.

use crate::cutter::surfaces::Seat;
use crate::cutter::tool::ToolProfile;
use crate::job::{CutDirection, PassOrder};
use crate::path::toolpath::Toolpath;
use crate::strategy::StrategyError;
use crate::strategy::emit::{Emit, Run};
use crate::strategy::nesting::{Cuts, Nested, distance, take_nearest};

use super::ScallopParams;
use super::lay::{Laid, Worked};
use super::rings::Planned;

/// Which side of a line its region lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// Round the region's outside: the region inside it.
    Outer,
    /// Round a hole of the region: the region outside it.
    Hole,
}

/// Whether a line on `side` of its region is cut before the region's
/// children, cut in `order`: where the cut goes on into its region.
pub(super) fn before_children(order: PassOrder, side: Side) -> bool {
    (order == PassOrder::OutsideIn) == (side == Side::Outer)
}

/// What a node of the tree cuts: a pass, taken with the rest of its slot the
/// nearest next, or a sequence of groups, each taken so in turn.
enum Pass {
    Run(Run),
    Sequence(Vec<Vec<Run>>),
}

impl Pass {
    /// Where it starts, seen from above.
    fn start(&self) -> Option<glam::DVec2> {
        match self {
            Self::Run(run) => run.points.first(),
            Self::Sequence(groups) => groups.iter().flatten().next()?.points.first(),
        }
        .map(|p| p.truncate())
    }
}

/// The rings of each zone's tree, laid on the part as `worked`, cut into a
/// path zone by zone, each from its roots, then its `last`, each the nearest
/// next; with how many passes it has. One seam runs through them all, from
/// where the first ring starts. From the boundary in, the rings wholly down
/// the flank beside the part come first, from the top down.
pub(super) fn cut(
    seat: &Seat<'_>,
    zones: Vec<(Planned, Vec<Worked>)>,
    params: &ScallopParams,
) -> Result<(Toolpath, u64), StrategyError> {
    let mut emit = Emit::new(params.feed);
    // Where the seam runs straight down a wall, the way from one ring onto
    // the next below is a plunge further than a cut step: down along the ring
    // instead, at the linking's default ramp angle, as contour finishing goes
    // from level to level, onto a ring that starts within half the tool of
    // where the last ended.
    emit.ramp = Some((params.ramp, 0.5 * seat.tool().max_radius()));
    emit.ramp_past = Some(params.max_cut_step);
    let mut cut = Cut {
        emit,
        toward_higher: false,
        direction: params.direction,
        climb_right: params.climb_right,
        stepover: params.stepover,
        seat,
        tolerance: params.tolerance,
    };
    let inside_out = params.order == PassOrder::InsideOut;
    let mut zones = zones;
    // From the boundary in, the rings wholly down the flank beside the part,
    // nothing under the tool, are cut first, from the top down: so no ring
    // there is cut under material a ring above it has yet to take. Which they
    // are the surface knows from how it was built ([`Laid::flank`]); a drop
    // there, the tool's side touching the part, would say either. A ring
    // that crosses onto the part is the field's, cut after them from where
    // the last of them ended. From the middle out the field's own order cuts
    // them last, top down.
    if !inside_out {
        let mut flank: Vec<(Side, Run)> = Vec::new();
        for (planned, worked) in &mut zones {
            for w in worked.iter_mut() {
                let lines = [&mut w.outer, &mut w.holes]
                    .into_iter()
                    .chain(w.sequence.iter_mut());
                for runs in lines {
                    let (off, on): (Vec<Laid>, Vec<Laid>) =
                        std::mem::take(runs).into_iter().partition(|l| l.flank);
                    *runs = on;
                    flank.extend(off.into_iter().map(|l| (planned.side, l.run)));
                }
            }
        }
        flank.sort_by(|(_, a), (_, b)| top(b).total_cmp(&top(a)));
        for (side, run) in flank {
            cut.toward_higher = before_children(params.order, side);
            cut.runs(vec![run])?;
        }
    }
    for (planned, worked) in zones {
        let toward_higher = before_children(params.order, planned.side);
        let mut tree = Nested::new();
        let mut roots = Vec::new();
        for (plan, w) in planned.plans.into_iter().zip(worked) {
            let runs = |runs: Vec<Laid>| {
                runs.into_iter()
                    .map(|l| Pass::Run(l.run))
                    .collect::<Vec<_>>()
            };
            // A sequence sits where a line round the region's outside does.
            let mut outer = runs(w.outer);
            if !w.sequence.is_empty() {
                let mut sequence: Vec<Vec<Run>> = w
                    .sequence
                    .into_iter()
                    .map(|ring| ring.into_iter().map(|l| l.run).collect())
                    .collect();
                if inside_out {
                    sequence.reverse();
                }
                outer.push(Pass::Sequence(sequence));
            }
            let holes = runs(w.holes);
            let i = tree.push(if before_children(params.order, Side::Outer) {
                (outer, holes)
            } else {
                (holes, outer)
            });
            // A child nested before it is pushed: only the parent must be there.
            for c in plan.children {
                tree.nest(i, c);
            }
            if plan.root {
                roots.push(i);
            }
        }
        tree.settle(Pass::start);
        // The higher side of a line as found is on its left: the side still
        // to finish, cutting toward the higher. Which way each is cut is its
        // own ([`Cut::reverses`]).
        cut.toward_higher = toward_higher;
        for mut roots in [roots, planned.last] {
            loop {
                let at = cut.emit.at;
                let Some(root) = take_nearest(&mut roots, |&r| distance(tree.anchor(r), at)) else {
                    break;
                };
                tree.cut(root, &mut cut)?;
            }
        }
    }
    Ok((cut.emit.path, cut.emit.passes))
}

/// The height of `run`'s highest point.
fn top(run: &Run) -> f64 {
    run.points
        .iter()
        .map(|p| p.z)
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Cutting the rings into the path, in order, from where the tool is.
struct Cut<'s> {
    emit: Emit,
    /// Whether the lines now cut are cut toward their higher side, their
    /// left as found: the side still to finish.
    toward_higher: bool,
    /// Which way they are asked to cut.
    direction: CutDirection,
    /// Whether climbing has the material on the tool's right, as with a
    /// clockwise spindle.
    climb_right: bool,
    /// How far apart neighbouring rings are, along the surface.
    stepover: f64,
    /// The part: where the material a ring meets stands, and to put a point
    /// of each ring where it crosses the seam.
    seat: &'s Seat<'s>,
    tolerance: f64,
}

impl Cut<'_> {
    /// `ring`, closed, with a point of its own where it crosses the seam
    /// ([`Seam::crossing`](crate::strategy::emit::Seam::crossing)), so
    /// it starts on it: on the chord there, raised onto the part where the
    /// chord dips into it, as it may by the tolerance. Where the tool there
    /// would be below where it rests, beside a wall the chord bows into, it
    /// starts at the nearer of the chord's ends instead.
    fn on_the_seam(&self, ring: &mut Run) {
        let (Some(seam), Some(at)) = (self.emit.seam(), self.emit.at) else {
            return;
        };
        let Some((i, t)) = seam.crossing(ring, at) else {
            return;
        };
        let n = ring.points.len();
        let (Some(&a), Some(&b)) = (ring.points.get(i), ring.points.get((i + 1) % n)) else {
            return;
        };
        let q = a.lerp(b, t);
        if q.distance(a) < 1e-6 || q.distance(b) < 1e-6 {
            return;
        }
        match self.seat.drop_at(q.x, q.y) {
            Some(rest) if rest > q.z + self.tolerance => {}
            rest => ring
                .points
                .insert(i + 1, q.truncate().extend(rest.map_or(q.z, |z| z.max(q.z)))),
        }
    }

    /// `runs`, the nearest next, each the way it cuts ([`Cut::reverses`]);
    /// the seam goes out from where the first closed one starts to the side
    /// still to finish, so each ring steps to the next along one straight
    /// line seen from above.
    fn runs(&mut self, runs: Vec<Run>) -> Result<(), StrategyError> {
        let mut each = Vec::with_capacity(runs.len());
        for mut run in runs {
            let reverse = self.reverses(&run);
            if reverse {
                run.points.reverse();
            }
            if run.closed {
                self.on_the_seam(&mut run);
            }
            each.push((run, Some(self.toward_higher != reverse)));
        }
        let both_ways = self.direction == CutDirection::BothWays;
        self.emit.nearest_first_on_a_seam(each, both_ways)
    }

    /// Whether `run`, as found, its higher side on its left, is turned round
    /// to cut the way asked.
    ///
    /// Both ways, every line goes toward the side still to finish as climbing
    /// would have it there, and an open one may start at either end. Asked to
    /// climb, or to cut conventional, the line goes the way that puts the
    /// material its cutter meets on the side asked: climbing with a clockwise
    /// spindle, the tool's right ([`material_on_the_right`](Self::material_on_the_right)).
    /// A line that meets material on one side along part of it and on the
    /// other along the rest, round a hollow's wall and then a boss's, goes
    /// the way that puts the more of it as asked.
    fn reverses(&self, run: &Run) -> bool {
        let right = self.climb_right != (self.direction == CutDirection::Conventional);
        // Toward the side still to finish, on the right where that is asked.
        let finishing = self.toward_higher == right;
        if self.direction == CutDirection::BothWays {
            return finishing;
        }
        let met = self.material_on_the_right(run);
        if met == 0.0 {
            finishing
        } else {
            (met > 0.0) != right
        }
    }

    /// How far the material a ring's cutter meets stands to its right, as it
    /// was found, rather than its left: positive to the right, summed along
    /// it and weighted by length.
    ///
    /// Where the tool meets it, the material is the skin the finish takes off
    /// the surface. Along a ring the cutter is in it on two sides: up the
    /// slope, where it touches the surface, the tool's radius out from its
    /// axis on a wall and nothing on level ground (the radius times the sine
    /// of the slope); and on the side still to finish, the next ring's
    /// stepover of skin not yet taken, about half of it beyond where the tool
    /// touches, square to the surface (half the stepover times the slope's
    /// cosine). Where the two sides differ, as down a hollow's wall from the
    /// boundary in, the greater says; on level ground it is the side still to
    /// finish alone, as it always was, and on a wall the wall. The slope is
    /// read from where the tool rests dropped either side of the ring, a
    /// quarter of its radius out.
    fn material_on_the_right(&self, run: &Run) -> f64 {
        let radius = self.seat.tool().max_radius();
        let out = 0.25 * radius;
        // The side still to finish: right of the line as found, or left.
        let finish = if self.toward_higher { -1.0 } else { 1.0 };
        let n = run.points.len();
        let segments = if run.closed { n } else { n.saturating_sub(1) };
        let mut met = 0.0;
        let mut pending = 0.0;
        for i in 0..segments {
            let (Some(a), Some(b)) = (run.points.get(i), run.points.get((i + 1) % n)) else {
                continue;
            };
            let along = (*b - *a).truncate();
            pending += along.length();
            if pending < out && i + 1 < segments {
                continue;
            }
            let Some(left) = along.try_normalize().map(|w| w.perp()) else {
                continue;
            };
            let mid = (*a + *b).truncate() * 0.5;
            let rest = |p: glam::DVec2| self.seat.drop_at(p.x, p.y);
            // How steeply the part rises to the line's left: dropped where
            // nothing is under the tool, the other side is taken as higher.
            let rise = match (rest(mid + out * left), rest(mid - out * left)) {
                (Some(l), Some(r)) => (l - r) / (2.0 * out),
                (Some(_), None) => f64::INFINITY,
                (None, Some(_)) => f64::NEG_INFINITY,
                (None, None) => 0.0,
            };
            // The slope's sine and cosine, up to the left.
            let (sine, cosine) = if rise.is_finite() {
                let h = rise.hypot(1.0);
                (rise / h, 1.0 / h)
            } else {
                (rise.signum(), 0.0)
            };
            met += pending * (-radius * sine + 0.5 * self.stepover * cosine * finish);
            pending = 0.0;
        }
        met
    }
}

impl Cuts<Pass> for Cut<'_> {
    type Error = StrategyError;

    fn at(&self) -> Option<glam::DVec2> {
        self.emit.at
    }

    /// A slot's runs, the nearest next; then each sequence, group by group.
    fn cut(&mut self, passes: Vec<Pass>) -> Result<(), StrategyError> {
        let mut runs = Vec::new();
        let mut sequences = Vec::new();
        for pass in passes {
            match pass {
                Pass::Run(run) => runs.push(run),
                Pass::Sequence(groups) => sequences.push(groups),
            }
        }
        if !runs.is_empty() {
            self.runs(runs)?;
        }
        for group in sequences.into_iter().flatten() {
            if !group.is_empty() {
                self.runs(group)?;
            }
        }
        Ok(())
    }
}
