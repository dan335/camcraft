//! What the kernel says each face and edge exactly is, carried beside the
//! triangles ([`camcraft_geom::topology::exact`]).
//!
//! Each face's surface is read as ogeom holds it, unwrapped from a trimmed or
//! offset surface where that leaves a plane, cylinder, cone, sphere or torus,
//! and placed where the face's shape puts it. Which way is out is the surface's
//! normal, turned round where the face runs against its surface, as ogeom's own
//! measuring takes it.
//!
//! An edge of the topology is a chain of mesh sides between two faces, and the
//! mesher does not say which of the file's edges a mesh point lies on, so each
//! chain is matched to them here. The file's edges a chain can lie on are those
//! its two faces share (or, along an open boundary, those of its one face that
//! no other face has). A mesh side lies on one of them if both its ends lie
//! within the tolerance of it, measured to the edge drawn far finer than that;
//! where several do, as where two of them meet, the one nearest the side's
//! middle. A chain with a side on none has no exact shape, and its fit stands.

use std::collections::BTreeMap;

use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::topology::exact::canonical;
use camcraft_geom::topology::{
    Body, ExactCurve, ExactShapes, FaceSurface, Facing, OtherCurve, OtherSurface, TopologyError,
};
use glam::{DVec3, dvec3};
use ogeom_core::Tolerances;
use ogeom_geom::{Curve, Surface, SurfaceGeometry, Transformable};
use ogeom_math::{Point, Transform, Vector};
use ogeom_mesh::{Deflection, polyline_of_edge};
use ogeom_topo::{
    EdgeRepr, Filter, Model, NodeData, Orientation, Shape, ShapeType, Triangulation, explore,
};

/// The kernel's tolerances, as [`crate::step`] meshes with.
const MILLIMETRES: Tolerances = Tolerances::millimetres();

/// How much finer than the tolerance an edge is drawn to measure mesh points
/// against it: a point on the edge is then never more than a quarter of the
/// tolerance from the drawing.
const DRAWN_PER_TOLERANCE: f64 = 0.25;

/// How deeply surfaces wrapped in trimmed and offset surfaces are unwrapped.
const MOST_WRAPPINGS: usize = 16;

/// The faces and edges of the bodies being meshed, as camcraft's shapes, in the
/// order the faces are meshed.
#[derive(Debug)]
pub(crate) struct Brep {
    /// How far a mesh point may lie from an edge and be on it, in millimetres.
    on: f64,
    faces: Vec<BrepFace>,
    edges: Vec<BrepEdge>,
    /// Each edge's shape, by its node, to find an edge again from another face.
    by_node: BTreeMap<u32, Vec<(Shape, usize)>>,
}

#[derive(Debug)]
struct BrepFace {
    surface: Option<FaceSurface>,
    /// Its edges, as indices into [`Brep::edges`], each once: no seam, nor any
    /// edge of no length.
    edges: Vec<usize>,
}

#[derive(Debug)]
struct BrepEdge {
    curve: ExactCurve,
    drawn: Drawn,
    /// How many faces it bounds.
    faces: usize,
}

impl Brep {
    /// An empty one, for meshing to within `tolerance` millimetres.
    pub(crate) fn new(tolerance: f64) -> Self {
        Self {
            on: tolerance,
            faces: Vec::new(),
            edges: Vec::new(),
            by_node: BTreeMap::new(),
        }
    }

    /// Add `face`, meshed as `mesh`, as the next face. What the kernel cannot
    /// say about it is left out, never refused: the fit stands for it.
    pub(crate) fn add_face(&mut self, model: &Model, face: &Shape, mesh: &Triangulation) {
        let surface = surface(model, face, mesh);
        let mut edges = Vec::new();
        let shapes = explore(model, face, Filter::OfType(ShapeType::Edge)).unwrap_or_default();
        for edge in &shapes {
            // A seam bounds its face twice, once each way, and never two faces.
            if shapes.iter().filter(|e| e.is_same(edge)).count() != 1 {
                continue;
            }
            if let Some(e) = self.edge(model, edge)
                && !edges.contains(&e)
            {
                edges.push(e);
                if let Some(found) = self.edges.get_mut(e) {
                    found.faces += 1;
                }
            }
        }
        self.faces.push(BrepFace { surface, edges });
    }

    /// Faces `faces` alone, in order, numbered from nought: one body of a
    /// file meshed whole. Its edges are all kept, those of other faces bounding
    /// none of these; no edge bounds faces of two bodies.
    pub(crate) fn only(self, faces: &std::ops::Range<usize>) -> Self {
        Self {
            faces: self
                .faces
                .into_iter()
                .skip(faces.start)
                .take(faces.len())
                .collect(),
            ..self
        }
    }

    /// The index of `edge`, added if it is new; `None` for an edge of no
    /// length or one the kernel cannot draw.
    fn edge(&mut self, model: &Model, edge: &Shape) -> Option<usize> {
        let node = edge.node().index();
        if let Some(&(_, i)) = self
            .by_node
            .get(&node)
            .and_then(|list| list.iter().find(|(s, _)| s.is_same(edge)))
        {
            return Some(i);
        }
        let NodeData::Edge(data) = model.node(edge)?.data() else {
            return None;
        };
        if data.degenerate {
            return None;
        }
        let Some(EdgeRepr::Curve3d { curve, .. }) = data.curve3d() else {
            return None;
        };
        let geometry = model.geometry().curve(*curve)?;
        let placement = edge.transform(model.datums()).ok()?;
        let placed = geometry.transformed(&placement, MILLIMETRES).ok()?;
        let deflection = Deflection {
            chord: self.on * DRAWN_PER_TOLERANCE,
            ..Deflection::default()
        };
        let points: Vec<DVec3> = polyline_of_edge(model, edge, deflection, MILLIMETRES)
            .ok()?
            .into_iter()
            .map(at)
            .collect();
        let drawn = Drawn::new(points)?;
        let i = self.edges.len();
        self.edges.push(BrepEdge {
            curve: curve_of(&placed),
            drawn,
            faces: 0,
        });
        self.by_node
            .entry(node)
            .or_default()
            .push((edge.clone(), i));
        Some(i)
    }
}

/// How the chains of a body were matched to the file's edges.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Matching {
    /// Chains whose faces share one edge of the file, which they lie on.
    pub(crate) one: usize,
    /// Chains whose faces share several, lying on one of them.
    pub(crate) one_of_several: usize,
    /// Chains lying along several of the file's edges.
    pub(crate) several: usize,
    /// Chains along faces that share no edge of the file.
    pub(crate) no_edge: usize,
    /// Chains with a side on none of the edges their faces share.
    pub(crate) off: usize,
}

/// `body`, whose faces are `brep`'s in order, with `brep`'s exact shapes; and
/// how its chains were matched to the file's edges.
pub(crate) fn attach(body: Body, brep: &Brep) -> Result<(Body, Matching), TopologyError> {
    let topology = body.topology();
    let mesh = body.mesh();
    // The file's edges on one curve share it, so that a chain along two arcs of
    // one circle is one piece.
    let mut curves: Vec<ExactCurve> = Vec::new();
    let curve_of: Vec<u32> = brep
        .edges
        .iter()
        .map(|e| {
            let found = curves
                .iter()
                .position(|c| c.same_as(&e.curve, topology.tolerance()))
                .unwrap_or_else(|| {
                    curves.push(e.curve);
                    curves.len() - 1
                });
            u32::try_from(found).unwrap_or(u32::MAX)
        })
        .collect();
    let faces_edges = |f: u32| brep.faces.get(f as usize).map_or(&[][..], |f| &f.edges[..]);
    let point = |v: u32| mesh.vertices().get(v as usize).copied();

    let mut matching = Matching::default();
    let mut sides: Vec<([u32; 2], u32)> = Vec::new();
    for edge in topology.edges() {
        let candidates: Vec<usize> = match edge.faces.as_slice() {
            [a, b] => faces_edges(*a)
                .iter()
                .copied()
                .filter(|e| faces_edges(*b).contains(e))
                .collect(),
            [a] => faces_edges(*a)
                .iter()
                .copied()
                .filter(|&e| brep.edges.get(e).is_some_and(|e| e.faces == 1))
                .collect(),
            _ => Vec::new(),
        };
        if candidates.is_empty() {
            matching.no_edge += 1;
            continue;
        }
        let drawn = |c: usize| brep.edges.get(c).map(|e| &e.drawn);
        let n = edge.points.len();
        let count = if edge.closed && n > 2 {
            n
        } else {
            n.saturating_sub(1)
        };
        // How far each point is from each candidate.
        let far: Vec<Vec<f64>> = edge
            .points
            .iter()
            .map(|&v| {
                candidates
                    .iter()
                    .map(|&c| match (point(v), drawn(c)) {
                        (Some(p), Some(d)) => d.distance(p),
                        _ => f64::INFINITY,
                    })
                    .collect()
            })
            .collect();
        let mut chosen: Vec<([u32; 2], usize)> = Vec::with_capacity(count);
        for i in 0..count {
            let j = (i + 1) % n;
            let (Some(&a), Some(&b), Some(fa), Some(fb)) = (
                edge.points.get(i),
                edge.points.get(j),
                far.get(i),
                far.get(j),
            ) else {
                break;
            };
            let middle = point(a).zip(point(b)).map(|(p, q)| (p + q) / 2.0);
            let best = candidates
                .iter()
                .enumerate()
                .filter(|&(k, _)| {
                    fa.get(k).is_some_and(|d| *d <= brep.on)
                        && fb.get(k).is_some_and(|d| *d <= brep.on)
                })
                .map(|(_, &c)| {
                    let d = match (middle, drawn(c)) {
                        (Some(m), Some(d)) => d.distance(m),
                        _ => f64::INFINITY,
                    };
                    (c, d)
                })
                .min_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0)));
            match best {
                Some((c, _)) => chosen.push(([a.min(b), a.max(b)], c)),
                None => break,
            }
        }
        if chosen.len() < count || count == 0 {
            matching.off += 1;
            continue;
        }
        let mut used: Vec<usize> = chosen.iter().map(|&(_, c)| c).collect();
        used.sort_unstable();
        used.dedup();
        match (used.len(), candidates.len()) {
            (1, 1) => matching.one += 1,
            (1, _) => matching.one_of_several += 1,
            _ => matching.several += 1,
        }
        sides.extend(
            chosen
                .into_iter()
                .filter_map(|(side, c)| Some((side, *curve_of.get(c)?))),
        );
    }
    let exact = ExactShapes {
        surfaces: brep.faces.iter().map(|f| f.surface).collect(),
        curves,
        sides,
    };
    Ok((body.with_exact(exact)?, matching))
}

/// An edge drawn as a polyline, in runs of a few segments each with a ball
/// round it, so a point far from a run is not measured against each segment.
#[derive(Debug)]
struct Drawn {
    points: Vec<DVec3>,
    /// `(first point, centre, radius)` of each run.
    runs: Vec<(usize, DVec3, f64)>,
}

/// Segments in a run of [`Drawn`].
const RUN: usize = 16;

impl Drawn {
    /// `points`, which must be two or more.
    fn new(points: Vec<DVec3>) -> Option<Self> {
        if points.len() < 2 {
            return None;
        }
        let runs = (0..points.len() - 1)
            .step_by(RUN)
            .filter_map(|first| {
                let run = points.get(first..=(first + RUN).min(points.len() - 1))?;
                #[allow(clippy::cast_precision_loss)] // a few points
                let centre = run.iter().sum::<DVec3>() / run.len() as f64;
                let radius = run.iter().map(|p| p.distance(centre)).fold(0.0, f64::max);
                Some((first, centre, radius))
            })
            .collect();
        Some(Self { points, runs })
    }

    /// How far `p` is from it.
    fn distance(&self, p: DVec3) -> f64 {
        let mut best = f64::INFINITY;
        for &(first, centre, radius) in &self.runs {
            if p.distance(centre) - radius >= best {
                continue;
            }
            let last = (first + RUN).min(self.points.len() - 1);
            for w in self.points.get(first..=last).unwrap_or(&[]).windows(2) {
                if let [a, b] = w {
                    best = best.min(closest_point_on_segment(p, *a, *b).distance(p));
                }
            }
        }
        best
    }
}

/// The surface `face` lies on, placed, with which way is out of it.
fn surface(model: &Model, face: &Shape, mesh: &Triangulation) -> Option<FaceSurface> {
    let NodeData::Face(data) = model.node(face)?.data() else {
        return None;
    };
    let own = model.geometry().surface(data.surface)?;
    let bare = match unwrapped(own) {
        Ok(bare) => bare,
        Err(other) => return Some(FaceSurface::Other(other)),
    };
    let placement = face.transform(model.datums()).ok()?;
    let placed = bare.transformed(&placement, MILLIMETRES).ok()?;
    // How far out of what the surface curves round a point is.
    let out_of = |p: DVec3| -> DVec3 {
        match &placed {
            SurfaceGeometry::Cylinder(c) => {
                let axis = c.cylinder().axis();
                (p - at(axis.location)).reject_from(vector(axis.direction.vector()))
            }
            SurfaceGeometry::Cone(c) => {
                let axis = c.cone().axis();
                (p - at(axis.location)).reject_from(vector(axis.direction.vector()))
            }
            SurfaceGeometry::Sphere(s) => p - at(s.sphere().centre()),
            SurfaceGeometry::Torus(t) => {
                let torus = t.torus();
                let centre = at(torus.centre());
                let axis = vector(torus.axis().direction.vector());
                let round = (p - centre).reject_from(axis).normalize_or_zero();
                p - (centre + round * torus.major_radius())
            }
            _ => DVec3::ZERO,
        }
    };
    // The mesh point furthest out of it, where which way is out is surest. A
    // plane is the same way out everywhere.
    let (_, uv) = mesh
        .positions
        .iter()
        .zip(&mesh.parameters)
        .map(|(p, uv)| (out_of(at(*p)).length(), *uv))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .or_else(|| matches!(placed, SurfaceGeometry::Plane(_)).then_some((0.0, (0.0, 0.0))))?;
    let (p, normal) = outward(own, &placement, face, uv)?;
    let facing = if normal.dot(out_of(p)) >= 0.0 {
        Facing::Away
    } else {
        Facing::Toward
    };
    let up = |d: ogeom_math::Direction| canonical(vector(d.vector()));
    Some(match &placed {
        SurfaceGeometry::Plane(s) => FaceSurface::Plane {
            origin: at(s.plane().origin()),
            normal,
        },
        SurfaceGeometry::Cylinder(s) => {
            let c = s.cylinder();
            FaceSurface::Cylinder {
                origin: at(c.axis().location),
                axis: up(c.axis().direction),
                radius: c.radius(),
                facing,
            }
        }
        SurfaceGeometry::Cone(s) => {
            let c = s.cone();
            let axis = vector(c.axis().direction.vector());
            // The kernel's half angle is negative where the cone narrows along
            // its axis.
            let (axis, half_angle) = if c.half_angle() < 0.0 {
                (-axis, -c.half_angle())
            } else {
                (axis, c.half_angle())
            };
            FaceSurface::Cone {
                origin: at(c.axis().location),
                axis,
                radius: c.reference_radius(),
                half_angle,
                facing,
            }
        }
        SurfaceGeometry::Sphere(s) => FaceSurface::Sphere {
            center: at(s.sphere().centre()),
            radius: s.sphere().radius(),
            facing,
        },
        SurfaceGeometry::Torus(s) => {
            let t = s.torus();
            FaceSurface::Torus {
                center: at(t.centre()),
                axis: up(t.axis().direction),
                major: t.major_radius(),
                minor: t.minor_radius(),
                facing,
            }
        }
        _ => return None,
    })
}

/// The plane, cylinder, cone, sphere or torus `surface` is, unwrapped from any
/// trimmed or offset surface round it, or what else it is.
fn unwrapped(surface: &SurfaceGeometry) -> Result<SurfaceGeometry, OtherSurface> {
    let mut bare = surface.clone();
    for _ in 0..MOST_WRAPPINGS {
        let inner = match &bare {
            SurfaceGeometry::Trimmed(t) => Some(t.basis().clone()),
            SurfaceGeometry::Offset(o) => Some(
                o.analytic(MILLIMETRES)
                    .ok()
                    .flatten()
                    .ok_or(OtherSurface::Offset)?,
            ),
            SurfaceGeometry::BSpline(_) => return Err(OtherSurface::BSpline),
            SurfaceGeometry::Revolution(_) => return Err(OtherSurface::Revolution),
            SurfaceGeometry::Extrusion(_) => return Err(OtherSurface::Extrusion),
            SurfaceGeometry::Plane(_)
            | SurfaceGeometry::Cylinder(_)
            | SurfaceGeometry::Cone(_)
            | SurfaceGeometry::Sphere(_)
            | SurfaceGeometry::Torus(_) => None,
        };
        match inner {
            Some(inner) => bare = inner,
            None => return Ok(bare),
        }
    }
    Err(OtherSurface::Unknown)
}

/// The point of `surface`, the face's own, at parameters `uv`, and the face's
/// outward normal there, both placed: the surface's normal, turned round where
/// the face runs against its surface.
fn outward(
    surface: &SurfaceGeometry,
    placement: &Transform,
    face: &Shape,
    (u, v): (f64, f64),
) -> Option<(DVec3, DVec3)> {
    let point = surface.point_at(u, v, MILLIMETRES).ok()?;
    let normal = surface.normal_at(u, v, MILLIMETRES).ok()?;
    let placed = vector(placement.apply_vector(normal.vector())).try_normalize()?;
    let normal = if face.orientation() == Orientation::Reversed {
        -placed
    } else {
        placed
    };
    Some((at(placement.apply(point)), normal))
}

/// `curve`, placed, as camcraft's.
fn curve_of(curve: &Curve) -> ExactCurve {
    let mut bare = curve;
    for _ in 0..MOST_WRAPPINGS {
        match bare {
            Curve::Trimmed(t) => bare = t.basis(),
            _ => break,
        }
    }
    match bare {
        Curve::Line(l) => {
            let axis = l.axis();
            ExactCurve::Line {
                origin: at(axis.location),
                direction: vector(axis.direction.vector()),
            }
        }
        Curve::Circle(c) => {
            let circle = c.circle();
            ExactCurve::Circle {
                center: at(circle.centre()),
                axis: canonical(vector(circle.frame().z().vector())),
                radius: circle.radius(),
            }
        }
        Curve::Ellipse(e) => {
            let ellipse = e.ellipse();
            let frame = ellipse.frame();
            ExactCurve::Ellipse {
                center: at(ellipse.centre()),
                axis: canonical(vector(frame.z().vector())),
                major_direction: vector(frame.x().vector()),
                major: ellipse.major_radius(),
                minor: ellipse.minor_radius(),
            }
        }
        Curve::Hyperbola(_) => ExactCurve::Other(OtherCurve::Hyperbola),
        Curve::Parabola(_) => ExactCurve::Other(OtherCurve::Parabola),
        Curve::BSpline(_) => ExactCurve::Other(OtherCurve::BSpline),
        Curve::Helix(_) => ExactCurve::Other(OtherCurve::Helix),
        Curve::Offset(_) => ExactCurve::Other(OtherCurve::Offset),
        Curve::OnSurface(_) => ExactCurve::Other(OtherCurve::OnSurface),
        Curve::Trimmed(_) => ExactCurve::Other(OtherCurve::Unknown),
    }
}

fn at(p: Point) -> DVec3 {
    dvec3(p.x, p.y, p.z)
}

fn vector(v: Vector) -> DVec3 {
    dvec3(v.x, v.y, v.z)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_geom::topology::{EdgeCurve, EdgeKind, FaceKind};

    fn fixtures() -> Vec<std::path::PathBuf> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
        let mut out: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "step"))
            .collect();
        out.sort();
        out
    }

    fn surface_name(s: Option<FaceSurface>) -> String {
        match s {
            None => "none".into(),
            Some(FaceSurface::Plane { .. }) => "plane".into(),
            Some(FaceSurface::Cylinder { .. }) => "cylinder".into(),
            Some(FaceSurface::Cone { .. }) => "cone".into(),
            Some(FaceSurface::Sphere { .. }) => "sphere".into(),
            Some(FaceSurface::Torus { .. }) => "torus".into(),
            Some(FaceSurface::Other(kind)) => format!("{kind:?}"),
        }
    }

    fn piece_name(p: &EdgeCurve) -> String {
        match p {
            EdgeCurve::Line { .. } => "line".into(),
            EdgeCurve::Arc(a) if a.full() => "circle".into(),
            EdgeCurve::Arc(_) => "arc".into(),
            EdgeCurve::Ellipse(_) => "ellipse".into(),
            EdgeCurve::Other { curve, .. } => format!("{curve:?}"),
        }
    }

    fn count(names: impl Iterator<Item = String>) -> String {
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        for n in names {
            *by.entry(n).or_default() += 1;
        }
        by.iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Every fixture's faces and edges by exact shape, how the edges were
    /// matched to the file's, and where the exact shapes and the fit disagree,
    /// printed for the record. Every chain is matched but where its faces share
    /// no edge of the file.
    #[test]
    fn every_fixture_by_exact_shape() {
        for (path, tolerance) in fixtures()
            .into_iter()
            .flat_map(|p| [(p.clone(), 0.01), (p, 0.05)])
        {
            let name = format!(
                "{} at {tolerance}",
                path.file_name().unwrap().to_string_lossy()
            );
            let (body, _, matching) = crate::step::load_step_matched(&path, tolerance).unwrap();
            let t = body.topology();
            let faces = count(t.faces().iter().map(|f| surface_name(f.surface)));
            let edges = count(t.edges().iter().map(|e| match &e.curves {
                None => "none".into(),
                Some(p) if p.len() == 1 => piece_name(&p[0]),
                Some(p) => format!(
                    "[{}]",
                    p.iter().map(piece_name).collect::<Vec<_>>().join("+")
                ),
            }));
            println!(
                "| {name} | {faces} | {edges} | {} | {} | {} | {} | {} |",
                matching.one,
                matching.one_of_several,
                matching.several,
                matching.no_edge,
                matching.off
            );
            for (i, f) in t.faces().iter().enumerate() {
                let exact_plane = matches!(f.surface, Some(FaceSurface::Plane { .. }));
                let fit_plane = matches!(f.kind, FaceKind::Plane { .. });
                if exact_plane != fit_plane {
                    println!(
                        "  {name}: face {i} exact {} fit {:?}",
                        surface_name(f.surface),
                        f.kind
                    );
                }
            }
            for (i, e) in t.edges().iter().enumerate() {
                let exact = e.curves.as_deref().unwrap_or(&[]);
                let agree = match (e.kind, exact) {
                    (EdgeKind::Line, [EdgeCurve::Line { .. }]) => true,
                    (EdgeKind::Circle(c), [EdgeCurve::Arc(a)]) => c.full == a.full(),
                    (EdgeKind::Curve, pieces) => {
                        !matches!(pieces, [EdgeCurve::Line { .. }] | [EdgeCurve::Arc(_)])
                    }
                    _ => false,
                };
                if !agree {
                    println!(
                        "  {name}: edge {i} faces {:?} points {} fit {} exact {:?}",
                        e.faces,
                        e.points.len(),
                        match e.kind {
                            EdgeKind::Line => "line".to_string(),
                            EdgeKind::Circle(c) if c.full => format!("circle r {:.4}", c.radius),
                            EdgeKind::Circle(c) => format!("arc r {:.4}", c.radius),
                            EdgeKind::Curve => "curve".to_string(),
                        },
                        exact.iter().map(piece_name).collect::<Vec<_>>()
                    );
                }
            }
            assert_eq!(
                matching.off, 0,
                "{name}: a chain lies along none of its faces' edges"
            );
        }
    }
}
