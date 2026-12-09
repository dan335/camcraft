use glam::{DVec3, dvec3};

use super::*;

/// Where `t` sends direction `n`.
fn turned(t: &Transform, n: DVec3) -> DVec3 {
    t.matrix().transform_vector3(n).normalize()
}

/// Every direction along an axis turns up in whole quarter turns, exactly,
/// with no turn about Z.
#[test]
fn a_direction_along_an_axis_turns_up_in_quarter_turns() {
    for (n, want) in [
        (DVec3::Z, [0.0, 0.0, 0.0]),
        (-DVec3::Z, [180.0, 0.0, 0.0]),
        (DVec3::Y, [90.0, 0.0, 0.0]),
        (-DVec3::Y, [-90.0, 0.0, 0.0]),
        (DVec3::X, [0.0, -90.0, 0.0]),
        (-DVec3::X, [0.0, 90.0, 0.0]),
    ] {
        let r = rotation_up(n).unwrap();
        assert_eq!(r, want, "{n}");
        assert!(
            r.iter().all(|a| !(a.is_sign_negative() && *a == 0.0)),
            "{n}: -0"
        );
        let t = Transform {
            rotation: r,
            ..Transform::default()
        };
        assert!(turned(&t, n).distance(DVec3::Z) < 1e-12, "{n}");
    }
}

/// A normal a hair off an axis, as a file or a fit gives one, is the axis.
#[test]
fn a_hair_off_an_axis_is_on_it() {
    assert_eq!(
        rotation_up(dvec3(1e-12, -3e-13, 1.0)).unwrap(),
        [0.0, 0.0, 0.0]
    );
    assert_eq!(
        rotation_up(dvec3(-1.0, 2e-12, -1e-12)).unwrap(),
        [0.0, 90.0, 0.0]
    );
}

/// A direction off every axis turns up, by a turn about X and one about Y.
#[test]
fn a_general_direction_turns_up() {
    for n in [
        dvec3(1.0, 2.0, 3.0),
        dvec3(-0.3, 0.7, -0.2),
        dvec3(0.0, -1.0, 1.0),
        dvec3(5.0, 0.0, -1.0),
    ] {
        let r = rotation_up(n).unwrap();
        assert_eq!(r[2], 0.0, "{n}");
        let t = Transform {
            rotation: r,
            ..Transform::default()
        };
        assert!(
            turned(&t, n.normalize()).distance(DVec3::Z) < 1e-12,
            "{n}: {r:?}"
        );
    }
    // Half way between up and +Y is an eighth of a turn, exactly.
    assert_eq!(rotation_up(dvec3(0.0, 1.0, 1.0)).unwrap(), [45.0, 0.0, 0.0]);
    assert_eq!(rotation_up(DVec3::ZERO), None);
    assert_eq!(rotation_up(DVec3::NAN), None);
}

/// The corners of a board 100 by 40 by 18 with its low corner at (500, 200,
/// 30), far from its file's origin.
fn board() -> Vec<DVec3> {
    let lo = dvec3(500.0, 200.0, 30.0);
    let size = dvec3(100.0, 40.0, 18.0);
    (0..8)
        .map(|k| {
            lo + size
                * dvec3(
                    f64::from(k & 1),
                    f64::from((k >> 1) & 1),
                    f64::from((k >> 2) & 1),
                )
        })
        .collect()
}

/// The box round `points` placed by `t`.
fn placed(t: &Transform, points: &[DVec3]) -> (DVec3, DVec3) {
    bounds(t.matrix(), points).unwrap()
}

/// A board turned onto its side stays where it was: its box's centre keeps
/// its X and Y, its lowest point its height, from wherever it was placed.
#[test]
fn a_part_turned_up_stays_where_it_was() {
    let points = board();
    let at = Transform {
        position: [10.0, -20.0, 5.0],
        rotation: [0.0, 0.0, 30.0],
        scale: [1.0; 3],
    };
    let (lo, hi) = placed(&at, &points);
    // Its front face, -Y, up: it stands 40 tall.
    let t = turned_up(&at, -DVec3::Y, &points, true).unwrap();
    assert_eq!(t.rotation, [-90.0, 0.0, 0.0]);
    let (new_lo, new_hi) = placed(&t, &points);
    let centre = |lo: DVec3, hi: DVec3| (lo + hi) / 2.0;
    assert!((centre(lo, hi).truncate() - centre(new_lo, new_hi).truncate()).length() < 1e-6);
    assert!((new_lo.z - lo.z).abs() < 1e-6);
    assert!((new_hi.z - new_lo.z - 40.0).abs() < 1e-9);
    // On a sheet, which places it, only its rotation changes.
    let sheet = turned_up(&Transform::default(), DVec3::X, &points, false).unwrap();
    assert_eq!(sheet.position, [0.0; 3]);
    assert_eq!(sheet.rotation, [0.0, -90.0, 0.0]);
}

/// A model stretched turns the face's normal as stretched, so the face is
/// level after: a slope of a box twice as long in X leans half as far.
#[test]
fn a_scaled_model_turns_its_face_level() {
    let points = board();
    let t = Transform {
        scale: [2.0, 1.0, 1.0],
        ..Transform::default()
    };
    // A face whose normal leans 45° towards +X in the file.
    let n = dvec3(1.0, 0.0, 1.0);
    let up = turned_up(&t, n, &points, true).unwrap();
    // A direction in the face, as placed, is level.
    let along = up.matrix().transform_vector3(dvec3(1.0, 0.0, -1.0));
    assert!(along.z.abs() < 1e-12, "{along}");
}
