use std::time::Duration;

use super::*;

#[test]
fn a_default_timer_keeps_nothing() {
    let t = Timer::default();
    assert!(!t.is_on());
    t.time("a", || ());
    t.start("b").busy(|| ());
    t.meter("c").time(|| ());
    assert!(t.stages().is_empty());
}

#[test]
fn stages_are_kept_in_the_order_first_named_and_within_their_parent() {
    let t = Timer::new();
    t.time("plan", || {
        t.within("plan").time("passes", || ());
    });
    t.time("plan", || ());
    let names: Vec<String> = t.stages().into_iter().map(|s| s.stage).collect();
    assert_eq!(names, ["plan", "plan/passes"]);
    let plan = t.stages().into_iter().next();
    assert_eq!(plan.map(|s| (s.started, s.pieces)), Some((2, 0)));
}

#[test]
fn a_stage_spread_over_threads_keeps_its_wall_and_its_pieces_summed() {
    let t = Timer::new();
    let span = t.start("spread");
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| span.busy(|| std::thread::sleep(Duration::from_millis(20))));
        }
    });
    span.end();
    let [stage] = t.stages().try_into().unwrap_or_else(|_| unreachable!());
    let (wall, busy) = (
        stage.wall.unwrap_or_default(),
        stage.busy.unwrap_or_default(),
    );
    assert_eq!((stage.started, stage.pieces), (1, 4));
    // Each piece's time is summed, however the threads were scheduled; the
    // wall time is the span's own, at least as long as any one piece.
    assert!(busy >= Duration::from_millis(80), "{busy:?}");
    assert!(wall >= Duration::from_millis(20), "{wall:?}");
}

#[test]
fn a_meter_sums_calls_and_a_clock_sums_them_first() {
    let t = Timer::new();
    let m = t.meter("calls");
    m.time(|| ());
    let mut c = Clock::default();
    c.time(|| ());
    c.time(|| ());
    m.add(c);
    let [stage] = t.stages().try_into().unwrap_or_else(|_| unreachable!());
    assert_eq!((stage.wall, stage.started, stage.pieces), (None, 0, 3));
    assert!(stage.busy.is_some());
}

#[test]
fn pieces_are_added_when_dropped() {
    let t = Timer::new();
    let span = t.start("stage");
    {
        let mut p = span.pieces();
        p.time(|| ());
        p.time(|| ());
    }
    let meter = t.meter("calls");
    let mut m = meter.pieces();
    m.time(|| ());
    drop(m);
    span.end();
    let pieces: Vec<u64> = t.stages().iter().map(|s| s.pieces).collect();
    assert_eq!(pieces, [2, 1]);
}

#[test]
fn each_stage_follows_the_one_it_is_within_and_untimed_meters_are_left_out() {
    let t = Timer::new();
    let _unused = t.meter("a/never");
    let late = t.meter("b/late");
    t.meter("a/calls").time(|| ());
    t.time("b", || ());
    t.time("a", || ());
    t.within("b").time("c", || ());
    late.time(|| ());
    let names: Vec<String> = t.stages().into_iter().map(|s| s.stage).collect();
    assert_eq!(names, ["a", "a/calls", "b", "b/c", "b/late"]);
}
