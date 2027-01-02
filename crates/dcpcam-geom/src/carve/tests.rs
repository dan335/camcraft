use super::*;
use crate::synthetic;
use glam::{dvec2, dvec3};

/// The area of every triangle of `mesh`, added up.
fn total_area(mesh: &TriMesh) -> f64 {
    (0..mesh.len())
        .map(|i| {
            let [a, b, c] = mesh.triangle(i).unwrap();
            (b - a).cross(c - a).length() * 0.5
        })
        .sum()
}

/// The box `lo` to `hi` seen from above, from `bottom` up, as a piece.
fn column(lo: DVec2, hi: DVec2, bottom: f64) -> Piece {
    Piece::new(
        vec![
            (dvec3(-1.0, 0.0, 0.0), -lo.x),
            (dvec3(1.0, 0.0, 0.0), hi.x),
            (dvec3(0.0, -1.0, 0.0), -lo.y),
            (dvec3(0.0, 1.0, 0.0), hi.y),
            (dvec3(0.0, 0.0, -1.0), -bottom),
        ],
        (lo, hi),
    )
}

/// A square hole carved out of a plane leaves the plane less the square,
/// and nothing of it inside the square.
#[test]
fn a_column_carves_a_square_out_of_a_plane() {
    let plane = synthetic::plane(0.0, 5.0);
    let piece = column(dvec2(-1.0, -2.0), dvec2(1.0, 2.0), -1.0);
    let carved = carved(&plane, std::slice::from_ref(&piece)).unwrap();
    assert!((total_area(&carved) - (100.0 - 8.0)).abs() < 1e-9);
    for i in 0..carved.len() {
        let [a, b, c] = carved.triangle(i).unwrap();
        let centre = (a + b + c) / 3.0;
        assert!(!piece.holds(centre), "{centre} is left inside");
    }
}

/// A piece that is above the surface, or beside it, takes nothing.
#[test]
fn a_piece_clear_of_the_surface_takes_nothing() {
    let plane = synthetic::plane(0.0, 5.0);
    let above = column(dvec2(-1.0, -1.0), dvec2(1.0, 1.0), 0.5);
    let beside = column(dvec2(6.0, 6.0), dvec2(8.0, 8.0), -1.0);
    let carved = carved(&plane, &[above, beside]).unwrap();
    assert!((total_area(&carved) - 100.0).abs() < 1e-9);
    assert!(carved.len() >= plane.len());
}

/// A corner of a box carved away: its top and two of its sides lose what is
/// inside the piece, and the rest is as it was; the carved mesh is the box's
/// surface less a 1 by 1 square off the top and a 1 by 1 square off each
/// side the piece reaches.
#[test]
fn a_corner_of_a_box_is_carved_off() {
    let cube = synthetic::cuboid(dvec3(0.0, 0.0, 0.0), dvec3(4.0, 4.0, 4.0));
    let piece = column(dvec2(3.0, 3.0), dvec2(5.0, 5.0), 3.0);
    let carved = carved(&cube, &[piece]).unwrap();
    assert!((total_area(&cube) - 96.0).abs() < 1e-9);
    assert!((total_area(&carved) - (96.0 - 3.0)).abs() < 1e-9);
}

/// Two pieces that overlap take their union once.
#[test]
fn overlapping_pieces_take_their_union() {
    let plane = synthetic::plane(0.0, 5.0);
    let a = column(dvec2(-2.0, -1.0), dvec2(1.0, 1.0), -1.0);
    let b = column(dvec2(-1.0, -1.0), dvec2(2.0, 1.0), -1.0);
    let carved = carved(&plane, &[a, b]).unwrap();
    assert!((total_area(&carved) - (100.0 - 8.0)).abs() < 1e-9);
}
