use std::collections::HashSet;

use super::*;
use glam::{DVec2, dvec3};

/// A `w` by `h` rectangle with its front-left corner at the origin.
fn rect(w: f64, h: f64) -> Region {
    Region::rectangle(DVec2::ZERO, DVec2::new(w, h))
}

fn stand(degrees: f64, x: f64, y: f64) -> Stand {
    Stand {
        turn: Turn::from_degrees(degrees).unwrap(),
        offset: dvec3(x, y, 0.0),
    }
}

/// A stand turns a point about Z, then moves it, up or down too; a direction
/// is only turned. A quarter turn is exact, and no stand leaves a point as it
/// was, bits and all.
#[test]
fn a_stand_turns_then_moves() {
    let s = stand(90.0, 10.0, -0.5);
    assert_eq!(s.point(dvec3(1.0, 2.0, 3.0)), dvec3(8.0, 0.5, 3.0));
    assert_eq!(s.direction(dvec3(1.0, 2.0, 3.0)), dvec3(-2.0, 1.0, 3.0));
    let seated = Stand {
        offset: dvec3(10.0, -0.5, -18.0),
        ..s
    };
    assert_eq!(seated.point(dvec3(1.0, 2.0, 3.0)), dvec3(8.0, 0.5, -15.0));
    assert_eq!(
        seated.direction(dvec3(1.0, 2.0, 3.0)),
        dvec3(-2.0, 1.0, 3.0)
    );
    let only_raised = Stand {
        offset: dvec3(0.0, 0.0, 2.0),
        ..Stand::NONE
    };
    assert!(!only_raised.is_none());
    assert_eq!(
        only_raised.point(dvec3(1.0, 2.0, 3.0)),
        dvec3(1.0, 2.0, 5.0)
    );
    // Seen from above, a move up or down is no move.
    assert_eq!(seated.region(&rect(2.0, 1.0)), s.region(&rect(2.0, 1.0)));
    let odd = dvec3(-0.0, f64::INFINITY, -0.0);
    let back = Stand::NONE.point(odd);
    assert_eq!(back.x.to_bits(), odd.x.to_bits());
    assert_eq!(back.y, f64::INFINITY);
    assert_eq!(back.z.to_bits(), odd.z.to_bits());
    let only_moved = stand(0.0, 1.0, 0.0).direction(odd);
    assert_eq!(only_moved.x.to_bits(), odd.x.to_bits());
    assert!(Stand::default().is_none() && !s.is_none());

    // The outline turned and moved as each of its points is.
    let square = rect(2.0, 1.0);
    let moved = s.region(&square);
    for (a, b) in square.rings()[0]
        .points()
        .iter()
        .zip(moved.rings()[0].points())
    {
        assert_eq!(s.point(a.extend(0.0)).truncate(), *b);
    }
}

/// Undoing a stand brings a point back: exactly at a quarter turn, to within
/// rounding at any other, and no stand leaves it as it was, bits and all.
#[test]
fn a_stand_undone_brings_a_point_back() {
    let p = dvec3(1.0, 2.0, 3.0);
    let quarter = Stand {
        offset: dvec3(10.0, -0.5, -18.0),
        ..stand(90.0, 0.0, 0.0)
    };
    assert_eq!(quarter.undo_point(quarter.point(p)), p);
    let free = stand(23.0, 4.0, 5.0);
    assert!(free.undo_point(free.point(p)).distance(p) < 1e-12);
    let odd = dvec3(-0.0, f64::INFINITY, -0.0);
    let back = Stand::NONE.undo_point(odd);
    assert_eq!(back.x.to_bits(), odd.x.to_bits());
    assert_eq!(back.y, f64::INFINITY);
}

/// Stands are equal and hash alike by their turns and their offsets' bits,
/// up and down as well as across.
#[test]
fn stands_are_keys() {
    let raised = |z: f64| Stand {
        offset: dvec3(1.0, 2.0, z),
        ..stand(90.0, 0.0, 0.0)
    };
    let set: HashSet<Stand> = [
        stand(90.0, 1.0, 2.0),
        stand(450.0, 1.0, 2.0),
        stand(90.0, 1.0, 2.000_000_000_001),
        raised(0.0),
        raised(-18.0),
        raised(-18.0),
        Stand::NONE,
    ]
    .into_iter()
    .collect();
    assert_eq!(set.len(), 4);
    assert_ne!(raised(-18.0), raised(-18.000_000_000_001));
}
