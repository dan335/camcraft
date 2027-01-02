//! What a setup's operations mean to cut into the part, and the part as they
//! mean to leave it.
//!
//! # Declared, not reported
//!
//! An operation that cuts into the part on purpose says so by what the job
//! asks of it, and only that: a 2D chamfer's bevels come from its picked
//! edges, its tool's cone, its width and its tip offset ([`bevel`]); a
//! thread's from its picked holes, as its Top and Bottom take them, and its
//! pitch diameter offset ([`threaded`]). Nothing is taken from what the
//! strategy did, so a strategy that cut more than asked is not excused by
//! having said so. Stock to leave below nothing, the third way, is the
//! operation's own tool, and needs nothing here.
//!
//! # The part as meant
//!
//! Each declared cut is a few convex pieces of space ([`Declared::pieces`]),
//! each no bigger than the cut, by at most a hair, and at most a quarter of
//! the tolerance smaller where a curve is made of planes: a chamfer's flank
//! along each straight of its edge, and round each corner the part turns
//! away from, as cones; a thread's cylinder from its bottom to its top. The
//! part's surface inside them is carved away ([`carved`]); what the cut
//! leaves of the part's faces stands round the opening. A tool cutting past
//! the declared cut meets those faces, which is how a cut deeper than
//! declared is found: a thread cut wider meets the hole's top face beyond
//! the tooth's reach, a chamfer cut deeper the top face past its width and
//! the wall below its foot. A cut that went below a declared face's middle
//! without reaching what it leaves round it would not be found.

use std::sync::Arc;

use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::carve::{Piece, carved};
use camcraft_geom::mesh::TriMesh;
use camcraft_job::tool_shape::{Cutter, ToolProfile};
use camcraft_job::{Job, JobError, Operation, Own, Resolved};
use camcraft_strategy::chamfer::{Bevel, BevelAsked, bevel};
use camcraft_strategy::thread::{Threaded, threaded};
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use glam::{DVec2, DVec3, dvec3};

use super::operation::{Named, chamfers_picked, curve_tolerance, heights_of, round_walls};
use super::{OperationResult, RunError, tool_of};
use crate::setup::features::Picking;
use crate::setup::{Bodies, Prepared};

/// A cut an operation declares it makes into the part.
#[derive(Debug, Clone, PartialEq)]
pub enum Declared {
    /// A 2D chamfer's, along one edge.
    Bevel(Bevel),
    /// A thread's, in one hole.
    Thread(Threaded),
}

impl Declared {
    /// How high the part is meant to be at `p`, seen from above, once cut;
    /// `None` where this cuts nothing.
    pub fn height_at(&self, p: DVec2) -> Option<f64> {
        match self {
            Declared::Bevel(b) => b.height_at(p),
            Declared::Thread(t) => t.height_at(p),
        }
    }

    /// The convex pieces of space it takes, to `tolerance`: see the module's
    /// docs.
    pub fn pieces(&self, tolerance: f64) -> Vec<Piece> {
        match self {
            Declared::Bevel(b) => bevel_pieces(b, tolerance),
            Declared::Thread(t) => thread_pieces(t, tolerance),
        }
    }
}

/// Each of `job`'s setup `index`'s operations' declared cuts, by its place,
/// for those with paths in `operations`; nothing for any other.
pub fn declared(
    job: &Job,
    index: usize,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    operations: &[OperationResult],
) -> Result<Vec<Vec<Declared>>, RunError> {
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    setup
        .operations
        .iter()
        .enumerate()
        .map(|(i, op)| {
            let made = operations.get(i).is_some_and(|o| o.made.has_paths());
            // As the job means it now, which a check of a result made before
            // it changed reads: resolved from the job, not the result. No
            // machine reaches what a cut declares.
            match job.tool_for(op) {
                Some(tool) if op.enabled && made => {
                    let r = op.resolve(tool, job, None);
                    declared_by(job, (op, &r), prepared, bodies)
                }
                _ => Ok(Vec::new()),
            }
        })
        .collect()
}

/// What `op`, which resolved to `r`, declares it cuts into the part.
fn declared_by(
    job: &Job,
    (op, r): (&Operation, &Resolved),
    prepared: &Prepared,
    bodies: &Bodies<'_>,
) -> Result<Vec<Declared>, RunError> {
    let named = Named::of(op);
    match r.own {
        Own::Chamfer2d {
            width, tip_offset, ..
        } => {
            let (_, tool) = tool_of(job, op)?;
            let Cutter::Cone(cone) = *tool.base() else {
                return Ok(Vec::new());
            };
            let asked = BevelAsked {
                tip: cone.tip(),
                radius: cone.max_radius(),
                rise: cone.rise(),
                width,
                tip_offset,
                tolerance: curve_tolerance(job),
            };
            let chamfers = chamfers_picked(job, named, prepared, bodies)?;
            Ok(chamfers
                .edges
                .iter()
                .map(|e| Declared::Bevel(bevel(e, &asked)))
                .collect())
        }
        Own::Thread {
            pitch_diameter_offset,
            ..
        } => {
            let picking = Picking::new(&op.selection, prepared, bodies, job.tolerance);
            let heights = heights_of((&op.name, &r.heights), &picking, &prepared.heights())?;
            let rounds = round_walls(job, (named, r), prepared, bodies, &heights)?;
            Ok(rounds
                .iter()
                .filter_map(|r| threaded(r, pitch_diameter_offset))
                .map(Declared::Thread)
                .collect())
        }
        _ => Ok(Vec::new()),
    }
}

/// The part as a setup's operations mean to leave it: its surface, less
/// what their declared cuts take ([`Declared::pieces`]), with an index to
/// drop a tool onto it by.
#[derive(Debug)]
pub struct MeantPart<'p> {
    part: Part<'p>,
}

/// The part as meant: the model's own, where nothing is declared.
#[derive(Debug)]
enum Part<'p> {
    Model(&'p Prepared),
    Carved(TriMesh, Arc<MeshBvh>),
}

impl<'p> MeantPart<'p> {
    /// The part `prepared` lays out, less `cuts`, to `tolerance`.
    pub fn new(
        prepared: &'p Prepared,
        cuts: &[Declared],
        tolerance: f64,
    ) -> Result<Self, RunError> {
        if cuts.is_empty() {
            return Ok(Self {
                part: Part::Model(prepared),
            });
        }
        let pieces: Vec<Piece> = cuts.iter().flat_map(|c| c.pieces(tolerance)).collect();
        let mesh = carved(&prepared.part, &pieces).map_err(crate::setup::PrepareError::from)?;
        let bvh = Arc::new(MeshBvh::new(&mesh));
        Ok(Self {
            part: Part::Carved(mesh, bvh),
        })
    }

    /// Setup `index` of `job`'s part as its operations with paths in
    /// `operations` mean to leave it.
    pub fn of(
        job: &Job,
        index: usize,
        prepared: &'p Prepared,
        bodies: &Bodies<'_>,
        operations: &[OperationResult],
    ) -> Result<Self, RunError> {
        let cuts: Vec<Declared> = declared(job, index, prepared, bodies, operations)?
            .into_iter()
            .flatten()
            .collect();
        Self::new(prepared, &cuts, job.tolerance)
    }

    /// A drop-cutter over it.
    pub fn cutter(&self) -> DropCutter<'_> {
        match &self.part {
            Part::Model(prepared) => prepared.drop_cutter(),
            Part::Carved(mesh, bvh) => DropCutter::sharing(mesh, Arc::clone(bvh)),
        }
    }
}

/// How far a piece stops short of what is declared, in millimetres: a hair,
/// so a face of the part lying just on what is declared stays.
const HAIR: f64 = 1e-6;

/// The angle between the planes a curved side of a piece is made of: small
/// enough that the planes stray from it by no more than a quarter of
/// `tolerance` at `radius` out, and that a cone rising `rise` for each unit
/// out strays by no more than that in height.
fn step(tolerance: f64, radius: f64, rise: f64) -> f64 {
    let stray = 0.25 * tolerance / (radius * rise.max(1.0)).max(1e-9);
    // 1 - cos(h) <= stray and 1 / cos(h) - 1 <= stray, for half a step h.
    let half = (1.0 / (1.0 + stray)).acos();
    (2.0 * half).clamp(1e-3, std::f64::consts::FRAC_PI_4)
}

/// The directions from `from` to `to`, turning `turn` (positive
/// anticlockwise), no further apart than `step`, both ends among them; and
/// the cosine of half the angle between two of them.
fn fan(from: DVec2, turn: f64, step: f64) -> (Vec<DVec2>, f64) {
    let count = camcraft_geom::steps::bounded_count((turn.abs() / step).ceil()).max(1);
    let between = turn / f64::from(count);
    let start = from.y.atan2(from.x);
    let dirs = (0..=count)
        .map(|k| DVec2::from_angle(start + between * f64::from(k)))
        .collect();
    (dirs, (0.5 * between).cos())
}

/// A plane with the inside where `n · p < d`, its normal level.
fn level(n: DVec2, d: f64) -> (DVec3, f64) {
    (n.extend(0.0), d)
}

/// A chamfer's pieces: one along each straight of its edge, between its
/// ends, or just past an end of an open edge, as the part may have a face
/// square to it there, from just past the edge across to the flank's reach on the part's
/// side, above the flank; and one round each corner the part turns away
/// from, and beyond each end of an open edge, above the flank's cone about
/// it, within the reach.
fn bevel_pieces(b: &Bevel, tolerance: f64) -> Vec<Piece> {
    let n = b.points.len();
    let side = if b.part_on_left { 1.0 } else { -1.0 };
    let segments = if b.closed { n } else { n.saturating_sub(1) };
    // On the edge either side is the part's, to the tolerance its points are
    // from it.
    let edge = tolerance;
    let rise = b.rise;
    let reach = b.reach;
    let flank_d = b.width * rise - HAIR;
    // Each straight: its start, its end, the way it runs and the part's side.
    let straights: Vec<(DVec3, DVec3, DVec2, DVec2)> = (0..segments)
        .filter_map(|i| {
            let (a, e) = (*b.points.get(i)?, *b.points.get((i + 1) % n)?);
            let u = (e - a).truncate().try_normalize()?;
            Some((a, e, u, u.perp() * side))
        })
        .collect();
    let mut out = Vec::new();
    for (k, &(a, e, u, across)) in straights.iter().enumerate() {
        let past = |open: bool| if open && !b.closed { edge } else { 0.0 };
        let (behind, ahead) = (past(k == 0), past(k + 1 == straights.len()));
        let (a2, e2) = (a.truncate(), e.truncate());
        let length = (e2 - a2).length();
        let grade = (e.z - a.z) / length;
        let flank = (
            dvec3(
                grade * u.x + rise * across.x,
                grade * u.y + rise * across.y,
                -1.0,
            ),
            grade * u.dot(a2) + rise * across.dot(a2) - a.z + flank_d,
        );
        let grow = DVec2::splat(reach + edge);
        out.push(Piece::new(
            vec![
                level(-u, -u.dot(a2) + behind),
                level(u, u.dot(a2) + length + ahead),
                level(-across, -across.dot(a2) + edge),
                level(across, across.dot(a2) + reach),
                flank,
            ],
            (a2.min(e2) - grow, a2.max(e2) + grow),
        ));
    }
    let turn_step = step(tolerance, reach, rise);
    // A corner's cone, about `v`, from the part's side `from` turning `turn`,
    // bounded by `walls` besides.
    let cone = |v: DVec3, from: DVec2, turn: f64, walls: [(DVec3, f64); 2]| {
        let v2 = v.truncate();
        let (dirs, cos) = fan(from, turn, turn_step);
        let mut planes = walls.to_vec();
        for d in dirs {
            // Above the cone: z > z_v + rise (d · q / cos - width).
            planes.push((
                (d * (rise / cos)).extend(-1.0),
                rise / cos * d.dot(v2) - v.z + flank_d,
            ));
            // Within the reach: inside the polygon the circle holds.
            planes.push(level(d, d.dot(v2) + reach * cos));
        }
        let grow = DVec2::splat(reach + edge);
        Piece::new(planes, (v2 - grow, v2 + grow))
    };
    let count = straights.len();
    let corners = if b.closed {
        count
    } else {
        count.saturating_sub(1)
    };
    for k in 0..corners {
        let (Some(&(_, v, ua, na)), Some(&(_, _, ub, nb))) =
            (straights.get(k), straights.get((k + 1) % count))
        else {
            continue;
        };
        let turn = na.angle_to(nb);
        // Round a corner the part turns toward, the straights' pieces meet;
        // round one it turns away from, the corner's own is wanted.
        if ua.perp_dot(ub) * side >= -1e-12 || turn.abs() < 1e-12 {
            continue;
        }
        let v2 = v.truncate();
        out.push(cone(
            v,
            na,
            turn,
            [level(-ua, -ua.dot(v2)), level(ub, ub.dot(v2))],
        ));
    }
    if !b.closed
        && let (Some(&(start, _, u, across)), Some(&(_, end, ue, ae))) =
            (straights.first(), straights.last())
    {
        let (s2, e2) = (start.truncate(), end.truncate());
        // Behind the start, on the part's side: from the side round to back
        // along it.
        let back = across.angle_to(-u);
        out.push(cone(
            start,
            across,
            back,
            [level(u, u.dot(s2)), level(-across, -across.dot(s2) + edge)],
        ));
        let on = ae.angle_to(ue);
        out.push(cone(
            end,
            ae,
            on,
            [level(-ue, -ue.dot(e2)), level(-ae, -ae.dot(e2) + edge)],
        ));
    }
    out
}

/// A thread's piece: inside the polygon the circle of the tooth's reach
/// holds, from just above the thread's bottom to the tolerance above its top.
fn thread_pieces(t: &Threaded, tolerance: f64) -> Vec<Piece> {
    let at = t.at;
    let (dirs, cos) = fan(
        DVec2::X,
        std::f64::consts::TAU,
        step(tolerance, t.reach, 0.0),
    );
    let mut planes: Vec<(DVec3, f64)> = dirs
        .into_iter()
        .map(|d| level(d, d.dot(at) + t.reach * cos))
        .collect();
    planes.push((DVec3::NEG_Z, -(t.bottom + HAIR)));
    planes.push((DVec3::Z, t.top + tolerance));
    let grow = DVec2::splat(t.reach);
    vec![Piece::new(planes, (at - grow, at + grow))]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
