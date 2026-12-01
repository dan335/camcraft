//! What a pick is called, in words: a face, an edge or a point on a model, or a
//! point on the stock's box, as the panel and the view's card show them.

use camcraft_core::job::{Along, Snap};
use camcraft_geom::topology::{
    Body, EdgeCurve, EdgeKind, Face, FaceKind, FaceSurface, OtherCurve, OtherSurface,
};

use crate::ui::measure::Measure;

/// Where the stock's corner, edge middle or face centre is, in words: "top,
/// front-left corner", "the middle of the top's front edge", "the centre of the
/// top".
pub fn describe_box_point(x: Along, y: Along, z: Along) -> String {
    let side = |a: Along, lo: &'static str, hi: &'static str| match a {
        Along::Min => Some(lo),
        Along::Max => Some(hi),
        Along::Center => None,
    };
    let (sx, sy, sz) = (
        side(x, "left", "right"),
        side(y, "front", "back"),
        side(z, "bottom", "top"),
    );
    match (sz, sy, sx) {
        (Some(z), Some(y), Some(x)) => format!("{z}, {y}-{x} corner"),
        (Some(z), Some(y), None) => format!("middle of the {z}'s {y} edge"),
        (Some(z), None, Some(x)) => format!("middle of the {z}'s {x} edge"),
        (None, Some(y), Some(x)) => format!("middle of the {y}-{x} upright edge"),
        (Some(s), None, None) | (None, Some(s), None) | (None, None, Some(s)) => {
            format!("centre of the {s}")
        }
        (None, None, None) => "centre".to_string(),
    }
}

/// How a round edge is described, in the unit shown: "Ø6.35 circle" or "R3.00
/// arc". The exact circle where the model carries its curves, the fitted one
/// where it does not ([`Edge::circle`](camcraft_geom::topology::Edge::circle)).
pub fn describe_circle(body: &Body, edge: u32, m: Measure) -> Option<String> {
    let c = body.topology().edge(edge)?.circle()?;
    Some(if c.full {
        format!("Ø{} circle", m.number(c.radius * 2.0, 2))
    } else {
        format!("R{} arc", m.number(c.radius, 2))
    })
}

/// An angle in degrees, to a tenth where it is not whole.
fn degrees(radians: f64) -> String {
    let d = radians.to_degrees();
    if (d - d.round()).abs() < 0.05 {
        format!("{d:.0}°")
    } else {
        format!("{d:.1}°")
    }
}

/// What a face is, in the unit shown: what the file says it exactly is where
/// the model carries its surfaces ("cylinder Ø8.00", "90° cone", "sphere
/// Ø20.00", "torus R8.00", "spline"), and where it does not, "plane" or
/// "curved" from its triangles.
fn face_kind(face: &Face, m: Measure) -> String {
    let across = |r: f64| m.number(2.0 * r, 2);
    match face.surface {
        Some(FaceSurface::Plane { .. }) => "plane".to_string(),
        Some(FaceSurface::Cylinder { radius, .. }) => format!("cylinder Ø{}", across(radius)),
        Some(FaceSurface::Cone { half_angle, .. }) => format!("{} cone", degrees(2.0 * half_angle)),
        Some(FaceSurface::Sphere { radius, .. }) => format!("sphere Ø{}", across(radius)),
        Some(FaceSurface::Torus { minor, .. }) => format!("torus R{}", m.number(minor, 2)),
        Some(FaceSurface::Other(other)) => match other {
            OtherSurface::BSpline | OtherSurface::Bezier => "spline",
            OtherSurface::Revolution => "revolved",
            OtherSurface::Extrusion => "extruded",
            OtherSurface::Offset | OtherSurface::Unknown => "curved",
        }
        .to_string(),
        None => match face.kind {
            FaceKind::Plane { .. } => "plane",
            FaceKind::Curved => "curved",
        }
        .to_string(),
    }
}

/// "Face 12 · plane · 240.0 mm² · on 'part'", or "cylinder Ø8.00" and the like
/// for what the face exactly is.
pub fn describe_face(body: &Body, model: &str, face: u32, m: Measure) -> String {
    match body.topology().face(face) {
        Some(f) => format!(
            "Face {face} · {} · {} · on '{model}'",
            face_kind(f, m),
            m.area(f.area)
        ),
        None => format!("Face {face} on '{model}'"),
    }
}

/// "Edge 3 · Ø6.35 circle · on 'part'", or a line, an ellipse, a spline or a
/// curve with its length. What the file says the edge exactly is where the
/// model carries its curves, and what its points fit where it does not.
pub fn describe_edge(body: &Body, model: &str, edge: u32, m: Measure) -> String {
    let Some(e) = body.topology().edge(edge) else {
        return format!("Edge {edge} on '{model}'");
    };
    let long = |what: &str| format!("{what} {} long", m.length(e.length, 2));
    let what = match (e.curves.as_deref(), e.circle()) {
        (_, Some(_)) => describe_circle(body, edge, m).unwrap_or_default(),
        (Some([EdgeCurve::Line { .. }]), None) => long("line"),
        (Some([EdgeCurve::Ellipse(el)]), None) => {
            let whole = if el.sweep.abs() >= std::f64::consts::TAU {
                "ellipse"
            } else {
                "ellipse arc"
            };
            format!(
                "{whole} {} × {}",
                m.number(2.0 * el.major, 2),
                m.number(2.0 * el.minor, 2)
            )
        }
        (
            Some(
                [
                    EdgeCurve::Other {
                        curve: OtherCurve::BSpline | OtherCurve::Bezier,
                        ..
                    },
                ],
            ),
            None,
        ) => long("spline"),
        (Some(_), None) => long("curve"),
        (None, None) => match e.kind {
            EdgeKind::Line => long("line"),
            EdgeKind::Curve | EdgeKind::Circle(_) => long("curve"),
        },
    };
    let closed = if e.closed { ", closed" } else { "" };
    format!("Edge {edge} · {what}{closed} · on '{model}'")
}

/// "Centre of the Ø6.35 circle on 'part'", "Corner 4 on 'part'", "Middle of edge 7
/// on 'part'".
pub fn describe_point(body: &Body, model: &str, snap: Snap, index: u32, m: Measure) -> String {
    match snap {
        Snap::Vertex => format!("Corner {index} on '{model}'"),
        Snap::CircleCenter => match describe_circle(body, index, m) {
            Some(c) => format!("Centre of the {c} on '{model}'"),
            None => format!("Centre of edge {index} on '{model}'"),
        },
        Snap::EdgeMiddle => {
            let long = body
                .topology()
                .edge(index)
                .map(|e| format!(", {} long", m.length(e.length, 2)))
                .unwrap_or_default();
            format!("Middle of edge {index}{long} on '{model}'")
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_geom::synthetic;
    use camcraft_geom::topology::ExactCurve;

    /// A hole's rim, and the point at its centre, are sized in the unit shown,
    /// as its edge is.
    #[test]
    fn a_circle_is_sized_in_the_unit_shown() {
        let body = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
        let t = body.topology();
        let rim = (0..u32::try_from(t.edges().len()).unwrap())
            .find(|&e| matches!(t.edge(e).unwrap().kind, EdgeKind::Circle(c) if c.full))
            .unwrap();
        assert_eq!(
            describe_circle(&body, rim, Measure::Metric).unwrap(),
            "Ø8.00 circle"
        );
        assert_eq!(
            describe_circle(&body, rim, Measure::Imperial).unwrap(),
            "Ø0.3150 circle"
        );
        let centre = describe_point(&body, "p", Snap::CircleCenter, rim, Measure::Imperial);
        assert_eq!(centre, "Centre of the Ø0.3150 circle on 'p'");
        assert!(describe_edge(&body, "p", rim, Measure::Imperial).contains("Ø0.3150 circle"));
    }

    /// The plate with its hole as a kernel gives it: `wall` the surface of the
    /// hole's wall, every flat face its plane, every edge a line or a circle,
    /// but the top rim `rim`.
    fn exact_plate(wall: FaceSurface, rim: ExactCurve) -> (Body, u32) {
        use camcraft_geom::topology::ExactShapes;
        let derived = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
        let t = derived.topology();
        let count = u32::try_from(t.faces().len()).unwrap();
        let body =
            Body::with_faces(derived.mesh().clone(), t.triangle_faces().to_vec(), count).unwrap();
        let t = body.topology();
        let surfaces = t
            .faces()
            .iter()
            .map(|f| match f.kind {
                FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                    origin: normal * offset,
                    normal,
                }),
                FaceKind::Curved => Some(wall),
            })
            .collect();
        let (mut curves, mut sides, mut top) = (Vec::new(), Vec::new(), 0);
        for (i, e) in t.edges().iter().enumerate() {
            let i = u32::try_from(i).unwrap();
            let points: Vec<_> = t.edge_points(body.mesh(), i).collect();
            let (first, last) = (points[0], *points.last().unwrap());
            curves.push(match e.kind {
                EdgeKind::Circle(c) if c.center.z > 1.0 => {
                    top = i;
                    rim
                }
                EdgeKind::Circle(c) => ExactCurve::Circle {
                    center: c.center,
                    axis: c.normal,
                    radius: c.radius,
                },
                _ => ExactCurve::Line {
                    origin: first,
                    direction: (last - first).normalize(),
                },
            });
            let n = e.points.len();
            for k in 0..if e.closed { n } else { n - 1 } {
                let (a, b) = (e.points[k], e.points[(k + 1) % n]);
                sides.push(([a.min(b), a.max(b)], i));
            }
        }
        let exact = ExactShapes {
            surfaces,
            curves,
            sides,
        };
        (body.with_exact(exact).unwrap(), top)
    }

    /// A face is described as what it exactly is where the model carries its
    /// surfaces, and an edge as what it exactly runs along; a mesh without
    /// them is described from its triangles, as before.
    #[test]
    fn faces_and_edges_are_named_by_what_they_exactly_are() {
        use camcraft_geom::topology::Facing;
        use glam::DVec3;
        let circle = ExactCurve::Circle {
            center: DVec3::new(0.0, 0.0, 5.0),
            axis: DVec3::Z,
            radius: 4.0,
        };
        let cylinder = FaceSurface::Cylinder {
            origin: DVec3::ZERO,
            axis: DVec3::Z,
            radius: 4.0,
            facing: Facing::Toward,
        };
        let (body, rim) = exact_plate(cylinder, circle);
        let wall = body
            .topology()
            .faces()
            .iter()
            .position(|f| f.kind == FaceKind::Curved)
            .map(|f| u32::try_from(f).unwrap())
            .unwrap();
        let face = |b: &Body| describe_face(b, "p", wall, Measure::Metric);
        assert!(
            face(&body).contains("· cylinder Ø8.00 ·"),
            "{}",
            face(&body)
        );
        assert!(describe_edge(&body, "p", rim, Measure::Metric).contains("Ø8.00 circle"));
        let cone = FaceSurface::Cone {
            origin: DVec3::ZERO,
            axis: DVec3::Z,
            radius: 4.0,
            half_angle: std::f64::consts::FRAC_PI_4,
            facing: Facing::Toward,
        };
        let (coned, _) = exact_plate(cone, circle);
        assert!(face(&coned).contains("· 90° cone ·"), "{}", face(&coned));
        // A rim exactly an ellipse is one, though a circle fits its points.
        let ellipse = ExactCurve::Ellipse {
            center: DVec3::new(0.0, 0.0, 5.0),
            axis: DVec3::Z,
            major_direction: DVec3::X,
            major: 4.0,
            minor: 3.9,
        };
        let (oval, rim) = exact_plate(cylinder, ellipse);
        assert_eq!(
            describe_edge(&oval, "p", rim, Measure::Metric),
            format!("Edge {rim} · ellipse 8.00 × 7.80, closed · on 'p'")
        );
        assert_eq!(describe_circle(&oval, rim, Measure::Metric), None);
        let spline = ExactCurve::Other(OtherCurve::BSpline);
        let (splined, rim) = exact_plate(cylinder, spline);
        assert!(describe_edge(&splined, "p", rim, Measure::Metric).contains("· spline "));
        // From the triangles alone, as before.
        let derived = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
        assert!(face(&derived).contains("· curved ·"), "{}", face(&derived));
    }
}
