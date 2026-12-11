use std::f64::consts::{FRAC_PI_2, TAU};

use glam::{DVec2, dvec2};

use super::*;

/// The tool's radius the passes are drawn for.
const R: f64 = 3.0;

/// The pass of a tool of radius [`R`]'s centre round a block `2a` by `2b`
/// about the origin, its corners rounded `rho`, anticlockwise from the
/// middle of its −Y side, so the block is on its left: points a millimetre
/// apart along its sides, five degrees round its corners.
fn round_block(a: f64, b: f64, rho: f64) -> Vec<DVec2> {
    let (ia, ib) = (a - rho, b - rho);
    let r = R + rho;
    let mut points = Vec::new();
    let side = |from: DVec2, to: DVec2, points: &mut Vec<DVec2>| {
        let n = from.distance(to).ceil().max(1.0);
        let mut k = 0.0;
        while k < n {
            points.push(from.lerp(to, k / n));
            k += 1.0;
        }
    };
    let corners = [
        (dvec2(ia, -ib), -FRAC_PI_2),
        (dvec2(ia, ib), 0.0),
        (dvec2(-ia, ib), FRAC_PI_2),
        (dvec2(-ia, -ib), std::f64::consts::PI),
    ];
    let start = dvec2(0.0, -ib - r);
    let mut at = start;
    for (c, from) in corners {
        let onto = c + DVec2::from_angle(from) * r;
        side(at, onto, &mut points);
        for k in 0..18 {
            points.push(c + DVec2::from_angle(from + f64::from(k) * FRAC_PI_2 / 18.0) * r);
        }
        at = c + DVec2::from_angle(from + FRAC_PI_2) * r;
    }
    side(at, start, &mut points);
    points
}

/// A disc's pass, `radius` round, anticlockwise from +X, a point every
/// degree.
fn disc(radius: f64) -> Vec<DVec2> {
    (0..360)
        .map(|k| DVec2::from_angle(f64::from(k) * TAU / 360.0) * radius)
        .collect()
}

fn grain(along: DVec2, clockwise: bool) -> WallGrain {
    WallGrain {
        grain: along.normalize(),
        clockwise,
    }
}

/// Where each of `wall`'s corners is, the middle of its turn, and whether it
/// is weak.
fn corners(wall: &Wall, points: &[DVec2]) -> Vec<(DVec2, bool)> {
    wall.corners
        .iter()
        .map(|c| {
            let n = points.len();
            let mut sum = DVec2::ZERO;
            let mut count = 0.0;
            let mut i = c.first;
            loop {
                sum += points[i];
                count += 1.0;
                if i == c.last {
                    break;
                }
                i = (i + 1) % n;
            }
            (sum / count, c.weak)
        })
        .collect()
}

/// The quadrants, as signs of X and Y, of the corners that are weak.
fn weak_quadrants(wall: &Wall, points: &[DVec2]) -> Vec<(f64, f64)> {
    let mut q: Vec<(f64, f64)> = corners(wall, points)
        .into_iter()
        .filter(|c| c.1)
        .map(|(p, _)| (p.x.signum(), p.y.signum()))
        .collect();
    q.sort_by(|a, b| a.partial_cmp(b).unwrap());
    q
}

#[test]
fn a_blocks_weak_corners_with_the_grain_along_x_are_its_plus_plus_and_minus_minus_ones() {
    let points = round_block(50.0, 20.0, 0.0);
    let wall = Wall::read(&points, true, R, &grain(DVec2::X, true)).unwrap();
    assert_eq!(wall.corners.len(), 4);
    assert!(wall.corners.iter().all(|c| c.outside));
    assert_eq!(weak_quadrants(&wall, &points), [(-1.0, -1.0), (1.0, 1.0)]);
    // Its ends are across the grain, its sides along.
    let mut across: Vec<f64> = wall.faces.iter().map(|f| f.across).collect();
    across.sort_by(f64::total_cmp);
    assert!(across[0] < 1e-9 && across[1] < 1e-9, "{across:?}");
    assert!(
        across[2] > 1.0 - 1e-9 && across[3] > 1.0 - 1e-9,
        "{across:?}"
    );
}

#[test]
fn the_weak_corners_are_the_same_whichever_way_the_pass_is_cut() {
    let mut points = round_block(50.0, 20.0, 0.0);
    points.reverse();
    // Clockwise round the block, which is on the pass's right: climbing.
    let wall = Wall::read(&points, false, R, &grain(DVec2::X, true)).unwrap();
    assert_eq!(weak_quadrants(&wall, &points), [(-1.0, -1.0), (1.0, 1.0)]);
}

#[test]
fn a_counter_clockwise_spindle_or_the_grain_along_y_makes_the_other_two_weak() {
    let points = round_block(50.0, 20.0, 0.0);
    let ccw = Wall::read(&points, true, R, &grain(DVec2::X, false)).unwrap();
    assert_eq!(weak_quadrants(&ccw, &points), [(-1.0, 1.0), (1.0, -1.0)]);
    let along_y = Wall::read(&points, true, R, &grain(DVec2::Y, true)).unwrap();
    assert_eq!(
        weak_quadrants(&along_y, &points),
        [(-1.0, 1.0), (1.0, -1.0)]
    );
}

#[test]
fn a_pockets_corners_are_inside_and_never_weak() {
    // Round a pocket the part is outside the pass: on its right going
    // anticlockwise.
    let points = round_block(50.0, 20.0, 0.0);
    let wall = Wall::read(&points, false, R, &grain(DVec2::X, true)).unwrap();
    assert_eq!(wall.corners.len(), 4);
    assert!(wall.corners.iter().all(|c| !c.outside && !c.weak));
}

#[test]
fn a_small_rounding_is_still_a_corner_and_a_large_one_is_not() {
    let small = round_block(50.0, 20.0, 1.0);
    let wall = Wall::read(&small, true, R, &grain(DVec2::X, true)).unwrap();
    assert_eq!(wall.corners.len(), 4);
    assert_eq!(weak_quadrants(&wall, &small), [(-1.0, -1.0), (1.0, 1.0)]);
    let large = round_block(50.0, 20.0, 10.0);
    let wall = Wall::read(&large, true, R, &grain(DVec2::X, true)).unwrap();
    assert!(wall.corners.is_empty(), "{:?}", wall.corners);
}

#[test]
fn a_disc_has_no_corners_and_starts_where_its_wall_runs_along_the_grain() {
    let points = disc(20.0);
    let wall = Wall::read(&points, true, R, &grain(DVec2::X, true)).unwrap();
    assert!(wall.corners.is_empty());
    let start = wall.started()[0];
    assert!(
        start.y.abs() > 20.0 - 1e-6 && start.x.abs() < 0.5,
        "{start}"
    );
    // Along Y, it starts at ±X.
    let wall = Wall::read(&points, true, R, &grain(DVec2::Y, true)).unwrap();
    let start = wall.started()[0];
    assert!(
        start.x.abs() > 20.0 - 1e-6 && start.y.abs() < 0.5,
        "{start}"
    );
}

#[test]
fn a_block_starts_halfway_along_a_side_on_long_grain() {
    let points = round_block(50.0, 20.0, 0.0);
    let wall = Wall::read(&points, true, R, &grain(DVec2::X, true)).unwrap();
    let started = wall.started();
    let s = started[0];
    assert!((s.y.abs() - 23.0).abs() < 1e-9 && s.x.abs() < 1.0, "{s}");
    // Along Y, halfway along an end.
    let wall = Wall::read(&points, true, R, &grain(DVec2::Y, true)).unwrap();
    let s = wall.started()[0];
    assert!((s.x.abs() - 53.0).abs() < 1e-9 && s.y.abs() < 1.0, "{s}");
    // Every point is kept, in order, with one put at the start.
    assert!(started.len() == points.len() || started.len() == points.len() + 1);
}

#[test]
fn at_thirty_degrees_a_block_starts_on_the_side_nearer_the_grain() {
    // Grain at 30° to the long sides: they are within 20° of nothing, so it
    // starts halfway along the face least across it, a long side.
    let points = round_block(50.0, 20.0, 0.0);
    let g = DVec2::from_angle(30f64.to_radians());
    let wall = Wall::read(&points, true, R, &grain(g, true)).unwrap();
    let s = wall.started()[0];
    assert!((s.y.abs() - 23.0).abs() < 1e-9, "{s}");
    // The ends are more across, sin 60° against sin 30°: still weak at
    // the same two corners.
    assert_eq!(weak_quadrants(&wall, &points), [(-1.0, -1.0), (1.0, 1.0)]);
}

/// [`round_block`] the other way round, clockwise, the block on its right:
/// climbing, with a clockwise spindle.
fn climbing_block(a: f64, b: f64) -> Vec<DVec2> {
    let mut points = round_block(a, b, 0.0);
    points.reverse();
    points
}

/// Each of `cuts` checked as one end of a block `2a` wide cut first, down
/// the +X end from past +X+Y or up the −X end from past −X−Y, as far as
/// `to` from the middle, then a millimetre off the wall.
fn ends_cut_first(cuts: &[Vec<DVec2>], a: f64, b: f64, to: f64) {
    assert_eq!(cuts.len(), 2);
    let x = a + R;
    for cut in cuts {
        let (start, last) = (cut[0], *cut.last().unwrap());
        let along = cut[cut.len() - 2];
        let s = start.x.signum();
        assert!((start.x - s * x).abs() < 1e-9, "{start}");
        assert!((start.y - s * (b + R + PAST)).abs() < 1e-9, "{start}");
        assert!(
            cut[..cut.len() - 1]
                .iter()
                .all(|p| (p.x - s * x).abs() < 1e-9),
            "{cut:?}"
        );
        assert!((along.y + s * to).abs() < 1e-9, "{along}");
        assert!(
            (last - along - dvec2(s * PAST, 0.0)).length() < 1e-9,
            "{last}"
        );
    }
}

#[test]
fn a_climbing_pass_cuts_each_weak_corner_first_a_diameter_on() {
    let points = climbing_block(50.0, 20.0);
    let wall = Wall::read(&points, false, R, &grain(DVec2::X, true)).unwrap();
    let mut count = WallCount::default();
    let cuts = wall.first_cuts(|_| true, &mut count);
    assert_eq!(
        count,
        WallCount {
            passes: 1,
            corners: 4,
            weak: 2,
            first: 2,
            no_room: 0
        }
    );
    // From past the corner to a diameter on along the end, 14 from the
    // middle.
    ends_cut_first(&cuts, 50.0, 20.0, -(20.0 - FIRST_RUN * R));
}

#[test]
fn an_end_shorter_than_two_diameters_is_cut_whole() {
    let points = climbing_block(50.0, 5.0);
    let wall = Wall::read(&points, false, R, &grain(DVec2::X, true)).unwrap();
    let cuts = wall.first_cuts(|_| true, &mut WallCount::default());
    ends_cut_first(&cuts, 50.0, 5.0, 5.0);
}

#[test]
fn a_conventional_pass_comes_to_its_ends_first_and_cuts_nothing_first() {
    // Anticlockwise, the block on its left: the edge sweeps the way the
    // tool goes and leaves each end before the pass comes to the side.
    let points = round_block(50.0, 20.0, 0.0);
    let wall = Wall::read(&points, true, R, &grain(DVec2::X, true)).unwrap();
    let mut count = WallCount::default();
    assert!(wall.first_cuts(|_| true, &mut count).is_empty());
    assert_eq!((count.weak, count.first, count.no_room), (2, 0, 0));
}

#[test]
fn a_side_of_one_stretch_is_a_face_not_part_of_a_corner() {
    let points: Vec<DVec2> = climbing_block(50.0, 20.0)
        .into_iter()
        .filter(|p| p.x.abs() >= 50.0 - 1e-9 && p.y.abs() >= 20.0 - 1e-9)
        .collect();
    let wall = Wall::read(&points, false, R, &grain(DVec2::X, true)).unwrap();
    assert_eq!(wall.corners.len(), 4);
    let cuts = wall.first_cuts(|_| true, &mut WallCount::default());
    ends_cut_first(&cuts, 50.0, 20.0, -(20.0 - FIRST_RUN * R));
}

#[test]
fn an_end_with_no_room_past_its_corner_is_left_to_the_pass() {
    let points = climbing_block(50.0, 20.0);
    let wall = Wall::read(&points, false, R, &grain(DVec2::X, true)).unwrap();
    let mut count = WallCount::default();
    let cuts = wall.first_cuts(|p| p.y.abs() <= 23.0 + 1e-9, &mut count);
    assert!(cuts.is_empty());
    assert_eq!((count.first, count.no_room), (0, 2));
}

#[test]
fn the_longest_run_goes_round_the_end() {
    assert_eq!(
        longest_run(&[true, false, true, true, false, true, true, true]),
        Some((5, 4))
    );
    assert_eq!(longest_run(&[false, false]), None);
    assert_eq!(longest_run(&[true, true]), Some((0, 2)));
}
