//! The exact shapes SolidCraft's kernel gives each face and edge, held to the fit, to the
//! file's own text and to themselves.
//!
//! Every committed STEP fixture: each face on a plane lies on the plane fitted to
//! its triangles; each edge fitted as a circle runs along an exact circle with
//! the same centre, axis and radius; each face on a plane, cylinder, cone,
//! sphere or torus lies on the surface the file's text states, read without the
//! kernel (`step_check::part21`); its outward side is the side its triangles
//! face; and none of it changes with the tessellation.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};

use camcraft_geom::topology::{Body, EdgeCurve, EdgeKind, FaceKind, FaceSurface, Facing};
use camcraft_import::step::load_step;
use glam::{DAffine3, DQuat, DVec3, dvec3};
use step_check::Surface;
use step_check::part21;

/// Tessellation tolerance, in millimetres.
const TOLERANCE: f64 = 0.01;

/// How closely the file's text and the kernel agree on a surface, in
/// millimetres: both read the same numbers, so only rounding parts them.
const SAME: f64 = 1e-6;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

fn fixtures() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(fixture(""))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "step"))
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    out.sort();
    assert!(out.len() >= 14, "{out:?}");
    out
}

fn parallel(a: DVec3, b: DVec3) -> bool {
    a.cross(b).length() <= 1e-9
}

/// What [`agrees_with_the_fit`] found.
#[derive(Debug, Default)]
struct Agreement {
    /// The largest distance between an exact plane and its fitted one within
    /// the topology's tolerance, in millimetres.
    plane: f64,
    /// The largest distance between a fitted circle's centre or radius and
    /// the exact one's, in millimetres.
    circle: f64,
    /// Faces whose fitted plane lies further than the topology's tolerance
    /// off the exact one, and by how far.
    planes_off: Vec<(usize, f64)>,
    /// Edges fitted as circles that are exactly arcs of ellipses.
    ellipses: Vec<usize>,
}

/// Every face on an exact plane is fitted as a plane, facing the same way and
/// lying on it but for the ones that come back in `planes_off`, and every edge
/// fitted as a circle runs along an exact one, its centre and radius within
/// `within` of the fit's, but for the ones that are exactly arcs of ellipses,
/// and but for the faces `dished`, whose triangles are fitted to no plane.
fn agrees_with_the_fit(name: &str, body: &Body, within: f64, dished: &[usize]) -> Agreement {
    let mut found = Agreement::default();
    let t = body.topology();
    for (i, f) in t.faces().iter().enumerate() {
        let Some(FaceSurface::Plane { origin, normal }) = f.surface else {
            continue;
        };
        let FaceKind::Plane { normal: n, offset } = f.kind else {
            assert!(
                dished.contains(&i),
                "{name}: face {i} lies on a plane its triangles are not fitted to"
            );
            continue;
        };
        assert!(
            !dished.contains(&i),
            "{name}: face {i} is fitted to a plane"
        );
        assert!(
            (normal - n).length() <= 1e-9,
            "{name}: face {i} faces {normal}, its triangles {n}"
        );
        let off = (normal.dot(origin) - offset).abs();
        if off <= t.tolerance() {
            found.plane = found.plane.max(off);
        } else {
            found.planes_off.push((i, off));
        }
    }
    for (i, e) in t.edges().iter().enumerate() {
        let EdgeKind::Circle(c) = e.kind else {
            continue;
        };
        let pieces = e
            .curves
            .as_ref()
            .unwrap_or_else(|| panic!("{name}: circle {i} has no exact shape"));
        if let [EdgeCurve::Ellipse(_)] = pieces.as_slice() {
            found.ellipses.push(i);
            continue;
        }
        let arc = pieces
            .iter()
            .find_map(|p| match p {
                EdgeCurve::Arc(a) => Some(*a),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name}: circle {i} is exactly {pieces:?}"));
        // The fit's normal is Newell's, of the polygon its points make.
        assert!(
            arc.axis.cross(c.normal).length() <= 1e-6 && arc.axis.dot(c.normal) > 0.0,
            "{name}: circle {i} turned, {} against {}",
            arc.axis,
            c.normal
        );
        let off = arc
            .center
            .distance(c.center)
            .max((arc.radius - c.radius).abs());
        assert!(off <= within, "{name}: circle {i} off by {off}");
        found.circle = found.circle.max(off);
    }
    found
}

/// The file's own surfaces, where its assembly puts them.
fn file_surfaces(name: &str) -> Vec<(Surface, Option<(DVec3, DVec3)>)> {
    let text = std::fs::read_to_string(fixture(name)).unwrap();
    part21::facts(&text)
        .unwrap()
        .file_faces
        .into_iter()
        .filter_map(|f| Some((f.surface?, f.bounds)))
        .collect()
}

/// Whether the kernel's `exact` is the file's `file`.
fn same_surface(exact: FaceSurface, file: Surface) -> bool {
    let on_axis =
        |p: DVec3, origin: DVec3, axis: DVec3| (p - origin).reject_from(axis).length() <= SAME;
    match (exact, file) {
        (
            FaceSurface::Plane { origin, normal },
            Surface::Plane {
                origin: o,
                normal: n,
            },
        ) => parallel(normal, n) && normal.dot(o - origin).abs() <= SAME,
        (
            FaceSurface::Cylinder {
                origin,
                axis,
                radius,
                ..
            },
            Surface::Cylinder {
                origin: o,
                axis: a,
                radius: r,
            },
        ) => parallel(axis, a) && on_axis(o, origin, axis) && (radius - r).abs() <= SAME,
        (
            exact @ FaceSurface::Cone {
                axis, half_angle, ..
            },
            Surface::Cone {
                origin: o,
                axis: a,
                radius: r,
                half_angle: h,
            },
        ) => {
            // The file's cone widens along its axis where its angle is positive.
            let widens = if h > 0.0 { a } else { -a };
            let apex = o - r / h.tan() * a;
            (axis - widens).length() <= 1e-9
                && (half_angle - h.abs()).abs() <= 1e-9
                && exact.apex().unwrap().distance(apex) <= SAME
        }
        (
            FaceSurface::Sphere { center, radius, .. },
            Surface::Sphere {
                center: c,
                radius: r,
            },
        ) => center.distance(c) <= SAME && (radius - r).abs() <= SAME,
        (
            FaceSurface::Torus {
                center,
                axis,
                major,
                minor,
                ..
            },
            Surface::Torus {
                origin,
                axis: a,
                major: j,
                minor: n,
            },
        ) => {
            parallel(axis, a)
                && center.distance(origin) <= SAME
                && (major - j).abs() <= SAME
                && (minor - n).abs() <= SAME
        }
        _ => false,
    }
}

/// Which way the face's largest triangle faces, out of what the surface curves
/// round: the triangles are wound out of the material.
fn triangles_face(body: &Body, f: usize, surface: FaceSurface) -> Option<Facing> {
    let face = &body.topology().faces()[f];
    let [a, b, c] = face
        .triangles
        .iter()
        .map(|&t| body.mesh().triangle(t as usize).unwrap())
        .max_by(|x, y| {
            let area = |[a, b, c]: [DVec3; 3]| (b - a).cross(c - a).length();
            area(*x).total_cmp(&area(*y))
        })?;
    let n = (b - a).cross(c - a);
    let p = (a + b + c) / 3.0;
    let out = match surface {
        FaceSurface::Cylinder { origin, axis, .. } | FaceSurface::Cone { origin, axis, .. } => {
            (p - origin).reject_from(axis)
        }
        FaceSurface::Sphere { center, .. } => p - center,
        FaceSurface::Torus {
            center,
            axis,
            major,
            ..
        } => p - (center + (p - center).reject_from(axis).normalize() * major),
        _ => return None,
    };
    Some(if n.dot(out) > 0.0 {
        Facing::Away
    } else {
        Facing::Toward
    })
}

/// Planes and circles agree with the fit on every fixture, and every face on
/// an exact surface lies on the one its file states, and faces the way its
/// triangles do.
#[test]
fn every_fixture_agrees_with_the_fit_and_its_file() {
    let mut worst = (0.0_f64, 0.0_f64);
    for name in fixtures() {
        let (body, _) = load_step(fixture(&name), TOLERANCE).unwrap();
        // The loose fit's top circle is raised 0.006 mm off the torus, so off
        // the top plane too: the top face's rim follows the circle and its
        // inside lies on the plane, a dish 0.006 mm deep, within the 0.01 mm
        // the file states for its geometry, and no plane to the fit.
        let loose = name == "round_edge_loose_fit.step";
        let found = agrees_with_the_fit(&name, &body, 1e-6, if loose { &[2] } else { &[] });
        worst = (worst.0.max(found.plane), worst.1.max(found.circle));
        assert_eq!(found.planes_off, [], "{name}: planes off their fit");
        // The drafted wall of ops_3d meets its floor's round in arcs of an
        // ellipse 4.14 by 4 mm, turning 15 degrees, whose five points at this
        // tolerance fit a circle 4.28 mm in radius within the fit's tolerance.
        let expected: &[usize] = if name == "ops_3d.step" {
            &[29, 32]
        } else {
            &[]
        };
        assert_eq!(
            found.ellipses, expected,
            "{name}: fitted circles that are ellipses"
        );

        let file = file_surfaces(&name);
        let t = body.topology();
        let mut exact = 0;
        for (i, f) in t.faces().iter().enumerate() {
            let surface = f
                .surface
                .unwrap_or_else(|| panic!("{name}: face {i} has no surface"));
            if !surface.is_exact() {
                continue;
            }
            exact += 1;
            let bounds = f.bounds.unwrap();
            let inside = |b: Option<(DVec3, DVec3)>| {
                b.is_none_or(|(lo, hi)| {
                    let slack = DVec3::splat(TOLERANCE);
                    (bounds.min - (lo - slack)).min_element() >= 0.0
                        && ((hi + slack) - bounds.max).min_element() >= 0.0
                })
            };
            assert!(
                file.iter()
                    .any(|&(s, b)| same_surface(surface, s) && inside(b)),
                "{name}: face {i} lies on {surface:?}, which its file does not state"
            );
            if let Some(facing) = triangles_face(&body, i, surface) {
                let (FaceSurface::Cylinder { facing: got, .. }
                | FaceSurface::Cone { facing: got, .. }
                | FaceSurface::Sphere { facing: got, .. }
                | FaceSurface::Torus { facing: got, .. }) = surface
                else {
                    unreachable!()
                };
                assert_eq!(got, facing, "{name}: face {i}, {surface:?}");
            }
        }
        assert_eq!(exact, file.len(), "{name}: the file's exact surfaces");
    }
    println!(
        "largest plane offset off its fit {:.3e} mm, circle off its fit {:.3e} mm",
        worst.0, worst.1
    );
}

/// The faces' surfaces, and the curves the edges run along, do not change with
/// the tessellation.
#[test]
fn exact_shapes_are_the_same_at_two_tolerances() {
    for name in fixtures() {
        let (fine, _) = load_step(fixture(&name), 0.01).unwrap();
        let (coarse, _) = load_step(fixture(&name), 0.05).unwrap();
        let surfaces = |b: &Body| -> Vec<Option<FaceSurface>> {
            b.topology().faces().iter().map(|f| f.surface).collect()
        };
        assert_eq!(surfaces(&fine), surfaces(&coarse), "{name}");
        let used = |b: &Body| {
            let exact = b.exact().unwrap();
            let mut ids: Vec<u32> = exact.sides.iter().map(|s| s.1).collect();
            ids.sort_unstable();
            ids.dedup();
            (exact.curves.clone(), ids)
        };
        assert_eq!(used(&fine), used(&coarse), "{name}");
    }
}

/// Placed by a turn, a scale the same every way and a mirror, a part's exact
/// shapes move with it, agreeing with its fit where it is; stretched, it has
/// none, and the fit alone stands.
/// `body`'s volume, from its triangles: positive where they are wound out of
/// the part.
fn signed_volume(body: &Body) -> f64 {
    let m = body.mesh();
    (0..m.triangles().len())
        .map(|i| {
            let [a, b, c] = m.triangle(i).unwrap();
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// A part the file itself places mirrored, through z = 0 by a transformation
/// operator whose third axis is -z, keeps its outside out: its triangles are
/// wound out of it, each plane's normal and each cylinder's side are the
/// mirror of the part's as the file states it, and its triangles face the way
/// its exact shapes say.
#[test]
fn a_part_the_file_mirrors_keeps_its_outside_out() {
    let name = "ops_2d.step";
    let text = std::fs::read_to_string(fixture(name)).unwrap();
    let relationship = "#11=SHAPE_REPRESENTATION_RELATIONSHIP('SRR','None',#1458,#12);";
    let shape = "#1458=SHAPE_REPRESENTATION('',(#866),#1450);";
    assert!(text.contains(relationship) && text.contains(shape));
    let mirrored = text.replace(relationship, "").replace(
        shape,
        "#1458=SHAPE_REPRESENTATION('',(#9001),#1450);\n\
         #9001=MAPPED_ITEM('',#9002,#9003);\n\
         #9002=REPRESENTATION_MAP(#866,#12);\n\
         #9003=CARTESIAN_TRANSFORMATION_OPERATOR_3D('','',$,$,#9004,$,#9005);\n\
         #9004=CARTESIAN_POINT('',(0.,0.,0.));\n\
         #9005=DIRECTION('',(0.,0.,-1.));",
    );
    let (body, _) = load_step(fixture(name), TOLERANCE).unwrap();
    let (flipped, _) =
        camcraft_import::step::read_step("mirrored", mirrored.as_bytes(), TOLERANCE).unwrap();
    let mirror = |p: DVec3| dvec3(p.x, p.y, -p.z);

    let (volume, mirrored_volume) = (signed_volume(&body), signed_volume(&flipped));
    assert!(volume > 0.0, "{volume}");
    assert!(
        (mirrored_volume - volume).abs() < 1e-6 * volume,
        "{mirrored_volume} {volume}"
    );
    let (was, now) = (
        body.mesh().bounds().unwrap(),
        flipped.mesh().bounds().unwrap(),
    );
    let corners = |b: camcraft_geom::mesh::Aabb| {
        let (p, q) = (mirror(b.min), mirror(b.max));
        (p.min(q), p.max(q))
    };
    let (lo, hi) = corners(was);
    assert!(
        (lo - now.min).length() < 1e-9 && (hi - now.max).length() < 1e-9,
        "{now:?}"
    );

    let (faces, flipped_faces) = (body.topology().faces(), flipped.topology().faces());
    assert_eq!(faces.len(), flipped_faces.len());
    let mut cylinders = 0;
    for (f, (a, b)) in faces.iter().zip(flipped_faces).enumerate() {
        match (a.surface.unwrap(), b.surface.unwrap()) {
            (
                FaceSurface::Plane { origin, normal },
                FaceSurface::Plane {
                    origin: o,
                    normal: n,
                },
            ) => {
                assert!(
                    (mirror(normal) - n).length() < 1e-9,
                    "face {f}: {normal} {n}"
                );
                assert!((mirror(origin) - o).dot(n).abs() < 1e-9, "face {f}");
                // Its largest triangle faces the way its normal does.
                let [p, q, r] = b
                    .triangles
                    .iter()
                    .map(|&k| flipped.mesh().triangle(k as usize).unwrap())
                    .max_by(|x, y| {
                        let area = |[a, b, c]: [DVec3; 3]| (b - a).cross(c - a).length();
                        area(*x).total_cmp(&area(*y))
                    })
                    .unwrap();
                assert!((q - p).cross(r - p).dot(n) > 0.0, "face {f}");
            }
            (
                FaceSurface::Cylinder {
                    origin,
                    radius,
                    facing,
                    ..
                },
                surface @ FaceSurface::Cylinder {
                    origin: o,
                    axis,
                    radius: r,
                    facing: g,
                },
            ) => {
                cylinders += 1;
                assert_eq!(facing, g, "face {f}");
                assert!((radius - r).abs() < 1e-12);
                assert!((mirror(origin) - o).reject_from(axis).length() < 1e-9);
                assert_eq!(triangles_face(&flipped, f, surface), Some(g), "face {f}");
            }
            (x, y) => assert_eq!(
                std::mem::discriminant(&x),
                std::mem::discriminant(&y),
                "face {f}"
            ),
        }
    }
    // Holes and bosses both: cylinders facing each way.
    assert!(cylinders >= 4, "{cylinders}");
}

#[test]
fn a_placed_part_moves_its_exact_shapes() {
    let name = "rail_guide.step";
    let (body, _) = load_step(fixture(name), TOLERANCE).unwrap();
    let turn = DAffine3::from_scale_rotation_translation(
        DVec3::splat(2.0),
        DQuat::from_axis_angle(dvec3(1.0, 2.0, 3.0).normalize(), 0.9),
        dvec3(50.0, -20.0, 7.0),
    );
    for placement in [turn, DAffine3::from_scale(dvec3(1.0, -1.0, 1.0)) * turn] {
        let placed = body.placed(placement).unwrap();
        let found = agrees_with_the_fit(name, &placed, 1e-6, &[]);
        assert!(found.ellipses.is_empty() && found.planes_off.is_empty());
        for (f, g) in body
            .topology()
            .faces()
            .iter()
            .zip(placed.topology().faces())
        {
            match (f.surface.unwrap(), g.surface.unwrap()) {
                (
                    FaceSurface::Cylinder {
                        origin,
                        radius,
                        facing,
                        ..
                    },
                    FaceSurface::Cylinder {
                        origin: o,
                        axis,
                        radius: r,
                        facing: g,
                    },
                ) => {
                    assert!((r - 2.0 * radius).abs() < 1e-9);
                    assert_eq!(facing, g);
                    let moved = placement.transform_point3(origin);
                    assert!((moved - o).reject_from(axis).length() < 1e-9);
                }
                (FaceSurface::Plane { .. }, FaceSurface::Plane { .. })
                | (FaceSurface::Cone { .. }, FaceSurface::Cone { .. }) => {}
                other => panic!("{other:?}"),
            }
        }
    }
    let stretched = body
        .placed(DAffine3::from_scale(dvec3(1.0, 1.0, 1.5)))
        .unwrap();
    let t = stretched.topology();
    assert!(t.faces().iter().all(|f| f.surface.is_none()));
    assert!(t.edges().iter().all(|e| e.curves.is_none()));
    assert!(
        t.faces()
            .iter()
            .any(|f| matches!(f.kind, FaceKind::Plane { .. })),
        "the fit still stands"
    );
}
