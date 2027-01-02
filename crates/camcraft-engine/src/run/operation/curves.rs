//! The paths of the strategies that run along what is picked, Slot, Trace,
//! 2D Chamfer and Engrave, and the slots, curves, edges and shapes
//! they run along, found from the picked edges and faces.

use camcraft_geom::carve::{Piece as Carved, carved};
use camcraft_geom::mesh::{MeshError, TriMesh};
use camcraft_geom::topology::{Body as Model, EdgeCurve, EdgeKind};
use camcraft_job::JobError;
use camcraft_job::tool_shape::{Cone, Cutter};
use camcraft_strategy::chamfer::{ChamferEdge, ChamferError, ChamferParams, chamfer};
use camcraft_strategy::curve::{Curve, Edge, Piece, join};
use camcraft_strategy::engrave::{self, EngraveParams, Shape};
use camcraft_strategy::nesting::nearest_next;
use camcraft_strategy::slot::{Slot, SlotError, SlotParams, slot, slot_of};
use camcraft_strategy::trace::{Beside, TraceError, TraceParams, trace};
use camcraft_toolpath::cutter::dropcutter::DropCutter;

use super::*;
use crate::setup::Seat;
use crate::setup::features::{self, find_edge, find_face};

/// An edge or face on one copy of a model: the model, which copy, and the
/// feature's number.
type OnCopy = (String, usize, u32);

/// Edge `index` of the body of `seat`, its model's copy `copy`, placed as
/// the setup has that copy, as a piece of curve.
///
/// Where the model carries the edge's exact curves, each piece as it exactly
/// is: an arc of a circle lying level an arc about its centre; an arc of a
/// circle that does not lie level, and an arc of an ellipse, lines through
/// points of it no further than `tol` / 2 apart from it; a line, or a curve
/// with no exact form here such as a spline, the lines through the edge's own
/// points along it. Where it does not (an STL file, a mesh from another
/// kernel, a model stretched by its placement), a round edge lying level is an
/// arc about the centre fitted to it, and anything else the lines through its
/// points.
pub(in crate::run) fn edge_curve(
    (model, copy): (&str, usize),
    seat: &Seat<'_>,
    index: u32,
    tol: f64,
) -> Option<Edge> {
    let body = seat.body;
    let t = body.topology();
    let edge = t.edge(index)?;
    let points: Vec<DVec3> = t
        .edge_points(body.mesh(), index)
        .map(|p| seat.to_setup(p))
        .collect();
    let first = *points.first()?;
    // The exact pieces' ends are the edge's own points, so this finds them all
    // but where the curves and the points disagree, which the import refuses.
    if let Some(curve) = edge
        .curves
        .as_deref()
        .and_then(|exact| exact_curve(exact, &points, edge.closed, seat, tol))
    {
        return Some(Edge {
            model: model.to_string(),
            copy,
            ends: edge.ends,
            curve,
        });
    }
    let level = points.iter().all(|p| (p.z - first.z).abs() <= tol);
    let mut pieces = Vec::new();
    match edge.kind {
        EdgeKind::Circle(c)
            if level && seat.direction_to_setup(c.normal).z.abs() >= 1.0 - 1.0e-6 =>
        {
            let centre = seat.to_setup(c.center).truncate();
            // How far round it turns, point by point.
            let mut ring = points.clone();
            if edge.closed {
                ring.push(first);
            }
            let sweep: f64 = ring
                .windows(2)
                .filter_map(|w| match w {
                    [a, b] => Some(camcraft_geom::arc::turn(
                        a.truncate() - centre,
                        b.truncate() - centre,
                    )),
                    _ => None,
                })
                .sum();
            let to = ring.last().copied().unwrap_or(first);
            pieces.push(Piece::Arc { to, centre, sweep });
        }
        _ => {
            pieces.extend(points.iter().skip(1).map(|&to| Piece::Line { to }));
            if edge.closed {
                pieces.push(Piece::Line { to: first });
            }
        }
    }
    Some(Edge {
        model: model.to_string(),
        copy,
        ends: edge.ends,
        curve: Curve {
            start: first,
            pieces,
        },
    })
}

/// The most points an arc or an ellipse is followed through, so a tolerance
/// far finer than the curve cannot run away.
const MOST_POINTS: f64 = 100_000.0;

/// An edge's exact `pieces` as a curve in the setup, through its own `points`
/// there, as [`edge_curve`] says; `None` where a piece's end is none of the
/// points, or a curve would need more than [`MOST_POINTS`] to follow.
fn exact_curve(
    pieces: &[EdgeCurve],
    points: &[DVec3],
    closed: bool,
    seat: &Seat<'_>,
    tol: f64,
) -> Option<Curve> {
    let to = |p: DVec3| seat.to_setup(p);
    let n = points.len();
    let at = |i: usize| points.get(i % n.max(1)).copied();
    // The point a piece ends at: the first of the edge's points after `from`
    // within the tolerance of where it ends, round a closed edge back to where
    // it started, `last` at most.
    let ending = |from: usize, end: DVec3, last: usize| {
        (from + 1..=last).find(|&i| at(i).is_some_and(|p| p.distance(end) <= tol))
    };
    // A closed edge's first piece may start before its first point.
    let first = pieces.first()?.start();
    let start = if closed {
        (0..n).min_by(|&a, &b| {
            let d = |i| at(i).map_or(f64::INFINITY, |p| p.distance(to(first)));
            d(a).total_cmp(&d(b))
        })?
    } else {
        0
    };
    let last = if closed { start + n } else { n - 1 };
    let mut out = Vec::new();
    let mut from = start;
    for (k, piece) in pieces.iter().enumerate() {
        let end = if k + 1 == pieces.len() {
            last
        } else {
            ending(from, to(piece.end()), last)?
        };
        let goal = at(end)?;
        // Lines through points of a curve `along` turning `turn` radians, a
        // step of it no more bent than a circle `r` round, no further than
        // half the tolerance off it.
        let through = |out: &mut Vec<Piece>, along: &dyn Fn(f64) -> DVec3, turn: f64, r: f64| {
            let step = 2.0 * (1.0 - (0.5 * tol / r).min(1.0)).acos();
            let count = (turn.abs() / step.max(1e-12)).ceil().max(1.0);
            if count > MOST_POINTS {
                return None;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let count = count as u32;
            for i in 1..count {
                out.push(Piece::Line {
                    to: to(along(f64::from(i) / f64::from(count))),
                });
            }
            out.push(Piece::Line { to: goal });
            Some(())
        };
        match piece {
            EdgeCurve::Arc(arc) => {
                let out_of = arc.start - arc.center;
                let round = |f: f64| {
                    let (sin, cos) = (arc.sweep * f).sin_cos();
                    arc.center + out_of * cos + arc.axis.cross(out_of) * sin
                };
                let upright = seat.direction_to_setup(arc.axis).z.abs() >= 1.0 - 1.0e-6;
                if upright {
                    // Which way it turns seen from above, wherever the copy
                    // stands and however it is turned or mirrored.
                    let centre = to(arc.center).truncate();
                    let a = to(arc.start).truncate() - centre;
                    let b = to(round(0.25)).truncate() - centre;
                    let sweep = arc.sweep.abs().copysign(a.perp_dot(b));
                    out.push(Piece::Arc {
                        to: goal,
                        centre,
                        sweep,
                    });
                } else {
                    through(&mut out, &round, arc.sweep, arc.radius)?;
                }
            }
            EdgeCurve::Ellipse(e) => {
                let along = |f: f64| e.point_at(e.start + e.sweep * f);
                // Bent tightest at the ends of its major axis, minor² / major
                // round, where a step of its angle runs at most major far: so
                // a step is no longer than one of a circle major³ / minor² round.
                let r = e.major.powi(3) / (e.minor * e.minor).max(1e-12);
                through(&mut out, &along, e.sweep, r)?;
            }
            EdgeCurve::Line { .. } | EdgeCurve::Other { .. } => {
                for i in from + 1..=end {
                    out.push(Piece::Line { to: at(i)? });
                }
            }
        }
        from = end;
    }
    Some(Curve {
        start: at(start)?,
        pieces: out,
    })
}

/// Model `model`, which operation `name` picked on: a body of it to find
/// the pick on, and every copy of it where `prepared` stands one
/// ([`Prepared::seats`]).
pub(super) fn copies_of<'b>(
    name: &str,
    prepared: &Prepared,
    bodies: &Bodies<'b>,
    model: &str,
) -> Result<(&'b Model, Vec<Seat<'b>>), RunError> {
    let not_loaded = || in_op(name)(FeatureError::NotLoaded(model.to_string()));
    let seats = prepared.seats(bodies, model).ok_or_else(not_loaded)?;
    let body = seats
        .first()
        .map(|s| s.body)
        .or_else(|| bodies.any(model))
        .ok_or_else(not_loaded)?;
    Ok((body, seats))
}

/// The tolerance the strategies that run along what is picked work to, and
/// their picks are read to: the job's, but never finer than a micron.
pub(in crate::run) fn curve_tolerance(job: &Job) -> f64 {
    job.tolerance.max(0.001)
}

/// `work`'s tool, which must be a cone, a V-bit or a chamfer mill; or `why`
/// not, where it is something else.
fn cone_of(work: &Work<'_>, why: &str) -> Result<Cone, RunError> {
    match *work.tool.base() {
        Cutter::Cone(cone) => Ok(cone),
        _ => Err(JobError::WrongTool {
            op: work.name.to_owned(),
            tool: work.tool_name.to_owned(),
            why: why.into(),
        }
        .into()),
    }
}

/// The picked edges of `named`, each once, as pieces of curve in the setup's frame,
/// and, where `faces`, the edges round each picked face: copy by copy, each
/// copy's in the order picked ([`most_copies`]).
fn picked_edges(
    job: &Job,
    named: Named<'_>,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    faces: bool,
) -> Result<Vec<Edge>, RunError> {
    Ok(picked_edge_ids(job, named, prepared, bodies, faces)?
        .into_iter()
        .map(|(_, edge)| edge)
        .collect())
}

/// A picked edge on one copy, with its model, its copy and its place in its
/// model's edges.
type PickedEdge = (OnCopy, Edge);

/// [`picked_edges`], each with its model, its copy and its place in its
/// model's edges: each edge found once on its model's body, then taken into
/// the frame for every copy, copy by copy ([`most_copies`]).
fn picked_edge_ids(
    job: &Job,
    named: Named<'_>,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    faces: bool,
) -> Result<Vec<PickedEdge>, RunError> {
    let name = named.name;
    let tol = curve_tolerance(job);
    let mut found: Vec<(String, u32)> = Vec::new();
    if faces {
        for pick in &named.selection.faces {
            let (body, _) = copies_of(name, prepared, bodies, &pick.model)?;
            let face = find_face(body, pick, features::tolerance(job.tolerance, body))
                .map_err(in_op(name))?;
            for &e in body
                .topology()
                .face(face.index)
                .map_or(&[][..], |f| f.edges.as_slice())
            {
                found.push((pick.model.clone(), e));
            }
        }
    }
    for pick in &named.selection.edges {
        let (body, _) = copies_of(name, prepared, bodies, &pick.model)?;
        let edge =
            find_edge(body, pick, features::tolerance(job.tolerance, body)).map_err(in_op(name))?;
        found.push((pick.model.clone(), edge.index));
    }
    // An edge is on every copy or none, so each is seen once for them all.
    let mut seen: Vec<(String, u32)> = Vec::with_capacity(found.len());
    for (model, e) in found {
        if !seen.iter().any(|(m, i)| *i == e && *m == model) {
            seen.push((model, e));
        }
    }
    let mut picked: Vec<(&str, u32, Vec<Seat<'_>>)> = Vec::with_capacity(seen.len());
    for (model, e) in &seen {
        picked.push((model, *e, copies_of(name, prepared, bodies, model)?.1));
    }
    let mut out: Vec<PickedEdge> = Vec::with_capacity(seen.len());
    for copy in 0..most_copies(picked.iter().map(|(.., c)| c)) {
        for (model, e, seats) in &picked {
            if let Some(seat) = seats.get(copy)
                && let Some(edge) = edge_curve((model, copy), seat, *e, tol)
            {
                out.push(((model.to_string(), copy, *e), edge));
            }
        }
    }
    Ok(out)
}

/// The most copies any of `copies` has: how many times round the picks are
/// gone, copy by copy.
///
/// What runs along picks takes them copy by copy, each copy's in the order
/// picked: every model's first copy, then every model's second, and so on.
/// So a part of several copies is cut a copy at a time, never one pick on
/// every copy and then the next, which would cross the sheet once a pick; and
/// a part of one copy is cut in the order picked, as it always was.
fn most_copies<'c, 'b: 'c>(copies: impl Iterator<Item = &'c Vec<Seat<'b>>>) -> usize {
    copies.map(Vec::len).max().unwrap_or(0)
}

/// The slots a slot operation's picked edges and floors go round, in the
/// setup's frame, in the order they are cut: each from the Top, the stock's
/// unless set, down to its own floor, or the Bottom where one is set, raised
/// by the stock to leave down. Each starts at its end lowest in X, then in Y;
/// unless the order picked is kept, the one starting nearest the work zero is
/// cut first, then always the one starting nearest where the last ended.
pub(in crate::run) fn slots_picked(
    job: &Job,
    (named, r): (Named<'_>, &Resolved),
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    ctx: &HeightContext,
) -> Result<Vec<Slot>, RunError> {
    let name = named.name;
    let edges = picked_edges(job, named, prepared, bodies, true)?;
    if edges.is_empty() {
        return Err(in_op(name)(SlotError::NothingPicked));
    }
    let tol = curve_tolerance(job);
    let (top, bottom) = r.heights.levels_3d(ctx);
    let axial = r.passes.stock_to_leave.axial;
    let mut found = Vec::new();
    for boundary in join(&edges) {
        if !boundary.is_closed(tol) {
            return Err(in_op(name)(SlotError::Open {
                at: boundary.end().to_array(),
            }));
        }
        let (middle, radius) = slot_of(&boundary, tol).map_err(in_op(name))?;
        let (a, b) = (middle.start, middle.end());
        let lower = (b.x, b.y) < (a.x, a.y);
        let middle = if lower { middle.reversed() } else { middle };
        let floor = if r.heights.bottom.is_given() {
            bottom
        } else {
            middle.start.z
        };
        found.push(Slot {
            middle,
            radius,
            top,
            bottom: floor + axial,
        });
    }
    let preserve = matches!(
        r.own,
        Own::Slot {
            preserve_order: true,
            ..
        }
    );
    if preserve {
        return Ok(found);
    }
    // From the work zero, always the nearest start. Where a slot ends
    // depends on how many legs its ramp has; its far end is near enough.
    Ok(nearest_next(found, DVec2::ZERO, |s| {
        (s.middle.start.truncate(), s.middle.end().truncate())
    }))
}

/// The curves a trace's, a project's or a morph's picked edges make, joined
/// end to end, in the setup's frame: copy by copy, each copy's in the order
/// picked ([`most_copies`]).
pub(in crate::run) fn curves_picked(
    job: &Job,
    named: Named<'_>,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
) -> Result<Vec<Curve>, RunError> {
    let name = named.name;
    if !named.selection.faces.is_empty() {
        return Err(in_op(name)(TraceError::FacesPicked));
    }
    let edges = picked_edges(job, named, prepared, bodies, false)?;
    if edges.is_empty() {
        return Err(in_op(name)(TraceError::NothingPicked));
    }
    Ok(join(&edges))
}

/// Each of `slots` cut along its middle, ramped down to each level along it.
/// A slot wider than the tool keeps its walls: the checks
/// say how much is left on them (CC219).
pub(super) fn slot_paths(
    work: &Work<'_>,
    (backoff, ramp_clearance, repeat): (f64, f64, bool),
    ramp_stepdown: f64,
    slots: &[Slot],
) -> Result<Paths, RunError> {
    let name = work.name;
    let params = SlotParams {
        radius: work.tool.cutter_radius(),
        stepdown: work.resolved.passes.stepdown,
        ramp_angle: work.resolved.linking.ramp_angle.to_radians(),
        ramp_stepdown,
        ramp_clearance,
        backoff,
        repeat,
        tolerance: curve_tolerance(work.job),
    };
    let (path, report) = slot(slots, &params).map_err(in_op(name))?;
    Ok((path, report.passes, StrategyDetail::Slot(report)))
}

/// What a trace asks of each curve, beyond its operation's passes.
#[derive(Debug, Clone, Copy)]
pub(super) struct TraceAsked {
    pub(super) beside: Beside,
    pub(super) axial_offset: f64,
    pub(super) pass_extension: f64,
    pub(super) max_angle: f64,
    pub(super) stepdowns: u32,
    pub(super) by_depth: bool,
    pub(super) both_ways: bool,
    pub(super) repeat: bool,
    pub(super) preserve_order: bool,
}

/// Each of `curves` followed.
pub(super) fn trace_paths(
    work: &Work<'_>,
    asked: TraceAsked,
    curves: &[Curve],
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let leave = work.resolved.passes.stock_to_leave;
    let params = TraceParams {
        beside: asked.beside,
        offset: work.tool.cutter_radius() + leave.radial,
        raise: asked.axial_offset + leave.axial,
        extension: asked.pass_extension,
        max_angle: asked.max_angle.to_radians(),
        levels: work.resolved.passes.stepdown.map(|d| (d, asked.stepdowns)),
        by_depth: asked.by_depth,
        both_ways: asked.both_ways,
        repeat: asked.repeat,
        preserve_order: asked.preserve_order,
        tolerance: curve_tolerance(work.job),
    };
    let (path, report) = trace(curves, &params).map_err(in_op(name))?;
    if report.steep > 0 {
        warnings.push(format!(
            "{} steeper than the maximum angle {} left out.",
            many(report.steep, "stretch", "stretches"),
            if report.steep == 1 { "is" } else { "are" }
        ));
    }
    Ok((path, report.passes, StrategyDetail::Trace(report)))
}

/// What a 2D chamfer cuts: its edges, each with the side the part is on, and
/// the part's faces other than those the edges join, which its clearance
/// keeps off, in the setup's frame.
#[derive(Clone)]
pub(in crate::run) struct Chamfers {
    pub(in crate::run) edges: Vec<ChamferEdge>,
    /// The faces that meet no edge, joined or at an end.
    others: TriMesh,
    /// The faces an open edge ends at: kept off but where the chamfer runs
    /// out through them ([`Chamfers::kept_off`]).
    ends: TriMesh,
}

impl Chamfers {
    /// `edges` of these, and the same faces to keep off.
    pub(in crate::run) fn only(&self, edges: Vec<ChamferEdge>) -> Self {
        Self {
            edges,
            ..self.clone()
        }
    }

    /// The faces a tool `reach` in radius keeps its clearance off: every one
    /// the edges do not join, less what the chamfer of an open edge runs out
    /// through. A face such an edge ends at, as a block's end is, is met by
    /// the flank there whatever is asked: on the part's side of the edge, no
    /// higher than the edge. A wall that stands over the edge at its end, or
    /// one across the tool's way on the other side, is kept off.
    fn kept_off(&self, reach: f64, tol: f64) -> Result<TriMesh, MeshError> {
        let pieces: Vec<Carved> = self
            .edges
            .iter()
            .filter(|e| !e.curve.is_closed(tol))
            .flat_map(|e| {
                [(e.curve.start, false), (e.curve.end(), true)].map(|(v, at_end)| {
                    let along = e.curve.heading(at_end);
                    let across = along.perp() * if e.part_on_left { 1.0 } else { -1.0 };
                    let at = v.truncate();
                    let side = |n: DVec2, out: f64| (n.extend(0.0), n.dot(at) + out);
                    Carved::new(
                        vec![
                            side(-across, tol),
                            side(across, reach),
                            side(along, reach),
                            side(-along, reach),
                            (DVec3::Z, v.z + tol),
                        ],
                        // The square's corners, whichever way it is turned.
                        (
                            at - DVec2::splat(2.0 * reach),
                            at + DVec2::splat(2.0 * reach),
                        ),
                    )
                })
            })
            .collect();
        TriMesh::merged(&[&self.others, &carved(&self.ends, &pieces)?])
    }
}

/// The edges a 2D chamfer's picks chamfer, in the setup's frame, copy by
/// copy, each copy's in the order picked ([`most_copies`]): each picked edge,
/// and every edge round each picked face, joined end to end; and the faces
/// they do not join.
pub(in crate::run) fn chamfers_picked(
    job: &Job,
    named: Named<'_>,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
) -> Result<Chamfers, RunError> {
    let name = named.name;
    let picked = picked_edge_ids(job, named, prepared, bodies, true)?;
    if picked.is_empty() {
        return Err(in_op(name)(ChamferError::NothingPicked));
    }
    let tol = curve_tolerance(job);
    let cutter = prepared.drop_cutter();
    let edges: Vec<Edge> = picked.iter().map(|(_, e)| e.clone()).collect();
    let mut found = Vec::new();
    for curve in join(&edges) {
        let part_on_left = part_side(&curve, &cutter, tol).map_err(in_op(name))?;
        found.push(ChamferEdge {
            curve,
            part_on_left,
        });
    }
    // The faces the chamfered edges join, and those they end at, by model and
    // copy.
    let mut joined: Vec<OnCopy> = Vec::new();
    let mut ended: Vec<OnCopy> = Vec::new();
    for ((model, copy, e), _) in &picked {
        let (body, _) = copies_of(name, prepared, bodies, model)?;
        let t = body.topology();
        let Some(edge) = t.edge(*e) else { continue };
        let on = |f: &u32| (model.clone(), *copy, *f);
        joined.extend(edge.faces.iter().map(on));
        for v in edge.ends.into_iter().flatten().filter_map(|v| t.vertex(v)) {
            let meeting = v.edges.iter().filter_map(|&e| t.edge(e));
            ended.extend(meeting.flat_map(|e| &e.faces).map(on));
        }
    }
    let [others, ends] = prepared
        .by_face(2, |piece, face| {
            let Some(f) = face else { return Some(0) };
            let on = (piece.model.clone(), piece.copy, f);
            (!joined.contains(&on)).then(|| usize::from(ended.contains(&on)))
        })?
        .try_into()
        .unwrap_or_default();
    Ok(Chamfers {
        edges: found,
        others,
        ends,
    })
}

/// Which side of `curve` the part is, seen from above: its left, or its
/// right. Told where it runs straightest, a little either side of the middle
/// of its longest piece: the part is level with the edge or above it on its
/// side, and lower on the other.
fn part_side(curve: &Curve, cutter: &DropCutter<'_>, tol: f64) -> Result<bool, ChamferError> {
    let Some((from, piece)) = curve.longest() else {
        return Err(ChamferError::NothingPicked);
    };
    let at = piece.point_at(from, 0.5);
    let ahead = piece.point_at(from, 0.5 + 1e-3);
    let behind = piece.point_at(from, 0.5 - 1e-3);
    let no_side = ChamferError::NoSide { x: at.x, y: at.y };
    let Some(heading) = (ahead - behind).truncate().try_normalize() else {
        return Err(no_side);
    };
    // A dot of a tool: what stands there.
    let Ok(probe) = camcraft_job::tool_shape::Flat::new(1e-3).map(Cutter::from) else {
        return Err(no_side);
    };
    let across = (tol * 20.0).max(0.05);
    let height = |side: f64| {
        let q = at.truncate() + heading.perp() * across * side;
        cutter.drop_at(&probe, q.x, q.y)
    };
    let on = |z: Option<f64>| z.is_some_and(|z| z >= at.z - 2.0 * tol);
    match (on(height(1.0)), on(height(-1.0))) {
        (true, false) => Ok(true),
        (false, true) => Ok(false),
        _ => Err(no_side),
    }
}

/// How high face `f` of the body of `seat` goes, in the setup's frame, on
/// that copy.
fn face_top(seat: &Seat<'_>, f: u32) -> Option<f64> {
    let body = seat.body;
    let mesh = body.mesh();
    let face = body.topology().face(f)?;
    face.triangles
        .iter()
        .filter_map(|&t| mesh.triangles().get(t as usize))
        .flatten()
        .filter_map(|&v| mesh.vertices().get(v as usize))
        .map(|&p| seat.to_setup(p).z)
        .reduce(f64::max)
}

/// The shapes an engraving's picks go round, in the setup's frame, copy by
/// copy, each copy's in the order picked ([`most_copies`]): each picked face's
/// outline, the loops of its edges, from the top of what stands round it,
/// the surface it is sunk into; and the loops the picked edges close, each
/// from its own height. Loops inside others are
/// their islands ([`engrave::shapes`]).
pub(in crate::run) fn engravings_picked(
    job: &Job,
    named: Named<'_>,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
) -> Result<Vec<Shape>, RunError> {
    let name = named.name;
    let tol = curve_tolerance(job);
    let mut loops: Vec<(Curve, f64)> = Vec::new();
    let mut taken: Vec<OnCopy> = Vec::new();
    let mut add = |on: (&str, usize), seat: &Seat<'_>, e: u32, out: &mut Vec<Edge>| {
        let id = (on.0.to_string(), on.1, e);
        if taken.contains(&id) {
            return;
        }
        if let Some(edge) = edge_curve(on, seat, e, tol) {
            out.push(edge);
        }
        taken.push(id);
    };
    // Each pick found once, on its model's body.
    let mut faces: Vec<(&str, Vec<Seat<'_>>, u32)> = Vec::new();
    for pick in &named.selection.faces {
        let (body, seats) = copies_of(name, prepared, bodies, &pick.model)?;
        let face =
            find_face(body, pick, features::tolerance(job.tolerance, body)).map_err(in_op(name))?;
        faces.push((&pick.model, seats, face.index));
    }
    let mut picked_edges: Vec<(&str, Vec<Seat<'_>>, u32)> = Vec::new();
    for pick in &named.selection.edges {
        let (body, seats) = copies_of(name, prepared, bodies, &pick.model)?;
        let edge =
            find_edge(body, pick, features::tolerance(job.tolerance, body)).map_err(in_op(name))?;
        picked_edges.push((&pick.model, seats, edge.index));
    }
    let most = most_copies(faces.iter().chain(&picked_edges).map(|(_, c, _)| c));
    // Copy by copy: its faces' outlines, then the loops of its edges.
    for copy in 0..most {
        for (model, seats, face) in &faces {
            let (model, face) = (*model, *face);
            let Some(seat) = seats.get(copy) else {
                continue;
            };
            let t = seat.body.topology();
            // The outline, from the top of what stands round it there.
            let mut edges = Vec::new();
            let mut top = face_top(seat, face).unwrap_or(f64::NEG_INFINITY);
            for &e in t.face(face).map_or(&[][..], |f| f.edges.as_slice()) {
                add((model, copy), seat, e, &mut edges);
                // What stands round it: the faces it shares its edges with.
                for &other in t.edge(e).map_or(&[][..], |e| e.faces.as_slice()) {
                    if other != face
                        && let Some(z) = face_top(seat, other)
                    {
                        top = top.max(z);
                    }
                }
            }
            loops.extend(join(&edges).into_iter().map(|c| (c, top)));
        }
        let mut edges = Vec::new();
        for (model, seats, e) in &picked_edges {
            if let Some(seat) = seats.get(copy) {
                add((model, copy), seat, *e, &mut edges);
            }
        }
        for c in join(&edges) {
            let top = c.steps().map(|(_, p)| p.to().z).fold(c.start.z, f64::max);
            loops.push((c, top));
        }
    }
    engrave::shapes(&loops, tol).map_err(in_op(name))
}

/// What an engraving asks, beyond its operation's passes.
#[derive(Debug, Clone, Copy)]
pub(super) struct EngraveAsked {
    pub(super) depth: Option<f64>,
    pub(super) sharp_corner_angle: f64,
}

/// `shapes` engraved, with `work`'s tool, which must be a cone.
pub(super) fn engrave_paths(
    work: &Work<'_>,
    asked: EngraveAsked,
    shapes: &[Shape],
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let cone = cone_of(
        work,
        "an engraving cuts with a cone: use a V-bit or chamfer mill",
    )?;
    let tolerance = curve_tolerance(work.job);
    let mut params = EngraveParams {
        tip: cone.tip(),
        rise: cone.rise(),
        radius: cone.max_radius(),
        depth: 0.0,
        sharp_corner: asked.sharp_corner_angle.to_radians(),
        stepdown: work.resolved.passes.stepdown,
        tolerance,
    };
    // As resolved: as given, or 0.95 of how deep the flank reaches. None only
    // for a tool that is no cone, turned away above.
    params.depth = asked.depth.ok_or_else(|| {
        in_op(name)(camcraft_strategy::StrategyError::Fault(
            "an engraving's depth resolved for a tool that is no cone".into(),
        ))
    })?;
    let (path, mut report) = engrave::engrave(shapes, &params).map_err(in_op(name))?;
    // Where the V would go below what the part lets it: a shape sunk less deep
    // than the V goes, or a face with nothing sunk into it. The run's check
    // finds it as a gouge; here it is said why.
    if let Some((x, y, deep)) = cuts_into_part(work, &path, tolerance)? {
        report.into_part = Some(([x, y], deep));
        let u = camcraft_job::say::Lengths(work.job.unit);
        warnings.push(format!(
            "The V-bit cuts up to {} into the model at {}. The shape is sunk less deep in the \
             model than the engraving goes ({}), or is not sunk there at all. Sink it deeper in \
             the model, or engrave less deep.",
            u.len(deep, 3),
            u.xy(x, y),
            u.len(params.depth, 3)
        ));
    }
    Ok((path, report.passes, StrategyDetail::Engrave(report)))
}

/// The deepest `path`'s cutting moves go below where `work`'s tool rests on
/// the part, by more than `tolerance`: where, and how far.
fn cuts_into_part(
    work: &Work<'_>,
    path: &RatedPath,
    tolerance: f64,
) -> Result<Option<(f64, f64, f64)>, RunError> {
    let seat = work.seat()?;
    let step = (0.25 * work.tool.max_radius()).clamp(0.05, 0.5);
    let mut worst: Option<(f64, f64, f64)> = None;
    let mut from: Option<DVec3> = None;
    for m in path.moves() {
        let to = m.to;
        if let (Some(a), camcraft_toolpath::path::toolpath::MoveRole::Cut) = (from, m.role) {
            let n = camcraft_geom::steps::bounded_count((a.distance(to) / step).ceil());
            for k in 0..=n {
                let t = f64::from(k) / f64::from(n);
                let p = match m.kind {
                    camcraft_toolpath::path::toolpath::MoveKind::Arc(arc) => arc.point_at(a, to, t),
                    camcraft_toolpath::path::toolpath::MoveKind::Linear => a.lerp(to, t),
                };
                let Some(rest) = seat.drop_at(p.x, p.y) else {
                    continue;
                };
                let deep = rest - p.z;
                if deep > tolerance && worst.is_none_or(|w| deep > w.2) {
                    worst = Some((p.x, p.y, deep));
                }
            }
        }
        from = Some(to);
    }
    Ok(worst)
}

/// What a 2D chamfer asks of each edge, beyond its operation's passes.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChamferAsked {
    pub(super) width: f64,
    pub(super) tip_offset: f64,
    pub(super) clearance: f64,
    pub(super) finishing_overlap: f64,
    pub(super) preserve_order: bool,
    /// How far onto and off each pass its straight leads go
    /// ([`Own::Chamfer2d`](camcraft_job::Own::Chamfer2d)).
    pub(super) lead: f64,
}

/// `chamfers` chamfered, with `work`'s tool, which must be a cone.
pub(super) fn chamfer_paths(
    work: &Work<'_>,
    asked: ChamferAsked,
    chamfers: &Chamfers,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let cone = cone_of(
        work,
        "a 2D chamfer cuts with a cone: use a chamfer mill or V-bit",
    )?;
    let radius = cone.max_radius();
    let tolerance = curve_tolerance(work.job);
    // The tool grown by the clearance, dropped onto the faces the edges do
    // not join: as high as its tip must be to keep off them.
    let grown = (asked.clearance > 0.0)
        .then(|| {
            Cone::new(
                radius + asked.clearance,
                cone.tip() + asked.clearance,
                (1.0 / cone.rise()).atan(),
            )
            .ok()
        })
        .flatten()
        .map(Cutter::from);
    let kept_off = match &grown {
        Some(grown) => chamfers
            .kept_off(grown.max_radius(), tolerance)
            .map_err(crate::setup::PrepareError::from)?,
        None => TriMesh::default(),
    };
    let others = DropCutter::new(&kept_off);
    let lift = |p: DVec2| -> Option<f64> { others.drop_at(grown.as_ref()?, p.x, p.y) };
    let params = ChamferParams {
        tip: cone.tip(),
        radius,
        rise: cone.rise(),
        width: asked.width,
        tip_offset: asked.tip_offset,
        overlap: asked.finishing_overlap,
        lead: asked.lead,
        preserve_order: asked.preserve_order,
        kept_on_right: work.kept_on_right(),
        tolerance,
        lift: grown
            .is_some()
            .then_some(&lift as &(dyn Fn(DVec2) -> Option<f64> + Sync)),
        walls: work.walls(),
    };
    let (path, report) = chamfer(&chamfers.edges, &params).map_err(in_op(name))?;
    if report.lifted > 0 {
        warnings.push(format!(
            "The tool is lifted in {} to keep the chamfer clearance off the model, so the \
             chamfer is narrower there.",
            many(report.lifted, "place", "places")
        ));
    }
    if report.left_out > 0 {
        warnings.push(format!(
            "The chamfer is left out in {} where the tool has no room beside the model.",
            many(report.left_out, "place", "places")
        ));
    }
    if asked.width <= 0.0 {
        warnings.push(
            "The chamfer width is zero, so a sharp edge is not cut. Only a chamfer already in \
             the model is followed."
                .into(),
        );
    }
    Ok((path, report.passes, StrategyDetail::Chamfer2d(report)))
}
