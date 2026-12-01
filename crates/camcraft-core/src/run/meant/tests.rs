use super::*;
use camcraft_geom::synthetic;
use glam::dvec2;

/// The area of every triangle of `mesh`, added up.
fn area(mesh: &TriMesh) -> f64 {
    (0..mesh.len())
        .map(|i| {
            let [a, b, c] = mesh.triangle(i).unwrap();
            (b - a).cross(c - a).length() * 0.5
        })
        .sum()
}

/// The 10 mm cube about the origin in X and Y, from 0 to 10.
fn cube() -> TriMesh {
    synthetic::cuboid(dvec3(-5.0, -5.0, 0.0), dvec3(5.0, 5.0, 10.0))
}

/// A chamfer 1 mm wide at 45° along the cube's top edge at X5, the edge
/// picked a millimetre past the cube's ends, the part on its left.
fn edge_bevel() -> Bevel {
    Bevel {
        points: vec![dvec3(5.0, -6.0, 10.0), dvec3(5.0, 6.0, 10.0)],
        closed: false,
        part_on_left: true,
        width: 1.0,
        rise: 1.0,
        reach: 2.0,
    }
}

/// A chamfer along one edge takes off the top a strip the width across, off
/// the wall a strip the width down, and off each end the triangle between:
/// 10, 10 and a half each, but for the hair above the flank it stops short
/// by, a micron, over 20 mm of strips.
#[test]
fn a_bevel_carves_its_chamfer_off_the_edge() {
    let cut = Declared::Bevel(edge_bevel());
    let carved = carved(&cube(), &cut.pieces(0.01)).unwrap();
    assert!((area(&cube()) - 600.0).abs() < 1e-9);
    let left = area(&carved) - 579.0;
    assert!(left > 0.0 && left < 21.0 * HAIR * 1.1, "{left}");
}

/// What a bevel's pieces take is what it declares, to a hair, and what it
/// declares is taken, but for a quarter of the tolerance round a corner: a
/// square outline with the part inside it, whose corners the strips meet
/// at, and a square pocket's rim with the part outside it, whose corners
/// the cones turn round.
#[test]
fn a_bevels_pieces_take_what_it_declares() {
    let tolerance = 0.01;
    for part_on_left in [true, false] {
        let b = Bevel {
            points: vec![
                dvec3(-5.0, -5.0, 10.0),
                dvec3(5.0, -5.0, 10.0),
                dvec3(5.0, 5.0, 10.0),
                dvec3(-5.0, 5.0, 10.0),
            ],
            closed: true,
            part_on_left,
            width: 1.0,
            rise: 1.0,
            reach: 2.5,
        };
        let pieces = Declared::Bevel(b.clone()).pieces(tolerance);
        let mut taken = 0;
        let mut seed = 7u64;
        for _ in 0..20_000 {
            let mut next = || {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                f64::from(u32::try_from(seed >> 40).unwrap()) / f64::from(1u32 << 24)
            };
            let p = dvec3(next() * 18.0 - 9.0, next() * 18.0 - 9.0, next() * 6.0 + 7.0);
            let held = pieces.iter().any(|piece| piece.holds(p));
            let meant = b.height_at(p.truncate());
            // How far outside the square: on its edge, to the tolerance its
            // points are from the edge, either side is the part's.
            let outside = (p.x.abs() - 5.0).max(p.y.abs() - 5.0);
            let beside = if part_on_left { outside } else { -outside };
            if held {
                taken += 1;
                assert!(
                    meant.is_some_and(|h| p.z > h) || (0.0..=tolerance).contains(&beside),
                    "{p} taken, but not meant: {meant:?}"
                );
            } else if let Some(h) = meant {
                // How far across from the edge, which the flank's line says;
                // the reach's circle round a corner is planes inside it.
                let across = (h - 10.0) / b.rise + b.width;
                let corner = [-5.0, 5.0]
                    .iter()
                    .flat_map(|&x| [-5.0, 5.0].map(move |y| dvec2(x, y)))
                    .map(|c| c.distance(p.truncate()))
                    .fold(f64::INFINITY, f64::min);
                let at_corner = corner <= b.reach + tolerance;
                if across < b.reach - tolerance {
                    let slack = if at_corner { 0.25 * tolerance } else { 1e-6 };
                    assert!(
                        p.z <= h + slack + 1e-9,
                        "{p} is meant cut, to {h}, but left"
                    );
                }
            }
        }
        assert!(taken > 100, "{taken}");
    }
}

/// A thread takes the hole's wall out to its reach, from its bottom to its
/// top: here the top face round a hole that is not there, a disc 2 mm round,
/// to the quarter of the tolerance the circle's planes stray.
#[test]
fn a_thread_carves_its_reach_out_of_the_top() {
    let cut = Declared::Thread(Threaded {
        at: DVec2::ZERO,
        hole: 0.0,
        reach: 2.0,
        bottom: 5.0,
        top: 10.0,
    });
    let carved = carved(&cube(), &cut.pieces(0.01)).unwrap();
    let gone = 600.0 - area(&carved);
    let disc = std::f64::consts::PI * 4.0;
    assert!(
        gone <= disc && gone > disc - 2.0 * std::f64::consts::PI * 2.0 * 0.0025,
        "{gone}"
    );
}
