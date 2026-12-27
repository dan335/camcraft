use super::*;
use crate::topology::{Body, FaceKind};
use glam::dvec3;

/// `mesh` closed, every edge walked once each way, and of the volume its
/// `pieces` are worked out to have.
fn is_whole(mesh: &TriMesh, pieces: &[Piece]) {
    let v = mesh.vertices();
    let mut edges = BTreeSet::new();
    let mut volume = 0.0;
    for t in mesh.triangles() {
        for k in 0..3 {
            assert!(edges.insert((t[k], t[(k + 1) % 3])), "walked twice: {t:?}");
        }
        let [a, b, c] = t.map(|i| v[i as usize]);
        volume += a.dot(b.cross(c)) / 6.0;
    }
    assert!(!edges.is_empty(), "nothing made");
    assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))), "open");
    let worked_out: f64 = pieces.iter().map(Piece::volume).sum();
    assert!(
        (volume - worked_out).abs() < 1e-6 * worked_out,
        "{volume} {worked_out}"
    );
}

/// A piece standing past another both above it and below it, and a gap
/// between them seen through: walls on both sides of each.
#[test]
fn a_solid_is_closed_whatever_stands_beside_what() {
    let square = |x: f64| -> Vec<DVec2> {
        [(0.0, 0.0), (4.0, 0.0), (4.0, 5.0), (0.0, 5.0)]
            .map(|(a, b)| dvec2(a + x, b))
            .to_vec()
    };
    let piece = |x: f64, floor: f64, top: f64| Piece {
        outline: square(x),
        holes: Vec::new(),
        floor,
        top,
    };
    let pieces = [
        piece(0.0, 1.0, 6.0),
        piece(4.0, 2.0, 3.0),
        piece(8.0, 0.0, 2.5),
    ];
    let mesh = solid(&pieces);
    is_whole(&mesh, &pieces);
    assert_eq!(mesh.bounds().unwrap().max, dvec3(12.0, 5.0, 6.0));
}

/// The nook is closed, of the size it says, and each of its named points is
/// on a flat face of its own, facing up.
#[test]
fn the_nook_is_as_it_says() {
    let mesh = nook::mesh();
    is_whole(&mesh, &nook::pieces());
    let bounds = mesh.bounds().unwrap();
    assert_eq!(
        (bounds.min, bounds.max),
        (dvec3(2.3, 1.7, 0.0), dvec3(48.3, 33.7, 11.0))
    );
    let body = Body::derived(mesh);
    let named = [
        nook::TOP,
        nook::POCKET_FLOOR,
        nook::ISLAND_TOP,
        nook::NOTCH_FLOOR,
    ];
    let faces: BTreeSet<_> = named.iter().map(|&p| face_at(&body, p)).collect();
    assert_eq!(faces.len(), named.len(), "each a face of its own");
}

/// The plate is closed, of the size it says, its hole one round wall and its
/// ledge facing down.
#[test]
fn the_plate_is_as_it_says() {
    let mesh = plate::mesh();
    is_whole(&mesh, &plate::pieces());
    let bounds = mesh.bounds().unwrap();
    assert_eq!(
        (bounds.min, bounds.max),
        (dvec3(-22.0, -14.0, 0.0), dvec3(22.0, 14.0, 9.0))
    );
    let body = Body::derived(mesh);
    face_at(&body, plate::TOP);
    let (mesh, topology) = (body.mesh(), body.topology());
    let on = |p: DVec3| {
        let near = |f: &u32| topology.distance_to_face(mesh, *f, p).unwrap() < 1e-6;
        (0..topology.faces().len() as u32).find(near).unwrap()
    };
    let ledge = topology.face(on(plate::LEDGE)).unwrap().kind;
    assert!(matches!(ledge, FaceKind::Plane { normal, .. } if normal.z < -0.999));
    // Straight across the hole.
    let across = 2.0 * dvec3(-6.3, -5.2, 4.5) - plate::HOLE_WALL;
    assert_eq!(on(plate::HOLE_WALL), on(across));
}

/// The one flat face of `body` facing up that `p` is on.
fn face_at(body: &Body, p: DVec3) -> u32 {
    let (mesh, topology) = (body.mesh(), body.topology());
    let on: Vec<u32> = (0..topology.faces().len() as u32)
        .filter(|&f| topology.distance_to_face(mesh, f, p).unwrap() < 1e-9)
        .collect();
    let [f] = on[..] else {
        panic!("{p} is on {on:?}");
    };
    let kind = &topology.face(f).unwrap().kind;
    assert!(
        matches!(kind, FaceKind::Plane { normal, .. } if normal.z > 0.999),
        "{p} is on {kind:?}"
    );
    f
}
