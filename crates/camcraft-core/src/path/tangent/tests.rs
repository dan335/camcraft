use super::*;
use crate::path::fit::fit_arcs;
use crate::path::toolpath::{Move, MoveKind};
use crate::testing::cut_through;
use glam::dvec3;

const TOLERANCE: f64 = 0.01;

/// Points along the plan curve `at` from parameter `from` to `to`, about
/// `step` apart, each at the height `z` gives it.
fn along(
    at: impl Fn(f64) -> DVec2,
    z: impl Fn(f64) -> f64,
    from: f64,
    to: f64,
    step: f64,
) -> Vec<DVec3> {
    // Fine enough that the curve's length is known to far better than a step.
    let fine = 20_000;
    let mut out = vec![at(from).extend(z(from))];
    let mut since = 0.0;
    let mut prev = at(from);
    for k in 1..=fine {
        let u = from + (to - from) * k as f64 / fine as f64;
        let p = at(u);
        since += p.distance(prev);
        prev = p;
        if since >= step || k == fine {
            out.push(p.extend(z(u)));
            since = 0.0;
        }
    }
    out
}

/// The moves of `path` after its first, each with where it starts.
fn feeds(path: &Toolpath) -> Vec<(DVec3, Move)> {
    path.steps()
        .skip(1)
        .filter_map(|(at, m)| Some((at?, *m)))
        .collect()
}

/// At each join of `path`'s moves after the first, how far the direction
/// turns seen from above, in radians, and where.
fn turns(path: &Toolpath) -> Vec<(f64, DVec3)> {
    let moves = feeds(path);
    moves
        .windows(2)
        .map(|w| {
            let ((a0, a), (b0, b)) = (w[0], w[1]);
            let out = a.tangent_at(a0, 1.0).unwrap().truncate().normalize();
            let into = b.tangent_at(b0, 0.0).unwrap().truncate().normalize();
            (turn(out, into).abs(), b0)
        })
        .collect()
}

/// The most the direction turns at any join of `path` seen from above.
fn sharpest(path: &Toolpath) -> f64 {
    turns(path).iter().map(|t| t.0).fold(0.0, f64::max)
}

/// At each join of `path`'s moves after the first, how far the slope its
/// height climbs at changes, as an angle.
fn slope_changes(path: &Toolpath) -> Vec<f64> {
    let climb = |t: DVec3| t.z.atan2(t.truncate().length());
    let moves = feeds(path);
    moves
        .windows(2)
        .map(|w| {
            let ((a0, a), (b0, b)) = (w[0], w[1]);
            (climb(b.tangent_at(b0, 0.0).unwrap()) - climb(a.tangent_at(a0, 1.0).unwrap())).abs()
        })
        .collect()
}

/// Points along `path` within 0.01 mm of each other, from its start.
fn sampled(path: &Toolpath) -> Vec<DVec3> {
    let mut at = path.moves()[0].to;
    let mut out = vec![at];
    for m in &path.moves()[1..] {
        let n = (m.length(at) / 0.01).ceil().max(1.0) as usize;
        for k in 1..=n {
            out.push(m.point_at(at, k as f64 / n as f64));
        }
        at = m.to;
    }
    out
}

/// How far the furthest point of either of `a` and `b` is from the other,
/// in space, each sampled finely.
fn strays(a: &Toolpath, b: &Toolpath) -> f64 {
    let (pa, pb) = (sampled(a), sampled(b));
    let near = |p: DVec3, q: &[DVec3]| {
        q.windows(2)
            .map(|w| to_segment(p, w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    };
    let one = pa.iter().map(|&p| near(p, &pb)).fold(0.0, f64::max);
    let other = pb.iter().map(|&p| near(p, &pa)).fold(0.0, f64::max);
    one.max(other)
}

/// `points` cut through, fitted at the tolerance: checked to stand for them,
/// from and to the same points, every arc a helix about Z of at least the
/// smallest radius and under a half turn.
fn fitted(points: &[DVec3]) -> (Toolpath, FitReport) {
    let path = cut_through(points, 1000.0);
    let (fitted, report) = fit_tangent_arcs(&path, TOLERANCE).unwrap();
    assert_eq!(fitted.end(), path.end());
    assert_eq!(fitted.moves()[0], path.moves()[0]);
    let away = strays(&path, &fitted);
    assert!(away <= TOLERANCE + 1e-6, "strays {away}");
    for (at, m) in feeds(&fitted) {
        if let MoveKind::Arc(a) = m.kind {
            assert_eq!(a.axis, DVec3::Z);
            assert!(a.sweep.abs() < std::f64::consts::PI);
            assert!(a.radius(at) >= SMALLEST_RADIUS - 1e-9);
            assert!(a.radius(at) <= LARGEST_RADIUS + 1e-9);
        }
    }
    (fitted, report)
}

/// A circle's points, nearly all the way round, are fitted with a few arcs,
/// every join tangent.
#[test]
fn a_circle_is_fitted_tangent_at_every_join() {
    let points = along(
        |u| DVec2::new(5.0, 5.0) + DVec2::from_angle(u) * 20.0,
        |_| -3.0,
        0.0,
        6.0,
        0.2,
    );
    let (path, report) = fitted(&points);
    assert!(report.arcs >= 2 && report.after <= 6, "{report:?}");
    assert!(sharpest(&path) < 1e-9, "{}", sharpest(&path));
}

/// An ellipse's points are fitted with arcs joined tangentially, every one of
/// them, where the arcs fitted one by one meet at corners. Its tightest
/// radius is 13.3 mm.
#[test]
fn an_ellipse_is_fitted_tangent_at_every_join() {
    let points = along(
        |u| DVec2::new(30.0 * u.cos(), 20.0 * u.sin()),
        |_| 0.0,
        0.0,
        6.0,
        0.2,
    );
    let (path, report) = fitted(&points);
    assert!(report.arcs > 4 && report.after < 60, "{report:?}");
    assert!(sharpest(&path) < 1e-9, "{}", sharpest(&path));
    let (one_by_one, _) = fit_arcs(&cut_through(&points, 1000.0), TOLERANCE).unwrap();
    assert!(sharpest(&one_by_one) > 1e-3, "{}", sharpest(&one_by_one));
}

/// A curve that bends one way and then the other is fitted tangent through
/// where it straightens between.
#[test]
fn an_s_curve_is_fitted_tangent_through_its_inflection() {
    let points = along(
        |u| DVec2::new(u, 10.0 * (u / 10.0).sin()),
        |_| 0.0,
        0.0,
        60.0,
        0.2,
    );
    let (path, report) = fitted(&points);
    assert!(report.arcs > 2, "{report:?}");
    assert!(sharpest(&path) < 1e-9, "{}", sharpest(&path));
    let (one_by_one, _) = fit_arcs(&cut_through(&points, 1000.0), TOLERANCE).unwrap();
    assert!(sharpest(&one_by_one) > 1e-3, "{}", sharpest(&one_by_one));
}

/// A straight stretch going on into a curve is a line and arcs, the line
/// tangent to the arc it meets.
#[test]
fn a_straight_stretch_goes_on_into_a_curve_tangentially() {
    let mut points: Vec<DVec3> = (0..100)
        .map(|k| dvec3(-20.0 + 0.2 * k as f64, 0.0, 0.0))
        .collect();
    points.extend(along(
        |u| DVec2::new(0.0, 15.0) + DVec2::from_angle(u - std::f64::consts::FRAC_PI_2) * 15.0,
        |_| 0.0,
        0.0,
        2.0,
        0.2,
    ));
    let (path, report) = fitted(&points);
    assert!(report.arcs >= 1, "{report:?}");
    assert!(
        path.moves()
            .iter()
            .any(|m| m.kind == MoveKind::Linear && m.role == MoveRole::Cut),
        "no line"
    );
    assert!(sharpest(&path) < 1e-9, "{}", sharpest(&path));
    let (one_by_one, _) = fit_arcs(&cut_through(&points, 1000.0), TOLERANCE).unwrap();
    assert!(sharpest(&one_by_one) > 1e-3, "{}", sharpest(&one_by_one));
}

/// A spiral climbing a cone is fitted with helices, their height in a
/// straight line along each, every join tangent seen from above, and the
/// slope changing where they meet by no more than the bound.
#[test]
fn a_spiral_up_a_cone_climbs_steadily_along_each_arc() {
    let r = |u: f64| 10.0 + 2.0 * u / std::f64::consts::TAU;
    let points = along(
        |u| DVec2::from_angle(u) * r(u),
        |u| r(u) - 10.0,
        0.0,
        3.0 * std::f64::consts::TAU,
        0.2,
    );
    let (path, report) = fitted(&points);
    assert!(report.arcs > 10, "{report:?}");
    assert!(sharpest(&path) < 1e-9, "{}", sharpest(&path));
    // Each arc's height is where its share of the turn puts it.
    for (at, m) in feeds(&path) {
        if let MoveKind::Arc(a) = m.kind {
            let mid = a.point_at(at, m.to, 0.5);
            assert!((mid.z - 0.5 * (at.z + m.to.z)).abs() < 1e-9);
        }
    }
    // The path's own moves change their slope by far less than the bound.
    let own = slope_changes(&cut_through(&points, 1000.0))
        .into_iter()
        .fold(0.0, f64::max);
    assert!(own < SLOPE_KINK, "{own}");
    let most = slope_changes(&path).into_iter().fold(0.0, f64::max);
    assert!(most <= SLOPE_KINK + 1e-9, "{most}");
    let (one_by_one, _) = fit_arcs(&cut_through(&points, 1000.0), TOLERANCE).unwrap();
    assert!(sharpest(&one_by_one) > 1e-3, "{}", sharpest(&one_by_one));
}

/// A path round a circle whose height bends sharply, more than the slope may
/// change at a join, is fitted going on round tangentially all the same: the
/// slope changes there by what the path needs, within the tolerance, and the
/// program turns nowhere seen from above.
#[test]
fn a_sharp_bend_in_height_keeps_the_program_going_on_tangent() {
    let points = along(
        |u| DVec2::from_angle(u) * 20.0,
        |u| 0.5 * (20.0 * u - 20.0).max(0.0),
        0.0,
        2.0,
        0.2,
    );
    let (path, _) = fitted(&points);
    assert!(sharpest(&path) < 1e-9, "{}", sharpest(&path));
    let changes = slope_changes(&path);
    let over = changes.iter().filter(|&&c| c > SLOPE_KINK).count();
    assert!(over >= 1, "{changes:?}");
}

/// A path that turns a corner keeps it: the program turns there as the path
/// does, and nowhere else.
#[test]
fn a_corner_is_kept_and_every_other_join_is_tangent() {
    let mut points: Vec<DVec3> = (0..=100).map(|k| dvec3(0.2 * k as f64, 0.0, 0.0)).collect();
    points.extend(
        along(
            |u| DVec2::new(5.0, 0.0) + DVec2::from_angle(u) * 15.0,
            |_| 0.0,
            0.0,
            2.5,
            0.2,
        )
        .into_iter()
        .skip(1),
    );
    let (path, _) = fitted(&points);
    let bent: Vec<_> = turns(&path).into_iter().filter(|t| t.0 > 1e-9).collect();
    assert_eq!(bent.len(), 1, "{bent:?}");
    let (angle, at) = bent[0];
    assert!(
        (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-6,
        "{angle}"
    );
    assert!(at.distance(dvec3(20.0, 0.0, 0.0)) < 1e-9, "{at}");
}

/// The same path fitted twice is fitted the same.
#[test]
fn the_same_path_is_fitted_the_same() {
    let points = along(
        |u| DVec2::new(30.0 * u.cos(), 15.0 * u.sin()),
        |u| 0.3 * u,
        0.0,
        6.0,
        0.2,
    );
    let path = cut_through(&points, 1000.0);
    let (one, a) = fit_tangent_arcs(&path, TOLERANCE).unwrap();
    let (two, b) = fit_tangent_arcs(&path, TOLERANCE).unwrap();
    assert!(one.same_moves(&two));
    assert_eq!(a, b);
}

/// Fitted, every pass is the one it was, from and to the same points: it
/// keeps all it was told, and the cut is the one the same passes told
/// nothing make.
#[test]
fn a_pass_fitted_keeps_what_it_is() {
    use crate::testing::{all_told, facts_of, linked_through, told_each};
    let ring = |r: f64, z: f64| {
        along(
            |u| DVec2::from_angle(u) * r,
            |_| z,
            0.0,
            std::f64::consts::TAU,
            0.2,
        )
    };
    let (outer, inner) = (ring(20.0, -1.0), ring(10.0, -2.0));
    let rings = linked_through(&[&outer, &inner], 1000.0);
    let laid = told_each(&rings, all_told);
    let (fitted, report) = fit_tangent_arcs(&laid, TOLERANCE).unwrap();
    assert!(report.arcs > 0);
    assert!(fitted.same_moves(&fit_tangent_arcs(&rings, TOLERANCE).unwrap().0));
    assert_eq!(facts_of(&fitted), facts_of(&laid));
    assert_eq!(fitted.check(), Ok(()));
}
