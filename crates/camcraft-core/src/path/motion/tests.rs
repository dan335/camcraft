//! The planner against answers worked out by hand: each case is a few moves
//! whose time follows from the speeds, the accelerations and the corner rule.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use super::*;
use crate::path::toolpath::Arc;
use glam::dvec3;

/// Every axis at `top` mm/min and `accel` mm/s², and `deviation` mm.
fn even(top: f64, accel: f64, deviation: f64) -> Motion {
    Motion {
        top_speed: [top; 3],
        acceleration: [accel; 3],
        junction_deviation: deviation,
    }
}

/// A path from the origin through `to`, cutting at `feed` mm/min.
fn cut(to: &[[f64; 3]], feed: f64) -> Toolpath {
    let mut t = Toolpath::new();
    t.rapid_to(DVec3::ZERO).unwrap();
    for p in to {
        t.feed_to(DVec3::from_array(*p), MoveRole::Cut, feed)
            .unwrap();
    }
    t
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// 100 mm at 100 mm/s, at 1000 mm/s²: a tenth of a second and 5 mm getting
/// going, the same stopping, and 90 mm in between at the feed.
#[test]
fn a_long_move_from_rest_to_rest_is_a_trapezoid() {
    let p = plan(&cut(&[[100.0, 0.0, 0.0]], 6000.0), &even(1e6, 1000.0, 0.01));
    assert!(close(p.seconds(), 1.1), "{}", p.seconds());
    assert!(close(p.asked_seconds(), 1.0));
    let m = p.moves()[1];
    assert_eq!((m.entry, m.exit, m.most), (0.0, 0.0, 6000.0));
    // At its middle it is at the feed; a millimetre in, at √(2·a·s).
    assert!(close(p.speed_at(1, 0.5).unwrap(), 6000.0));
    assert!(close(m.speed_at(0.01), 2000f64.sqrt() * 60.0));
    assert!(close(m.speed_at(0.99), 2000f64.sqrt() * 60.0));
    // Where it starts, it is standing.
    assert_eq!(p.moves()[0].seconds, 0.0);
    assert_eq!(p.speed_at(2, 0.0), None);
}

/// 2 mm never reaches 100 mm/s: up to √(a·d) at its middle and straight back
/// down.
#[test]
fn a_short_move_never_reaches_its_feed() {
    let p = plan(&cut(&[[2.0, 0.0, 0.0]], 6000.0), &even(1e6, 1000.0, 0.01));
    assert!(close(p.seconds(), 2.0 * 2000f64.sqrt() / 1000.0));
    assert!(close(p.speed_at(1, 0.5).unwrap(), 2000f64.sqrt() * 60.0));
    // All of it is under half the feed but the middle: under 50 mm/s for
    // 1.25 mm from each end.
    assert!(close(p.moves()[1].slower_than(3000.0), 2.0));
    let c = p.cutting();
    assert!(close(c.length, 2.0) && close(c.under_half, 2.0), "{c:?}");
}

/// The fastest a move goes is the most it may where it gets there, and
/// otherwise where getting going meets slowing down: the most of its speed
/// anywhere along it, from rest or from a corner taken at speed.
#[test]
fn the_fastest_a_move_goes_is_the_most_of_its_speed_along_it() {
    let motion = even(1e6, 1000.0, 0.01);
    let long = plan(&cut(&[[100.0, 0.0, 0.0]], 6000.0), &motion);
    assert!(close(long.moves()[1].fastest(), 6000.0));
    let short = plan(&cut(&[[2.0, 0.0, 0.0]], 6000.0), &motion);
    assert!(close(short.moves()[1].fastest(), 2000f64.sqrt() * 60.0));
    // Round a right angle, short moves: each starts and ends at the corner's
    // speed, neither at rest nor at its feed.
    let corner = plan(
        &cut(&[[3.0, 0.0, 0.0], [3.0, 3.0, 0.0], [0.0, 3.0, 0.0]], 6000.0),
        &motion,
    );
    for m in &corner.moves()[1..] {
        let sampled = (0..=1000)
            .map(|k| m.speed_at(f64::from(k) / 1000.0))
            .fold(0.0, f64::max);
        assert!(m.fastest() >= sampled - 1e-9, "{m:?}");
        assert!(m.fastest() - sampled < 1e-3 * sampled, "{m:?}");
    }
}

/// A line in two pieces, or a hundred, is the same line: straight on is no
/// corner, and a move that goes nowhere changes nothing.
#[test]
fn moves_in_line_go_on_without_slowing() {
    let motion = even(1e6, 1000.0, 0.01);
    let two = plan(
        &cut(&[[50.0, 0.0, 0.0], [100.0, 0.0, 0.0]], 6000.0),
        &motion,
    );
    assert!(close(two.seconds(), 1.1), "{}", two.seconds());
    assert!(close(two.moves()[1].exit, 6000.0));
    assert!(close(two.moves()[2].entry, 6000.0));
    let pieces: Vec<[f64; 3]> = (1..=100).map(|i| [f64::from(i), 0.0, 0.0]).collect();
    assert!(close(plan(&cut(&pieces, 6000.0), &motion).seconds(), 1.1));
    let still = plan(
        &cut(
            &[[50.0, 0.0, 0.0], [50.0, 0.0, 0.0], [100.0, 0.0, 0.0]],
            6000.0,
        ),
        &motion,
    );
    assert!(close(still.seconds(), 1.1));
    assert_eq!(still.moves()[2].length, 0.0);
    assert!(close(still.moves()[2].entry, 6000.0));
    // Tiny moves, a micron each, are no different.
    let tiny: Vec<[f64; 3]> = (1..=2000)
        .map(|i| [f64::from(i) * 1e-3, 0.0, 0.0])
        .collect();
    let short = plan(&cut(&tiny, 6000.0), &motion).seconds();
    assert!(close(short, 2.0 * 2000f64.sqrt() / 1000.0), "{short}");
}

/// A square corner is taken at √(a·δ·sin 45° / (1 − sin 45°)): slowing to it
/// from the feed and getting going again after it.
#[test]
fn a_square_corner_is_taken_at_the_junction_speed() {
    let motion = even(1e6, 1000.0, 0.002);
    let p = plan(
        &cut(&[[100.0, 0.0, 0.0], [100.0, 100.0, 0.0]], 6000.0),
        &motion,
    );
    let v = (1000.0 * 0.002 * FRAC_1_SQRT_2 / (1.0 - FRAC_1_SQRT_2)).sqrt();
    assert!(close(p.moves()[1].exit, v * 60.0));
    assert!(close(p.moves()[2].entry, v * 60.0));
    // Each leg: up to 100 mm/s in 0.1 s and 5 mm, down to v, and along.
    let down = 5.0 - v * v / 2000.0;
    let leg = 0.1 + (100.0 - v) / 1000.0 + (100.0 - 5.0 - down) / 100.0;
    assert!(
        close(p.seconds(), 2.0 * leg),
        "{} vs {}",
        p.seconds(),
        2.0 * leg
    );
    // Under 50 mm/s: 1.25 mm from rest, and from 50 down to v and back.
    let near = (2500.0 - v * v) / 2000.0;
    assert!(close(p.cutting().under_half, 2.0 * (1.25 + near)));
    // Straight back is a stop.
    let back = plan(&cut(&[[100.0, 0.0, 0.0], [0.0, 0.0, 0.0]], 6000.0), &motion);
    assert_eq!(back.moves()[1].exit, 0.0);
    assert!(close(back.seconds(), 2.2));
}

/// Round an arc the tool is held on it at v²/r: a half circle of radius 2.5
/// at 1000 mm/s² goes no faster than √(a·r) = 50 mm/s, whatever its feed.
#[test]
fn an_arc_is_held_to_what_its_acceleration_can_hold() {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(2.5, 0.0, 0.0)).unwrap();
    let arc = Arc {
        centre: DVec3::ZERO,
        axis: DVec3::Z,
        sweep: PI,
    };
    t.arc_to(dvec3(-2.5, 0.0, 0.0), arc, MoveRole::Cut, 6000.0)
        .unwrap();
    let p = plan(&t, &even(1e6, 1000.0, 0.01));
    let m = p.moves()[1];
    assert!(close(m.most, 3000.0), "{}", m.most);
    assert!(!m.clamped);
    // 0.05 s and 1.25 mm getting going, the same stopping.
    let length = 2.5 * PI;
    assert!(
        close(p.seconds(), 0.1 + (length - 2.5) / 50.0),
        "{}",
        p.seconds()
    );
    // At 400 mm/min it is no limit.
    let mut slow = Toolpath::new();
    slow.rapid_to(dvec3(2.5, 0.0, 0.0)).unwrap();
    slow.arc_to(dvec3(-2.5, 0.0, 0.0), arc, MoveRole::Cut, 400.0)
        .unwrap();
    assert!(close(
        plan(&slow, &even(1e6, 1000.0, 0.01)).moves()[1].most,
        400.0
    ));
    // A helix about Z rising as far as it goes round is held the same in its
    // plane, so faster along itself, and its rise is held to Z.
    let mut helix = Toolpath::new();
    helix.rapid_to(dvec3(2.5, 0.0, 0.0)).unwrap();
    helix
        .arc_to(dvec3(-2.5, 0.0, 2.5 * PI), arc, MoveRole::Ramp, 1e5)
        .unwrap();
    let m = plan(&helix, &even(1e6, 1000.0, 0.01)).moves()[1];
    assert!(close(m.most, 3000.0 * 2f64.sqrt()), "{}", m.most);
}

/// A move mostly down is held to Z's lower top speed and acceleration, shared
/// out along it: the axis that reaches its own first sets each.
#[test]
fn a_move_mostly_in_z_goes_as_z_lets_it() {
    let motion = Motion {
        top_speed: [6000.0, 6000.0, 600.0],
        acceleration: [1000.0, 1000.0, 100.0],
        junction_deviation: 0.01,
    };
    let p = plan(&cut(&[[3.0, 0.0, -40.0]], 1e5), &motion);
    let length = 1609f64.sqrt();
    let (x, z) = (3.0 / length, 40.0 / length);
    let top = (100.0 / x).min(10.0 / z);
    let a = (1000.0 / x).min(100.0 / z);
    assert!(close(top, 10.0 / z) && close(a, 100.0 / z));
    let m = p.moves()[1];
    assert!(m.clamped);
    assert!(close(m.most, top * 60.0));
    assert!(close(m.acceleration, a));
    let want = 2.0 * top / a + (length - top * top / a) / top;
    assert!(close(p.seconds(), want), "{} vs {want}", p.seconds());
    assert_eq!(p.clamped(), (1, Some(1)));
}

/// A rapid goes at the most the axes allow along it, and a feed asked faster
/// is taken at the same; a feed within it is not.
#[test]
fn a_rapid_goes_at_the_top_speed() {
    let motion = even(6000.0, 1000.0, 0.01);
    let mut t = Toolpath::new();
    t.rapid_to(DVec3::ZERO).unwrap();
    t.rapid_to(dvec3(100.0, 0.0, 0.0)).unwrap();
    let rapid = plan(&t, &motion);
    assert!(close(rapid.seconds(), 1.1));
    assert!(close(rapid.moves()[1].asked, 6000.0));
    assert_eq!(rapid.clamped(), (0, None));
    // Diagonally, each axis at its own top speed: √2 as fast along it.
    let mut d = Toolpath::new();
    d.rapid_to(DVec3::ZERO).unwrap();
    d.rapid_to(dvec3(100.0, 100.0, 0.0)).unwrap();
    assert!(close(
        plan(&d, &motion).moves()[1].most,
        6000.0 * 2f64.sqrt()
    ));
    let fast = plan(&cut(&[[100.0, 0.0, 0.0]], 9000.0), &motion);
    assert!(close(fast.seconds(), 1.1));
    assert_eq!(fast.clamped(), (1, Some(1)));
    assert!(close(fast.asked_seconds(), 100.0 / 150.0));
    assert_eq!(
        plan(&cut(&[[100.0, 0.0, 0.0]], 6000.0), &motion)
            .clamped()
            .0,
        0
    );
}

/// A rapid down onto a plunge in line slows to the plunge's feed before it:
/// the slower of two moves sets the speed between them.
#[test]
fn the_slower_move_sets_the_speed_between_them() {
    let motion = even(6000.0, 1000.0, 0.01);
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 100.0)).unwrap();
    t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    t.feed_to(DVec3::ZERO, MoveRole::Plunge, 600.0).unwrap();
    let p = plan(&t, &motion);
    assert!(close(p.moves()[1].exit, 600.0));
    assert!(close(p.moves()[2].entry, 600.0));
    // Down 90 mm: up to 100 mm/s, down to 10, then 10 mm at 10 mm/s and stop.
    let rapid = 0.1 + 0.09 + (90.0 - 5.0 - (10_000.0 - 100.0) / 2000.0) / 100.0;
    let plunge = 0.01 + (10.0 - 0.05) / 10.0;
    assert!(close(p.seconds(), rapid + plunge), "{}", p.seconds());
}

/// No move, or a path of one, takes no time.
#[test]
fn nothing_takes_no_time() {
    let motion = even(6000.0, 1000.0, 0.01);
    assert_eq!(plan(&Toolpath::new(), &motion).seconds(), 0.0);
    let p = plan(&cut(&[], 1000.0), &motion);
    assert_eq!((p.seconds(), p.moves().len()), (0.0, 1));
    assert_eq!(p.cutting(), Cutting::default());
}
