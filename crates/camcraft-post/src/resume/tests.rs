use super::*;
use camcraft_toolpath::path::drilling::{DrillParams, Hole, drill, hole_bottoms};
use camcraft_toolpath::path::rate::FeedNumbers;
use camcraft_toolpath::path::toolpath::Arc;
use glam::{DVec3, dvec2, dvec3};

/// A half turn of helix about the vertical through `centre`, from `from` to
/// `to`.
fn half_turn(centre: DVec3, from: DVec3, to: DVec3) -> Arc {
    Arc::about(centre, DVec3::Z, from, to, true, 1e-9).unwrap()
}

/// Down by a helix into a cut, out, across, down a straight ramp into
/// another:
///
/// 0 rapid in, 1 rapid down to the helix, 2 and 3 the helix, 4 and 5 cuts,
/// 6 out, 7 across, 8 down, 9 the ramp, 10 a cut.
fn entries() -> Toolpath {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    t.rapid_to(dvec3(5.0, 0.0, 2.0)).unwrap();
    let c = dvec3(0.0, 0.0, 0.0);
    let (a, b, e) = (
        dvec3(5.0, 0.0, 2.0),
        dvec3(-5.0, 0.0, 1.0),
        dvec3(5.0, 0.0, 0.0),
    );
    t.arc_to(b, half_turn(c, a, b), MoveRole::Ramp, 400.0)
        .unwrap();
    t.arc_to(e, half_turn(c, b, e), MoveRole::Ramp, 400.0)
        .unwrap();
    t.feed_to(dvec3(20.0, 0.0, 0.0), MoveRole::Cut, 1200.0)
        .unwrap();
    t.feed_to(dvec3(20.0, 10.0, 0.0), MoveRole::Cut, 1200.0)
        .unwrap();
    t.feed_to(dvec3(20.0, 10.0, 5.0), MoveRole::Retract, 1200.0)
        .unwrap();
    t.rapid_to(dvec3(40.0, 10.0, 5.0)).unwrap();
    t.rapid_to(dvec3(40.0, 10.0, 1.0)).unwrap();
    t.feed_to(dvec3(45.0, 10.0, 0.0), MoveRole::Ramp, 400.0)
        .unwrap();
    t.feed_to(dvec3(60.0, 10.0, 0.0), MoveRole::Cut, 1200.0)
        .unwrap();
    t
}

/// Inside a helix, or a ramp, the program starts where the way down began,
/// come to by the rapid that came down to it; in a cut, at the move asked,
/// even one straight after a ramp; at a rapid come to by a rapid, at that
/// one; past the end, at the last move.
#[test]
fn a_resume_moves_back_to_where_its_entry_began() {
    let path = entries();
    let at = |k| start(&path, k);
    assert_eq!(at(3), 1, "the helix's second half");
    assert_eq!(at(2), 1, "the helix's first half");
    assert_eq!(at(9), 8, "the straight ramp");
    assert_eq!(at(4), 4, "the cut after the helix");
    assert_eq!(at(5), 5);
    assert_eq!(at(6), 6, "the retract");
    assert_eq!(at(7), 7, "a rapid after a retract");
    assert_eq!(at(8), 7, "a rapid after a rapid");
    assert_eq!(at(10), 10);
    assert_eq!(at(1), 0);
    assert_eq!(at(0), 0);
    assert_eq!(at(99), 10);
    assert_eq!(start(&Toolpath::new(), 4), 0);
}

/// From a cut, the program comes down to where it starts: a rapid to over
/// it at the clearance height, a feed down at the plunge feed to it, then
/// the path's moves from there, every one as it was.
#[test]
fn from_a_cut_it_feeds_down_to_the_cut() {
    let path = entries();
    let r = resumed(&path, 5, 10.0, 300.0).unwrap();
    assert_eq!((r.approach, r.down), (2, 2));
    assert_eq!(r.from, 5);
    let m = r.path.moves();
    assert_eq!(m[0].role, MoveRole::Rapid);
    assert_eq!(m[0].to, dvec3(20.0, 0.0, 10.0));
    assert_eq!(m[1].role, MoveRole::Plunge);
    assert_eq!(m[1].to, dvec3(20.0, 0.0, 0.0));
    assert_eq!(m[1].feed, Some(300.0));
    assert_eq!(&m[2..], &path.moves()[5..]);
    assert_eq!(r.original(0), None);
    assert_eq!(r.original(1), None);
    assert_eq!(r.original(2), Some(5));
    assert_eq!(r.original(7), Some(10));

    // Where it starts is no lower than the clearance height: a rapid to it.
    let high = resumed(&path, 5, -1.0, 300.0).unwrap();
    assert_eq!(high.approach, 1);
    assert_eq!(high.path.moves()[0].to, dvec3(20.0, 0.0, 0.0));
    assert_eq!(&high.path.moves()[1..], &path.moves()[5..]);
}

/// From a rapid that ends below the clearance height, a rapid to over its
/// end at that height, then the path's own moves from it, so the program's
/// first move is never below it; from one that ends above, nothing added;
/// from the start, the path as it is. An arc after the way down starts from
/// where it ends, so the helix resumed from its start is the same helix.
#[test]
fn from_a_rapid_it_comes_down_from_the_clearance_height() {
    let path = entries();
    let r = resumed(&path, 1, 10.0, 300.0).unwrap();
    assert_eq!((r.approach, r.down), (1, 2));
    assert_eq!(r.path.moves()[0].role, MoveRole::Rapid);
    assert_eq!(r.path.moves()[0].to, dvec3(5.0, 0.0, 10.0));
    assert_eq!(&r.path.moves()[1..], &path.moves()[1..]);
    assert_eq!(r.original(0), None);
    assert_eq!(r.original(1), Some(1));

    let high = resumed(&path, 1, 1.0, 300.0).unwrap();
    assert_eq!((high.approach, high.down), (0, 1));
    assert_eq!(high.path.moves(), &path.moves()[1..]);

    let whole = resumed(&path, 0, 10.0, 300.0).unwrap();
    assert_eq!(whole.path, path);
    assert_eq!((whole.approach, whole.down), (0, 0));

    let helix = resumed(&path, 2, 10.0, 300.0).unwrap();
    assert_eq!(&helix.path.moves()[2..], &path.moves()[2..]);
}

/// Two holes drilled with pecks, not yet linked: anywhere in the second,
/// the program starts at the start of its pass, there being no rapid over
/// it, and its holes are still holes, so it pauses and cycles as the whole
/// program does.
#[test]
fn in_a_hole_it_starts_at_the_hole() {
    let hole = |x: f64| Hole {
        at: dvec2(x, 0.0),
        top: 0.0,
        start: 0.0,
        bottom: -6.0,
        radius: 0.0,
        through: false,
    };
    let params = DrillParams {
        peck: Some(2.0),
        by_depth: None,
    };
    let path = drill(&[hole(0.0), hole(10.0)], &params).unwrap();
    let path = path.written(&FeedNumbers::all(100.0)).unwrap();
    let second = path.spans()[1].clone();
    for k in second.join.start..second.body.end {
        assert_eq!(start(&path, k), second.join.start, "move {k}");
    }
    let r = resumed(&path, second.join.start, 10.0, 300.0).unwrap();
    let bottoms = hole_bottoms(&r.path);
    assert_eq!(bottoms.len(), 1);
    assert_eq!(r.original(bottoms[0]), hole_bottoms(&path).get(1).copied());
}
