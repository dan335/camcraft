use super::*;
use glam::dvec3;

#[test]
fn rejects_non_finite_targets() {
    let mut t = Toolpath::<f64>::new();
    assert!(matches!(
        t.rapid_to(dvec3(f64::NAN, 0.0, 0.0)),
        Err(ToolpathError::NonFiniteTarget(_))
    ));
    assert!(t.is_empty(), "a rejected move must not be stored");
}

/// A feeding move without a feed would reach the post and become a rapid into
/// the work. The type refuses to hold one.
#[test]
fn feeding_moves_must_carry_a_feed() {
    let mut t = Toolpath::new();
    let bad = Move {
        to: dvec3(1.0, 0.0, 0.0),
        kind: MoveKind::Linear,
        role: MoveRole::Cut,
        feed: None,
    };
    assert_eq!(
        t.push(bad),
        Err(ToolpathError::FeedMismatch {
            role: MoveRole::Cut,
            expected: true
        })
    );
    assert!(matches!(
        t.feed_to(dvec3(1.0, 0.0, 0.0), MoveRole::Cut, 0.0),
        Err(ToolpathError::BadFeed(_))
    ));
    assert!(
        t.feed_to(dvec3(1.0, 0.0, 0.0), MoveRole::Cut, 500.0)
            .is_ok()
    );
}

#[test]
fn rapids_must_not_carry_a_feed() {
    let mut t = Toolpath::new();
    let bad = Move {
        to: dvec3(1.0, 0.0, 0.0),
        kind: MoveKind::Linear,
        role: MoveRole::Rapid,
        feed: Some(500.0),
    };
    assert_eq!(
        t.push(bad),
        Err(ToolpathError::FeedMismatch {
            role: MoveRole::Rapid,
            expected: false
        })
    );
}

#[test]
fn only_a_link_is_unplanned() {
    assert!(MoveRole::Link.is_unplanned());
    assert!(!MoveRole::Rapid.is_unplanned());
}

#[test]
fn unplanned_links_are_detectable() {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
    assert!(!t.has_unplanned_links());
    t.feed_to(dvec3(1.0, 0.0, 0.0), MoveRole::Link, 100.0)
        .unwrap();
    assert!(
        t.has_unplanned_links(),
        "a finished program must be able to prove it has none"
    );
}

#[test]
fn measures_only_cutting_moves() {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 0.0)).unwrap();
    t.feed_to(dvec3(3.0, 0.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.rapid_to(dvec3(3.0, 10.0, 0.0)).unwrap();
    t.feed_to(dvec3(3.0, 14.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    assert_eq!(t.cutting_length(dvec3(0.0, 0.0, 0.0)), 7.0);
    assert_eq!(t.end(), Some(dvec3(3.0, 14.0, 0.0)));
    assert_eq!(t.len(), 4);
}

/// The check that a geometrically perfect path can still be unmachinable.
#[test]
fn detects_cut_moves_that_are_really_plunges() {
    let mut t = Toolpath::new();
    // A gentle pass, then a wall: correct points, unmachinable connection.
    t.feed_to(dvec3(0.0, 0.0, 10.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(5.0, 0.0, 10.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(5.01, 0.0, -7.0), MoveRole::Cut, 500.0)
        .unwrap();

    let (count, deepest) = t.steep_cut_descents(dvec3(0.0, 0.0, 10.0), 1.0);
    assert_eq!(count, 1, "the wall crossing must be caught");
    assert!((deepest - 17.0).abs() < 1e-9, "deepest was {deepest}");

    // Climbing a wall is not the same hazard as diving down one.
    let mut up = Toolpath::new();
    up.feed_to(dvec3(0.0, 0.0, 10.0), MoveRole::Cut, 500.0)
        .unwrap();
    up.feed_to(dvec3(0.01, 0.0, 27.0), MoveRole::Cut, 500.0)
        .unwrap();
    assert_eq!(up.steep_cut_descents(dvec3(0.0, 0.0, 10.0), 1.0).0, 0);
}

/// A plunge split into short moves is the same plunge: one descent, measured
/// in full, so no single move's smallness lets it through.
#[test]
fn a_split_plunge_is_one_descent() {
    let mut t = Toolpath::new();
    t.feed_to(dvec3(5.0, 0.0, 10.0), MoveRole::Cut, 500.0)
        .unwrap();
    for k in 1..=6 {
        let k = f64::from(k);
        t.feed_to(
            dvec3(5.0 + k * 0.01, 0.0, 10.0 - k * 0.4),
            MoveRole::Cut,
            500.0,
        )
        .unwrap();
    }
    // Along, then down again: a second, separate descent.
    t.feed_to(dvec3(8.0, 0.0, 7.6), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(8.01, 0.0, 7.3), MoveRole::Cut, 500.0)
        .unwrap();

    let all = t.steep_descents(dvec3(5.0, 0.0, 10.0), 10.0);
    assert_eq!(all.len(), 2, "{all:?}");
    assert!((all[0].depth - 2.4).abs() < 1e-9, "{all:?}");
    assert_eq!((all[0].first, all[0].last), (1, 6));
    assert!((all[1].depth - 0.3).abs() < 1e-9, "{all:?}");
    assert_eq!(t.steep_cut_descents(dvec3(5.0, 0.0, 10.0), 10.0).0, 2);
}

#[test]
fn a_shallow_pass_has_no_steep_descents() {
    let mut t = Toolpath::new();
    for i in 1..20 {
        let x = f64::from(i);
        t.feed_to(dvec3(x, 0.0, 10.0 - x * 0.1), MoveRole::Cut, 500.0)
            .unwrap();
    }
    assert_eq!(t.steep_cut_descents(dvec3(0.0, 0.0, 10.0), 1.0), (0, 0.0));
}

/// An arc starts where the path is and must end where its move does; it is
/// never a rapid, plunge or retract, and never a path's first move.
#[test]
fn arcs_are_checked_against_where_the_path_is() {
    let quarter = Arc {
        centre: dvec3(1.0, 0.0, 0.0),
        axis: DVec3::Z,
        sweep: -std::f64::consts::FRAC_PI_2,
    };
    let mut t = Toolpath::new();
    assert_eq!(
        t.arc_to(dvec3(1.0, 1.0, 0.0), quarter, MoveRole::Cut, 400.0),
        Err(ToolpathError::ArcWithoutStart)
    );
    t.feed_to(DVec3::ZERO, MoveRole::Cut, 400.0).unwrap();
    // Clockwise from the origin about (1, 0) is up to (1, 1).
    t.arc_to(dvec3(1.0, 1.0, 0.0), quarter, MoveRole::Cut, 400.0)
        .unwrap();
    let m = t.moves()[1];
    let length = m.length(DVec3::ZERO);
    assert!((length - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(t.cutting_length(DVec3::ZERO), length);
    // It does not end there.
    assert_eq!(
        t.arc_to(dvec3(3.0, 0.0, 0.0), quarter, MoveRole::Cut, 400.0),
        Err(ToolpathError::BadArc(dvec3(3.0, 0.0, 0.0)))
    );
    let broken = Arc {
        centre: dvec3(f64::INFINITY, 0.0, 0.0),
        ..quarter
    };
    assert!(
        t.arc_to(dvec3(2.0, 0.0, 0.0), broken, MoveRole::Cut, 400.0)
            .is_err()
    );
    let plunge = Move {
        to: dvec3(2.0, 0.0, 0.0),
        kind: MoveKind::Arc(quarter),
        role: MoveRole::Plunge,
        feed: Some(100.0),
    };
    assert_eq!(
        t.push(plunge),
        Err(ToolpathError::CurvedMove(MoveRole::Plunge))
    );
}

/// Split at each link, each pass starting at its own, and what comes before
/// the first link a pass of its own.
#[test]
fn a_path_splits_into_passes_at_its_links() {
    let mut t = Toolpath::new();
    assert_eq!(t.passes().count(), 0);
    t.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Link, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 0.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 1.0, 0.0), MoveRole::Link, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 2.0, 0.0), MoveRole::Link, 500.0)
        .unwrap();
    t.feed_to(dvec3(2.0, 2.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    let lengths: Vec<usize> = t.passes().map(<[Move]>::len).collect();
    assert_eq!(lengths, [1, 2, 1, 2]);
    assert_eq!(t.passes().next().unwrap()[0].role, MoveRole::Rapid);
    assert!(t.passes().skip(1).all(|p| p[0].role == MoveRole::Link));
    assert_eq!(t.passes().flatten().count(), t.len());
}

/// Seen from above, an arc about Z runs round its circle, measured exactly
/// however it climbs; one about another axis, along its chords.
#[test]
fn an_arc_is_measured_as_seen_from_above() {
    let helix = Move {
        to: dvec3(2.0, 0.0, -1.0),
        kind: MoveKind::Arc(Arc {
            centre: dvec3(1.0, 0.0, 0.0),
            axis: DVec3::Z,
            sweep: std::f64::consts::PI,
        }),
        role: MoveRole::Ramp,
        feed: Some(400.0),
    };
    assert_eq!(helix.flat_length(DVec3::ZERO), std::f64::consts::PI);
    // A quarter turn down from straight above its centre to level with it:
    // seen from above, it runs out one radius.
    let quarter = Arc {
        centre: DVec3::ZERO,
        axis: DVec3::Y,
        sweep: std::f64::consts::FRAC_PI_2,
    };
    let from = dvec3(0.0, 0.0, 1.0);
    assert!(quarter.ends_at(from, DVec3::X, 1e-12));
    let lead = Move {
        to: DVec3::X,
        kind: MoveKind::Arc(quarter),
        role: MoveRole::Lead,
        feed: Some(400.0),
    };
    assert!((lead.flat_length(from) - 1.0).abs() < 1e-9);
    let straight = Move {
        kind: MoveKind::Linear,
        ..lead
    };
    assert_eq!(straight.flat_length(from), 1.0);
}

/// Run backwards, an arc passes the same points the other way.
#[test]
fn a_reversed_arc_runs_back_over_itself() {
    let from = DVec3::ZERO;
    let m = Move {
        to: dvec3(2.0, 0.0, 0.0),
        kind: MoveKind::Arc(Arc {
            centre: dvec3(1.0, 0.0, 0.0),
            axis: DVec3::Z,
            sweep: std::f64::consts::PI,
        }),
        role: MoveRole::Cut,
        feed: Some(400.0),
    };
    let back = m.reversed(from);
    assert_eq!(back.to, from);
    assert!(back.point_at(m.to, 0.25).distance(m.point_at(from, 0.75)) < 1e-12);
}

/// A link down onto `(x, 0, z)`, told `facts`, and a pass of two cuts from
/// there.
fn pass_at(t: &mut Toolpath, x: f64, z: f64, facts: Facts) {
    t.link_to(dvec3(x, 0.0, z), 500.0, facts).unwrap();
    t.feed_to(dvec3(x + 1.0, 0.0, z), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(x + 1.0, 1.0, z), MoveRole::Cut, 500.0)
        .unwrap();
}

/// Where each pass of `t` begins, as `passes` has it and as its spans do.
fn starts(t: &Toolpath) -> (Vec<usize>, Vec<usize>) {
    let by_links = t
        .passes()
        .scan(0, |at, p| {
            let start = *at;
            *at += p.len();
            Some(start)
        })
        .collect();
    let by_spans = t.spans().iter().map(|s| s.join.start).collect();
    (by_links, by_spans)
}

/// What `t` says of each pass.
fn told(t: &Toolpath) -> Vec<Facts> {
    t.pass_list().map(|p| p.facts).collect()
}

/// Built by pushing moves alone, a path has a pass for each link, told
/// nothing, and a head for the moves before the first: the passes `passes`
/// splits it into, each with its link.
#[test]
fn pushed_moves_make_a_pass_for_each_link() {
    let mut t = Toolpath::new();
    assert!(t.spans().is_empty());
    assert_eq!(t.check(), Ok(()));
    t.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Link, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 0.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 1.0, 0.0), MoveRole::Link, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 2.0, 0.0), MoveRole::Link, 500.0)
        .unwrap();
    t.feed_to(dvec3(2.0, 2.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    let spans: Vec<(Join, std::ops::Range<usize>, std::ops::Range<usize>)> = t
        .spans()
        .iter()
        .map(|s| (s.way_in, s.join.clone(), s.body.clone()))
        .collect();
    assert_eq!(
        spans,
        [
            (Join::Head, 0..0, 0..1),
            (Join::Open, 1..2, 2..3),
            (Join::Open, 3..4, 4..4),
            (Join::Open, 4..5, 5..6),
        ]
    );
    assert_eq!(told(&t), [Facts::none(); 4]);
    let (by_links, by_spans) = starts(&t);
    assert_eq!(by_links, by_spans);
    // Each pass, its link and its moves, is the one `passes` gives.
    for (p, moves) in t.pass_list().zip(t.passes()) {
        assert_eq!([p.join_moves, p.body].concat(), moves);
    }
    assert_eq!(t.check(), Ok(()));

    // A path that starts with a link has no head.
    let mut l = Toolpath::new();
    pass_at(&mut l, 0.0, 0.0, Facts::none());
    assert_eq!(l.spans().len(), 1);
    assert_eq!(l.spans()[0].way_in, Join::Open);
    assert_eq!(l.check(), Ok(()));
}

/// A link written with what its pass is says so, for that pass alone.
#[test]
fn a_link_says_what_its_pass_is() {
    let ring = Facts {
        closed: Some(true),
        lay: Some(Lay::AtLevel(-2.0)),
        hand: Some(Hand::Left),
        target: Some(1),
        starts_clear: None,
        held_to_way: None,
        hop_onto: None,
    };
    let mut t = Toolpath::new();
    pass_at(&mut t, 0.0, -2.0, ring);
    pass_at(&mut t, 5.0, -3.0, Facts::none());
    t.feed_to(dvec3(9.0, 0.0, -3.0), MoveRole::Link, 500.0)
        .unwrap();
    assert_eq!(told(&t), [ring, Facts::none(), Facts::none()]);
    let first = t.pass_list().next().unwrap();
    assert_eq!(first.way_in, Join::Open);
    assert_eq!(first.join_moves.len(), 1);
    assert_eq!(first.join_moves[0].role, MoveRole::Link);
    assert_eq!(first.body.len(), 2);
    assert_eq!(t.check(), Ok(()));
    assert_eq!(Hand::Left.flipped(), Hand::Right);
}

/// Appended as a path, what its passes are is kept; appended as moves, it is
/// not, and the two are the same cut but not the same path.
#[test]
fn a_path_appended_keeps_its_passes_and_moves_do_not() {
    let level = |z| Facts {
        lay: Some(Lay::AtLevel(z)),
        hand: Some(Hand::Right),
        ..Facts::none()
    };
    let mut rings = Toolpath::new();
    pass_at(&mut rings, 0.0, -1.0, level(-1.0));
    pass_at(&mut rings, 0.0, -2.0, level(-2.0));

    let mut start = Toolpath::new();
    pass_at(&mut start, 10.0, 0.0, Facts::none());
    let mut kept = start.clone();
    kept.append_path(&rings).unwrap();
    let mut dropped = start.clone();
    dropped.append(rings.moves()).unwrap();

    assert_eq!(told(&kept), [Facts::none(), level(-1.0), level(-2.0)]);
    assert_eq!(told(&dropped), [Facts::none(); 3]);
    assert!(kept.same_moves(&dropped));
    assert_ne!(kept, dropped);
    assert_eq!(starts(&kept), starts(&dropped));
    assert_eq!(kept.check(), Ok(()));
    assert_eq!(dropped.check(), Ok(()));

    // Onto nothing, it is the path appended.
    let mut whole = Toolpath::new();
    whole.append_path(&rings).unwrap();
    assert_eq!(whole, rings);

    // A head carries on the last pass, which is no longer what it was told.
    let mut headed = Toolpath::new();
    headed
        .feed_to(dvec3(3.0, 3.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    pass_at(&mut headed, 4.0, 0.0, level(0.0));
    let mut joined = rings.clone();
    joined.append_path(&headed).unwrap();
    assert_eq!(told(&joined), [level(-1.0), Facts::none(), level(0.0)]);
    assert_eq!(joined.spans()[1].body, 4..7);
    let mut pushed = rings.clone();
    pushed.append(headed.moves()).unwrap();
    assert!(joined.same_moves(&pushed));
    assert_eq!(starts(&joined), starts(&pushed));
    assert_eq!(joined.check(), Ok(()));
    // Onto nothing, a head stays the head, and keeps what it was told.
    let mut alone = Toolpath::new();
    alone.append_path(&headed).unwrap();
    assert_eq!(alone, headed);
}

/// An index that does not fit its moves is caught, whatever is wrong with
/// it.
#[test]
fn a_broken_index_is_caught() {
    let mut good = Toolpath::new();
    good.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
    pass_at(&mut good, 0.0, 0.0, Facts::none());
    pass_at(&mut good, 5.0, 0.0, Facts::none());
    assert_eq!(good.check(), Ok(()));
    let caught = |change: &dyn Fn(&mut Toolpath)| {
        let mut t = good.clone();
        change(&mut t);
        match t.check() {
            Err(ToolpathError::BrokenPasses { problem, .. }) => problem,
            other => panic!("not caught: {other:?}"),
        }
    };
    // A pass that does not start where the last ended, or runs past the end.
    caught(&|t| t.spans[1].join.start = 2);
    caught(&|t| t.spans[2].body.end = 99);
    // Moves no pass has.
    caught(&|t| t.spans[2].body.end -= 1);
    caught(&|t| {
        t.spans.pop();
    });
    // A head anywhere but first, or with moves before it.
    caught(&|t| t.spans[1].way_in = Join::Head);
    caught(&|t| {
        t.spans[0].join = 0..1;
        t.spans[0].body = 1..1;
    });
    // An open join that is not its one link: two moves, or none.
    let two = caught(&|t| {
        t.spans.remove(0);
        t.spans[0].join = 0..2;
    });
    assert_eq!(two, "an open join that is not one link");
    caught(&|t| t.spans[0].way_in = Join::Open);
    // Two passes run together, a link inside the one.
    let run_together = caught(&|t| {
        let second = t.spans.remove(2);
        t.spans[1].body.end = second.body.end;
    });
    assert_eq!(run_together, "a link inside the pass");
    // A join made or linked holds no link.
    caught(&|t| t.spans[1].way_in = Join::Made(Made::StepOver));
    caught(&|t| t.spans[2].way_in = Join::Linked(Linked::Lifted(Entry::Plunge)));
}

/// A join made holds no link, and the passes then begin where it does, not
/// where `passes` splits them: the check holds the two to agree only while
/// every join is a head or a link.
#[test]
fn a_made_join_needs_no_link() {
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 0.0, 0.0), MoveRole::Cut, 500.0)
        .unwrap();
    t.feed_to(dvec3(1.0, 0.0, -1.0), MoveRole::Ramp, 500.0)
        .unwrap();
    t.feed_to(dvec3(0.0, 0.0, -1.0), MoveRole::Cut, 500.0)
        .unwrap();
    assert_eq!(t.spans().len(), 1);
    t.spans = vec![
        PassSpan {
            join: 0..0,
            body: 0..2,
            way_in: Join::Head,
            facts: Facts::none(),
        },
        PassSpan {
            join: 2..3,
            body: 3..4,
            way_in: Join::Made(Made::RampOnto),
            facts: Facts::none(),
        },
    ];
    assert_eq!(t.check(), Ok(()));
    let (by_links, by_spans) = starts(&t);
    assert_ne!(by_links, by_spans);
}

/// As the linker writes them: the moves of a link made, then those moves
/// named the join of the pass they lead to, which keeps what it was told and
/// takes the moves after as its own; and a join from anywhere else refused,
/// the index left as it was.
#[test]
fn a_join_is_named_once_it_is_made() {
    let hole = Facts {
        lay: Some(Lay::Other),
        target: Some(3),
        ..Facts::none()
    };
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 20.0)).unwrap();
    t.rapid_to(dvec3(0.0, 0.0, 2.0)).unwrap();
    t.join_from(0, Linked::Lifted(Entry::Plunge), hole).unwrap();
    t.feed_to(dvec3(0.0, 0.0, -5.0), MoveRole::Plunge, 300.0)
        .unwrap();
    t.feed_to(dvec3(0.0, 0.0, 2.0), MoveRole::Retract, 900.0)
        .unwrap();
    let start = t.len();
    t.rapid_to(dvec3(0.0, 0.0, 20.0)).unwrap();
    t.rapid_to(dvec3(9.0, 0.0, 20.0)).unwrap();
    t.join_from(start, Linked::Lifted(Entry::Plunge), Facts::none())
        .unwrap();
    t.feed_to(dvec3(9.0, 0.0, -5.0), MoveRole::Plunge, 300.0)
        .unwrap();
    assert_eq!(t.check(), Ok(()));
    let spans: Vec<_> = t
        .spans()
        .iter()
        .map(|s| (s.join.clone(), s.body.clone(), s.facts))
        .collect();
    assert_eq!(spans, [(0..2, 2..4, hole), (4..6, 6..7, Facts::none())]);
    // From before the last pass's own moves: refused, nothing changed.
    let was = t.clone();
    assert!(matches!(
        t.join_from(5, Linked::Level, Facts::none()),
        Err(ToolpathError::BrokenPasses { .. })
    ));
    assert_eq!(t, was);
    // A head made only of the link's moves, as the first link's are, is no
    // head: they are the join. One with moves before them keeps those.
    let mut h = Toolpath::new();
    h.rapid_to(dvec3(0.0, 0.0, 20.0)).unwrap();
    let mut whole = h.clone();
    whole.join_from(0, Linked::Level, Facts::none()).unwrap();
    assert_eq!(whole.spans().len(), 1);
    assert_eq!(whole.spans()[0].join, 0..1);
    assert_eq!(whole.check(), Ok(()));
    h.join_from(1, Linked::Level, Facts::none()).unwrap();
    assert_eq!(h.spans().len(), 2);
    assert_eq!(h.check(), Ok(()));
    // Told later, as a head is.
    h.tell(hole);
    assert_eq!(told(&h).last(), Some(&hole));
}

/// A pass appended alone, from another path, is the pass it was: its join,
/// its body, how it was come to and what it was told.
#[test]
fn a_pass_appended_is_the_pass_it_was() {
    let hole = |i| Facts {
        lay: Some(Lay::Other),
        target: Some(i),
        ..Facts::none()
    };
    let mut from = Toolpath::new();
    pass_at(&mut from, 0.0, 0.0, hole(0));
    let start = from.len();
    from.rapid_to(dvec3(5.0, 0.0, 9.0)).unwrap();
    from.join_from(start, Linked::Lifted(Entry::Lead), hole(1))
        .unwrap();
    from.feed_to(dvec3(5.0, 0.0, 0.0), MoveRole::Plunge, 300.0)
        .unwrap();
    let mut every = Toolpath::new();
    for pass in from.pass_list() {
        every.append_pass(pass).unwrap();
    }
    assert_eq!(every, from);
    let mut second = Toolpath::new();
    second
        .append_pass(from.pass_list().nth(1).unwrap())
        .unwrap();
    assert_eq!(second.spans().len(), 1);
    assert_eq!(
        second.spans()[0].way_in,
        Join::Linked(Linked::Lifted(Entry::Lead))
    );
    assert_eq!(told(&second), [hole(1)]);
    assert_eq!(second.check(), Ok(()));
}
