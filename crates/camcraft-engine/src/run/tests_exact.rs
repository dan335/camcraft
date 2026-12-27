//! The readers of a model's exact shapes: what each reads where the model
//! carries them, and that each falls back to the fit where it does not.
//!
//! The bodies are synthetic, their shapes known: a plate 40 across and 5 thick
//! with a hole 8 across through it, as a kernel would hand it over
//! ([`synthetic::exact_from_fit`]), and given other shapes where a test needs
//! the exact answer and the fit's told apart.

use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_geom::topology::{Body, EdgeKind, ExactCurve, FaceKind, FaceSurface, Facing};
use camcraft_job::stand::Stand;
use camcraft_strategy::curve::Piece;
use camcraft_toolpath::path::chain::Chain;
use camcraft_toolpath::path::drilling::holes;
use glam::{DVec3, dvec3};

use super::operation::{edge_curve, hole_bottom};
use crate::setup::Seat;
use crate::setup::frame::Frame;

/// The plate's half width, thickness and hole radius.
const HALF: f64 = 20.0;
const THICK: f64 = 5.0;
const RADIUS: f64 = 4.0;

/// The plate with its hole, its faces as a file names them: the wall of the
/// hole one face, or in `halves`, two either side of `y = 0`.
fn plate(halves: bool) -> Body {
    plate_in(if halves { 2 } else { 1 }, 32)
}

/// The plate with its hole drawn in `segments` round, its wall in `parts`
/// faces, each as wide a turn round the hole, the first from -X round below.
fn plate_in(parts: u32, segments: u32) -> Body {
    let mesh = synthetic::plate_with_hole(HALF, THICK, RADIUS, segments);
    let derived = Body::derived(mesh.clone());
    let t = derived.topology();
    let wall = t
        .faces()
        .iter()
        .position(|f| f.kind == FaceKind::Curved)
        .unwrap() as u32;
    let count = t.faces().len() as u32;
    let labels: Vec<u32> = t
        .triangle_faces()
        .iter()
        .enumerate()
        .map(|(i, &f)| {
            let [a, b, c] = mesh.triangle(i).unwrap();
            let m = a + b + c;
            let turned = (m.y.atan2(m.x) + std::f64::consts::PI) / std::f64::consts::TAU;
            let part = ((turned * f64::from(parts)).floor() as u32).min(parts.max(1) - 1);
            if f == wall && part > 0 {
                count + part - 1
            } else {
                f
            }
        })
        .collect();
    Body::with_faces(mesh, labels, count + parts.max(1) - 1).unwrap()
}

/// `body` with its planes, its hole's wall on `wall`, and its edges the lines
/// and circles they fit.
fn exact(body: Body, wall: FaceSurface) -> Body {
    synthetic::exact_from_fit(
        body,
        |_, f| match f.kind {
            FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                origin: normal * offset,
                normal,
            }),
            FaceKind::Curved => Some(wall),
        },
        |_| None,
    )
    .unwrap()
}

/// The hole's wall, a bore.
fn bore() -> FaceSurface {
    FaceSurface::Cylinder {
        origin: DVec3::ZERO,
        axis: DVec3::Z,
        radius: RADIUS,
        facing: Facing::Toward,
    }
}

/// The edges round the hole's top, in order.
fn top_rims(body: &Body) -> Vec<u32> {
    let t = body.topology();
    (0..t.edges().len() as u32)
        .filter(|&e| {
            matches!(t.edge(e).unwrap().kind,
                EdgeKind::Circle(c) if c.center.z > THICK / 2.0 && c.radius < HALF / 2.0)
        })
        .collect()
}

/// Each of `edges` of `body` as a picked chain, in the body's own frame.
fn chains(body: &Body, edges: &[u32]) -> Vec<Chain> {
    let t = body.topology();
    edges
        .iter()
        .map(|&e| Chain {
            model: "plate".into(),
            copy: 0,
            edge: e,
            points: t.edge_points(body.mesh(), e).collect(),
            closed: t.edge(e).unwrap().closed,
            ends: t.edge(e).unwrap().ends,
        })
        .collect()
}

/// The bottom of the hole under `edge`, and whether it opens there.
fn bottom_of(body: &Body, edge: u32) -> Option<(f64, bool)> {
    hole_bottom(edge, body, |p| p.z, 1e-3)
}

/// A hole written as two half cylinders is one hole, through the plate: each
/// half of its rim goes down its own half of the wall to the bottom.
#[test]
fn a_hole_in_two_half_cylinders_is_one_hole() {
    let body = exact(plate(true), bore());
    let rims = top_rims(&body);
    assert_eq!(rims.len(), 2, "the rim in halves");
    for &rim in &rims {
        assert!(!body.topology().edge(rim).unwrap().circle().unwrap().full);
        assert_eq!(bottom_of(&body, rim), Some((0.0, true)), "rim {rim}");
    }
    let circle = |c: &Chain| {
        let circle = body.topology().edge(c.edge)?.circle()?;
        Some((circle.center, circle.radius))
    };
    let bottom = |c: &Chain| bottom_of(&body, c.edge).unwrap_or((-99.0, false));
    let found = holes(&chains(&body, &rims), circle, bottom, 1e-3).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let hole = &found[0];
    assert!(hole.at.length() < 1e-9 && (hole.radius - RADIUS).abs() < 1e-9);
    assert_eq!((hole.top, hole.bottom), (THICK, 0.0));
    assert!(hole.through, "out through the plate's underside");
}

/// A wall the file says is a cone is not a hole's wall to go down, though its
/// rims are the same circle; a mesh with no kernel behind it goes down any
/// curved face, as it did.
#[test]
fn a_cone_is_not_walked_down_as_a_wall() {
    let cone = FaceSurface::Cone {
        origin: DVec3::ZERO,
        axis: DVec3::Z,
        radius: RADIUS,
        half_angle: 0.1,
        facing: Facing::Toward,
    };
    for halves in [false, true] {
        let body = exact(plate(halves), cone);
        for rim in top_rims(&body) {
            assert_eq!(bottom_of(&body, rim), None, "halves {halves}");
        }
        let fitted = plate(halves);
        for rim in top_rims(&fitted) {
            assert_eq!(
                bottom_of(&fitted, rim),
                Some((0.0, true)),
                "halves {halves}"
            );
        }
    }
    let stl = Body::derived(synthetic::plate_with_hole(HALF, THICK, RADIUS, 32));
    for rim in top_rims(&stl) {
        assert_eq!(bottom_of(&stl, rim), Some((0.0, true)));
    }
}

/// How far up the plate's hole is chamfered underneath, at 45°.
const CHAMFER: f64 = 1.0;

/// The plate with its hole chamfered underneath, [`CHAMFER`] up at 45°, as
/// facets `segments` round: the wall from the top down to the chamfer, the
/// chamfer widening from there out to the underside.
fn chamfered_under(segments: u32) -> TriMesh {
    let n = segments;
    let mut v = Vec::new();
    // Five rings: the chamfer's foot, the wall's foot, the wall's top, and
    // the outside at the bottom and the top.
    for (radius, z) in [
        (Some(RADIUS + CHAMFER), 0.0),
        (Some(RADIUS), CHAMFER),
        (Some(RADIUS), THICK),
        (None, 0.0),
        (None, THICK),
    ] {
        for i in 0..n {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            let (s, c) = a.sin_cos();
            let r = radius.unwrap_or(HALF / c.abs().max(s.abs()));
            v.push(dvec3(r * c, r * s, z));
        }
    }
    let at = |ring: u32, i: u32| ring * n + i % n;
    let mut t = Vec::new();
    for i in 0..n {
        let j = i + 1;
        let (f0, f1, w0, w1, h0, h1) = (at(0, i), at(0, j), at(1, i), at(1, j), at(2, i), at(2, j));
        let (ob0, ob1, ot0, ot1) = (at(3, i), at(3, j), at(4, i), at(4, j));
        t.extend([
            [h0, ot0, ot1],
            [h0, ot1, h1], // top, up
            [f0, ob1, ob0],
            [f0, f1, ob1], // bottom, down
            [w0, h1, w1],
            [w0, h0, h1], // wall, in towards the axis
            [f0, w1, f1],
            [f0, w0, w1], // chamfer, in and down
            [ob0, ob1, ot1],
            [ob0, ot1, ot0], // outside, out
        ]);
    }
    TriMesh::new(v, t).unwrap()
}

/// A hole chamfered where it comes out underneath opens there, as one
/// coming straight out does: the drill breaks out of its wall where the
/// chamfer starts, so a break-through goes past that. Its face there is a
/// cone widening downward, whether the file says so or only its facets do.
#[test]
fn a_hole_chamfered_underneath_opens() {
    let fitted = Body::derived(chamfered_under(32));
    // The kernel's: the wall a bore, the chamfer a cone widening downward.
    let t = fitted.topology();
    let low = |f: u32| {
        t.triangle_faces()
            .iter()
            .enumerate()
            .filter(|&(_, &g)| g == f)
            .all(|(i, _)| {
                let [a, b, c] = fitted.mesh().triangle(i).unwrap();
                a.z + b.z + c.z < 3.0 * CHAMFER + 1e-9
            })
    };
    let exact = synthetic::exact_from_fit(
        fitted.clone(),
        |f, face| match face.kind {
            FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                origin: normal * offset,
                normal,
            }),
            FaceKind::Curved if low(f) => Some(FaceSurface::Cone {
                origin: dvec3(0.0, 0.0, CHAMFER),
                axis: -DVec3::Z,
                radius: RADIUS,
                half_angle: std::f64::consts::FRAC_PI_4,
                facing: Facing::Toward,
            }),
            FaceKind::Curved => Some(bore()),
        },
        |_| None,
    )
    .unwrap();
    for body in [&fitted, &exact] {
        let rims = top_rims(body);
        assert!(!rims.is_empty());
        for rim in rims {
            let (bottom, opens) = bottom_of(body, rim).unwrap();
            assert!((bottom - CHAMFER).abs() < 1e-9, "{bottom}");
            assert!(opens, "rim {rim}");
        }
    }
}

/// A rim's circle is the exact one where the model carries its curves: here
/// given off the fit's by a hundredth, so the two are told apart.
#[test]
fn a_rim_is_its_exact_circle() {
    let body = plate(false);
    let rim = top_rims(&body)[0];
    let moved = dvec3(0.01, 0.0, THICK);
    let body = synthetic::exact_from_fit(
        body,
        |_, f| match f.kind {
            FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                origin: normal * offset,
                normal,
            }),
            FaceKind::Curved => Some(bore()),
        },
        |e| {
            (e == rim).then_some(ExactCurve::Circle {
                center: moved,
                axis: DVec3::Z,
                radius: RADIUS + 0.01,
            })
        },
    )
    .unwrap();
    let c = body.topology().edge(rim).unwrap().circle().unwrap();
    assert_eq!((c.center, c.radius), (moved, RADIUS + 0.01));
    assert!(c.full);
}

/// An eighth of a hole's rim drawn in three points, too few for a circle to be
/// fitted, is still an arc where the model says it is one: an eighth of a turn
/// about the hole's axis, as a 2D cut's level circles and every reader of a
/// round edge take it. The fit alone calls it a curve.
#[test]
fn an_arc_in_three_points_is_still_an_arc() {
    let fitted = plate_in(8, 16);
    let t = fitted.topology();
    let rims: Vec<u32> = (0..t.edges().len() as u32)
        .filter(|&e| {
            t.edge(e).unwrap().points.len() == 3
                && t.edge_points(fitted.mesh(), e)
                    .all(|p| (p.truncate().length() - RADIUS).abs() < 1e-9)
        })
        .collect();
    assert_eq!(rims.len(), 16, "eight eighths top and bottom");
    // The kernel's own circles under the eighths.
    let height = |e: u32| t.edge_points(fitted.mesh(), e).next().unwrap().z;
    let body = synthetic::exact_from_fit(
        fitted.clone(),
        |_, f| match f.kind {
            FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                origin: normal * offset,
                normal,
            }),
            FaceKind::Curved => Some(bore()),
        },
        |e| {
            rims.contains(&e).then(|| ExactCurve::Circle {
                center: dvec3(0.0, 0.0, height(e)),
                axis: DVec3::Z,
                radius: RADIUS,
            })
        },
    )
    .unwrap();
    for &e in &rims {
        let edge = fitted.topology().edge(e).unwrap();
        assert_eq!(edge.kind, EdgeKind::Curve, "too few points to fit");
        assert_eq!(edge.circle(), None);
        let c = body.topology().edge(e).unwrap().circle().unwrap();
        assert!(c.center.truncate().length() < 1e-9 && (c.radius - RADIUS).abs() < 1e-9);
        assert!(!c.full);
        assert_eq!(c.normal, DVec3::Z);
    }
}

/// `body` standing once, where it is, in a frame that leaves it as it is.
fn seat(body: &Body) -> Seat<'_> {
    Seat {
        place: 0,
        body,
        stand: Stand::default(),
        frame: Frame::default(),
    }
}

/// The plate with its hole's top rim exactly an ellipse 4 by 3.9, as the
/// file's kernel might give an edge a circle fits, and the rim's number.
fn ellipse_rim() -> (Body, u32) {
    let fitted = plate(false);
    let rim = top_rims(&fitted)[0];
    let body = synthetic::exact_from_fit(
        fitted,
        |_, f| match f.kind {
            FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                origin: normal * offset,
                normal,
            }),
            FaceKind::Curved => Some(bore()),
        },
        |e| {
            (e == rim).then_some(ExactCurve::Ellipse {
                center: dvec3(0.0, 0.0, THICK),
                axis: DVec3::Z,
                major_direction: DVec3::X,
                major: RADIUS,
                minor: 3.9,
            })
        },
    )
    .unwrap();
    (body, rim)
}

/// A picked edge exactly an arc of an ellipse is followed as the ellipse:
/// lines through points on it, none further than half the tolerance off it,
/// though a circle fits the mesh's points and the fit alone follows it as an
/// arc about the circle's centre.
#[test]
fn an_ellipse_edge_is_followed_as_an_ellipse() {
    let (body, rim) = ellipse_rim();
    let tol = 0.01;
    let on = ("plate", 0);
    let edge = edge_curve(on, &seat(&body), rim, tol).unwrap();
    assert!(
        edge.curve
            .pieces
            .iter()
            .all(|p| matches!(p, Piece::Line { .. })),
        "{:?}",
        edge.curve.pieces
    );
    // Every point on the ellipse, and every chord within half the tolerance of
    // it: a chord's middle is where it is furthest off.
    let off = |p: DVec3| {
        let (x, y) = (p.x / RADIUS, p.y / 3.9);
        ((x * x + y * y).sqrt() - 1.0).abs() * RADIUS
    };
    let mut at = edge.curve.start;
    for piece in &edge.curve.pieces {
        let to = piece.to();
        assert!(
            off(to) < 1e-9 || to.truncate().length() > RADIUS - 1e-9,
            "{to}"
        );
        assert!(off((at + to) / 2.0) <= tol / 2.0 + 1e-9, "{at} to {to}");
        at = to;
    }
    assert!(edge.curve.pieces.len() > 32, "more points than the mesh's");
    // The fit alone: one arc about the circle the mesh's points fit.
    let fitted = plate(false);
    let edge = edge_curve(on, &seat(&fitted), rim, tol).unwrap();
    assert!(matches!(edge.curve.pieces.as_slice(), [Piece::Arc { .. }]));
    // An STL of the part follows it as the fit does.
    let stl = Body::derived(synthetic::plate_with_hole(HALF, THICK, RADIUS, 32));
    let rim = top_rims(&stl)[0];
    let edge = edge_curve(on, &seat(&stl), rim, tol).unwrap();
    assert!(matches!(edge.curve.pieces.as_slice(), [Piece::Arc { .. }]));
}

/// A picked edge exactly a circle lying level is one arc, about the exact
/// centre, a whole turn exactly, the way its points run.
#[test]
fn a_circle_edge_is_one_exact_arc() {
    let body = exact(plate(false), bore());
    let rim = top_rims(&body)[0];
    let on = ("plate", 0);
    let edge = edge_curve(on, &seat(&body), rim, 0.01).unwrap();
    let [Piece::Arc { to, centre, sweep }] = edge.curve.pieces.as_slice() else {
        unreachable!("{:?}", edge.curve.pieces);
    };
    assert_eq!(to.to_array(), edge.curve.start.to_array());
    assert!(centre.length() < 1e-9);
    assert_eq!(sweep.abs(), std::f64::consts::TAU);
    // The way the fit's arc turns.
    let fitted = edge_curve(on, &seat(&plate(false)), rim, 0.01).unwrap();
    let [Piece::Arc { sweep: fit, .. }] = fitted.curve.pieces.as_slice() else {
        unreachable!();
    };
    assert_eq!(sweep.signum(), fit.signum());
}
