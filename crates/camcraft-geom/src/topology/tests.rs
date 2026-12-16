#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;
use crate::synthetic;
use glam::dvec3;
use std::collections::{BTreeMap, BTreeSet};

/// The mesh with vertices within a nanometre joined and triangles that lose a
/// corner dropped, as the importers leave it. A UV sphere's seam and poles are
/// only nearly coincident, by a rounding error in `sin`.
fn weld(mesh: &TriMesh) -> TriMesh {
    let mut index: BTreeMap<[i64; 3], u32> = BTreeMap::new();
    let mut vertices = Vec::new();
    #[allow(clippy::cast_possible_truncation)]
    let mut id = |p: DVec3| {
        let key = [p.x, p.y, p.z].map(|c| (c * 1e9).round() as i64);
        *index.entry(key).or_insert_with(|| {
            vertices.push(p);
            u32::try_from(vertices.len() - 1).unwrap()
        })
    };
    let mut triangles = Vec::new();
    for i in 0..mesh.len() {
        let t = mesh.triangle(i).unwrap().map(&mut id);
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            triangles.push(t);
        }
    }
    TriMesh::new(vertices, triangles).unwrap()
}

fn planes(t: &Topology) -> Vec<(DVec3, f64)> {
    t.faces()
        .iter()
        .filter_map(|f| match f.kind {
            FaceKind::Plane { normal, offset } => Some((normal, offset)),
            FaceKind::Curved => None,
        })
        .collect()
}

fn has_plane(t: &Topology, normal: DVec3, offset: f64) -> bool {
    planes(t)
        .iter()
        .any(|(n, o)| (*n - normal).length() < 1e-9 && (o - offset).abs() < 1e-9)
}

/// Each face as the set of its triangles' corners, so faces compare across
/// renumbering and reordering.
fn face_sets(body: &Body) -> BTreeSet<Vec<[u32; 3]>> {
    body.topology()
        .faces()
        .iter()
        .map(|f| {
            let mut tris: Vec<[u32; 3]> = f
                .triangles
                .iter()
                .map(|&t| {
                    let mut c = *body.mesh().triangles().get(t as usize).unwrap();
                    c.sort_unstable();
                    c
                })
                .collect();
            tris.sort_unstable();
            tris
        })
        .collect()
}

#[test]
fn a_box_has_six_faces_twelve_edges_and_eight_corners() {
    let body = Body::derived(synthetic::cuboid(
        dvec3(-1.0, -2.0, -3.0),
        dvec3(4.0, 5.0, 6.0),
    ));
    let t = body.topology();
    assert_eq!(t.source(), FaceSource::Derived);
    assert_eq!(t.faces().len(), 6);
    assert_eq!(planes(t).len(), 6);
    assert!(has_plane(t, dvec3(0.0, 0.0, 1.0), 6.0));
    assert!(has_plane(t, dvec3(0.0, 0.0, -1.0), 3.0));
    assert!(has_plane(t, dvec3(-1.0, 0.0, 0.0), 1.0));
    assert_eq!(t.edges().len(), 12);
    for e in t.edges() {
        assert_eq!(e.kind, EdgeKind::Line);
        assert_eq!(e.faces.len(), 2);
        assert!(!e.closed);
        assert_eq!(e.points.len(), 2);
    }
    assert_eq!(t.vertices().len(), 8);
    for v in t.vertices() {
        assert_eq!(v.edges.len(), 3);
    }
    for f in t.faces() {
        assert_eq!(f.edges.len(), 4);
        assert_eq!(f.triangles.len(), 2);
    }
    // Vertices come in order of position.
    assert_eq!(
        t.vertices().first().unwrap().position,
        dvec3(-1.0, -2.0, -3.0)
    );
    assert_eq!(t.vertices().last().unwrap().position, dvec3(4.0, 5.0, 6.0));
}

#[test]
fn faces_named_by_the_file_are_kept_as_named() {
    let mesh = synthetic::cuboid(DVec3::ZERO, DVec3::ONE);
    // Two triangles a side, labelled backwards to show the numbering is the file's.
    let labels: Vec<u32> = (0..12).map(|t| 5 - t / 2).collect();
    let body = Body::with_faces(mesh.clone(), labels, 6).unwrap();
    let t = body.topology();
    assert_eq!(t.source(), FaceSource::File);
    assert_eq!(t.face_of(0), Some(5));
    assert_eq!(t.face(5).unwrap().triangles, vec![0, 1]);
    assert_eq!(t.edges().len(), 12);
    // A face the file names but no triangle carries is kept, empty.
    let labels: Vec<u32> = (0..12).map(|t| t / 2).collect();
    let body = Body::with_faces(mesh.clone(), labels, 7).unwrap();
    assert_eq!(body.topology().faces().len(), 7);
    assert!(body.topology().face(6).unwrap().triangles.is_empty());
    assert_eq!(body.topology().face(6).unwrap().bounds, None);

    assert_eq!(
        Body::with_faces(mesh.clone(), vec![0; 11], 1),
        Err(TopologyError::LabelCount {
            labels: 11,
            triangles: 12
        })
    );
    assert_eq!(
        Body::with_faces(mesh, vec![0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0], 3),
        Err(TopologyError::LabelRange {
            triangle: 2,
            face: 3,
            count: 3
        })
    );
}

#[test]
fn an_open_step_keeps_the_corners_of_its_outline() {
    let body = Body::derived(synthetic::step(5.0, 10.0));
    let t = body.topology();
    assert_eq!(t.faces().len(), 3);
    assert!(has_plane(t, dvec3(0.0, 0.0, 1.0), 5.0));
    assert!(has_plane(t, dvec3(0.0, 0.0, 1.0), 0.0));
    assert_eq!(planes(t).len(), 3);
    // Two edges where the wall meets the levels, three along each level's open
    // outline, and one along each open end of the wall.
    assert_eq!(t.edges().len(), 10);
    assert_eq!(t.edges().iter().filter(|e| e.faces.len() == 2).count(), 2);
    assert!(t.edges().iter().all(|e| e.kind == EdgeKind::Line));
    assert_eq!(t.vertices().len(), 8);
}

#[test]
fn a_hole_has_a_curved_wall_and_round_rims() {
    let body = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let t = body.topology();
    assert_eq!(t.faces().len(), 7);
    assert_eq!(planes(t).len(), 6);
    assert!(has_plane(t, dvec3(0.0, 0.0, 1.0), 5.0));
    assert!(has_plane(t, dvec3(0.0, 0.0, -1.0), 0.0));
    assert!(has_plane(t, dvec3(1.0, 0.0, 0.0), 20.0));
    let wall = t
        .faces()
        .iter()
        .find(|f| f.kind == FaceKind::Curved)
        .unwrap();
    assert_eq!(wall.triangles.len(), 64);
    assert_eq!(wall.edges.len(), 2);

    assert_eq!(t.edges().len(), 14);
    let mut rims: Vec<Circle> = t
        .edges()
        .iter()
        .filter_map(|e| match e.kind {
            EdgeKind::Circle(c) => Some(c),
            _ => None,
        })
        .collect();
    rims.sort_by(|a, b| a.center.z.total_cmp(&b.center.z));
    assert_eq!(rims.len(), 2);
    for (c, z) in rims.iter().zip([0.0, 5.0]) {
        assert!(c.full);
        assert!((c.radius - 4.0).abs() < 1e-9, "{}", c.radius);
        assert!(c.center.distance(dvec3(0.0, 0.0, z)) < 1e-9, "{}", c.center);
        assert!((c.normal - dvec3(0.0, 0.0, 1.0)).length() < 1e-12);
    }
    let rim = t.edges().iter().find(|e| e.closed).unwrap();
    assert_eq!(rim.points.len(), 32);
    assert_eq!(rim.ends, None);
    assert_eq!(
        t.edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::Line)
            .count(),
        12
    );
    assert_eq!(t.vertices().len(), 8);
}

#[test]
fn a_sphere_is_one_curved_face_with_no_edges() {
    let body = Body::derived(weld(&synthetic::uv_sphere(5.0, 16, 24)));
    let t = body.topology();
    assert_eq!(t.faces().len(), 1);
    assert_eq!(t.faces().first().unwrap().kind, FaceKind::Curved);
    assert!(t.edges().is_empty());
    assert!(t.vertices().is_empty());
}

/// A floor that runs into its wall through a fillet: the fillet's facets are no
/// larger than each other, so they are one curved face, and the floor and wall,
/// which dwarf them, stay planes.
#[test]
fn a_fillet_between_planes_is_its_own_curved_face() {
    let mut profile = vec![dvec3(-20.0, 0.0, 0.0), dvec3(0.0, 0.0, 0.0)];
    for i in 1..=8 {
        let a = std::f64::consts::FRAC_PI_2 * f64::from(i) / 8.0;
        profile.push(dvec3(5.0 * a.sin(), 0.0, 5.0 - 5.0 * a.cos()));
    }
    profile.push(dvec3(5.0, 0.0, 25.0));
    let mut vertices = profile.clone();
    vertices.extend(profile.iter().map(|p| *p + dvec3(0.0, 10.0, 0.0)));
    let n = u32::try_from(profile.len()).unwrap();
    let triangles = (0..n - 1)
        .flat_map(|i| [[i, i + n + 1, i + 1], [i, i + n, i + n + 1]])
        .collect();
    let body = Body::derived(TriMesh::new(vertices, triangles).unwrap());
    let t = body.topology();
    assert_eq!(t.faces().len(), 3);
    assert!(has_plane(t, dvec3(0.0, 0.0, 1.0), 0.0) || has_plane(t, dvec3(0.0, 0.0, -1.0), 0.0));
    assert_eq!(planes(t).len(), 2);
    let fillet = t
        .faces()
        .iter()
        .find(|f| f.kind == FaceKind::Curved)
        .unwrap();
    assert_eq!(fillet.triangles.len(), 16);
    // The edges on either side of the fillet are straight, and the arcs at its
    // open ends are arcs of its radius.
    let arcs: Vec<Circle> = t
        .edges()
        .iter()
        .filter_map(|e| match e.kind {
            EdgeKind::Circle(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(arcs.len(), 2);
    assert!(
        arcs.iter()
            .all(|c| (c.radius - 5.0).abs() < 1e-9 && !c.full)
    );
}

#[test]
fn winding_and_triangle_order_do_not_change_the_faces() {
    let mesh = synthetic::plate_with_hole(15.0, 3.0, 2.5, 24);
    let body = Body::derived(mesh.clone());

    let flipped: Vec<[u32; 3]> = mesh
        .triangles()
        .iter()
        .enumerate()
        .map(|(i, &[a, b, c])| if i % 2 == 0 { [a, c, b] } else { [a, b, c] })
        .collect();
    let flipped = Body::derived(TriMesh::new(mesh.vertices().to_vec(), flipped).unwrap());
    assert_eq!(face_sets(&flipped), face_sets(&body));
    assert_eq!(
        flipped.topology().edges().len(),
        body.topology().edges().len()
    );

    let mut reordered = mesh.triangles().to_vec();
    reordered.reverse();
    let reordered = Body::derived(TriMesh::new(mesh.vertices().to_vec(), reordered).unwrap());
    assert_eq!(face_sets(&reordered), face_sets(&body));
    // Edges run through the same points, and vertices sit in the same places;
    // only the numbers faces and edges get may differ.
    let points = |b: &Body| -> Vec<Vec<u32>> {
        b.topology()
            .edges()
            .iter()
            .map(|e| e.points.clone())
            .collect()
    };
    let mut a = points(&reordered);
    let mut b = points(&body);
    a.sort();
    b.sort();
    assert_eq!(a, b);
    let corners =
        |b: &Body| -> Vec<DVec3> { b.topology().vertices().iter().map(|v| v.position).collect() };
    assert_eq!(corners(&reordered), corners(&body));
}

#[test]
fn the_same_mesh_gives_the_same_topology() {
    let mesh = synthetic::plate_with_hole(10.0, 2.0, 3.0, 40);
    assert_eq!(Body::derived(mesh.clone()), Body::derived(mesh));
}

#[test]
fn edges_answer_where_their_points_are() {
    let body = Body::derived(synthetic::cuboid(DVec3::ZERO, dvec3(10.0, 4.0, 2.0)));
    let (mesh, t) = (body.mesh(), body.topology());
    // The edge along X at the front bottom.
    let e = u32::try_from(
        t.edges()
            .iter()
            .position(|e| {
                let p: Vec<DVec3> = e
                    .points
                    .iter()
                    .map(|&v| *mesh.vertices().get(v as usize).unwrap())
                    .collect();
                p == [DVec3::ZERO, dvec3(10.0, 0.0, 0.0)]
            })
            .unwrap(),
    )
    .unwrap();
    assert!((t.edge(e).unwrap().length - 10.0).abs() < 1e-12);
    assert_eq!(t.edge_middle(mesh, e), Some(dvec3(5.0, 0.0, 0.0)));
    let (q, d) = t.closest_on_edge(mesh, e, dvec3(3.0, -1.0, 0.0)).unwrap();
    assert_eq!(q, dvec3(3.0, 0.0, 0.0));
    assert!((d - 1.0).abs() < 1e-12);
    assert_eq!(t.edge_points(mesh, e).count(), 2);
    assert_eq!(t.edge_points(mesh, 999).count(), 0);

    let top = t
        .faces()
        .iter()
        .position(|f| matches!(f.kind, FaceKind::Plane { normal, .. } if normal.z > 0.5))
        .unwrap();
    let top = u32::try_from(top).unwrap();
    let d = t.distance_to_face(mesh, top, dvec3(5.0, 2.0, 7.0)).unwrap();
    assert!((d - 5.0).abs() < 1e-12);
    assert_eq!(t.distance_to_face(mesh, 99, DVec3::ZERO), None);

    // A hole's rim: its middle is on the far side of the circle from its start.
    let body = Body::derived(synthetic::plate_with_hole(10.0, 2.0, 3.0, 16));
    let (mesh, t) = (body.mesh(), body.topology());
    let rim = u32::try_from(t.edges().iter().position(|e| e.closed).unwrap()).unwrap();
    let start = t.edge_points(mesh, rim).next().unwrap();
    let middle = t.edge_middle(mesh, rim).unwrap();
    assert!(
        (start.distance(middle) - 6.0).abs() < 1e-9,
        "{start} {middle}"
    );
}

#[test]
fn nothing_at_all_has_no_topology() {
    let body = Body::derived(TriMesh::default());
    assert!(body.topology().faces().is_empty());
    assert!(body.topology().edges().is_empty());
    assert_eq!(body.topology().face_of(0), None);
}

/// A level edge goes round with the level edges joined to it: the bottom of a
/// box, its four bottom edges and not the walls' upright ones; the plate's hole,
/// its rim alone. An upright edge is in no level loop.
#[test]
fn a_level_edge_goes_round_at_its_height() {
    let body = Body::derived(synthetic::cuboid(
        dvec3(0.0, 0.0, 0.0),
        dvec3(4.0, 5.0, 6.0),
    ));
    let t = body.topology();
    let points = |e: u32| t.edge_points(body.mesh(), e).collect::<Vec<_>>();
    let level_at = |e: u32, z: f64| points(e).iter().all(|p| (p.z - z).abs() < 1e-9);
    let bottom: Vec<u32> = (0..12).filter(|&e| level_at(e, 0.0)).collect();
    assert_eq!(bottom.len(), 4);
    for &e in &bottom {
        let mut round = t.level_loop(e, points, 1e-6).unwrap();
        assert_eq!(round.first(), Some(&e));
        round.sort_unstable();
        assert_eq!(round, bottom);
    }
    let upright = (0..12)
        .find(|&e| !level_at(e, 0.0) && !level_at(e, 6.0))
        .unwrap();
    assert_eq!(t.level_loop(upright, points, 1e-6), None);

    let plate = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let t = plate.topology();
    let (rim, _) = t
        .edges()
        .iter()
        .enumerate()
        .find(|(_, e)| e.closed)
        .unwrap();
    let rim = u32::try_from(rim).unwrap();
    let points = |e: u32| t.edge_points(plate.mesh(), e).collect::<Vec<_>>();
    assert_eq!(t.level_loop(rim, points, 1e-6), Some(vec![rim]));
}

/// A block shaped as a slot seen from above, 4 high: straight sides along X
/// from -5 to 5, 2 out, and round ends, its faces named: top, bottom, the two
/// sides and the two ends, so its top's edges meet without a corner.
fn rounded_bar() -> Body {
    use std::f64::consts::PI;
    let (half, r, h) = (5.0, 2.0, 4.0);
    // The outline, anticlockwise from (-5, -2), and which wall each piece is.
    let mut outline: Vec<(glam::DVec2, u32)> = Vec::new();
    for k in 0..10 {
        let x = -half + 2.0 * half * f64::from(k) / 10.0;
        outline.push((glam::dvec2(x, -r), 2));
    }
    for k in 0..16 {
        let a = -PI / 2.0 + PI * f64::from(k) / 16.0;
        outline.push((glam::dvec2(half, 0.0) + glam::DVec2::from_angle(a) * r, 4));
    }
    for k in 0..10 {
        let x = half - 2.0 * half * f64::from(k) / 10.0;
        outline.push((glam::dvec2(x, r), 3));
    }
    for k in 0..16 {
        let a = PI / 2.0 + PI * f64::from(k) / 16.0;
        outline.push((glam::dvec2(-half, 0.0) + glam::DVec2::from_angle(a) * r, 5));
    }
    let n = u32::try_from(outline.len()).unwrap();
    let mut v: Vec<DVec3> = outline.iter().map(|(p, _)| p.extend(h)).collect();
    v.extend(outline.iter().map(|(p, _)| p.extend(0.0)));
    v.push(dvec3(0.0, 0.0, h));
    v.push(dvec3(0.0, 0.0, 0.0));
    let (top, bottom) = (2 * n, 2 * n + 1);
    let mut t = Vec::new();
    let mut labels = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        t.push([top, i, j]);
        labels.push(0);
        t.push([bottom, n + j, n + i]);
        labels.push(1);
        let wall = outline.get(i as usize).map_or(2, |o| o.1);
        t.push([n + i, n + j, j]);
        t.push([n + i, j, i]);
        labels.extend([wall, wall]);
    }
    Body::with_faces(TriMesh::new(v, t).unwrap(), labels, 6).unwrap()
}

/// An edge runs on into the edges that leave its corners without turning, so
/// the slot-shaped top's four edges are one chain whichever is picked, and a
/// box's edge, turning a right angle at each corner, is a chain by itself.
#[test]
fn an_edge_runs_on_where_its_neighbours_do_not_turn() {
    let body = rounded_bar();
    let t = body.topology();
    let points = |e: u32| t.edge_points(body.mesh(), e).collect::<Vec<_>>();
    let top: Vec<u32> = (0..u32::try_from(t.edges().len()).unwrap())
        .filter(|&e| points(e).iter().all(|p| (p.z - 4.0).abs() < 1e-9))
        .collect();
    assert_eq!(top.len(), 4, "{top:?}");
    for &e in &top {
        let mut chain = t.smooth_chain(e, points, 0.2);
        assert!(chain.contains(&e));
        chain.sort_unstable();
        assert_eq!(chain, top);
    }
    let cube = Body::derived(synthetic::cuboid(DVec3::ZERO, dvec3(4.0, 5.0, 6.0)));
    let t = cube.topology();
    let points = |e: u32| t.edge_points(cube.mesh(), e).collect::<Vec<_>>();
    for e in 0..12 {
        assert_eq!(t.smooth_chain(e, points, 0.2), vec![e]);
    }
}

/// A placed body is moved, turned and scaled as a whole, keeping its faces'
/// numbers; mirrored, its faces still face out; and placed again, it is placed
/// from where its file put it, not from where it was.
#[test]
fn a_placed_body_keeps_its_faces() {
    use glam::{DAffine3, DQuat};
    let body = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let turn = DAffine3::from_scale_rotation_translation(
        DVec3::splat(2.0),
        DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
        dvec3(100.0, 0.0, 10.0),
    );
    let placed = body.placed(turn).unwrap();
    assert_eq!(placed.placement(), turn);
    let (a, b) = (body.topology(), placed.topology());
    assert_eq!(
        a.triangle_faces(),
        b.triangle_faces(),
        "the faces keep their numbers"
    );
    assert_eq!(a.edges().len(), b.edges().len());
    assert!(
        has_plane(b, dvec3(0.0, 0.0, 1.0), 20.0),
        "the top, at 2 x 5 + 10"
    );
    assert!(has_plane(b, dvec3(0.0, 1.0, 0.0), 40.0), "+X turned to +Y");
    let rim = b
        .edges()
        .iter()
        .find_map(|e| match e.kind {
            EdgeKind::Circle(c) if c.center.z > 15.0 => Some(c),
            _ => None,
        })
        .unwrap();
    assert!((rim.radius - 8.0).abs() < 1e-9, "{}", rim.radius);
    assert!(
        rim.center.distance(dvec3(100.0, 0.0, 20.0)) < 1e-9,
        "{}",
        rim.center
    );

    let mirrored = placed
        .placed(DAffine3::from_scale(dvec3(-1.0, 1.0, 1.0)))
        .unwrap();
    let m = mirrored.topology();
    assert!(
        has_plane(m, dvec3(0.0, 0.0, 1.0), 5.0),
        "placed from the file"
    );
    assert!(
        has_plane(m, dvec3(1.0, 0.0, 0.0), 20.0),
        "-X mirrored, facing out"
    );
    assert!(has_plane(m, dvec3(-1.0, 0.0, 0.0), 20.0));
    assert_eq!(a.triangle_faces(), m.triangle_faces());
}

/// The plate with its hole as a kernel would give it: its faces the file's, with
/// the planes and the cylinder they lie on, and the lines and circles its edges
/// run along, here taken from the fit, which is exact on this mesh.
fn plate_with_exact() -> Body {
    let derived = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let t = derived.topology();
    let count = u32::try_from(t.faces().len()).unwrap();
    let body =
        Body::with_faces(derived.mesh().clone(), t.triangle_faces().to_vec(), count).unwrap();
    let t = body.topology();
    let surfaces = t
        .faces()
        .iter()
        .map(|f| {
            Some(match f.kind {
                FaceKind::Plane { normal, offset } => FaceSurface::Plane {
                    origin: normal * offset,
                    normal,
                },
                FaceKind::Curved => FaceSurface::Cylinder {
                    origin: DVec3::ZERO,
                    axis: DVec3::Z,
                    radius: 4.0,
                    facing: Facing::Toward,
                },
            })
        })
        .collect();
    let mut curves = Vec::new();
    let mut sides = Vec::new();
    for (i, e) in t.edges().iter().enumerate() {
        let i = u32::try_from(i).unwrap();
        let points: Vec<DVec3> = t.edge_points(body.mesh(), i).collect();
        let (first, last) = (*points.first().unwrap(), *points.last().unwrap());
        curves.push(match e.kind {
            EdgeKind::Line => ExactCurve::Line {
                origin: first,
                direction: (last - first).normalize(),
            },
            EdgeKind::Circle(c) => ExactCurve::Circle {
                center: c.center,
                axis: c.normal,
                radius: c.radius,
            },
            EdgeKind::Curve => unreachable!("the plate has no other curve"),
        });
        let n = e.points.len();
        let count = if e.closed { n } else { n - 1 };
        for k in 0..count {
            let (a, b) = (e.points[k], e.points[(k + 1) % n]);
            sides.push(([a.min(b), a.max(b)], i));
        }
    }
    body.with_exact(ExactShapes {
        surfaces,
        curves,
        sides,
    })
    .unwrap()
}

/// Each face and edge's exact shape, checked against where the body is: every
/// plane the face's own fitted plane, facing out the way its triangles do, the
/// hole a bore `radius` across about `axis` through `hole`, its rims full
/// circles, and every line piece from the edge's first point to its last.
fn exact_matches_where_it_is(body: &Body, hole: DVec3, axis: DVec3, radius: f64) {
    let t = body.topology();
    for (i, f) in t.faces().iter().enumerate() {
        match (f.kind, f.surface.unwrap()) {
            (FaceKind::Plane { normal, offset }, FaceSurface::Plane { origin, normal: n }) => {
                assert!(
                    (n - normal).length() < 1e-9,
                    "face {i}: {n} against {normal}"
                );
                assert!((n.dot(origin) - offset).abs() < 1e-9, "face {i}");
            }
            (
                FaceKind::Curved,
                FaceSurface::Cylinder {
                    origin,
                    axis: a,
                    radius: r,
                    facing,
                },
            ) => {
                assert!((a - axis).length() < 1e-9, "{a}");
                assert!((origin - hole).cross(axis).length() < 1e-9, "{origin}");
                assert!((r - radius).abs() < 1e-9, "{r}");
                assert_eq!(facing, Facing::Toward);
            }
            other => unreachable!("face {i}: {other:?}"),
        }
    }
    let mut rims = 0;
    for (i, e) in t.edges().iter().enumerate() {
        let points: Vec<DVec3> = t
            .edge_points(body.mesh(), u32::try_from(i).unwrap())
            .collect();
        let pieces = e.curves.as_ref().unwrap();
        match (e.kind, pieces.as_slice()) {
            (EdgeKind::Line, [EdgeCurve::Line { start, end }]) => {
                assert!(start.distance(points[0]) < 1e-9, "edge {i}");
                assert!(end.distance(*points.last().unwrap()) < 1e-9, "edge {i}");
            }
            (EdgeKind::Circle(c), [EdgeCurve::Arc(arc)]) => {
                rims += 1;
                assert!(arc.full() && c.full, "edge {i}");
                assert!((arc.radius - radius).abs() < 1e-9, "edge {i}");
                assert!(arc.center.distance(c.center) < 1e-9, "edge {i}");
                assert!((arc.axis - axis).length() < 1e-9, "edge {i}");
                assert!(arc.start.distance(points[0]) < 1e-9, "edge {i}");
            }
            other => unreachable!("edge {i}: {other:?}"),
        }
    }
    assert_eq!(rims, 2);
}

/// What a kernel gives goes on the faces and edges, beside the fit and changing
/// nothing of it; a mesh with no kernel has the fit alone.
#[test]
fn exact_shapes_go_on_the_faces_and_edges() {
    let body = plate_with_exact();
    exact_matches_where_it_is(&body, DVec3::ZERO, DVec3::Z, 4.0);
    let derived = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let (a, b) = (derived.topology(), body.topology());
    assert_eq!(a.edges().len(), b.edges().len());
    for (x, y) in a.edges().iter().zip(b.edges()) {
        assert_eq!((&x.points, x.kind), (&y.points, y.kind));
        assert_eq!(x.curves, None);
    }
    assert!(a.faces().iter().all(|f| f.surface.is_none()));
    assert!(derived.exact().is_none());
}

/// Placed by a turn, a scale the same every way and a mirror, the exact shapes
/// move with the body; stretched, it has none and the fit alone; placed back,
/// it has them again.
#[test]
fn exact_shapes_move_with_a_placement_that_keeps_shapes() {
    use glam::{DAffine3, DQuat};
    let body = plate_with_exact();
    let turn = DAffine3::from_scale_rotation_translation(
        DVec3::splat(2.0),
        DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
        dvec3(100.0, 0.0, 10.0),
    );
    // The hole's axis, Z, turned to -Y, which an axis gives as +Y.
    let placed = body.placed(turn).unwrap();
    exact_matches_where_it_is(&placed, dvec3(100.0, 0.0, 10.0), DVec3::Y, 8.0);
    let mirrored = DAffine3::from_scale(dvec3(-1.0, 1.0, 1.0)) * turn;
    let placed = body.placed(mirrored).unwrap();
    exact_matches_where_it_is(&placed, dvec3(-100.0, 0.0, 10.0), DVec3::Y, 8.0);

    let stretched = body
        .placed(DAffine3::from_scale(dvec3(1.0, 1.0, 2.0)))
        .unwrap();
    let t = stretched.topology();
    assert!(t.faces().iter().all(|f| f.surface.is_none()));
    assert!(t.edges().iter().all(|e| e.curves.is_none()));
    assert!(
        t.edges()
            .iter()
            .any(|e| matches!(e.kind, EdgeKind::Circle(_))),
        "the fit still stands"
    );
    assert_eq!(stretched.exact(), body.exact());
    let back = stretched.placed(DAffine3::IDENTITY).unwrap();
    assert_eq!(back.topology(), body.topology());
}

#[test]
fn exact_shapes_that_do_not_fit_the_body_are_refused() {
    let body = plate_with_exact();
    let exact = body.exact().unwrap().clone();
    let faces = body.topology().faces().len();
    let mut short = exact.clone();
    short.surfaces.pop();
    assert_eq!(
        body.clone().with_exact(short),
        Err(TopologyError::SurfaceCount {
            surfaces: faces - 1,
            faces
        })
    );
    let curves = u32::try_from(exact.curves.len()).unwrap();
    let mut past = exact.clone();
    past.sides[0].1 = curves;
    assert!(matches!(
        body.clone().with_exact(past),
        Err(TopologyError::SideCurve { curve, .. }) if curve == curves
    ));
    let mut twice = exact.clone();
    let again = twice.sides[0];
    twice.sides.push(again);
    assert!(matches!(
        body.clone().with_exact(twice),
        Err(TopologyError::SideCurve { side, .. }) if side == again.0
    ));
    let mut backwards = exact;
    let [a, b] = backwards.sides[0].0;
    backwards.sides[0].0 = [b, a];
    assert!(matches!(
        body.with_exact(backwards),
        Err(TopologyError::SideCurve { .. })
    ));
}

/// How long placing a body of a million triangles again takes: what the app
/// does on its window thread to draw a model moved before the exact one
/// comes. A measurement, run by hand in a release build:
/// `cargo test --release -p camcraft-geom --lib placing_a_million -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn placing_a_million_triangles_timed() {
    let (w, h) = (1000u32, 500u32);
    let mut vertices = Vec::new();
    for j in 0..=h {
        for i in 0..=w {
            let (x, y) = (f64::from(i) * 0.1, f64::from(j) * 0.1);
            vertices.push(dvec3(x, y, (x * 0.3).sin() * (y * 0.2).cos()));
        }
    }
    let at = |i: u32, j: u32| j * (w + 1) + i;
    let mut triangles = Vec::new();
    for j in 0..h {
        for i in 0..w {
            triangles.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            triangles.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    let mesh = TriMesh::new(vertices, triangles).unwrap();
    let body = Body::derived(mesh);
    let to = DAffine3::from_rotation_translation(
        glam::DQuat::from_rotation_z(0.5),
        dvec3(10.0, 5.0, 0.0),
    );
    for _ in 0..3 {
        let start = std::time::Instant::now();
        let placed = body.placed(to).unwrap();
        let took = start.elapsed();
        println!(
            "placed {} triangles in {:.1} ms",
            placed.mesh().len(),
            took.as_secs_f64() * 1e3
        );
    }
}
