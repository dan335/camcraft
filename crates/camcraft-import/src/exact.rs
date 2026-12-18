//! What the kernel says each face and edge exactly is, carried beside the
//! triangles ([`camcraft_geom::topology::exact`]).
//!
//! Each face's surface is read from the kernel's record of the file: a plane,
//! cylinder, cone, sphere or torus as such, anything else by its kind alone,
//! placed where the product tree puts its body. Which way is out of it is the
//! natural normal of the surface the face is parameterised on, turned round where
//! the face's shell uses it the other way, as the record states.
//!
//! An edge of the topology is a chain of mesh sides between two faces, and the
//! mesher does not say which of the file's edges a mesh point lies on, so each
//! chain is matched to them here. The file's edges a chain can lie on are those
//! its two faces share (or, along an open boundary, those of its one face that
//! no other face has). A mesh side lies on one of them if both its ends lie
//! within the tolerance of it, measured to the edge drawn far finer than that;
//! where several do, as where two of them meet, the one nearest the side's
//! middle. A chain with a side on none has no exact shape, and its fit stands.

use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::topology::exact::canonical;
use camcraft_geom::topology::{
    Body, ExactCurve, ExactShapes, FaceSurface, Facing, OtherCurve, OtherSurface, TopologyError,
};
use glam::{DAffine3, DVec3, dvec3};
use solidcore::eval::SurfaceEval;
use solidcore_record::brep::{self, Curve, Frame, Surface};

use crate::face::FaceMesh;
use crate::measure::at;

/// The faces and edges of the bodies being meshed, as camcraft's shapes, in the
/// order the faces are meshed.
#[derive(Debug)]
pub(crate) struct Brep {
    /// How far a mesh point may lie from an edge and be on it, in millimetres.
    on: f64,
    faces: Vec<BrepFace>,
    edges: Vec<BrepEdge>,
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
        }
    }

    /// Add an edge that is `curve`, drawn as `drawn` to well within the
    /// tolerance of it; its index, or `None` for an edge of no length.
    pub(crate) fn add_edge(&mut self, curve: ExactCurve, drawn: Vec<DVec3>) -> Option<usize> {
        let first = *drawn.first()?;
        if drawn
            .iter()
            .all(|p| p.distance(first) <= f64::EPSILON * first.length().max(1.0))
        {
            return None;
        }
        let drawn = Drawn::new(drawn)?;
        self.edges.push(BrepEdge {
            curve,
            drawn,
            faces: 0,
        });
        Some(self.edges.len() - 1)
    }

    /// Add the next face: on `surface` where the kernel says what it is, and
    /// bounded by `edges`, each an index [`Brep::add_edge`] gave, once, and
    /// no seam.
    pub(crate) fn add_face(&mut self, surface: Option<FaceSurface>, edges: Vec<usize>) {
        for &e in &edges {
            if let Some(edge) = self.edges.get_mut(e) {
                edge.faces += 1;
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

/// A frame of the record placed by `place`: its origin, and its x, y and z.
fn placed_frame(frame: &Frame, place: DAffine3) -> (DVec3, DVec3, DVec3, DVec3) {
    let v = |a: [f64; 3]| dvec3(a[0], a[1], a[2]);
    let (x, y) = (
        place.transform_vector3(v(frame.x_axis)),
        place.transform_vector3(v(frame.y_axis)),
    );
    (place.transform_point3(v(frame.origin)), x, y, x.cross(y))
}

/// The surface of `face`, placed by `place`, with which way is out of it: the
/// natural normal of the surface it is parameterised on, turned round unless
/// `forward`, read at the middle of the largest of its triangles in `mesh`.
/// `None` where that cannot be read.
pub(crate) fn surface_of(
    face: &brep::Face,
    forward: bool,
    mesh: &FaceMesh,
    place: DAffine3,
) -> Option<FaceSurface> {
    let kind = match &face.surface {
        Surface::Spline { .. } | Surface::RationalSpline { .. } => {
            return Some(FaceSurface::Other(OtherSurface::BSpline));
        }
        Surface::PlacedRevolution { .. } => {
            return Some(FaceSurface::Other(OtherSurface::Revolution));
        }
        Surface::Blend { .. } | Surface::Sweep { .. } => {
            return Some(FaceSurface::Other(OtherSurface::Unknown));
        }
        kind => kind,
    };
    // The middle of the largest triangle, on the surface the face's parameters
    // are on, and the face's outward normal there.
    let parametric = face.nurbs.as_ref().unwrap_or(&face.surface);
    let eval = SurfaceEval::new(&solidcore_convert::surface(parametric).ok()?).ok()?;
    let (_, uv) = mesh
        .triangles
        .iter()
        .filter_map(|t| {
            let [(a, ua), (b, ub), (c, uc)] = [mesh.at(t[0])?, mesh.at(t[1])?, mesh.at(t[2])?];
            let area = (b - a).cross(c - a).length();
            let uv = [(ua[0] + ub[0] + uc[0]) / 3.0, (ua[1] + ub[1] + uc[1]) / 3.0];
            (area.is_finite() && uv.iter().all(|x| x.is_finite())).then_some((area, uv))
        })
        .max_by(|x, y| x.0.total_cmp(&y.0))?;
    let (point, du, dv) = eval.derivs(uv[0], uv[1])?;
    let natural = at(du.cross(dv));
    let normal = place
        .transform_vector3(if forward { natural } else { -natural })
        .try_normalize()?;
    let p = place.transform_point3(at(point));
    let facing = |out_of: DVec3| {
        if normal.dot(out_of) >= 0.0 {
            Facing::Away
        } else {
            Facing::Toward
        }
    };
    let v = |a: [f64; 3]| dvec3(a[0], a[1], a[2]);
    Some(match kind {
        Surface::Plane { origin, .. } | Surface::PlaneThrough { origin, .. } => {
            FaceSurface::Plane {
                origin: place.transform_point3(v(*origin)),
                normal,
            }
        }
        Surface::Cylinder { frame, radius } => {
            let (origin, _, _, z) = placed_frame(frame, place);
            FaceSurface::Cylinder {
                origin,
                axis: canonical(z.normalize()),
                radius: *radius,
                facing: facing((p - origin).reject_from(z)),
            }
        }
        Surface::Cone {
            frame,
            radius_at_origin,
            half_angle,
        } => {
            let (origin, _, _, z) = placed_frame(frame, place);
            let z = z.normalize();
            // The record's half angle is negative where the cone narrows along
            // its axis.
            let (axis, half_angle) = if *half_angle < 0.0 {
                (-z, -half_angle)
            } else {
                (z, *half_angle)
            };
            FaceSurface::Cone {
                origin,
                axis,
                radius: *radius_at_origin,
                half_angle,
                facing: facing((p - origin).reject_from(z)),
            }
        }
        Surface::Sphere { frame, radius } => {
            let (center, ..) = placed_frame(frame, place);
            FaceSurface::Sphere {
                center,
                radius: *radius,
                facing: facing(p - center),
            }
        }
        Surface::BallPatch { center, radius } => {
            let center = place.transform_point3(v(*center));
            FaceSurface::Sphere {
                center,
                radius: *radius,
                facing: facing(p - center),
            }
        }
        Surface::Torus {
            frame,
            major_radius,
            minor_radius,
            ..
        } => {
            let (center, _, _, z) = placed_frame(frame, place);
            let z = z.normalize();
            let round = (p - center).reject_from(z).normalize_or_zero();
            FaceSurface::Torus {
                center,
                axis: canonical(z),
                major: *major_radius,
                minor: *minor_radius,
                facing: facing(p - (center + round * *major_radius)),
            }
        }
        _ => return None,
    })
}

/// The curve `edge` runs along, placed by `place`, as camcraft's.
pub(crate) fn curve_of(edge: &brep::Edge, place: DAffine3) -> ExactCurve {
    let v = |a: [f64; 3]| dvec3(a[0], a[1], a[2]);
    match &edge.curve {
        Curve::Line { start, end } => {
            let start = place.transform_point3(v(*start));
            let end = place.transform_point3(v(*end));
            ExactCurve::Line {
                origin: start,
                direction: (end - start).normalize_or_zero(),
            }
        }
        Curve::Circle { frame, radius } => {
            let (center, _, _, z) = placed_frame(frame, place);
            ExactCurve::Circle {
                center,
                axis: canonical(z.normalize_or_zero()),
                radius: *radius,
            }
        }
        Curve::Ellipse { frame, radii } => {
            let (center, x, y, z) = placed_frame(frame, place);
            let (major_direction, major, minor) = if radii[0] >= radii[1] {
                (x, radii[0], radii[1])
            } else {
                (y, radii[1], radii[0])
            };
            ExactCurve::Ellipse {
                center,
                axis: canonical(z.normalize_or_zero()),
                major_direction: major_direction.normalize_or_zero(),
                major,
                minor,
            }
        }
        // A polyline is a B-spline of degree one.
        Curve::Polyline { .. } | Curve::Spline { .. } | Curve::RationalSpline { .. } => {
            ExactCurve::Other(OtherCurve::BSpline)
        }
        Curve::SurfaceIntersection { .. } => ExactCurve::Other(OtherCurve::Unknown),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use std::collections::BTreeMap;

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
