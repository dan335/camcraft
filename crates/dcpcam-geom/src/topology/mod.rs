//! The faces, edges and corners of a model, over its triangles.
//!
//! A person machining a part points at *features*: the floor of a pocket, the rim
//! of a hole, a corner to put the work zero on. The engine cuts triangles. This
//! module joins the two: a [`Topology`] says which face every triangle belongs to,
//! and from that, where the edges between faces run and where they meet.
//!
//! # Where faces come from
//!
//! - **STEP** files carry their faces. The importer labels every triangle with the
//!   B-rep face it was tessellated from, in the file's own face order, so a face
//!   here is exactly a face in the CAD program ([`FaceSource::File`]).
//! - **STL** files do not. The faces are found again from the triangles ([`derive`],
//!   [`FaceSource::Derived`]): planes where the triangles are flat, curved faces
//!   between creases.
//!
//! Everything past the labels is the same for both.
//!
//! # Edges and vertices
//!
//! An edge is a chain of mesh edges along which the faces on either side stay the
//! same: between two faces, or along an open boundary of one. A chain ends at a
//! *vertex*: where three or more faces meet, where the faces on either side change,
//! or where it turns sharper than 30°, so an open plate's outline still has its
//! corners. A chain that meets none of those closes on itself: the rim of a
//! hole.
//!
//! A B-rep edge is a curve between two faces. Two of them between the same pair of
//! faces, meeting smoothly, come out here as one chain; nothing needs them apart.
//!
//! # Exact shapes
//!
//! What shape a face or an edge is comes from the triangles: [`FaceKind`] and
//! [`EdgeKind`] are fitted to them, for every source. A model read through a CAD
//! kernel also carries what the kernel says each face and edge exactly is
//! ([`Face::surface`], [`Edge::curves`]; see [`exact`]), beside the fit and
//! read by nothing yet.
//!
//! # Placement
//!
//! A body is where its model is placed in the job ([`Body::placed`]): moved,
//! turned and scaled from where its file put it. The faces keep their numbers, so
//! a pick made before a move still names the same face, and its point, saved in
//! the file's coordinates, is found by [`Body::placement`]. The exact shapes move
//! with the body when the placement keeps shapes; a scale that differs between
//! directions drops them, and the fit alone stands.
//!
//! # Determinism
//!
//! Every order is fixed: edges by the faces they separate and then their first
//! point, vertices by position, chains start at their smallest point. No hashing
//! decides anything, so the same triangles give the same topology everywhere.

/// A fold sharper than this, in degrees, is an edge between faces: where a
/// mesh's faces are found again from its triangles, and where a tool resting on
/// two triangles at once rests on a sharp edge between them.
pub const CREASE_DEGREES: f64 = 30.0;

mod build;
mod derive;
pub mod exact;
mod fit;

use crate::mesh::{Aabb, TriMesh, closest_point_on_segment, closest_point_on_triangle};
use derive::DeriveParams;
pub use exact::{
    CircleArc, EdgeCurve, EllipseArc, ExactCurve, ExactShapes, FaceSurface, Facing, OtherCurve,
    OtherSurface,
};
use glam::{DAffine3, DVec3};

/// Where a model's faces came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceSource {
    /// The file named them: every face is a B-rep face, numbered as the file
    /// numbers them, and keeps its number when tessellated again.
    File,
    /// Found from the triangles, for a file that carries no faces.
    Derived,
}

/// What shape a face is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaceKind {
    /// Flat: every point `p` on it has `normal · p == offset`, within the
    /// topology's [`tolerance`](Topology::tolerance). The normal is a unit vector
    /// pointing the way the face's largest triangle is wound, which for a closed
    /// solid read from a file is outward.
    Plane {
        /// Unit normal.
        normal: DVec3,
        /// Distance of the plane from the origin along `normal`.
        offset: f64,
    },
    /// Anything else.
    Curved,
}

/// One face of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// Its triangles, as indices into the mesh, ascending.
    pub triangles: Vec<u32>,
    /// Its shape.
    pub kind: FaceKind,
    /// Its area, in square millimetres.
    pub area: f64,
    /// Its bounds, or `None` for a face with no triangles.
    pub bounds: Option<Aabb>,
    /// The edges around it, as indices into [`Topology::edges`], ascending.
    pub edges: Vec<u32>,
    /// The surface it exactly lies on, as the file's kernel gave it; `None` for
    /// a model with no kernel behind it, such as an STL file, for a face the
    /// kernel could not say, and for a body placed with a scale that differs
    /// between directions. [`kind`](Self::kind) still decides what the fit
    /// decides; the measures and the Round operation read this.
    pub surface: Option<FaceSurface>,
}

/// A circle, or an arc of one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    /// Its centre.
    pub center: DVec3,
    /// A unit normal to its plane. A circle has no side, so this points up, or if
    /// the circle stands on edge, towards +Y, or failing that +X.
    pub normal: DVec3,
    /// Its radius.
    pub radius: f64,
    /// Whether it goes all the way round.
    pub full: bool,
}

/// What shape an edge is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EdgeKind {
    /// A straight line between its ends.
    Line,
    /// A circle or an arc of one.
    Circle(Circle),
    /// Anything else.
    Curve,
}

/// One edge of a model: a chain of mesh edges.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// Its points, as mesh vertex indices, in order. A closed edge does not repeat
    /// its first point at the end.
    pub points: Vec<u32>,
    /// Whether it closes on itself.
    pub closed: bool,
    /// The faces it runs along, ascending: one for an open boundary, two between
    /// faces, more where the mesh is not a proper solid.
    pub faces: Vec<u32>,
    /// The vertices at its ends, as indices into [`Topology::vertices`]; `None`
    /// for a closed edge.
    pub ends: Option<[u32; 2]>,
    /// Its length, in millimetres.
    pub length: f64,
    /// Its shape.
    pub kind: EdgeKind,
    /// The curves it exactly runs along, as the file's kernel gave them: one
    /// piece for each stretch on one curve, in order along [`points`](Self::points)
    /// and each running their way. The file's edges on one curve, such as a
    /// circle written as two arcs, are one piece. A closed edge's first piece
    /// may start before its first point and run on past it. `None` where any
    /// part of the edge lies along no curve the kernel named, and wherever
    /// [`Face::surface`] is `None` for want of a kernel or for the placement.
    /// Read through [`circle`](Self::circle) where a circle is asked for.
    pub curves: Option<Vec<EdgeCurve>>,
}

impl Edge {
    /// The circle it runs round, or the arc of one it is: the exact circle
    /// where the model carries its [`curves`](Self::curves), and where it does
    /// not (an STL file, a mesh from another kernel, a body stretched by its
    /// placement), the one fitted to its points ([`kind`](Self::kind)).
    ///
    /// `None` for an edge that is not one circle's. Where the curves are
    /// carried they decide: an arc drawn in too few points to fit is a circle,
    /// and an arc of an ellipse that a circle happens to fit is not.
    pub fn circle(&self) -> Option<Circle> {
        match self.curves.as_deref() {
            Some([EdgeCurve::Arc(arc)]) => Some(Circle {
                center: arc.center,
                normal: arc.axis,
                radius: arc.radius,
                full: arc.full(),
            }),
            Some(_) => None,
            None => match self.kind {
                EdgeKind::Circle(c) => Some(c),
                EdgeKind::Line | EdgeKind::Curve => None,
            },
        }
    }
}

/// A corner: where edges end.
#[derive(Debug, Clone, PartialEq)]
pub struct Vertex {
    /// The mesh vertex it is.
    pub mesh_vertex: u32,
    /// Where it is.
    pub position: DVec3,
    /// The edges that end here, ascending.
    pub edges: Vec<u32>,
}

/// A model's faces, edges and vertices. See the [module docs](self).
#[derive(Debug, Clone, PartialEq)]
pub struct Topology {
    source: FaceSource,
    tri_face: Vec<u32>,
    faces: Vec<Face>,
    edges: Vec<Edge>,
    vertices: Vec<Vertex>,
    size: f64,
}

/// Face labels that do not fit their mesh.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TopologyError {
    /// There was not one label per triangle.
    #[error("{labels} face labels for {triangles} triangles")]
    LabelCount {
        /// How many labels there were.
        labels: usize,
        /// How many triangles.
        triangles: usize,
    },
    /// A label named a face past the last.
    #[error("triangle {triangle} is on face {face}, but there are only {count} faces")]
    LabelRange {
        /// The triangle.
        triangle: usize,
        /// Its label.
        face: u32,
        /// How many faces there are.
        count: u32,
    },
    /// There was not one exact surface, or `None`, per face.
    #[error("{surfaces} exact surfaces for {faces} faces")]
    SurfaceCount {
        /// How many surfaces there were.
        surfaces: usize,
        /// How many faces.
        faces: usize,
    },
    /// A side of the mesh was given a curve wrongly: its vertices out of order
    /// or past the last, its curve past the last, or the side named twice.
    #[error("mesh side {side:?} cannot lie on curve {curve}")]
    SideCurve {
        /// The side, as its two mesh vertices.
        side: [u32; 2],
        /// The curve it was given.
        curve: u32,
    },
}

/// A mesh with its topology: what a model is, from import on.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    mesh: TriMesh,
    topology: Topology,
    placement: DAffine3,
    /// The kernel's exact shapes, in the file's coordinates: kept whatever the
    /// placement, so a body placed back from a stretch has them again.
    exact: Option<ExactShapes>,
}

impl Body {
    /// A mesh whose faces the file named: `labels` gives each triangle's face, out
    /// of `count`.
    pub fn with_faces(mesh: TriMesh, labels: Vec<u32>, count: u32) -> Result<Self, TopologyError> {
        if labels.len() != mesh.len() {
            return Err(TopologyError::LabelCount {
                labels: labels.len(),
                triangles: mesh.len(),
            });
        }
        if let Some((triangle, &face)) = labels.iter().enumerate().find(|(_, f)| **f >= count) {
            return Err(TopologyError::LabelRange {
                triangle,
                face,
                count,
            });
        }
        let topology = Topology::build(&mesh, labels, count, FaceSource::File);
        Ok(Self {
            mesh,
            topology,
            placement: DAffine3::IDENTITY,
            exact: None,
        })
    }

    /// The body with what its kernel says its faces and edges exactly are,
    /// stated in the file's coordinates, the body's before any placement: put on
    /// [`Face::surface`] and [`Edge::curves`], and moved with every placement
    /// that keeps shapes. Nothing else about the body changes.
    pub fn with_exact(mut self, mut exact: ExactShapes) -> Result<Self, TopologyError> {
        let faces = self.topology.faces.len();
        if exact.surfaces.len() != faces {
            return Err(TopologyError::SurfaceCount {
                surfaces: exact.surfaces.len(),
                faces,
            });
        }
        exact.sides.sort_unstable_by_key(|s| s.0);
        let vertices = self.mesh.vertices().len();
        let curves = exact.curves.len();
        let wrong = |&([a, b], curve): &([u32; 2], u32)| {
            a >= b || b as usize >= vertices || curve as usize >= curves
        };
        let repeated = exact.sides.windows(2).find_map(|w| match w {
            [x, y] if x.0 == y.0 => Some(*y),
            _ => None,
        });
        if let Some((side, curve)) = exact.sides.iter().find(|s| wrong(s)).copied().or(repeated) {
            return Err(TopologyError::SideCurve { side, curve });
        }
        exact::fill(&mut self.topology, &self.mesh, Some(&exact), self.placement);
        self.exact = Some(exact);
        Ok(self)
    }

    /// A mesh with no faces of its own, whose faces are found from its triangles.
    pub fn derived(mesh: TriMesh) -> Self {
        let size = build::diagonal(&mesh);
        let sides = build::sides(&mesh);
        let params = DeriveParams::default();
        let (labels, count) = derive::faces(&mesh, &sides, &params, fit_tolerance(size), size);
        let topology =
            Topology::build_with(&mesh, &sides, size, labels, count, FaceSource::Derived);
        Self {
            mesh,
            topology,
            placement: DAffine3::IDENTITY,
            exact: None,
        }
    }

    /// The body as its file put it, placed by `placement` instead: every point
    /// moved by it, and the faces keeping their numbers. A placement that mirrors
    /// turns the triangles round, so they still face out.
    ///
    /// The exact shapes ([`Face::surface`], [`Edge::curves`]) move with it where
    /// the placement keeps shapes: any turn, move and mirror, and a scale the
    /// same in every direction. A scale that differs between directions turns a
    /// circle into an ellipse and a cylinder into an elliptic one, which these
    /// shapes cannot say, so the placed body has none, and its fit alone
    /// stands; placed again without the stretch, it has them back.
    pub fn placed(&self, placement: DAffine3) -> Result<Self, crate::mesh::MeshError> {
        let to = placement * self.placement.inverse();
        let mut mesh = self.mesh.mapped(|p| to.transform_point3(p))?;
        if to.matrix3.determinant() < 0.0 {
            mesh = TriMesh::new(
                mesh.vertices().to_vec(),
                mesh.triangles()
                    .iter()
                    .map(|&[a, b, c]| [a, c, b])
                    .collect(),
            )?;
        }
        let t = &self.topology;
        let count = u32::try_from(t.faces.len()).unwrap_or(u32::MAX);
        let mut topology = Topology::build(&mesh, t.tri_face.clone(), count, t.source);
        exact::fill(&mut topology, &mesh, self.exact.as_ref(), placement);
        Ok(Self {
            mesh,
            topology,
            placement,
            exact: self.exact.clone(),
        })
    }

    /// Where it is placed: from the coordinates of its file to where it is.
    pub fn placement(&self) -> DAffine3 {
        self.placement
    }

    /// The triangles.
    pub fn mesh(&self) -> &TriMesh {
        &self.mesh
    }

    /// Their faces, edges and vertices.
    pub fn topology(&self) -> &Topology {
        &self.topology
    }

    /// What its kernel said its faces and edges exactly are, in the file's
    /// coordinates, whatever the placement; `None` for a model with no kernel
    /// behind it.
    pub fn exact(&self) -> Option<&ExactShapes> {
        self.exact.as_ref()
    }
}

/// How far a point may lie from a fitted plane, line or circle and still be on it,
/// for a model whose bounds have diagonal `size`.
///
/// A tenth of a micron, and a millionth of the part's size on top: what float
/// coordinates in a file carry, and far below anything a cutter could show.
pub(crate) fn fit_tolerance(size: f64) -> f64 {
    1e-4 + 1e-6 * size
}

impl Topology {
    /// Where the faces came from.
    pub fn source(&self) -> FaceSource {
        self.source
    }

    /// The diagonal of the model's bounds.
    pub fn size(&self) -> f64 {
        self.size
    }

    /// How close to a plane, line or circle a point must be to be on it.
    pub fn tolerance(&self) -> f64 {
        fit_tolerance(self.size)
    }

    /// The face of each triangle.
    pub fn triangle_faces(&self) -> &[u32] {
        &self.tri_face
    }

    /// The face triangle `t` is part of.
    pub fn face_of(&self, t: u32) -> Option<u32> {
        self.tri_face.get(t as usize).copied()
    }

    /// Every face. A model read from a file may have faces with no triangles: the
    /// file's numbering is kept whole even where a face tessellated to nothing.
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    /// Every edge.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Every vertex.
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// Face `f`.
    pub fn face(&self, f: u32) -> Option<&Face> {
        self.faces.get(f as usize)
    }

    /// Edge `e`.
    pub fn edge(&self, e: u32) -> Option<&Edge> {
        self.edges.get(e as usize)
    }

    /// Vertex `v`.
    pub fn vertex(&self, v: u32) -> Option<&Vertex> {
        self.vertices.get(v as usize)
    }

    /// The loop edge `e` goes round at its own height: the edges joined to it end
    /// to end that stay level with it, taking at each corner the one that turns
    /// least, back to where `e` starts. How faces are split does not matter, so
    /// a chamfer cut into strips still gives the outline it runs along. A closed
    /// edge is a loop by itself.
    ///
    /// `points` gives an edge's points, in order, in the frame whose Z is up;
    /// level is within `tolerance`. `None` for an edge that is not level, or whose
    /// loop does not close.
    pub fn level_loop(
        &self,
        e: u32,
        points: impl Fn(u32) -> Vec<DVec3>,
        tolerance: f64,
    ) -> Option<Vec<u32>> {
        let first = self.edge(e)?;
        if first.closed {
            return Some(vec![e]);
        }
        let height = |n: u32| {
            let p = points(n);
            let lo = p.iter().map(|p| p.z).reduce(f64::min)?;
            let hi = p.iter().map(|p| p.z).reduce(f64::max)?;
            (hi - lo <= tolerance).then_some((lo + hi) / 2.0)
        };
        let z = height(e)?;
        // Edge `n`'s points in order away from vertex `from`, and the vertex at
        // its far end.
        let away = |n: u32, from: u32| {
            let edge = self.edge(n)?;
            let [a, b] = edge.ends?;
            let far = if a == from {
                b
            } else if b == from {
                a
            } else {
                return None;
            };
            let mut p = points(n);
            let starts_here = edge.points.first() == Some(&self.vertex(from)?.mesh_vertex);
            if !starts_here {
                p.reverse();
            }
            Some((p, far))
        };
        let [origin, start] = first.ends?;
        let (p, at) = away(e, origin)?;
        if at != start {
            return None;
        }
        let mut heading = arriving(&p)?;
        let mut at = start;
        let mut out = vec![e];
        while at != origin {
            let (next, far, arrive) = self
                .vertex(at)?
                .edges
                .iter()
                .filter(|n| !out.contains(n))
                .filter(|&&n| height(n).is_some_and(|h| (h - z).abs() <= tolerance))
                .filter_map(|&n| {
                    let (p, far) = away(n, at)?;
                    let turn = turn(heading, leaving(&p)?);
                    Some((n, far, arriving(&p)?, turn))
                })
                .min_by(|a, b| a.3.total_cmp(&b.3))
                .map(|(n, far, arrive, _)| (n, far, arrive))?;
            out.push(next);
            at = far;
            heading = arrive;
            if out.len() > self.edges.len() {
                return None;
            }
        }
        Some(out)
    }

    /// The edges running on smoothly from edge `e` both ways, in order from one
    /// end of them to the other, `e` among them: at each corner, the other edge
    /// that leaves it turning least from the way the chain arrives, if that is
    /// no more than `most` radians, in space. A closed edge is a chain by itself,
    /// and a chain that comes back round to `e` stops there. So a hole's rim in
    /// halves is taken whole, a rounded outline all the way round, and a square
    /// one side at a time.
    ///
    /// `points` gives an edge's points, in order.
    pub fn smooth_chain(&self, e: u32, points: impl Fn(u32) -> Vec<DVec3>, most: f64) -> Vec<u32> {
        let Some(first) = self.edge(e) else {
            return vec![e];
        };
        let Some([start, end]) = first.ends.filter(|_| !first.closed) else {
            return vec![e];
        };
        // Edge `n`'s points in order away from vertex `from`, and the vertex at
        // its far end.
        let away = |n: u32, from: u32| {
            let edge = self.edge(n)?;
            let [a, b] = edge.ends?;
            let far = if a == from {
                b
            } else if b == from {
                a
            } else {
                return None;
            };
            let mut p = points(n);
            if edge.points.first() != Some(&self.vertex(from)?.mesh_vertex) {
                p.reverse();
            }
            Some((p, far))
        };
        let way = |p: &[DVec3], at_end: bool| -> Option<DVec3> {
            if at_end {
                let to = *p.last()?;
                p.iter().rev().map(|q| to - *q).find(|d| d.length() > 1e-9)
            } else {
                let from = *p.first()?;
                p.iter().map(|q| *q - from).find(|d| d.length() > 1e-9)
            }
            .map(DVec3::normalize)
        };
        let mut chain = vec![e];
        // Out from each end, the way `e` arrives there; each edge once.
        let mut ahead: Vec<u32> = Vec::new();
        let mut behind: Vec<u32> = Vec::new();
        for (from, list) in [(start, &mut ahead), (end, &mut behind)] {
            // Along `e` from `from`, to its other end, and on from there.
            let Some((p, mut at)) = away(e, from) else {
                continue;
            };
            let Some(mut heading) = way(&p, true) else {
                continue;
            };
            for _ in 0..self.edges.len() {
                let Some(v) = self.vertex(at) else { break };
                let next = v
                    .edges
                    .iter()
                    .filter(|&&n| n != e && !chain.contains(&n))
                    .filter_map(|&n| {
                        let (p, far) = away(n, at)?;
                        let leave = way(&p, false)?;
                        let angle = heading.dot(leave).clamp(-1.0, 1.0).acos();
                        Some((n, far, way(&p, true)?, angle))
                    })
                    .min_by(|a, b| a.3.total_cmp(&b.3).then(a.0.cmp(&b.0)))
                    .filter(|c| c.3 <= most);
                let Some((n, far, arrive, _)) = next else {
                    break;
                };
                list.push(n);
                chain.push(n);
                heading = arrive;
                at = far;
                // Round to where it started: closed.
                if at == start || at == end {
                    break;
                }
            }
        }
        behind.reverse();
        behind.push(e);
        behind.extend(ahead);
        behind
    }

    /// Edge `e`'s points, in order, from `mesh`, the mesh this topology is of. A
    /// closed edge's first point is not repeated.
    pub fn edge_points<'a>(
        &'a self,
        mesh: &'a TriMesh,
        e: u32,
    ) -> impl Iterator<Item = DVec3> + 'a {
        self.edges
            .get(e as usize)
            .map_or(&[][..], |e| e.points.as_slice())
            .iter()
            .filter_map(|&v| mesh.vertices().get(v as usize).copied())
    }

    /// Edge `e`'s segments, the closing one included.
    fn segments<'a>(
        &'a self,
        mesh: &'a TriMesh,
        e: u32,
    ) -> impl Iterator<Item = (DVec3, DVec3)> + 'a {
        let closed = self.edge(e).is_some_and(|e| e.closed);
        let points: Vec<DVec3> = self.edge_points(mesh, e).collect();
        let closing = match (closed, points.first(), points.last()) {
            (true, Some(&a), Some(&b)) if points.len() > 2 => Some((b, a)),
            _ => None,
        };
        let open: Vec<(DVec3, DVec3)> = points.windows(2).filter_map(pair).collect();
        open.into_iter().chain(closing)
    }

    /// The point of edge `e` nearest `p`, and how far it is.
    pub fn closest_on_edge(&self, mesh: &TriMesh, e: u32, p: DVec3) -> Option<(DVec3, f64)> {
        let single = self
            .edge(e)
            .filter(|e| e.points.len() == 1)
            .and_then(|_| self.edge_points(mesh, e).next())
            .map(|q| (q, q.distance(p)));
        self.segments(mesh, e)
            .map(|(a, b)| {
                let q = closest_point_on_segment(p, a, b);
                (q, q.distance(p))
            })
            .chain(single)
            .min_by(|x, y| x.1.total_cmp(&y.1))
    }

    /// How far `p` lies from face `f`, or `None` for a face with no triangles.
    pub fn distance_to_face(&self, mesh: &TriMesh, f: u32, p: DVec3) -> Option<f64> {
        self.face(f)?
            .triangles
            .iter()
            .filter_map(|&t| mesh.triangle(t as usize))
            .map(|t| closest_point_on_triangle(p, t).distance(p))
            .min_by(f64::total_cmp)
    }

    /// The point halfway along edge `e`, measured along it.
    pub fn edge_middle(&self, mesh: &TriMesh, e: u32) -> Option<DVec3> {
        let half = self.edge(e)?.length / 2.0;
        let mut run = 0.0;
        let mut last = None;
        for (a, b) in self.segments(mesh, e) {
            let l = a.distance(b);
            if run + l >= half && l > 0.0 {
                return Some(a + (b - a) * ((half - run) / l));
            }
            run += l;
            last = Some(b);
        }
        last.or_else(|| self.edge_points(mesh, e).next())
    }
}

/// The way a chain of points leaves its first point, seen from above.
fn leaving(p: &[DVec3]) -> Option<glam::DVec2> {
    let from = p.first()?.truncate();
    p.iter()
        .map(|q| q.truncate() - from)
        .find(|d| d.length() > 1e-9)
        .map(glam::DVec2::normalize)
}

/// The way a chain of points arrives at its last point, seen from above.
fn arriving(p: &[DVec3]) -> Option<glam::DVec2> {
    let to = p.last()?.truncate();
    p.iter()
        .rev()
        .map(|q| to - q.truncate())
        .find(|d| d.length() > 1e-9)
        .map(glam::DVec2::normalize)
}

/// How far, in radians either way, heading `from` turns to go `to`.
fn turn(from: glam::DVec2, to: glam::DVec2) -> f64 {
    crate::arc::turn(from, to).abs()
}

fn pair(w: &[DVec3]) -> Option<(DVec3, DVec3)> {
    match w {
        [a, b] => Some((*a, *b)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
