//! What a face and an edge exactly are, where the model came with it.
//!
//! A model read through a CAD kernel knows the surface each face lies on and the
//! curve each edge runs along. Its importer hands them over as camcraft's own
//! types, an [`ExactShapes`], given with [`Body::with_exact`](super::Body::with_exact);
//! the topology then carries them beside the fit, on [`Face::surface`](super::Face::surface)
//! and [`Edge::curves`](super::Edge::curves). A mesh that comes without a kernel,
//! such as an STL file, has only the fit ([`FaceKind`](super::FaceKind),
//! [`EdgeKind`](super::EdgeKind)), and these stay `None`.
//!
//! An edge here is a chain of mesh sides, and one chain may run along several of
//! the file's edges: a circle written as two arcs, or a line, an arc and a line
//! between the same two faces. So an edge's exact shape is a list of pieces, in
//! order along it, and the file's edges that lie on one curve (the two arcs of a
//! circle) come out as one piece. The importer says which curve each mesh side
//! lies on ([`ExactShapes::sides`]); the pieces are worked out from that and the
//! chain's own points, so they follow the chain however it is numbered or
//! placed.
//!
//! The fit still decides everything it decided before (decision 0044). The
//! measures, the Round operation and a setup's faces read these where a
//! model has them. A STEP file's importer gives them, and so does a shape the
//! job makes ([`crate::shapes`]).

use std::f64::consts::{PI, TAU};

use glam::{DAffine3, DVec3};

use super::{Edge, Topology, fit};
use crate::mesh::TriMesh;

/// An axis with no side pointed the way this module points one: up, or if it
/// lies level towards +Y, or failing that +X, as a fitted circle's normal is.
pub fn canonical(axis: DVec3) -> DVec3 {
    fit::canonical(axis)
}

/// Which way a curved face faces, from what it curves round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    /// Its outward normal points away from its axis, centre or, on a torus, the
    /// circle at the middle of its tube: a boss, a dome, a rounded edge.
    Away,
    /// Its outward normal points towards it: a bore, a spherical hollow, a
    /// fillet in a corner.
    Toward,
}

/// The surface a face lies on, as the file's kernel gave it, in the body's
/// coordinates and in millimetres.
///
/// "Outward" is out of the material, the way the face's triangles are wound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaceSurface {
    /// Flat.
    Plane {
        /// A point on it.
        origin: DVec3,
        /// Its outward unit normal.
        normal: DVec3,
    },
    /// `radius` from the line through `origin` along `axis`.
    Cylinder {
        /// A point on the axis.
        origin: DVec3,
        /// The axis, a unit vector pointing up, or if it lies level towards +Y,
        /// or failing that +X.
        axis: DVec3,
        /// The radius.
        radius: f64,
        /// Whether it is a boss or a bore.
        facing: Facing,
    },
    /// A circular cone: `radius` from its axis at `origin`, widening along
    /// `axis` at `half_angle`.
    Cone {
        /// The point on the axis where it is `radius` from it.
        origin: DVec3,
        /// The axis, a unit vector pointing the way the cone widens.
        axis: DVec3,
        /// Its radius at `origin`, zero or more.
        radius: f64,
        /// The angle between its side and its axis, in radians, strictly
        /// between zero and a right angle.
        half_angle: f64,
        /// Whether it faces out of its axis, as a tapered boss, or in, as a
        /// countersink.
        facing: Facing,
    },
    /// `radius` from `center`.
    Sphere {
        /// The centre.
        center: DVec3,
        /// The radius.
        radius: f64,
        /// Whether it is a dome or a hollow.
        facing: Facing,
    },
    /// A tube `minor` in radius round a circle `major` in radius, about `axis`
    /// through `center`.
    Torus {
        /// The centre.
        center: DVec3,
        /// The axis, a unit vector, as a cylinder's.
        axis: DVec3,
        /// The radius of the circle at the middle of the tube.
        major: f64,
        /// The radius of the tube.
        minor: f64,
        /// Whether it is a rounded edge or a fillet in a corner.
        facing: Facing,
    },
    /// A surface with no exact form here.
    Other(OtherSurface),
}

/// A surface [`FaceSurface`] has no exact form for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherSurface {
    /// A B-spline or NURBS patch.
    BSpline,
    /// A Bézier patch.
    Bezier,
    /// A curve revolved about an axis.
    Revolution,
    /// A curve swept along a direction.
    Extrusion,
    /// A surface offset from another that is not itself one of the exact
    /// surfaces.
    Offset,
    /// Anything else.
    Unknown,
}

impl FaceSurface {
    /// A cone's apex, where its radius comes to nothing.
    pub fn apex(&self) -> Option<DVec3> {
        match *self {
            Self::Cone {
                origin,
                axis,
                radius,
                half_angle,
                ..
            } => Some(origin - axis * (radius / half_angle.tan())),
            _ => None,
        }
    }

    /// Whether it is a plane, cylinder, cone, sphere or torus.
    pub fn is_exact(&self) -> bool {
        !matches!(self, Self::Other(_))
    }

    /// The same surface moved by `affine`, where it keeps shapes (a turn, a
    /// move, a mirror and one scale every way); `None` where it does not.
    pub fn placed(&self, affine: DAffine3) -> Option<Self> {
        Similarity::of(affine).map(|by| self.moved(&by))
    }

    fn moved(&self, by: &Similarity) -> Self {
        match *self {
            Self::Plane { origin, normal } => Self::Plane {
                origin: by.point(origin),
                normal: by.direction(normal),
            },
            Self::Cylinder {
                origin,
                axis,
                radius,
                facing,
            } => Self::Cylinder {
                origin: by.point(origin),
                axis: canonical(by.direction(axis)),
                radius: by.length(radius),
                facing,
            },
            Self::Cone {
                origin,
                axis,
                radius,
                half_angle,
                facing,
            } => Self::Cone {
                origin: by.point(origin),
                axis: by.direction(axis),
                radius: by.length(radius),
                half_angle,
                facing,
            },
            Self::Sphere {
                center,
                radius,
                facing,
            } => Self::Sphere {
                center: by.point(center),
                radius: by.length(radius),
                facing,
            },
            Self::Torus {
                center,
                axis,
                major,
                minor,
                facing,
            } => Self::Torus {
                center: by.point(center),
                axis: canonical(by.direction(axis)),
                major: by.length(major),
                minor: by.length(minor),
                facing,
            },
            Self::Other(kind) => Self::Other(kind),
        }
    }
}

/// A curve one or more of a model's edges run along, whole, as the file's
/// kernel gave it, in the body's coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExactCurve {
    /// A straight line.
    Line {
        /// A point on it.
        origin: DVec3,
        /// Its unit direction.
        direction: DVec3,
    },
    /// A circle.
    Circle {
        /// The centre.
        center: DVec3,
        /// A unit normal to its plane, as [`Circle::normal`](super::Circle::normal).
        axis: DVec3,
        /// The radius.
        radius: f64,
    },
    /// An ellipse.
    Ellipse {
        /// The centre.
        center: DVec3,
        /// A unit normal to its plane, as a circle's.
        axis: DVec3,
        /// The unit direction of its major axis.
        major_direction: DVec3,
        /// Its major radius.
        major: f64,
        /// Its minor radius.
        minor: f64,
    },
    /// A curve with no exact form here.
    Other(OtherCurve),
}

/// A curve [`ExactCurve`] has no exact form for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherCurve {
    /// A B-spline or NURBS curve.
    BSpline,
    /// A Bézier curve.
    Bezier,
    /// A branch of a hyperbola.
    Hyperbola,
    /// A parabola.
    Parabola,
    /// A helix.
    Helix,
    /// A curve offset from another.
    Offset,
    /// A curve drawn in a surface's parameters.
    OnSurface,
    /// Anything else.
    Unknown,
}

/// How far apart, as the sine of the angle between them, two directions may be
/// and still be the same: far below anything a file means, far above rounding.
const PARALLEL: f64 = 1e-9;

impl ExactCurve {
    /// Whether `other` is the same curve, to within `tolerance` millimetres:
    /// two of a file's edges on one circle, or one line. A curve with no exact
    /// form here is the same as nothing else.
    pub fn same_as(&self, other: &Self, tolerance: f64) -> bool {
        let parallel = |a: DVec3, b: DVec3| a.cross(b).length() <= PARALLEL;
        match (*self, *other) {
            (
                Self::Line { origin, direction },
                Self::Line {
                    origin: o2,
                    direction: d2,
                },
            ) => {
                parallel(direction, d2)
                    && (o2 - origin).reject_from(direction).length() <= tolerance
            }
            (
                Self::Circle {
                    center,
                    axis,
                    radius,
                },
                Self::Circle {
                    center: c2,
                    axis: a2,
                    radius: r2,
                },
            ) => {
                parallel(axis, a2)
                    && center.distance(c2) <= tolerance
                    && (radius - r2).abs() <= tolerance
            }
            (
                Self::Ellipse {
                    center,
                    axis,
                    major_direction,
                    major,
                    minor,
                },
                Self::Ellipse {
                    center: c2,
                    axis: a2,
                    major_direction: m2,
                    major: j2,
                    minor: n2,
                },
            ) => {
                parallel(axis, a2)
                    && parallel(major_direction, m2)
                    && center.distance(c2) <= tolerance
                    && (major - j2).abs() <= tolerance
                    && (minor - n2).abs() <= tolerance
            }
            _ => false,
        }
    }

    fn moved(&self, by: &Similarity) -> Self {
        match *self {
            Self::Line { origin, direction } => Self::Line {
                origin: by.point(origin),
                direction: by.direction(direction),
            },
            Self::Circle {
                center,
                axis,
                radius,
            } => Self::Circle {
                center: by.point(center),
                axis: canonical(by.direction(axis)),
                radius: by.length(radius),
            },
            Self::Ellipse {
                center,
                axis,
                major_direction,
                major,
                minor,
            } => Self::Ellipse {
                center: by.point(center),
                axis: canonical(by.direction(axis)),
                major_direction: by.direction(major_direction),
                major: by.length(major),
                minor: by.length(minor),
            },
            Self::Other(kind) => Self::Other(kind),
        }
    }

    /// The piece of it that `points`, in order and on it, run along. `whole`
    /// says they go all the way round and back to the first.
    fn piece(&self, points: &[DVec3], whole: bool) -> Option<EdgeCurve> {
        let (&first, &last) = (points.first()?, points.last()?);
        Some(match *self {
            Self::Line { origin, direction } => {
                let foot = |p: DVec3| origin + direction * (p - origin).dot(direction);
                EdgeCurve::Line {
                    start: foot(first),
                    end: foot(last),
                }
            }
            Self::Circle {
                center,
                axis,
                radius,
            } => {
                let radial = |p: DVec3| (p - center).reject_from_normalized(axis);
                let turned = turned(points.iter().map(|&p| radial(p)), |a, b| {
                    a.cross(b).dot(axis).atan2(a.dot(b))
                });
                let out = radial(first).try_normalize()?;
                EdgeCurve::Arc(CircleArc {
                    center,
                    axis,
                    radius,
                    start: center + out * radius,
                    sweep: if whole { TAU.copysign(turned) } else { turned },
                })
            }
            Self::Ellipse {
                center,
                axis,
                major_direction,
                major,
                minor,
            } => {
                let minor_direction = axis.cross(major_direction);
                let angle = |p: DVec3| {
                    let v = p - center;
                    (v.dot(minor_direction) / minor).atan2(v.dot(major_direction) / major)
                };
                let turned = turned(points.iter().map(|&p| angle(p)), |a, b| wrap(b - a));
                EdgeCurve::Ellipse(EllipseArc {
                    center,
                    axis,
                    major_direction,
                    major,
                    minor,
                    start: angle(first),
                    sweep: if whole { TAU.copysign(turned) } else { turned },
                })
            }
            Self::Other(curve) => EdgeCurve::Other {
                curve,
                start: first,
                end: last,
            },
        })
    }
}

/// The sum of `step` over each pair of neighbours in `items`.
fn turned<T: Copy>(items: impl Iterator<Item = T>, step: impl Fn(T, T) -> f64) -> f64 {
    let mut sum = 0.0;
    let mut last: Option<T> = None;
    for item in items {
        if let Some(previous) = last {
            sum += step(previous, item);
        }
        last = Some(item);
    }
    sum
}

/// `a` turned into `(-π, π]`.
fn wrap(a: f64) -> f64 {
    let a = a.rem_euclid(TAU);
    if a > PI { a - TAU } else { a }
}

/// One piece of an edge's exact shape, running the way the edge's points do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EdgeCurve {
    /// A straight line, from `start` to `end`.
    Line {
        /// Where it starts.
        start: DVec3,
        /// Where it ends.
        end: DVec3,
    },
    /// A circle or an arc of one.
    Arc(CircleArc),
    /// An ellipse or an arc of one.
    Ellipse(EllipseArc),
    /// A curve with no exact form here, from `start` to `end`: two of the
    /// edge's own points.
    Other {
        /// What it is.
        curve: OtherCurve,
        /// Where it starts.
        start: DVec3,
        /// Where it ends.
        end: DVec3,
    },
}

impl EdgeCurve {
    /// Where it starts.
    pub fn start(&self) -> DVec3 {
        match self {
            Self::Line { start, .. } | Self::Other { start, .. } => *start,
            Self::Arc(arc) => arc.start,
            Self::Ellipse(e) => e.point_at(e.start),
        }
    }

    /// Where it ends.
    pub fn end(&self) -> DVec3 {
        match self {
            Self::Line { end, .. } | Self::Other { end, .. } => *end,
            Self::Arc(arc) => arc.end(),
            Self::Ellipse(e) => e.point_at(e.start + e.sweep),
        }
    }
}

/// A circle, or an arc of one, on an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircleArc {
    /// The centre.
    pub center: DVec3,
    /// A unit normal to its plane, pointing up, or if the circle stands on edge,
    /// towards +Y, or failing that +X, as [`Circle::normal`](super::Circle::normal).
    pub axis: DVec3,
    /// The radius.
    pub radius: f64,
    /// Where it starts, on the circle.
    pub start: DVec3,
    /// How far it turns from `start`, in radians: counter-clockwise about
    /// `axis` when positive. A full circle is exactly `2π` either way.
    pub sweep: f64,
}

impl CircleArc {
    /// Whether it goes all the way round.
    pub fn full(&self) -> bool {
        self.sweep.abs() >= TAU
    }

    /// Where it ends.
    pub fn end(&self) -> DVec3 {
        if self.full() {
            return self.start;
        }
        let out = self.start - self.center;
        let (sin, cos) = self.sweep.sin_cos();
        self.center + out * cos + self.axis.cross(out) * sin
    }
}

/// An ellipse, or an arc of one, on an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipseArc {
    /// The centre.
    pub center: DVec3,
    /// A unit normal to its plane, as a [`CircleArc`]'s.
    pub axis: DVec3,
    /// The unit direction of its major axis.
    pub major_direction: DVec3,
    /// Its major radius.
    pub major: f64,
    /// Its minor radius.
    pub minor: f64,
    /// Where it starts, as the angle `t` of the point
    /// `center + major·cos t·major_direction + minor·sin t·(axis × major_direction)`.
    pub start: f64,
    /// How far `t` turns from `start`, in radians: counter-clockwise about
    /// `axis` when positive. A whole ellipse is exactly `2π` either way.
    pub sweep: f64,
}

impl EllipseArc {
    /// The point at angle `t`; see [`start`](Self::start).
    pub fn point_at(&self, t: f64) -> DVec3 {
        let (sin, cos) = t.sin_cos();
        self.center
            + self.major_direction * (self.major * cos)
            + self.axis.cross(self.major_direction) * (self.minor * sin)
    }
}

/// What a model's kernel says its faces and edges exactly are, in the
/// coordinates of the body it is given to: the importer's half of
/// [`Body::with_exact`](super::Body::with_exact).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExactShapes {
    /// The surface each face lies on, by face number; `None` for a face whose
    /// surface the kernel could not say.
    pub surfaces: Vec<Option<FaceSurface>>,
    /// The curves the edges run along, each once.
    pub curves: Vec<ExactCurve>,
    /// Every side of the mesh that lies along one of the file's edges, as its
    /// two mesh vertices, the lower first, and the curve it lies on, as an index
    /// into [`curves`](Self::curves). A side along no edge the kernel could
    /// name is left out, and so the chain it is part of has no exact shape.
    pub sides: Vec<([u32; 2], u32)>,
}

/// A placement that keeps shapes: a turn, a move, a mirror and one scale in
/// every direction.
#[derive(Debug, Clone, Copy)]
struct Similarity {
    affine: DAffine3,
    scale: f64,
}

impl Similarity {
    /// `affine`, if it keeps shapes, to within rounding.
    fn of(affine: DAffine3) -> Option<Self> {
        let m = affine.matrix3;
        let (x, y, z) = (m.x_axis, m.y_axis, m.z_axis);
        let s2 = x.length_squared();
        if !(s2.is_finite() && s2 > 0.0) {
            return None;
        }
        let near = |v: f64, want: f64| (v - want).abs() <= 1e-9 * s2;
        let keeps = near(y.length_squared(), s2)
            && near(z.length_squared(), s2)
            && near(x.dot(y), 0.0)
            && near(y.dot(z), 0.0)
            && near(z.dot(x), 0.0);
        keeps.then(|| Self {
            affine,
            scale: s2.sqrt(),
        })
    }

    fn point(&self, p: DVec3) -> DVec3 {
        self.affine.transform_point3(p)
    }

    /// A unit direction, or a normal: under a similarity the two move alike.
    fn direction(&self, d: DVec3) -> DVec3 {
        self.affine.transform_vector3(d).normalize_or_zero()
    }

    fn length(&self, l: f64) -> f64 {
        l * self.scale
    }
}

/// Put `exact`, stated in the body's file coordinates, on `topology`'s faces and
/// edges where `placement` puts the body: moved with it if it keeps shapes, and
/// left off if it does not, a scale that differs between directions turning
/// circles into ellipses. `mesh` is the placed mesh the topology is of.
pub(super) fn fill(
    topology: &mut Topology,
    mesh: &TriMesh,
    exact: Option<&ExactShapes>,
    placement: DAffine3,
) {
    let placed = exact.zip(Similarity::of(placement));
    for (f, face) in topology.faces.iter_mut().enumerate() {
        face.surface = placed.and_then(|(exact, by)| {
            exact
                .surfaces
                .get(f)
                .copied()
                .flatten()
                .map(|s| s.moved(&by))
        });
    }
    let curves: Vec<ExactCurve> = placed
        .map(|(exact, by)| exact.curves.iter().map(|c| c.moved(&by)).collect())
        .unwrap_or_default();
    for edge in &mut topology.edges {
        edge.curves = placed.and_then(|(exact, _)| pieces(edge, mesh, &exact.sides, &curves));
    }
}

/// Edge `edge`'s exact shape: the curve under each of its sides, `sides`
/// sorted, and the runs of sides on one curve made pieces. `None` if any side
/// is on no curve.
fn pieces(
    edge: &Edge,
    mesh: &TriMesh,
    sides: &[([u32; 2], u32)],
    curves: &[ExactCurve],
) -> Option<Vec<EdgeCurve>> {
    let n = edge.points.len();
    let count = if edge.closed && n > 2 {
        n
    } else {
        n.saturating_sub(1)
    };
    if count == 0 {
        return None;
    }
    let vertex = |i: usize| edge.points.get(i % n).copied();
    // The curve under each side, and runs of one curve: (curve, first side,
    // sides).
    let mut runs: Vec<(u32, usize, usize)> = Vec::new();
    for i in 0..count {
        let (a, b) = (vertex(i)?, vertex(i + 1)?);
        let key = [a.min(b), a.max(b)];
        let at = sides.binary_search_by_key(&key, |s| s.0).ok()?;
        let curve = sides.get(at)?.1;
        match runs.last_mut() {
            Some(run) if run.0 == curve => run.2 += 1,
            _ => runs.push((curve, i, 1)),
        }
    }
    // A closed edge that starts partway along a piece: its last run and its
    // first are that piece.
    if edge.closed
        && runs.len() > 1
        && runs.first().map(|r| r.0) == runs.last().map(|r| r.0)
        && let Some(last) = runs.pop()
        && let Some(first) = runs.first_mut()
    {
        *first = (first.0, last.1, last.2 + first.2);
    }
    let whole = edge.closed && runs.len() == 1;
    runs.iter()
        .map(|&(curve, first, sides)| {
            let points = (first..=first + sides)
                .map(|i| mesh.vertices().get(vertex(i)? as usize).copied())
                .collect::<Option<Vec<DVec3>>>()?;
            curves.get(curve as usize)?.piece(&points, whole)
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use glam::{DMat3, DQuat, dvec3};

    #[test]
    fn a_similarity_is_told_from_a_stretch() {
        let turn =
            DAffine3::from_rotation_translation(DQuat::from_rotation_z(0.7), dvec3(1.0, 2.0, 3.0));
        assert!(Similarity::of(turn).is_some());
        let mirror = DAffine3::from_mat3(DMat3::from_diagonal(dvec3(-2.0, 2.0, 2.0)));
        let s = Similarity::of(mirror).unwrap();
        assert_eq!(s.length(1.5), 3.0);
        let stretch = DAffine3::from_scale(dvec3(1.0, 1.0, 2.0));
        assert!(Similarity::of(stretch).is_none());
        assert!(Similarity::of(DAffine3::from_scale(DVec3::ZERO)).is_none());
    }

    #[test]
    fn an_arc_is_measured_from_its_points() {
        let circle = ExactCurve::Circle {
            center: dvec3(1.0, 1.0, 0.0),
            axis: DVec3::Z,
            radius: 2.0,
        };
        let on = |a: f64| dvec3(1.0 + 2.0 * a.cos(), 1.0 + 2.0 * a.sin(), 0.0);
        // A quarter, clockwise seen from above.
        let points: Vec<DVec3> = (0..=8).map(|i| on(-f64::from(i) * PI / 16.0)).collect();
        let Some(EdgeCurve::Arc(arc)) = circle.piece(&points, false) else {
            unreachable!("not an arc");
        };
        assert!((arc.sweep + PI / 2.0).abs() < 1e-12, "{}", arc.sweep);
        assert!(arc.start.distance(on(0.0)) < 1e-12);
        assert!(arc.end().distance(on(-PI / 2.0)) < 1e-12);
        assert!(!arc.full());
        // All the way round, closed on its first point.
        let mut round: Vec<DVec3> = (0..12).map(|i| on(f64::from(i) * TAU / 12.0)).collect();
        round.push(on(0.0));
        let Some(EdgeCurve::Arc(arc)) = circle.piece(&round, true) else {
            unreachable!("not a circle");
        };
        assert_eq!(arc.sweep, TAU);
        assert!(arc.full());
    }

    #[test]
    fn an_ellipse_arc_ends_where_its_points_do() {
        let ellipse = ExactCurve::Ellipse {
            center: DVec3::ZERO,
            axis: DVec3::Z,
            major_direction: DVec3::X,
            major: 3.0,
            minor: 1.0,
        };
        let on = |t: f64| dvec3(3.0 * t.cos(), t.sin(), 0.0);
        let points: Vec<DVec3> = (0..=10).map(|i| on(0.2 + f64::from(i) * 0.25)).collect();
        let Some(EdgeCurve::Ellipse(arc)) = ellipse.piece(&points, false) else {
            unreachable!("not an ellipse");
        };
        assert!((arc.start - 0.2).abs() < 1e-12);
        assert!((arc.sweep - 2.5).abs() < 1e-12);
        let piece = EdgeCurve::Ellipse(arc);
        assert!(piece.end().distance(on(2.7)) < 1e-12);
    }

    /// A closed edge that starts partway along an arc has the arc as one piece,
    /// from where it starts before the edge's first point to where it ends past
    /// it, and the other curve as the next.
    #[test]
    fn a_closed_edge_joins_the_piece_it_starts_inside() {
        let on = |i: u32| {
            let a = f64::from(i) * TAU / 8.0;
            dvec3(a.cos(), a.sin(), 0.0)
        };
        let mesh = TriMesh::new((0..8).map(on).collect(), vec![[0, 1, 2]]).unwrap();
        let edge = Edge {
            points: (0..8).collect(),
            closed: true,
            faces: vec![0, 1],
            ends: None,
            length: 0.0,
            kind: crate::topology::EdgeKind::Curve,
            curves: None,
        };
        let circle = ExactCurve::Circle {
            center: DVec3::ZERO,
            axis: DVec3::Z,
            radius: 1.0,
        };
        let other = ExactCurve::Other(OtherCurve::BSpline);
        // Sides 0-1 and 1-2 on the circle, 2-3 to 5-6 on the other curve, 6-7
        // and 7-0 on the circle again.
        let sides = vec![
            ([0, 1], 0),
            ([0, 7], 0),
            ([1, 2], 0),
            ([2, 3], 1),
            ([3, 4], 1),
            ([4, 5], 1),
            ([5, 6], 1),
            ([6, 7], 0),
        ];
        let got = pieces(&edge, &mesh, &sides, &[circle, other]).unwrap();
        let [EdgeCurve::Arc(arc), EdgeCurve::Other { start, end, .. }] = got.as_slice() else {
            unreachable!("{got:?}");
        };
        assert!(arc.start.distance(on(6)) < 1e-12, "{}", arc.start);
        assert!((arc.sweep - PI).abs() < 1e-12, "{}", arc.sweep);
        assert!(arc.end().distance(on(2)) < 1e-12);
        assert_eq!((*start, *end), (on(2), on(6)));
        // A side on no curve leaves the edge with no exact shape.
        let short: Vec<_> = sides.iter().copied().filter(|s| s.0 != [4, 5]).collect();
        assert_eq!(pieces(&edge, &mesh, &short, &[circle, other]), None);
    }

    #[test]
    fn a_cone_comes_to_its_apex() {
        let cone = FaceSurface::Cone {
            origin: dvec3(0.0, 0.0, 5.0),
            axis: DVec3::Z,
            radius: 5.0,
            half_angle: PI / 4.0,
            facing: Facing::Toward,
        };
        assert!(cone.apex().unwrap().distance(DVec3::ZERO) < 1e-12);
        assert!(cone.is_exact());
        assert!(!FaceSurface::Other(OtherSurface::BSpline).is_exact());
    }

    #[test]
    fn two_arcs_of_one_circle_are_one_curve() {
        let a = ExactCurve::Circle {
            center: dvec3(1.0, 2.0, 3.0),
            axis: DVec3::Z,
            radius: 4.0,
        };
        let b = ExactCurve::Circle {
            center: dvec3(1.0, 2.0, 3.0 + 1e-12),
            axis: -DVec3::Z,
            radius: 4.0,
        };
        assert!(a.same_as(&b, 1e-6));
        let c = ExactCurve::Circle {
            center: dvec3(1.0, 2.0, 3.0),
            axis: DVec3::Z,
            radius: 4.1,
        };
        assert!(!a.same_as(&c, 1e-6));
        let line = ExactCurve::Line {
            origin: DVec3::ZERO,
            direction: DVec3::X,
        };
        let along = ExactCurve::Line {
            origin: dvec3(5.0, 0.0, 0.0),
            direction: -DVec3::X,
        };
        assert!(line.same_as(&along, 1e-6));
        let other = ExactCurve::Other(OtherCurve::BSpline);
        assert!(!other.same_as(&other, 1e-6));
    }
}
