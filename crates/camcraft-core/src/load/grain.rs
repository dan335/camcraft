//! Walls cut against the grain, where tear-out happens ([decision 0061]).
//!
//! The edge at a wall moves along it at the spindle's speed, the way the
//! spindle's turning and the wall's side of the tool say, whichever way the
//! tool travels: so whether a wall is cut against the grain is a matter of
//! the wall's line, seen from above, against the grain's. With a clockwise
//! spindle, a wall turned clockwise from the grain is cut against it; with a
//! counter-clockwise one, a wall turned the other way. Cut conventional, the
//! edge leaves the wall lifting the fibres, where torn grain is found; cut
//! climbing, it comes to the wall pressing them in.
//!
//! A flag, not a prediction: a board's grain wanders, and nothing here says
//! a wall will tear.
//!
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md

use std::f64::consts::FRAC_1_SQRT_2;

use camcraft_sim::stock::Stock;
use glam::{DVec2, DVec3};

use super::engagement::{Engagement, IN_MATERIAL, nearest_cell};
use crate::job::SpindleDirection;
use crate::path::toolpath::Toolpath;

/// How far, in degrees, a wall's line is turned from the grain the way that
/// cuts against it, at least and at most, for the wall to be noted. Under
/// the least, oak routed against the grain kept a good surface (at 10° and
/// 20°), and a wall so near the grain is cut by the grain's own wander as
/// much as by its line; past the most, the wall is nearly square across the
/// grain, end grain, where which way the fibres run against the edge is the
/// grain's wander's to say. Both are judgements on the studies the decision
/// names, not measured limits.
pub const AGAINST: (f64, f64) = (20.0, 80.0);

/// How far the travel must go along the level, of each unit it goes, for a
/// wall's line to be read from it: a move steeper is a plunge, and the wall
/// it leaves is a hole's, read as the helix round it goes.
const LEVEL: f64 = 1.0e-6;

/// How far, in degrees, a wall along `line`, a unit vector in the level, is
/// turned from the grain `grain`, a unit vector, the way that cuts against
/// it with a spindle turning `spindle`: nothing where it is cut with it. The
/// same for either way along the line and either way along the grain.
pub fn against(grain: DVec2, line: DVec2, spindle: SpindleDirection) -> f64 {
    // From the grain to the line, anticlockwise, in (−90°, 90°].
    let mut turned = grain.perp_dot(line).atan2(grain.dot(line)).to_degrees();
    if turned > 90.0 {
        turned -= 180.0;
    } else if turned <= -90.0 {
        turned += 180.0;
    }
    let clockwise = match spindle {
        SpindleDirection::Clockwise => -turned,
        SpindleDirection::CounterClockwise => turned,
    };
    clockwise.max(0.0)
}

/// Whether a wall turned `degrees` against the grain is noted.
pub fn noted(degrees: f64) -> bool {
    (AGAINST.0..=AGAINST.1).contains(&degrees)
}

/// A stretch of a path, over consecutive moves, that cuts a wall against
/// the grain conventional.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// The move it starts in.
    pub at: usize,
    /// Where it starts.
    pub from: DVec3,
    /// Where it ends.
    pub to: DVec3,
    /// How long it is, in millimetres.
    pub length: f64,
}

/// Which way the grain runs in a setup's level, where a setup's places lay
/// it ([decision 0091]): one way over all of it where every place lays it
/// alike, as one place does; else block by block, each block of stock the
/// way its own place lays it.
///
/// [decision 0091]: ../../../../docs/decisions/0091-layouts.md
#[derive(Debug, Clone, PartialEq)]
pub enum Grains {
    /// The same everywhere: a unit vector along it, or nothing where the
    /// stock gives no grain or the places look at its sides.
    One(Option<DVec2>),
    /// Block by block: each block's footprint, its least and greatest
    /// corner seen from above, with the grain along it there.
    ByBlock(Vec<(DVec2, DVec2, Option<DVec2>)>),
}

impl Default for Grains {
    fn default() -> Self {
        Self::One(None)
    }
}

impl Grains {
    /// Whether there is no grain anywhere to read walls against.
    pub fn is_none(&self) -> bool {
        match self {
            Self::One(g) => g.is_none(),
            Self::ByBlock(blocks) => blocks.iter().all(|(.., g)| g.is_none()),
        }
    }

    /// The grain at `p`, seen from above: the block's it lies in, or the
    /// nearest block's where it lies in none, as the tool's tip outside a
    /// block does.
    pub fn at(&self, p: DVec2) -> Option<DVec2> {
        match self {
            Self::One(g) => *g,
            Self::ByBlock(blocks) => blocks
                .iter()
                .map(|&(lo, hi, g)| (p.clamp(lo, hi).distance_squared(p), g))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .and_then(|(_, g)| g),
        }
    }
}

/// What a path's walls come to against the grain.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TearOut {
    /// How far it goes in material, in millimetres.
    pub in_material: f64,
    /// How far it cuts a wall against the grain conventional: what is noted.
    pub conventional: f64,
    /// How far it cuts a wall against the grain climbing.
    pub climbing: f64,
    /// The longest stretch cutting a wall against the grain conventional.
    pub longest: Option<Stretch>,
}

impl TearOut {
    /// The walls `path` cuts, as `met` read them, that still stand in
    /// `after`, the material when the operation is done, against the grain
    /// `grain` lays where each is cut, in the path's level, with its spindle
    /// turning `spindle`.
    ///
    /// A wall a later pass of the same operation cuts away, as a clearing
    /// pass's side does to the next pass's, is no wall the part keeps, and is
    /// not counted: it stands where, just outside the tool's rim on its side,
    /// the material when the operation is done is higher than the tool's tip.
    pub fn of(
        path: &Toolpath,
        met: &Engagement,
        grain: &Grains,
        spindle: SpindleDirection,
        after: &Stock,
    ) -> Self {
        // Which side of the tool cuts conventional: the right where the
        // spindle keeps the material there cutting conventional.
        let conventional_right = spindle.keeps_on_right(true);
        let field = after.top();
        // Where the wall is read, from the axis: half a cell's diagonal
        // outside the rim, as the reading reads the side.
        let reach = (met.diameter / 2.0 + field.pitch() * FRAC_1_SQRT_2) / field.pitch();
        // Whether a wall on the tool's side `toward`, a unit vector, with its
        // tip at `tip`, still stands when the operation is done.
        let stands = |tip: DVec3, toward: DVec2| {
            let at = (tip.truncate() - field.origin()) / field.pitch() + toward * reach;
            nearest_cell(field, at).is_some_and(|(_, h)| h > tip.z + IN_MATERIAL)
        };
        let mut out = TearOut::default();
        let mut open: Option<Stretch> = None;
        let close = |open: &mut Option<Stretch>, out: &mut TearOut| {
            if let Some(s) = open.take()
                && out.longest.is_none_or(|l| s.length > l.length)
            {
                out.longest = Some(s);
            }
        };
        for (i, (from, m)) in path.steps().enumerate() {
            let e = met.met(i);
            let Some(from) = from.filter(|_| e.engaged()) else {
                close(&mut open, &mut out);
                continue;
            };
            let n = f64::from(e.samples().max(1));
            let share = m.length(from) / n;
            for (j, lead) in (0u32..).zip(met.leads(i)) {
                if lead.is_none() {
                    close(&mut open, &mut out);
                    continue;
                }
                out.in_material += share;
                let t = (f64::from(j) + 0.5) / n;
                let level = m
                    .tangent_at(from, t)
                    .map(DVec3::truncate)
                    .filter(|d| d.length() > LEVEL)
                    .map(DVec2::normalize);
                // The grain where the tool is: one way, or its block's.
                let here = match grain {
                    Grains::One(g) => *g,
                    Grains::ByBlock(_) => grain.at(m.point_at(from, t).truncate()),
                };
                let Some(along) =
                    level.filter(|d| here.is_some_and(|grain| noted(against(grain, *d, spindle))))
                else {
                    close(&mut open, &mut out);
                    continue;
                };
                // The tool's left and right, and which of them a wall stands
                // on, left there and kept.
                let tip = m.point_at(from, t);
                let left = along.perp();
                let (conventional_side, climbing_side) = if conventional_right {
                    ((e.walls.right, -left), (e.walls.left, left))
                } else {
                    ((e.walls.left, left), (e.walls.right, -left))
                };
                let kept = |(wall, toward): (bool, DVec2)| wall && stands(tip, toward);
                if kept(climbing_side) {
                    out.climbing += share;
                }
                if !kept(conventional_side) {
                    close(&mut open, &mut out);
                    continue;
                }
                out.conventional += share;
                let to = m.point_at(from, (f64::from(j) + 1.0) / n);
                let s = open.get_or_insert(Stretch {
                    at: i,
                    from: m.point_at(from, f64::from(j) / n),
                    to,
                    length: 0.0,
                });
                s.to = to;
                s.length += share;
            }
        }
        close(&mut open, &mut out);
        out
    }

    /// The share of its length in material that cuts a wall against the
    /// grain conventional: nothing where it is never in material.
    pub fn share(&self) -> f64 {
        if self.in_material > 0.0 {
            self.conventional / self.in_material
        } else {
            0.0
        }
    }
}
