use super::*;
use glam::dvec2;

fn rim(edge: u32, centre: DVec3, radius: f64) -> Chain {
    let points = (0..16)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 16.0;
            centre + dvec3(radius * a.cos(), radius * a.sin(), 0.0)
        })
        .collect();
    Chain {
        model: "plate".into(),
        copy: 0,
        edge,
        points,
        closed: true,
        ends: None,
    }
}

fn fit(c: &Chain) -> Option<(DVec3, f64)> {
    let n = c.points.len() as f64;
    let centre = c.points.iter().copied().sum::<DVec3>() / n;
    Some((centre, c.points[0].distance(centre)))
}

/// A rim alone goes down to the bottom given for it: its own hole's, or the
/// operation's.
#[test]
fn a_rim_alone_is_drilled_to_the_bottom_given_for_it() {
    let got = holes(
        &[rim(1, dvec3(5.0, 5.0, 10.0), 3.0)],
        fit,
        |_| (-1.0, false),
        0.01,
    )
    .unwrap();
    assert_eq!(got.len(), 1);
    assert!(got[0].at.distance(dvec2(5.0, 5.0)) < 1e-9);
    assert_eq!((got[0].top, got[0].bottom), (10.0, -1.0));
    assert!((got[0].radius - 3.0).abs() < 1e-9);
}

/// Both rims of one hole make one hole, from the top one to the bottom one.
#[test]
fn both_rims_of_a_hole_set_its_depth() {
    let got = holes(
        &[
            rim(1, dvec3(0.0, 0.0, 4.0), 2.0),
            rim(2, dvec3(20.0, 0.0, 10.0), 2.0),
            rim(3, dvec3(0.0, 0.0, 10.0), 2.0),
        ],
        fit,
        |_| (-5.0, false),
        0.01,
    )
    .unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!((got[0].top, got[0].bottom), (10.0, 4.0));
    assert_eq!((got[1].top, got[1].bottom), (10.0, -5.0));
}

/// Two rims of one axis at one height, a counterbore's floor's two edges,
/// are one rim: drilled from there to the lower of the bottoms given for them,
/// the small hole's below the floor rather than the counterbore's wall's.
#[test]
fn rims_at_one_height_are_drilled_to_the_bottom_asked_for() {
    let got = holes(
        &[
            rim(1, dvec3(0.0, 0.0, 7.0), 5.0),
            rim(2, dvec3(0.0, 0.0, 7.0), 2.0),
        ],
        fit,
        |c| {
            if c.edge == 2 {
                (-1.0, false)
            } else {
                (3.0, false)
            }
        },
        0.01,
    )
    .unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].top, got[0].bottom), (7.0, -1.0));
    assert!((got[0].radius - 5.0).abs() < 1e-9);
}

#[test]
fn what_is_not_a_hole_is_said() {
    assert_eq!(
        holes(&[], fit, |_| (0.0, false), 0.01),
        Err(HoleError::NothingPicked)
    );
    let square = rim(4, dvec3(0.0, 0.0, 5.0), 2.0);
    assert!(matches!(
        holes(
            std::slice::from_ref(&square),
            |_| None,
            |_| (0.0, false),
            0.01
        ),
        Err(HoleError::NotRound { edge: 4, .. })
    ));
    let mut tilted = square;
    tilted.points[3].z += 1.0;
    assert!(matches!(
        holes(&[tilted], fit, |_| (0.0, false), 0.01),
        Err(HoleError::NotVertical { .. })
    ));
    assert!(matches!(
        holes(
            &[rim(5, dvec3(0.0, 0.0, 5.0), 2.0)],
            fit,
            |_| (6.0, false),
            0.01
        ),
        Err(HoleError::NoDepth { .. })
    ));
}

/// Pecks go down by their depth each time, back out to the R plane between,
/// and come back to just above where the last one stopped.
#[test]
fn pecks_back_out_between() {
    let hole = Hole {
        at: dvec2(1.0, 2.0),
        top: 10.0,
        start: 10.0,
        bottom: 4.0,
        radius: 3.0,
        through: false,
    };
    let params = DrillParams {
        peck: Some(2.5),
        by_depth: None,
        feed: 200.0,
        retract_feed: 1000.0,
    };
    let path = drill(&[hole], &params).unwrap();
    let downs: Vec<f64> = path
        .moves()
        .windows(2)
        .filter(|w| w[1].role == MoveRole::Retract)
        .map(|w| w[0].to.z)
        .collect();
    assert_eq!(downs, [7.5, 5.0, 4.0]);
    let lowest = path.moves().iter().map(|m| m.to.z).fold(f64::MAX, f64::min);
    assert_eq!(lowest, 4.0);
    assert_eq!(path.end().unwrap().z, 12.0, "ends at the R plane");
    assert!(path.moves().iter().all(|m| m.role != MoveRole::Cut));

    let once = drill(
        &[hole],
        &DrillParams {
            peck: None,
            ..params
        },
    )
    .unwrap();
    assert_eq!(once.len(), 3, "link, plunge, retract");
}

/// The depths each plunge of `path` goes down by, in order.
fn plunged(path: &Toolpath) -> Vec<f64> {
    let mut at = path.moves()[0].to;
    let mut out = Vec::new();
    for m in &path.moves()[1..] {
        if m.role == MoveRole::Plunge && m.to.z < at.z {
            out.push(at.z - m.to.z);
        }
        at = m.to;
    }
    out
}

/// A peck that divides the hole's depth exactly but not in binary, 0.6 into
/// 6, 1.2 into 12 and 0.3 into 0.9, makes as many pecks as it says and no
/// more: no cycle left over to cut a sliver of nothing, the whole hole fed
/// again in air to reach it.
#[test]
fn pecks_that_divide_the_depth_make_no_more() {
    for (depth, peck, count) in [(6.0, 0.6, 10), (12.0, 1.2, 10), (0.9, 0.3, 3)] {
        let params = DrillParams {
            peck: Some(peck),
            by_depth: None,
            feed: 200.0,
            retract_feed: 1000.0,
        };
        let path = drill(&[deep(depth)], &params).unwrap();
        let bottoms: Vec<f64> = path
            .moves()
            .windows(2)
            .filter(|w| w[1].role == MoveRole::Retract)
            .map(|w| w[0].to.z)
            .collect();
        assert_eq!(bottoms.len(), count, "{depth} at {peck}: {bottoms:?}");
        assert_eq!(*bottoms.last().unwrap(), -depth);
        // Each peck goes down a peck, the half millimetre over it fed back
        // down besides; none is a sliver.
        let pecks: Vec<f64> = bottoms
            .iter()
            .scan(0.0, |above, &z| {
                let d = *above - z;
                *above = z;
                Some(d)
            })
            .collect();
        assert!(
            pecks.iter().all(|&d| (d - peck).abs() < 1e-9),
            "{depth} at {peck}: {pecks:?}"
        );
        assert!(
            plunged(&path).iter().all(|&d| d > 1e-6),
            "{depth} at {peck}"
        );
    }
}

/// A hole of as many pecks as are allowed is drilled to its bottom and left
/// at its R plane: never stopped short, the next hole's link starting inside
/// it. One more peck is refused.
#[test]
fn the_most_pecks_reach_the_bottom() {
    let params = DrillParams {
        peck: Some(0.001),
        by_depth: None,
        feed: 200.0,
        retract_feed: 1000.0,
    };
    let path = drill(&[deep(10.0)], &params).unwrap();
    let lowest = path.moves().iter().map(|m| m.to.z).fold(f64::MAX, f64::min);
    assert_eq!(lowest, -10.0);
    assert_eq!(path.end().unwrap().z, RETRACT_GAP, "ends at the R plane");
    assert!(drill(&[deep(10.002)], &params).is_err());
}

#[test]
fn holes_are_drilled_nearest_first() {
    let at = |x: f64| Hole {
        at: dvec2(x, 0.0),
        top: 1.0,
        start: 1.0,
        bottom: 0.0,
        radius: 1.0,
        through: false,
    };
    let order: Vec<f64> = nearest_first(&[at(0.0), at(10.0), at(3.0), at(4.0)])
        .iter()
        .map(|h| h.at.x)
        .collect();
    assert_eq!(order, [0.0, 3.0, 4.0, 10.0]);
    assert!(nearest_first(&[]).is_empty());
}

/// A hole picked by both rims opens where a rim's own wall ends at its lowest
/// rim and opens there; a hole picked by its top rim alone opens as its
/// wall's end says.
#[test]
fn a_hole_opens_where_its_wall_ends_and_opens() {
    let top = rim(1, dvec3(0.0, 0.0, 10.0), 2.0);
    let low = rim(2, dvec3(0.0, 0.0, 0.0), 2.0);
    // The top rim's wall runs down to the bottom rim and opens there; the
    // bottom rim alone has no wall below it and goes to the operation's.
    let ends = |c: &Chain| {
        if c.edge == 1 {
            (0.0, true)
        } else {
            (-5.0, false)
        }
    };
    let got = holes(&[top.clone(), low], fit, ends, 0.01).unwrap();
    assert_eq!((got[0].bottom, got[0].through), (0.0, true));
    let alone = holes(std::slice::from_ref(&top), fit, ends, 0.01).unwrap();
    assert_eq!((alone[0].bottom, alone[0].through), (0.0, true));
    let blind = holes(&[top], fit, |_| (4.0, false), 0.01).unwrap();
    assert!(!blind[0].through);
}

fn deep(depth: f64) -> Hole {
    Hole {
        at: dvec2(0.0, 0.0),
        top: 0.0,
        start: 0.0,
        bottom: -depth,
        radius: 3.0,
        through: false,
    }
}

/// Pecks chosen by depth, for a 6 mm tool: none to 18 mm (three
/// diameters), breaking the chip to 30 (five), backing out past that, each
/// a diameter deep unless the peck says.
#[test]
fn pecks_by_depth_are_chosen_by_diameters() {
    let by = DrillParams {
        peck: None,
        by_depth: Some(6.0),
        feed: 100.0,
        retract_feed: 500.0,
    };
    assert_eq!(by.pecks(&deep(18.0)), Pecks::None);
    assert_eq!(by.pecks(&deep(18.1)), Pecks::BreakChip(6.0));
    assert_eq!(by.pecks(&deep(30.0)), Pecks::BreakChip(6.0));
    assert_eq!(by.pecks(&deep(30.1)), Pecks::Out(6.0, Back::Rapid));
    let given = DrillParams {
        peck: Some(4.0),
        ..by
    };
    assert_eq!(given.pecks(&deep(24.0)), Pecks::BreakChip(4.0));
    // Off, every hole pecks as the peck says, as it always did.
    let asked = DrillParams {
        by_depth: None,
        ..given
    };
    assert_eq!(asked.pecks(&deep(5.0)), Pecks::Out(4.0, Back::Fed));
    let once = DrillParams {
        peck: None,
        ..asked
    };
    assert_eq!(once.pecks(&deep(50.0)), Pecks::None);
}

/// A peck that breaks the chip backs off half a millimetre and goes on down
/// from there, never out of the hole until the bottom.
#[test]
fn chip_breaking_pecks_stay_in_the_hole() {
    let params = DrillParams {
        peck: None,
        by_depth: Some(6.0),
        feed: 100.0,
        retract_feed: 500.0,
    };
    let path = drill(&[deep(24.0)], &params).unwrap();
    let zs: Vec<(MoveRole, f64)> = path.moves().iter().map(|m| (m.role, m.to.z)).collect();
    assert_eq!(
        zs[1..],
        [
            (MoveRole::Plunge, -6.0),
            (MoveRole::Retract, -5.5),
            (MoveRole::Plunge, -12.0),
            (MoveRole::Retract, -11.5),
            (MoveRole::Plunge, -18.0),
            (MoveRole::Retract, -17.5),
            (MoveRole::Plunge, -24.0),
            (MoveRole::Retract, 2.0),
        ]
    );
    // Past five diameters, each backs out to the R plane.
    let out = drill(&[deep(36.0)], &params).unwrap();
    let outs = out
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Retract && m.to.z == 2.0)
        .count();
    assert_eq!(outs, 6);
    // Shallow, once down and up.
    assert_eq!(drill(&[deep(12.0)], &params).unwrap().len(), 3);
}

/// A peck chosen by depth that backs out of the hole comes back down the
/// hole already drilled at rapid, to half a millimetre over where it had
/// drilled to, and feeds only from there: no air fed. A peck asked by its
/// depth alone comes back down at the feed, as it always has.
#[test]
fn pecks_out_by_depth_come_back_at_rapid() {
    let params = DrillParams {
        peck: None,
        by_depth: Some(6.0),
        feed: 100.0,
        retract_feed: 500.0,
    };
    let path = drill(&[deep(36.0)], &params).unwrap();
    let zs: Vec<(MoveRole, f64)> = path.moves().iter().map(|m| (m.role, m.to.z)).collect();
    assert_eq!(
        zs[1..7],
        [
            (MoveRole::Plunge, -6.0),
            (MoveRole::Retract, 2.0),
            (MoveRole::Rapid, -5.5),
            (MoveRole::Plunge, -12.0),
            (MoveRole::Retract, 2.0),
            (MoveRole::Rapid, -11.5),
        ]
    );
    // Fed, only the pecks themselves and the half millimetre over each:
    // 2 mm from the R plane to the top, the 36 mm deep and 5 × 0.5 mm.
    let mut at = path.moves()[0].to;
    let mut fed = 0.0;
    for m in &path.moves()[1..] {
        if m.role == MoveRole::Plunge {
            fed += at.z - m.to.z;
        }
        at = m.to;
    }
    assert!((fed - (2.0 + 36.0 + 5.0 * PECK_GAP)).abs() < 1e-9, "{fed}");
    // Asked by their depth alone, fed back down as before.
    let asked = drill(
        &[deep(36.0)],
        &DrillParams {
            peck: Some(6.0),
            by_depth: None,
            ..params
        },
    )
    .unwrap();
    assert!(asked.moves().iter().all(|m| m.role != MoveRole::Rapid));
    assert_eq!(asked.len(), path.len());
}

/// A spot 6 mm across with a 90° point is 3 mm deep, with a 118° one 1.80
/// mm; a 6 mm 118° drill's point is 1.80 mm long, so it breaks through a
/// millimetre past it 2.80 mm under the far face, and a flat end the
/// margin alone.
#[test]
fn a_point_is_as_deep_as_its_angle_says() {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(point_depth(6.0, 90.0).unwrap(), 3.0));
    let p118 = 3.0 / 59f64.to_radians().tan();
    assert!(close(point_depth(6.0, 118.0).unwrap(), p118));
    assert!((p118 - 1.8026).abs() < 1e-4);
    assert!(close(
        break_through_depth(6.0, Some(118.0), 1.0),
        p118 + 1.0
    ));
    assert!(close(break_through_depth(6.0, None, 1.0), 1.0));
    assert_eq!(point_depth(6.0, 180.0), None);
    assert_eq!(point_depth(6.0, 0.0), None);
}
