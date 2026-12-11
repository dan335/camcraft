//! Solids a job makes without a file: a cylinder, a tube, a cone, a sphere,
//! a dome and a wedge, each with its faces numbered and each face's exact
//! surface, and each edge's exact line or circle, as a CAD kernel hands a
//! STEP file's over. What reads a model's exact faces reads these the same.
//!
//! The round ones stand on Z0 about the Z axis, so turning the model keeps
//! them about it. The wedge stands as a box does, its corner of least X, Y
//! and Z at the origin.
//!
//! Their points lie on the true surface and their triangles inside it, no
//! further than the tolerance, as a file's are meshed. A ring has a multiple
//! of four points, one on each of X and Y, so the bounds are the shape's own.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use glam::{DVec2, DVec3, dvec3};

use crate::mesh::TriMesh;
use crate::synthetic::MAX_SUBDIVISION;
use crate::topology::{Body, ExactCurve, ExactShapes, FaceSurface, Facing};

/// A cylinder `diameter` across and `height` high.
pub fn cylinder(diameter: f64, height: f64, tolerance: f64) -> Option<Body> {
    let r = diameter * 0.5;
    let n = ring(r, tolerance);
    revolve(
        &[
            (DVec2::new(0.0, 0.0), None),
            (DVec2::new(r, 0.0), Some(0)),
            (DVec2::new(r, height), Some(1)),
            (DVec2::new(0.0, height), Some(2)),
        ],
        false,
        &[floor(0.0), side(r, Facing::Away), roof(height)],
        n,
    )
}

/// A tube `outer` across outside and `inner` inside, `height` high.
pub fn tube(outer: f64, inner: f64, height: f64, tolerance: f64) -> Option<Body> {
    let (ro, ri) = (outer * 0.5, inner * 0.5);
    let n = ring(ro, tolerance);
    revolve(
        &[
            (DVec2::new(ri, 0.0), Some(3)),
            (DVec2::new(ro, 0.0), Some(0)),
            (DVec2::new(ro, height), Some(1)),
            (DVec2::new(ri, height), Some(2)),
        ],
        true,
        &[
            floor(0.0),
            side(ro, Facing::Away),
            roof(height),
            side(ri, Facing::Toward),
        ],
        n,
    )
}

/// A cone `bottom` across at its foot and `top` across at its top, `height`
/// high: a point where `top` is nothing. Its top no wider than its foot.
pub fn cone(bottom: f64, top: f64, height: f64, tolerance: f64) -> Option<Body> {
    let (rb, rt) = (bottom * 0.5, top * 0.5);
    if rt > rb {
        return None;
    }
    let n = ring(rb, tolerance);
    let slope = if rt < rb {
        FaceSurface::Cone {
            origin: DVec3::ZERO,
            axis: DVec3::NEG_Z,
            radius: rb,
            half_angle: ((rb - rt) / height).atan(),
            facing: Facing::Away,
        }
    } else {
        side(rb, Facing::Away)
    };
    let mut profile = vec![
        (DVec2::new(0.0, 0.0), None),
        (DVec2::new(rb, 0.0), Some(0)),
        (DVec2::new(rt, height), Some(1)),
    ];
    let mut surfaces = vec![floor(0.0), slope];
    if rt > 0.0 {
        profile.push((DVec2::new(0.0, height), Some(2)));
        surfaces.push(roof(height));
    }
    revolve(&profile, false, &surfaces, n)
}

/// A ball `diameter` across, standing on Z0.
pub fn sphere(diameter: f64, tolerance: f64) -> Option<Body> {
    let r = diameter * 0.5;
    let n = ring(r, tolerance);
    let centre = DVec2::new(0.0, r);
    // Half a turn from the bottom to the top, in steps of the ring's.
    let steps = n / 2;
    let profile: Vec<(DVec2, Option<u32>)> = (0..=steps)
        .map(|k| {
            let a = -FRAC_PI_2 + PI * f64::from(k) / f64::from(steps);
            let p = centre + DVec2::new(a.cos(), a.sin()) * r;
            (on_axis(p, k == 0 || k == steps), (k > 0).then_some(0))
        })
        .collect();
    revolve(
        &profile,
        false,
        &[FaceSurface::Sphere {
            center: dvec3(0.0, 0.0, r),
            radius: r,
            facing: Facing::Away,
        }],
        n,
    )
}

/// Half a ball `diameter` across, on a flat base on Z0.
pub fn dome(diameter: f64, tolerance: f64) -> Option<Body> {
    let r = diameter * 0.5;
    let n = ring(r, tolerance);
    let steps = n / 4;
    let mut profile = vec![(DVec2::ZERO, None)];
    profile.extend((0..=steps).map(|k| {
        let a = FRAC_PI_2 * f64::from(k) / f64::from(steps);
        let p = DVec2::new(a.cos(), a.sin()) * r;
        (on_axis(p, k == steps), Some(if k == 0 { 0 } else { 1 }))
    }));
    revolve(
        &profile,
        false,
        &[
            floor(0.0),
            FaceSurface::Sphere {
                center: DVec3::ZERO,
                radius: r,
                facing: Facing::Away,
            },
        ],
        n,
    )
}

/// A wedge `length` along X, `width` along Y and `height` high at X0, its
/// top sloping down to nothing at X = `length`.
pub fn wedge(length: f64, width: f64, height: f64) -> Option<Body> {
    let v = vec![
        dvec3(0.0, 0.0, 0.0),
        dvec3(length, 0.0, 0.0),
        dvec3(0.0, 0.0, height),
        dvec3(0.0, width, 0.0),
        dvec3(length, width, 0.0),
        dvec3(0.0, width, height),
    ];
    // Bottom, back at X0, slope, front at Y0, far end at Y = width.
    let t = vec![
        [0, 3, 4],
        [0, 4, 1],
        [0, 2, 5],
        [0, 5, 3],
        [1, 4, 5],
        [1, 5, 2],
        [0, 1, 2],
        [3, 5, 4],
    ];
    let labels = vec![0, 0, 1, 1, 2, 2, 3, 4];
    let slope = dvec3(height, 0.0, length).normalize();
    let surfaces = [
        plane(DVec3::ZERO, DVec3::NEG_Z),
        plane(DVec3::ZERO, DVec3::NEG_X),
        plane(dvec3(length, 0.0, 0.0), slope),
        plane(DVec3::ZERO, DVec3::NEG_Y),
        plane(dvec3(0.0, width, 0.0), DVec3::Y),
    ];
    exact(TriMesh::new(v, t).ok()?, labels, &surfaces, &[])
}

/// The point `p` of a profile, put exactly on the axis where it is a pole.
fn on_axis(p: DVec2, pole: bool) -> DVec2 {
    if pole { DVec2::new(0.0, p.y) } else { p }
}

fn plane(origin: DVec3, normal: DVec3) -> Option<FaceSurface> {
    Some(FaceSurface::Plane { origin, normal })
}

/// A flat bottom at height `z`, facing down.
fn floor(z: f64) -> FaceSurface {
    FaceSurface::Plane {
        origin: dvec3(0.0, 0.0, z),
        normal: DVec3::NEG_Z,
    }
}

/// A flat top at height `z`, facing up.
fn roof(z: f64) -> FaceSurface {
    FaceSurface::Plane {
        origin: dvec3(0.0, 0.0, z),
        normal: DVec3::Z,
    }
}

/// A side `r` from the Z axis.
fn side(r: f64, facing: Facing) -> FaceSurface {
    FaceSurface::Cylinder {
        origin: DVec3::ZERO,
        axis: DVec3::Z,
        radius: r,
        facing,
    }
}

/// How many points a ring of radius `r` has: the fewest, a multiple of four
/// and at least eight, whose chords fall no more than `tolerance` inside the
/// circle.
fn ring(r: f64, tolerance: f64) -> u32 {
    let sag = |n: u32| r * (1.0 - (PI / f64::from(n)).cos());
    (2..MAX_SUBDIVISION / 4)
        .map(|k| 4 * k)
        .find(|&n| sag(n) <= tolerance)
        .unwrap_or(MAX_SUBDIVISION)
}

/// The solid swept by turning `profile` once about the Z axis, `n` points a
/// ring: each point `(r, z)` with the face of the stretch up to it from the
/// point before, numbering `surfaces`; a point on the axis is one point, a
/// pole. `closed` where the profile comes back to its first point, as a
/// tube's does, the first point's face being that of the stretch back to it.
/// The profile goes round with the material on its left, seen with Z up and
/// the axis on the left: so a solid's outside faces out.
fn revolve(
    profile: &[(DVec2, Option<u32>)],
    closed: bool,
    surfaces: &[FaceSurface],
    n: u32,
) -> Option<Body> {
    let mut v: Vec<DVec3> = Vec::new();
    // Each point's first vertex, and whether it is a pole.
    let mut first: Vec<(u32, bool)> = Vec::new();
    for (p, _) in profile {
        let start = u32::try_from(v.len()).ok()?;
        if p.x <= 0.0 {
            v.push(dvec3(0.0, 0.0, p.y));
            first.push((start, true));
        } else {
            v.extend((0..n).map(|k| {
                let (s, c) = (TAU * f64::from(k) / f64::from(n)).sin_cos();
                dvec3(p.x * c, p.x * s, p.y)
            }));
            first.push((start, false));
        }
    }
    let at = |(start, pole): (u32, bool), k: u32| if pole { start } else { start + k % n };
    let count = profile.len();
    let stretches = if closed {
        count
    } else {
        count.saturating_sub(1)
    };
    let (mut t, mut labels) = (Vec::new(), Vec::new());
    for i in 0..stretches {
        let j = (i + 1) % count;
        let (Some(&a), Some(&b)) = (first.get(i), first.get(j)) else {
            return None;
        };
        let face = profile.get(j)?.1?;
        for k in 0..n {
            if !b.1 {
                t.push([at(a, k), at(b, k + 1), at(b, k)]);
                labels.push(face);
            }
            if !a.1 {
                t.push([at(a, k), at(a, k + 1), at(b, k + 1)]);
                labels.push(face);
            }
        }
    }
    let rings: Vec<DVec2> = profile
        .iter()
        .map(|(p, _)| *p)
        .filter(|p| p.x > 0.0)
        .collect();
    let surfaces: Vec<Option<FaceSurface>> = surfaces.iter().copied().map(Some).collect();
    exact(TriMesh::new(v, t).ok()?, labels, &surfaces, &rings)
}

/// The body of `mesh`, each triangle on the face `labels` gives it, each face
/// on its surface of `surfaces`, and each edge exactly the circle of `rings`
/// (`(r, z)`, about the Z axis) it runs round, or else the line through its
/// ends.
fn exact(
    mesh: TriMesh,
    labels: Vec<u32>,
    surfaces: &[Option<FaceSurface>],
    rings: &[DVec2],
) -> Option<Body> {
    let count = u32::try_from(surfaces.len()).ok()?;
    let body = Body::with_faces(mesh, labels, count).ok()?;
    let t = body.topology();
    let (mut curves, mut sides) = (Vec::new(), Vec::new());
    for (i, e) in t.edges().iter().enumerate() {
        let i = u32::try_from(i).ok()?;
        let points: Vec<DVec3> = t.edge_points(body.mesh(), i).collect();
        let (first, last) = (*points.first()?, *points.last()?);
        let round = rings.iter().find(|q| {
            points.iter().all(|p| {
                (p.z - q.y).abs() < 1e-9
                    && (p.truncate().length() - q.x).abs() < 1e-9 * q.x.max(1.0)
            })
        });
        curves.push(match round {
            Some(q) => ExactCurve::Circle {
                center: dvec3(0.0, 0.0, q.y),
                axis: DVec3::Z,
                radius: q.x,
            },
            None => ExactCurve::Line {
                origin: first,
                direction: (last - first).normalize_or_zero(),
            },
        });
        let n = e.points.len();
        let along = if e.closed { n } else { n.saturating_sub(1) };
        for k in 0..along {
            let (a, b) = (*e.points.get(k)?, *e.points.get((k + 1) % n)?);
            sides.push(([a.min(b), a.max(b)], i));
        }
    }
    body.with_exact(ExactShapes {
        surfaces: surfaces.to_vec(),
        curves,
        sides,
    })
    .ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
