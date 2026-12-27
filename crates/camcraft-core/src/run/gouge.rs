//! Whether a program cuts into the part, asked of the part itself, with no
//! grid between: the check the program must pass not to be refused (CC112),
//! and the note that an operation cut into what it was to leave (CC226).
//!
//! # The rule
//!
//! Along every move the program feeds on, the cutting tool, shrunk all round
//! by the slack, is dropped onto the part as the setup's operations mean to
//! leave it ([`MeantPart`]). Where it comes to rest above the tool's tip,
//! the tool is more than the slack into the part. The slack is the job's
//! tolerance and the operation's smoothing tolerance, which the program
//! follows the part within. The tool is the job's cutter with nothing added
//! but stock to leave below nothing, which is a cut past the part asked
//! for. With the operation's stock to leave and each group of faces' own as
//! well, the same drop says where it cut into what it was to leave.
//!
//! The moves are the engine's own, as they are posted before the post rounds
//! them to its decimals: nothing here reads a program back.
//!
//! # One question
//!
//! Each move is asked what everything that lays moves on the part asks as it
//! lays them ([`KeepOut`]): so what a strategy or the linker accepted, the
//! check accepts, and the way it samples, and what it promises, is said
//! there. Moves are looked at in parallel and their answers added up in
//! order, so the result does not depend on thread count.

use camcraft_job::{Operation, SurfaceAction};
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::cutter::keep_out::{KeepOut, Verdict};
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::path::toolpath::{Move, MoveRole};
use glam::DVec3;
use rayon::prelude::*;

use super::meant::MeantPart;
use super::{OperationResult, RunError, tool_of};
use crate::world::World;

/// Where a program's tool went into the part, or into what it was to leave.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Incursion {
    /// Moves that go in.
    pub moves: u64,
    /// The first of them, by its place in the program, and where on it the
    /// tool went deepest in.
    pub first: Option<(usize, DVec3)>,
    /// How far the tool, shrunk by the slack, came to rest above its tip at
    /// worst, in millimetres: how much higher it would have to be to clear
    /// the part straight up. Beside a wall, the wall's height above its tip,
    /// however little it is into it.
    pub deepest: f64,
    /// How far the tool was into the part past the slack at worst, the
    /// shortest way out, sideways or up, in millimetres: the most, of the
    /// moves that go in, of how much more than the slack the tool must be
    /// shrunk by all round, where each goes deepest in, to be clear of it
    /// ([`all_round`]). Never more than [`deepest`](Self::deepest).
    pub all_round: f64,
    /// Single-triangle tests made.
    pub tests: u64,
}

impl Incursion {
    /// Whether the tool went in anywhere.
    pub fn found(&self) -> bool {
        self.moves > 0
    }
}

/// What the check found of one operation's program.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gouges {
    /// Where its tool went into the part as meant (CC112).
    pub into_part: Incursion,
    /// Where it went into the stock it was to leave, its own and its groups'
    /// (CC226): `None` where it was to leave none.
    pub into_left: Option<Incursion>,
    /// The slack: the tolerance and the smoothing tolerance, in millimetres.
    pub slack: f64,
}

/// Operation `spec` of `world`'s job, as `made`, checked against `part`, the
/// part as its setup means to leave it, laid out as `world` has it.
pub fn gouges(
    world: &World<'_>,
    spec: &Operation,
    made: &OperationResult,
    part: &MeantPart<'_>,
) -> Result<Gouges, RunError> {
    let job = world.job();
    let (tool, cutting) = tool_of(job, spec)?;
    // As the job means it now, as its tool is built: a result made before it
    // changed is checked against it. No machine reaches the slack or the
    // stock to leave.
    let r = spec.resolve(tool, job, None);
    let slack = r.total_tolerance(job.tolerance);
    let base = cutting.base();
    let leave = r.passes.stock_to_leave;
    // Into the part: the cutter, cut past the part only as asked.
    let into = Allowance::new(leave.radial.min(0.0), leave.axial.min(0.0))?;
    let tool = EffectiveTool::of(base, into)?;
    let whole = PartSurfaces::whole(part.cutter());
    let seat = world.drop(&whole, &tool)?;
    let into_part = incursion(made.path.moves(), |s| world.clear(&seat, s), slack);
    // Into what it was to leave: with its stock to leave and its groups'.
    let groups_leave = spec
        .surfaces
        .groups
        .iter()
        .any(|g| g.action == SurfaceAction::Machine && (g.radial > 0.0 || g.axial > 0.0));
    let into_left = if leave.radial > 0.0 || leave.axial > 0.0 || groups_leave {
        let surfaces = world.part(&spec.surfaces, &spec.name)?;
        let seat = world.drop(&surfaces, &cutting)?;
        Some(incursion(
            made.path.moves(),
            |s| world.clear_of_machined(&seat, s),
            slack,
        ))
    } else {
        None
    };
    Ok(Gouges {
        into_part,
        into_left,
        slack,
    })
}

/// Where `moves` go in, as `keep` asks of each that feeds to `slack`;
/// `keep(s)` asks it to `s`.
fn incursion<'s>(
    moves: &[Move],
    keep: impl Fn(f64) -> KeepOut<'s> + Sync,
    slack: f64,
) -> Incursion {
    let held = keep(slack);
    let starts: Vec<DVec3> = std::iter::once(moves.first().map_or(DVec3::ZERO, |m| m.to))
        .chain(moves.iter().map(|m| m.to))
        .collect();
    let each: Vec<(Verdict, f64)> = moves
        .par_iter()
        .zip(starts.par_iter())
        .with_max_len(AT_ONCE)
        .map(|(m, &from)| {
            if m.role == MoveRole::Rapid {
                return (Verdict::default(), 0.0);
            }
            let v = held.along(from, m);
            let round = v
                .deepest
                .map_or(0.0, |(deep, at)| all_round(&keep, slack, at, deep));
            (v, round)
        })
        .collect();
    let mut out = Incursion::default();
    for (i, (v, round)) in each.iter().enumerate() {
        out.tests += v.tests;
        if let Some((deep, at)) = v.deepest {
            out.moves += 1;
            out.first.get_or_insert((i, at));
            out.deepest = out.deepest.max(deep);
            out.all_round = out.all_round.max(*round);
        }
    }
    out
}

/// How far the tool with its tip at `p`, `rise` too low there to clear the
/// part straight up, is into it past `slack` the shortest way out, sideways
/// or up: how much more than the slack `keep` must shrink it by all round
/// for it to be clear there, to a ten-thousandth of a millimetre. No more
/// than `rise`: shrunk by that all round, it lies inside itself raised by it.
fn all_round<'s>(keep: &impl Fn(f64) -> KeepOut<'s>, slack: f64, p: DVec3, rise: f64) -> f64 {
    let (mut into, mut clear) = (0.0, rise);
    while clear - into > ALL_ROUND_TO {
        let mid = 0.5 * (into + clear);
        if keep(slack + mid).in_at(p).is_some() {
            into = mid;
        } else {
            clear = mid;
        }
    }
    clear
}

/// The most moves one thread takes at once. A move that goes in takes a
/// thousand times as long as one that does not, and those that do come
/// together, as the turns of a helix: more at once would leave them all to
/// one thread.
const AT_ONCE: usize = 4;

/// How near [`all_round`] finds how far a tool is into the part, in
/// millimetres.
const ALL_ROUND_TO: f64 = 1e-4;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
