//! Each made solid's size, faces and volume against its closed form, and
//! what it measures.

use super::*;
use crate::measure::measure;
use crate::topology::FaceSurface;

const TOL: f64 = 0.01;

/// The volume a closed mesh wound outward holds.
fn volume(body: &Body) -> f64 {
    let m = body.mesh();
    (0..m.len())
        .filter_map(|t| m.triangle(t))
        .map(|[a, b, c]| a.dot(b.cross(c)) / 6.0)
        .sum()
}

/// The area of a regular polygon of `n` corners `r` from its middle.
fn polygon(r: f64, n: u32) -> f64 {
    0.5 * f64::from(n) * r * r * (TAU / f64::from(n)).sin()
}

/// How many points a ring of the body has: those at its greatest Z on the
/// circle of radius `r`.
fn points_on(body: &Body, r: f64, z: f64) -> u32 {
    let n = body
        .mesh()
        .vertices()
        .iter()
        .filter(|p| (p.z - z).abs() < 1e-12 && (p.truncate().length() - r).abs() < 1e-9)
        .count();
    u32::try_from(n).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Every face of `body` on an exact surface, and every edge on an exact
/// curve.
fn all_exact(body: &Body) -> bool {
    let t = body.topology();
    body.exact().is_some()
        && t.faces()
            .iter()
            .all(|f| f.surface.is_some_and(|s| s.is_exact()))
        && t.edges().iter().all(|e| e.curves.is_some())
}

fn bounds(body: &Body) -> (DVec3, DVec3) {
    let b = body.mesh().bounds().unwrap();
    (b.min, b.max)
}

/// A cylinder 40 across and 20 high: its bounds exactly, three faces, its
/// volume a prism's on its ring, within the tolerance of the true one.
#[test]
fn a_cylinder() {
    let body = cylinder(40.0, 20.0, TOL).unwrap();
    assert_eq!(
        bounds(&body),
        (dvec3(-20.0, -20.0, 0.0), dvec3(20.0, 20.0, 20.0))
    );
    assert_eq!(body.topology().faces().len(), 3);
    assert_eq!(body.topology().edges().len(), 2);
    assert!(all_exact(&body));
    let n = points_on(&body, 20.0, 20.0);
    assert_eq!(n % 4, 0);
    assert!(20.0 * (1.0 - (PI / f64::from(n)).cos()) <= TOL);
    assert!(close(volume(&body), polygon(20.0, n) * 20.0));
    let truth = PI * 400.0 * 20.0;
    assert!(volume(&body) <= truth && volume(&body) > truth * (1.0 - 2.0 * TOL / 20.0));
}

/// A tube 40 outside and 30 inside: four faces, its bore facing in, its
/// volume the ring between two prisms.
#[test]
fn a_tube() {
    let body = tube(40.0, 30.0, 20.0, TOL).unwrap();
    assert_eq!(
        bounds(&body),
        (dvec3(-20.0, -20.0, 0.0), dvec3(20.0, 20.0, 20.0))
    );
    assert_eq!(body.topology().faces().len(), 4);
    assert!(all_exact(&body));
    let bore = body
        .topology()
        .faces()
        .iter()
        .filter_map(|f| f.surface)
        .find(|s| {
            matches!(
                s,
                FaceSurface::Cylinder {
                    facing: Facing::Toward,
                    ..
                }
            )
        });
    assert!(matches!(bore, Some(FaceSurface::Cylinder { radius, .. }) if radius == 15.0));
    let n = points_on(&body, 20.0, 20.0);
    assert!(close(
        volume(&body),
        (polygon(20.0, n) - polygon(15.0, n)) * 20.0
    ));
}

/// A cone 40 across at its foot, 10 at its top and 30 high, and one coming
/// to a point: a frustum of two similar polygons; a cone wider at its top is
/// not made.
#[test]
fn a_cone() {
    let body = cone(40.0, 10.0, 30.0, TOL).unwrap();
    assert_eq!(
        bounds(&body),
        (dvec3(-20.0, -20.0, 0.0), dvec3(20.0, 20.0, 30.0))
    );
    assert_eq!(body.topology().faces().len(), 3);
    assert!(all_exact(&body));
    let n = points_on(&body, 20.0, 0.0);
    let (a, b) = (polygon(20.0, n), polygon(5.0, n));
    assert!(close(volume(&body), 30.0 / 3.0 * (a + b + (a * b).sqrt())));
    let slope = body
        .topology()
        .faces()
        .iter()
        .find_map(|f| match f.surface {
            Some(FaceSurface::Cone { half_angle, .. }) => Some(half_angle),
            _ => None,
        })
        .unwrap();
    assert!(close(slope, (15.0f64 / 30.0).atan()));

    let point = cone(40.0, 0.0, 30.0, TOL).unwrap();
    assert_eq!(point.topology().faces().len(), 2);
    assert!(all_exact(&point));
    assert_eq!(bounds(&point).1, dvec3(20.0, 20.0, 30.0));
    let n = points_on(&point, 20.0, 0.0);
    assert!(close(volume(&point), polygon(20.0, n) * 10.0));
    assert!(cone(10.0, 40.0, 30.0, TOL).is_none());
}

/// A ball 50 across on Z0: one face, no edge, its bounds exactly; its
/// volume within the tolerance of the true one.
#[test]
fn a_sphere() {
    let body = sphere(50.0, TOL).unwrap();
    assert_eq!(
        bounds(&body),
        (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 50.0))
    );
    assert_eq!(body.topology().faces().len(), 1);
    assert!(body.topology().edges().is_empty());
    assert!(all_exact(&body));
    let truth = 4.0 / 3.0 * PI * 25.0f64.powi(3);
    let skin = 4.0 * PI * 25.0 * 25.0 * 2.0 * TOL;
    let v = volume(&body);
    assert!(v <= truth && v > truth - skin, "{v} {truth}");
}

/// Half a ball 50 across on a flat base: two faces, the circle between.
#[test]
fn a_dome() {
    let body = dome(50.0, TOL).unwrap();
    assert_eq!(
        bounds(&body),
        (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 25.0))
    );
    assert_eq!(body.topology().faces().len(), 2);
    assert_eq!(body.topology().edges().len(), 1);
    assert!(all_exact(&body));
    let truth = 2.0 / 3.0 * PI * 25.0f64.powi(3);
    let skin = 3.0 * PI * 25.0 * 25.0 * 2.0 * TOL;
    let v = volume(&body);
    assert!(v <= truth && v > truth - skin, "{v} {truth}");
}

/// A wedge 60 long, 30 wide and 20 high: five flat faces, nine straight
/// edges, half a box's volume, exactly.
#[test]
fn a_wedge() {
    let body = wedge(60.0, 30.0, 20.0).unwrap();
    assert_eq!(bounds(&body), (DVec3::ZERO, dvec3(60.0, 30.0, 20.0)));
    assert_eq!(body.topology().faces().len(), 5);
    assert_eq!(body.topology().edges().len(), 9);
    assert!(all_exact(&body));
    assert!(close(volume(&body), 60.0 * 30.0 * 20.0 / 2.0));
}

/// What each measures, seen from above: the tube's bore is a hole through it
/// as wide as its inside; the others have no corner a tool must fit, no
/// hole and no pocket; every figure read from exact faces.
#[test]
fn what_each_measures() {
    let m = measure(&tube(40.0, 30.0, 20.0, TOL).unwrap(), DVec3::Z, 0.25).unwrap();
    assert!(m.exact);
    let h = m.holes.smallest.unwrap();
    assert!(h.diameter == 30.0 && h.through && h.exact, "{h:?}");
    assert_eq!((m.holes.count, m.pockets), (1, 0));
    assert!(m.walls.smallest.is_none() && m.feet.smallest.is_none());
    for body in [
        cylinder(40.0, 20.0, TOL),
        cone(40.0, 10.0, 30.0, TOL),
        cone(40.0, 0.0, 30.0, TOL),
        sphere(50.0, TOL),
        dome(50.0, TOL),
        wedge(60.0, 30.0, 20.0),
    ] {
        let m = measure(&body.unwrap(), DVec3::Z, 0.25).unwrap();
        assert!(m.exact);
        assert!(
            m.walls.smallest.is_none() && m.feet.smallest.is_none() && m.hollows.smallest.is_none(),
            "{:?}",
            m.places
        );
        assert_eq!(
            (m.walls.sharp, m.feet.sharp, m.holes.count, m.pockets),
            (0, 0, 0, 0)
        );
    }
}
