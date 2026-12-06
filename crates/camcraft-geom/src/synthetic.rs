//! Primitives whose shape is known exactly: planes, a step, a sphere, a box, a
//! plate with a hole and a prism round a circle.
//!
//! Most exist so tests can assert against *real answers*, worked out in closed
//! form, rather than against committed values that merely lock in whatever the
//! code did first; the drop-cutter, the simulator and the benchmarks all need
//! them. Two are used beyond the tests: [`cuboid`] is the mesh of a model the
//! job describes as a box, and [`cuboid`] and [`prism_round_circle`] are the
//! meshes of a setup's box and cylinder fixtures.
//!
//! # Tessellation is not the shape
//!
//! A tessellated sphere is not a sphere: every chord lies inside the true surface,
//! so a drop-cutter run against the mesh sits slightly *below* the closed-form
//! answer for the ideal solid. Tests must therefore compare within that bound, not
//! for equality. [`uv_sphere_max_sag`] returns it, so the tolerance is derived
//! rather than guessed. [`prism_round_circle`] errs the other way on purpose: its
//! sides touch the circle and its corners stand outside it, never inside.
//!
//! [`plane`] and [`step`] have no such error — they are exactly planar, which is
//! what makes `step` the sharp-edge test shape that a dilation-based
//! implementation cannot pass.

use crate::mesh::TriMesh;
use glam::{DVec2, DVec3, dvec3};

/// A flat plane at height `z`, spanning `[-half, half]` in X and Y.
///
/// Closed form: for any tool, `Zcl = z` everywhere the tool is fully over the plane.
pub fn plane(z: f64, half: f64) -> TriMesh {
    let v = vec![
        dvec3(-half, -half, z),
        dvec3(half, -half, z),
        dvec3(half, half, z),
        dvec3(-half, half, z),
    ];
    // Wound counter-clockwise seen from +Z, so the normal points up.
    TriMesh::new(v, vec![[0, 1, 2], [0, 2, 3]]).unwrap_or_default()
}

/// An inclined plane `z = z0 + a*x + b*y`, spanning `[-half, half]` in X and Y.
///
/// This is the shape that exercises a *sloped* facet, which neither [`plane`] nor
/// [`step`] can: both of those are horizontal, so a cutter's contact degenerates to
/// the point directly beneath it and any rim handling goes untested.
///
/// Closed forms, valid wherever the tool footprint stays inside the patch:
///
/// ```text
/// flat, radius R:  Zcl = z0 + a*x + b*y + R * sqrt(a^2 + b^2)
/// ball, radius r:  Zcl = z0 + a*x + b*y + r * (sqrt(a^2 + b^2 + 1) - 1)
/// ```
///
/// A flat mill rests on the *uphill rim* of its disc, not its centre — that
/// `R * sqrt(a^2 + b^2)` term is the whole point. Both terms vanish on the level,
/// agreeing with [`plane`].
pub fn inclined_plane(a: f64, b: f64, z0: f64, half: f64) -> TriMesh {
    let z = |x: f64, y: f64| z0 + a * x + b * y;
    let v = vec![
        dvec3(-half, -half, z(-half, -half)),
        dvec3(half, -half, z(half, -half)),
        dvec3(half, half, z(half, half)),
        dvec3(-half, half, z(-half, half)),
    ];
    TriMesh::new(v, vec![[0, 1, 2], [0, 2, 3]]).unwrap_or_default()
}

/// A sharp step: height `h` over `x <= 0`, height `0` over `x >= 0`, joined by a
/// vertical wall, spanning `[-half, half]` in both axes.
///
/// Closed form for a flat end mill of radius `R`, whose disc touches the upper
/// level exactly while `x < R`:
///
/// ```text
/// Zcl(x, y) = h   for x < R
///             0   for x >= R
/// ```
///
/// Exactly planar, so there is no tessellation error to allow for. This is the
/// shape that catches edge rounding.
pub fn step(h: f64, half: f64) -> TriMesh {
    let v = vec![
        // upper plateau, x in [-half, 0]
        dvec3(-half, -half, h),
        dvec3(0.0, -half, h),
        dvec3(0.0, half, h),
        dvec3(-half, half, h),
        // lower shelf, x in [0, half]
        dvec3(0.0, -half, 0.0),
        dvec3(half, -half, 0.0),
        dvec3(half, half, 0.0),
        dvec3(0.0, half, 0.0),
    ];
    let t = vec![
        [0, 1, 2],
        [0, 2, 3], // plateau
        [4, 5, 6],
        [4, 6, 7], // shelf
        [1, 4, 7],
        [1, 7, 2], // vertical wall at x = 0
    ];
    TriMesh::new(v, t).unwrap_or_default()
}

/// A UV sphere of radius `r` centred at the origin, with `lat` stacks and `lon`
/// sectors.
///
/// Closed form for a ball cutter of radius `br` against the ideal sphere, remembering
/// that the controlled point is the **tool tip** and not the ball centre: the centre
/// traces a sphere of radius `r + br`, so
///
/// ```text
/// Zcl(x, y) = sqrt((r + br)^2 - x^2 - y^2) - br
/// ```
///
/// Getting that `- br` wrong would bake an error of one ball radius into everything
/// downstream, which is precisely why this shape exists.
///
/// `lat` and `lon` are clamped to `[2, 4096]` and `[3, 4096]` respectively, which
/// keeps every index well inside `u32` and makes overflow impossible rather than
/// merely unlikely.
pub fn uv_sphere(r: f64, lat: u32, lon: u32) -> TriMesh {
    let (lat, lon) = clamp_subdivision(lat, lon);
    let row = lon + 1;
    let mut v: Vec<DVec3> = Vec::with_capacity((row as usize) * (lat as usize + 1));
    for i in 0..=lat {
        let theta = std::f64::consts::PI * f64::from(i) / f64::from(lat);
        let (st, ct) = theta.sin_cos();
        for j in 0..=lon {
            let phi = std::f64::consts::TAU * f64::from(j) / f64::from(lon);
            let (sp, cp) = phi.sin_cos();
            v.push(dvec3(r * st * cp, r * st * sp, r * ct));
        }
    }
    let mut t = Vec::with_capacity(lat as usize * lon as usize * 2);
    for i in 0..lat {
        for j in 0..lon {
            let a = i * row + j;
            let c = (i + 1) * row + j;
            t.push([a, c, a + 1]);
            t.push([a + 1, c, c + 1]);
        }
    }
    TriMesh::new(v, t).unwrap_or_default()
}

/// A closed box from `min` to `max`, two triangles a side, wound outward.
///
/// The simplest solid with known faces, edges and corners: 6, 12 and 8.
pub fn cuboid(min: DVec3, max: DVec3) -> TriMesh {
    let corner = |i: u32| {
        dvec3(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    let v = (0..8).map(corner).collect();
    // Each side as a quad wound counter-clockwise seen from outside.
    let quads = [
        [0, 2, 3, 1], // bottom, -Z
        [4, 5, 7, 6], // top, +Z
        [0, 1, 5, 4], // front, -Y
        [2, 6, 7, 3], // back, +Y
        [0, 4, 6, 2], // left, -X
        [1, 3, 7, 5], // right, +X
    ];
    let t = quads
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .collect();
    TriMesh::new(v, t).unwrap_or_default()
}

/// A prism standing from `bottom` to `top`, drawn round the circle of `radius`
/// about `centre` seen from above: a regular polygon whose every side touches
/// the circle at its middle, so no point of it is inside the circle, with
/// sides enough that no corner stands more than `tolerance` outside it
/// ([`prism_sides`]). Closed, wound outward, with a point at the middle of
/// each end.
pub fn prism_round_circle(
    centre: DVec2,
    radius: f64,
    bottom: f64,
    top: f64,
    tolerance: f64,
) -> TriMesh {
    let n = prism_sides(radius, tolerance);
    let half = std::f64::consts::PI / f64::from(n);
    let corner = radius / half.cos();
    let mut v = Vec::with_capacity(2 * n as usize + 2);
    for z in [bottom, top] {
        for i in 0..n {
            let (s, c) = (2.0 * half * f64::from(i)).sin_cos();
            v.push(dvec3(centre.x + corner * c, centre.y + corner * s, z));
        }
    }
    v.push(dvec3(centre.x, centre.y, bottom));
    v.push(dvec3(centre.x, centre.y, top));
    let (low, high) = (2 * n, 2 * n + 1);
    let mut t = Vec::with_capacity(4 * n as usize);
    for i in 0..n {
        let j = (i + 1) % n;
        let (b0, b1, t0, t1) = (i, j, n + i, n + j);
        t.extend([
            [low, b1, b0],  // bottom, down
            [high, t0, t1], // top, up
            [b0, b1, t1],
            [b0, t1, t0], // side, out
        ]);
    }
    TriMesh::new(v, t).unwrap_or_default()
}

/// How many sides [`prism_round_circle`] draws round a circle of `radius`.
///
/// A regular polygon of `n` sides drawn round a circle of radius `r` has its
/// corners `r / cos(π / n)` from the middle, so this is the fewest sides from
/// 8 up for which `r / cos(π / n) - r` is no more than `tolerance`; at most
/// [`MAX_SUBDIVISION`], which only a circle some hundred thousand times its
/// tolerance across needs, and whose corners then stand further out.
pub fn prism_sides(radius: f64, tolerance: f64) -> u32 {
    let outside = |n: u32| radius / (std::f64::consts::PI / f64::from(n)).cos() - radius;
    (8..MAX_SUBDIVISION)
        .find(|&n| outside(n) <= tolerance)
        .unwrap_or(MAX_SUBDIVISION)
}

/// A square plate `[-half, half]` in X and Y and `[0, h]` in Z, with a round
/// through hole of radius `r` at its centre, made of `segments` facets.
///
/// `segments` is rounded up to a multiple of eight, at least eight, so the rays
/// that join the hole to the outside land on the plate's corners and every side
/// stays flat. Closed and wound outward. Its faces are known: top, bottom, four
/// sides and the hole's wall; the hole's rims are circles about the Z axis.
pub fn plate_with_hole(half: f64, h: f64, r: f64, segments: u32) -> TriMesh {
    let n = segments.clamp(8, MAX_SUBDIVISION).div_ceil(8) * 8;
    let mut v = Vec::with_capacity(4 * n as usize);
    // Four rings: hole bottom, hole top, outside bottom, outside top.
    for ring in 0..4 {
        let z = if ring % 2 == 0 { 0.0 } else { h };
        for i in 0..n {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            let (s, c) = a.sin_cos();
            let p = if ring < 2 {
                dvec3(r * c, r * s, z)
            } else {
                // Out along the same ray to the square's edge.
                let k = half / c.abs().max(s.abs());
                dvec3(k * c, k * s, z)
            };
            v.push(p);
        }
    }
    let at = |ring: u32, i: u32| ring * n + i % n;
    let mut t = Vec::with_capacity(8 * n as usize);
    for i in 0..n {
        let j = i + 1;
        let (hb0, hb1, ht0, ht1) = (at(0, i), at(0, j), at(1, i), at(1, j));
        let (ob0, ob1, ot0, ot1) = (at(2, i), at(2, j), at(3, i), at(3, j));
        t.extend([
            [ht0, ot0, ot1],
            [ht0, ot1, ht1], // top, up
            [hb0, ob1, ob0],
            [hb0, hb1, ob1], // bottom, down
            [hb0, ht1, hb1],
            [hb0, ht0, ht1], // hole wall, in towards the axis
            [ob0, ob1, ot1],
            [ob0, ot1, ot0], // outside, out
        ]);
    }
    TriMesh::new(v, t).unwrap_or_default()
}

/// Upper bound on [`uv_sphere`] subdivision, chosen so the largest possible vertex
/// index stays far below `u32::MAX`.
pub(crate) const MAX_SUBDIVISION: u32 = 4096;

fn clamp_subdivision(lat: u32, lon: u32) -> (u32, u32) {
    (lat.clamp(2, MAX_SUBDIVISION), lon.clamp(3, MAX_SUBDIVISION))
}

/// The largest distance by which a [`uv_sphere`] chord falls inside the true sphere.
///
/// A chord subtending central angle `d` on radius `r` sags by `r * (1 - cos(d / 2))`,
/// so the bound is set by the *longest* edge in the mesh. That is not simply the
/// larger of the two grid steps: the quads are split diagonally, and a diagonal spans
/// a latitude step and a longitude step at once, subtending more than either alone.
///
/// Rather than approximate, this walks the stacks and takes the exact maximum over
/// meridian, parallel and diagonal edges, using the spherical law of cosines
///
/// ```text
/// cos d = cos t0 cos t1 + sin t0 sin t1 cos dphi
/// ```
///
/// Tests size their tolerance from this instead of guessing, so a genuinely wrong
/// answer still fails.
pub fn uv_sphere_max_sag(r: f64, lat: u32, lon: u32) -> f64 {
    let (lat, lon) = clamp_subdivision(lat, lon);
    let dphi = std::f64::consts::TAU / f64::from(lon);
    let stack = |i: u32| std::f64::consts::PI * f64::from(i) / f64::from(lat);

    let separation = |t0: f64, t1: f64| -> f64 {
        let c = t0.cos() * t1.cos() + t0.sin() * t1.sin() * dphi.cos();
        c.clamp(-1.0, 1.0).acos()
    };

    let mut max_angle: f64 = 0.0;
    for i in 0..lat {
        let (t0, t1) = (stack(i), stack(i + 1));
        // Meridian edge: pure latitude step.
        max_angle = max_angle.max(t1 - t0);
        // Parallel edges at both stack boundaries.
        max_angle = max_angle.max(separation(t0, t0));
        max_angle = max_angle.max(separation(t1, t1));
        // The diagonal that splits the quad — usually the longest of the three.
        max_angle = max_angle.max(separation(t0, t1));
    }
    r * (1.0 - (max_angle / 2.0).cos())
}

/// `body` as a CAD kernel would hand it over: each face on the surface
/// `surface` gives it (`None` where the kernel could not say), and each edge
/// exactly the line or circle its points fit, or a spline where they fit
/// neither, or the curve `curve` gives it by number instead. For readers of the
/// exact shapes to be tried on a mesh whose shapes are known, and told apart
/// from the fit by giving them otherwise. `None` if the shapes do not fit the
/// body, which a test should not ask for.
pub fn exact_from_fit(
    body: crate::topology::Body,
    surface: impl Fn(u32, &crate::topology::Face) -> Option<crate::topology::FaceSurface>,
    curve: impl Fn(u32) -> Option<crate::topology::ExactCurve>,
) -> Option<crate::topology::Body> {
    use crate::topology::{EdgeKind, ExactCurve, ExactShapes, OtherCurve};
    let t = body.topology();
    let surfaces = t
        .faces()
        .iter()
        .enumerate()
        .map(|(f, face)| surface(u32::try_from(f).ok()?, face))
        .collect();
    let mut curves = Vec::new();
    let mut sides = Vec::new();
    for (i, e) in t.edges().iter().enumerate() {
        let i = u32::try_from(i).ok()?;
        let points: Vec<DVec3> = t.edge_points(body.mesh(), i).collect();
        let (first, last) = (*points.first()?, *points.last()?);
        curves.push(curve(i).unwrap_or(match e.kind {
            EdgeKind::Line => ExactCurve::Line {
                origin: first,
                direction: (last - first).normalize_or_zero(),
            },
            EdgeKind::Circle(c) => ExactCurve::Circle {
                center: c.center,
                axis: c.normal,
                radius: c.radius,
            },
            EdgeKind::Curve => ExactCurve::Other(OtherCurve::BSpline),
        }));
        let n = e.points.len();
        let count = if e.closed { n } else { n.saturating_sub(1) };
        for k in 0..count {
            let (a, b) = (*e.points.get(k)?, *e.points.get((k + 1) % n)?);
            sides.push(([a.min(b), a.max(b)], i));
        }
    }
    body.with_exact(ExactShapes {
        surfaces,
        curves,
        sides,
    })
    .ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn plane_is_flat_and_sized() {
        let m = plane(3.0, 10.0);
        assert_eq!(m.len(), 2);
        let b = m.bounds().unwrap();
        assert_eq!(b.min, dvec3(-10.0, -10.0, 3.0));
        assert_eq!(b.max, dvec3(10.0, 10.0, 3.0));
    }

    #[test]
    fn step_spans_both_levels() {
        let m = step(5.0, 10.0);
        let b = m.bounds().unwrap();
        assert_eq!(b.min.z, 0.0);
        assert_eq!(b.max.z, 5.0);
        // Plateau, shelf, and the wall joining them.
        assert_eq!(m.len(), 6);
    }

    #[test]
    fn sphere_vertices_lie_on_the_sphere() {
        let r = 7.0;
        let m = uv_sphere(r, 16, 24);
        for v in m.vertices() {
            assert!(
                (v.length() - r).abs() < 1e-9,
                "vertex off the sphere: {v:?}"
            );
        }
        let b = m.bounds().unwrap();
        // Poles are exact, so Z reaches the full radius.
        assert!((b.max.z - r).abs() < 1e-9);
        assert!((b.min.z + r).abs() < 1e-9);
    }

    /// The sag bound must actually bound the sag, or every test using it is a lie.
    #[test]
    fn sag_bound_holds_for_edge_midpoints() {
        let (r, lat, lon) = (7.0, 12, 18);
        let m = uv_sphere(r, lat, lon);
        let bound = uv_sphere_max_sag(r, lat, lon);
        assert!(bound > 0.0);
        for i in 0..m.len() {
            let t = m.triangle(i).unwrap();
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let mid = (a + b) * 0.5;
                if mid.length() < 1e-12 {
                    continue;
                }
                let sag = r - mid.length();
                assert!(
                    sag <= bound + 1e-12,
                    "chord sag {sag} exceeded the stated bound {bound}"
                );
            }
        }
    }

    /// The prism round a circle is never inside it and no more than the
    /// tolerance outside it: every side touches it at its middle, and every
    /// corner stands within the tolerance, with the fewest sides that do.
    /// Closed and wound outward, it holds the polygon's area times its height.
    #[test]
    fn a_prism_stands_round_its_circle_within_the_tolerance() {
        let centre = DVec2::new(12.0, -3.0);
        let cases = [
            (6.0, 0.01),
            (6.0, 0.05),
            (0.5, 0.01),
            (40.0, 0.001),
            (3.0, 5.0),
        ];
        for (r, tol) in cases {
            let m = prism_round_circle(centre, r, -4.0, 9.0, tol);
            let n = prism_sides(r, tol);
            assert_eq!(m.len(), 4 * n as usize);
            let b = m.bounds().unwrap();
            assert_eq!((b.min.z, b.max.z), (-4.0, 9.0));
            let outside = |p: DVec3| (p.truncate() - centre).length() - r;
            // The corners: every point but the middles of the ends, bottom
            // ring then top.
            let corners = &m.vertices()[..2 * n as usize];
            for p in corners {
                let o = outside(*p);
                assert!(
                    (0.0..=tol + 1e-12).contains(&o),
                    "corner {o} out, r {r} tol {tol}"
                );
            }
            for k in 0..n as usize {
                let (a, b) = (corners[k], corners[(k + 1) % n as usize]);
                let mid = outside((a + b) * 0.5);
                assert!(
                    mid.abs() < 1e-9,
                    "side {k} of r {r} is {mid} off the circle"
                );
            }
            if n > 8 {
                let fewer = r / (std::f64::consts::PI / f64::from(n - 1)).cos() - r;
                assert!(fewer > tol, "{n} sides where {} would do", n - 1);
            }
            let volume: f64 = (0..m.len())
                .map(|i| {
                    let t = m.triangle(i).unwrap();
                    t[0].dot(t[1].cross(t[2])) / 6.0
                })
                .sum();
            let n = f64::from(n);
            let area = n * r * r * (std::f64::consts::PI / n).tan();
            assert!((volume / (area * 13.0) - 1.0).abs() < 1e-9, "{volume}");
        }
        assert_eq!(prism_sides(6.0, 0.0), MAX_SUBDIVISION);
        assert_eq!(prism_sides(1.0, 1e-12), MAX_SUBDIVISION);
        assert_eq!(prism_sides(1.0, 10.0), 8);
    }

    #[test]
    fn degenerate_parameters_are_clamped_not_panicked() {
        assert!(!uv_sphere(1.0, 0, 0).is_empty());
        assert!(uv_sphere_max_sag(1.0, 0, 0).is_finite());
    }
}
