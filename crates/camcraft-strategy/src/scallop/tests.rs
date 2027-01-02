use super::*;
use crate::ground::guided;
use camcraft_geom::contour::Contour;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_toolpath::cutter::allowance::Allowance;
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::path::toolpath::MoveRole;
use camcraft_toolpath::testing::{ball, disc, flat};
use glam::{DVec2, DVec3, dvec2};

/// Each pass in `path`: its points, in order. A pass ends at a link, and
/// where one ring is ramped onto the next without lifting: the next pass
/// starts where the ramp ends, and the ramp is in neither.
fn passes(path: &RatedPath) -> Vec<Vec<DVec3>> {
    let mut out: Vec<Vec<DVec3>> = Vec::new();
    let mut ramping = false;
    for m in path.moves() {
        match m.role {
            MoveRole::Link => out.push(vec![m.to]),
            MoveRole::Transition => {
                if !ramping {
                    out.push(Vec::new());
                }
                if let Some(p) = out.last_mut() {
                    *p = vec![m.to];
                }
            }
            _ => {
                if let Some(p) = out.last_mut() {
                    p.push(m.to);
                }
            }
        }
        ramping = m.role == MoveRole::Transition;
    }
    out
}

fn signed_area(points: &[DVec3]) -> f64 {
    let flat: Vec<DVec2> = points.iter().map(|p| p.truncate()).collect();
    Contour::new(flat).map_or(0.0, |c| c.signed_area())
}

fn square(half: f64) -> Region {
    Region::rectangle(DVec2::splat(-half), DVec2::splat(half))
}

fn params(stepover: f64) -> ScallopParams {
    ScallopParams {
        stepover,
        tolerance: 0.01,
        direction: CutDirection::Climb,
        ..Default::default()
    }
}

/// A plate, a square boundary: the passes are the square shrunk by whole
/// stepovers, the first the boundary itself, and cut from the boundary in.
#[test]
fn on_a_plate_the_passes_are_offsets_of_the_boundary() {
    let mesh = synthetic::plane(0.0, 20.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&flat(1.0)).unwrap();
    let s = 1.0;
    let (path, report) = scallop_finish(&seat, &square(8.0), &params(s)).unwrap();
    assert!(report.is_clean(), "{report:?}");
    let found = passes(&path);
    assert!(found.len() >= 8, "{}", found.len());
    let pitch = report.pitch;
    let mut levels = Vec::new();
    for pass in &found {
        // Away from the corners' diagonals, where the offsets meet.
        let ins: Vec<f64> = pass
            .iter()
            .filter(|p| (p.x.abs() - p.y.abs()).abs() > 2.0 * pitch)
            .map(|p| 8.0 - p.x.abs().max(p.y.abs()))
            .collect();
        let Some(&first) = ins.first() else { continue };
        let k = (first / s).round();
        for d in &ins {
            assert!((d - k * s).abs() < 1e-3, "{d} is not at {k} stepovers in");
        }
        levels.push(k);
        for p in pass {
            assert!(p.z.abs() < 1e-9);
        }
    }
    assert_eq!(levels.first(), Some(&0.0), "the boundary first");
    for w in levels.windows(2) {
        assert!(w[1] >= w[0], "outside in: {levels:?}");
    }
}

/// On a dome the passes are a stepover apart along the surface, however steep:
/// a ball's tip rides a sphere 12 across, so a pass at `r` from the middle is
/// `12·acos(r/12)` from the equator along it.
#[test]
fn on_a_dome_the_passes_are_a_stepover_apart_along_the_surface() {
    let (lat, lon) = (160, 240);
    let mesh = synthetic::uv_sphere(10.0, lat, lon);
    let sag = synthetic::uv_sphere_max_sag(10.0, lat, lon);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let s = 0.5;
    // A boundary at 7 from the middle, 36° down the dome.
    let edge = 12.0 * (7.0f64 / 12.0).acos();
    let (path, report) = scallop_finish(&seat, &disc(7.0), &params(s)).unwrap();
    assert!(report.is_clean(), "{report:?}");
    let along = |p: &DVec3| 12.0 * (p.truncate().length().min(12.0) / 12.0).acos() - edge;
    let mut found = passes(&path);
    // The last is the top-up, halfway from the last level to the crest.
    let top_up = found.pop().unwrap();
    let crest = 12.0 * 7f64.atan2((144.0f64 - 49.0).sqrt());
    let top_level = (crest / s).floor() * s;
    for p in &top_up {
        assert!(
            (along(p) - (top_level + crest) / 2.0).abs() < 0.25 * s,
            "{p:?}"
        );
    }
    let mut means = Vec::new();
    for pass in &found {
        let at: Vec<f64> = pass.iter().map(along).collect();
        let mean = at.iter().sum::<f64>() / at.len() as f64;
        let level = (mean / s).round() * s;
        for a in &at {
            // First order in the grid's pitch, most where the rings close in.
            assert!((a - level).abs() < 0.25 * s + sag, "{a} is not at {level}");
        }
        means.push(mean);
    }
    assert!(means.len() >= 10, "{}", means.len());
    for w in means.windows(2) {
        let gap = w[1] - w[0];
        assert!(
            (gap - s).abs() < 0.1 * s,
            "passes {gap} apart, not {s}: {means:?}"
        );
    }
}

/// Where the surface is outside the slope range, nothing is cut.
#[test]
fn slope_limits_are_kept_to() {
    let mesh = synthetic::uv_sphere(10.0, 120, 180);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let p = ScallopParams {
        slope_from: 20f64.to_radians(),
        slope_to: 50f64.to_radians(),
        ..params(0.5)
    };
    let (path, report) = scallop_finish(&seat, &disc(11.0), &p).unwrap();
    assert!(report.outside_slope > 0, "{report:?}");
    let (lo, hi) = (
        12.0 * 20f64.to_radians().sin(),
        12.0 * 50f64.to_radians().sin(),
    );
    let slack = 2.0 * report.pitch;
    let found = passes(&path);
    assert!(!found.is_empty());
    for pass in found {
        for q in pass {
            let r = q.truncate().length();
            assert!(r > lo - slack && r < hi + slack, "{r} outside {lo}..{hi}");
        }
    }
}

/// Each closed ring of `path` that `keep` takes by its points: whether it
/// goes round anticlockwise seen from above.
fn anticlockwise(path: &RatedPath, keep: impl Fn(&[DVec3]) -> bool) -> Vec<bool> {
    passes(path)
        .iter()
        .filter(|pass| pass.len() > 8 && keep(pass))
        .map(|pass| signed_area(pass))
        .filter(|a| a.abs() > 1.0)
        .map(|a| a > 0.0)
        .collect()
}

/// Climbing makes the surface on the tool's right, with a
/// clockwise spindle, whichever side is still to finish (decision 0096): a
/// ring down a hole's wall, the wall outside it, goes round anticlockwise,
/// from the boundary in and from the middle out alike, and cutting
/// conventional clockwise; round a dome's steep side, the dome inside it,
/// clockwise. On the level plate round the hole a ring goes as it always
/// did, toward the side still to finish.
#[test]
fn climbing_puts_the_wall_on_the_right_round_a_hollow_and_a_boss() {
    let mesh = synthetic::plate_with_hole(12.0, 5.0, 6.0, 64);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    // Down the hole's upright wall, below where the ball rolls over its rim.
    let in_the_hole = |pass: &[DVec3]| {
        pass.iter()
            .all(|q| q.truncate().length() < 5.5 && q.z < 3.9)
    };
    let on_the_plate = |pass: &[DVec3]| pass.iter().all(|q| q.truncate().length() > 7.5);
    for order in [PassOrder::OutsideIn, PassOrder::InsideOut] {
        for (direction, wall_anticlockwise) in [
            (CutDirection::Climb, true),
            (CutDirection::Conventional, false),
        ] {
            let p = ScallopParams {
                order,
                direction,
                bottom: 1.0,
                ..params(0.5)
            };
            let (path, _) = scallop_finish(&seat, &square(10.0), &p).unwrap();
            let down = anticlockwise(&path, in_the_hole);
            assert!(down.len() >= 4, "{order:?} {direction:?}: {down:?}");
            assert!(
                down.iter().all(|&a| a == wall_anticlockwise),
                "{order:?} {direction:?}: {down:?}"
            );
            // On the plate, toward the side still to finish as before:
            // climbing from the boundary in, clockwise.
            let level = anticlockwise(&path, on_the_plate);
            assert!(!level.is_empty(), "{order:?} {direction:?}");
            let finishing_clockwise =
                (order == PassOrder::OutsideIn) == (direction == CutDirection::Climb);
            assert!(
                level.iter().all(|&a| a != finishing_clockwise),
                "{order:?} {direction:?}: {level:?}"
            );
        }
    }

    let mesh = synthetic::uv_sphere(10.0, 120, 180);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    // Steeper than 50° where the ball's tip is more than 12 sin 50° out.
    let steep = |pass: &[DVec3]| pass.iter().all(|q| q.truncate().length() > 9.2);
    for order in [PassOrder::OutsideIn, PassOrder::InsideOut] {
        let p = ScallopParams {
            order,
            ..params(0.5)
        };
        let (path, _) = scallop_finish(&seat, &disc(11.0), &p).unwrap();
        let round = anticlockwise(&path, steep);
        assert!(round.len() >= 3, "{order:?}: {round:?}");
        assert!(round.iter().all(|&a| !a), "{order:?}: {round:?}");
    }
}

/// A ring that rides the stock's top and dips over a rim takes its way from
/// the dip: the top it rides is left bare and makes no surface (decision
/// 0096). On a plate whose top is the stock's, with the boundary's side
/// just inside a hole's rim, the first rings in from it ride the top all
/// round but there, where they dip over the rim, the hole inside each ring
/// and the wall outside it: climbing, they go anticlockwise, as down the
/// hole. Weighed with the top as if it made surface, the long level
/// stretches outweigh the dip, and they go toward the side still to
/// finish, clockwise from the boundary in.
#[test]
fn a_ring_over_a_bare_top_goes_the_way_its_dip_asks() {
    let mesh = synthetic::plate_with_hole(20.0, 5.0, 6.0, 64);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    let area = Region::rectangle(dvec2(-5.75, -10.0), dvec2(14.25, 10.0));
    // On the top somewhere, and over the rim, the hole inside it, somewhere
    // else: resting on the rim, not down the hole's wall.
    let dips = |pass: &[DVec3]| {
        let low = pass.iter().map(|q| q.z).fold(f64::INFINITY, f64::min);
        pass.iter().any(|q| q.z > 5.0 - 1e-6)
            && (4.5..4.95).contains(&low)
            && pass.iter().any(|q| q.x < -5.0)
    };
    let round = |stock_top: f64| {
        let p = ScallopParams {
            stock_top,
            bottom: 1.0,
            ..params(0.2)
        };
        let (path, _) = scallop_finish(&seat, &area, &p).unwrap();
        anticlockwise(&path, dips)
    };
    let bare = round(5.0);
    assert!(!bare.is_empty(), "no ring rides the top and dips");
    assert!(bare.iter().all(|&a| a), "{bare:?}");
    let weighed = round(f64::INFINITY);
    assert!(weighed.iter().any(|&a| !a), "{weighed:?}");
}

/// Both ways cuts as it always has: each ring toward the side still to
/// finish as climbing would have it there, whatever the wall. From the
/// middle of a dome out, that is outward on the tool's right,
/// anticlockwise, round its steep side too, where climbing goes clockwise
/// to have the dome on the right.
#[test]
fn both_ways_still_cuts_toward_the_side_still_to_finish() {
    let mesh = synthetic::uv_sphere(10.0, 120, 180);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let p = ScallopParams {
        order: PassOrder::InsideOut,
        direction: CutDirection::BothWays,
        ..params(0.5)
    };
    let (path, _) = scallop_finish(&seat, &disc(11.0), &p).unwrap();
    let all = anticlockwise(&path, |_| true);
    assert!(all.len() >= 8, "{all:?}");
    assert!(all.iter().all(|&a| a), "{all:?}");
}

/// Inside out, the innermost passes come first and the boundary last.
#[test]
fn inside_out_ends_on_the_boundary() {
    let mesh = synthetic::plane(0.0, 20.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&flat(1.0)).unwrap();
    let p = ScallopParams {
        order: PassOrder::InsideOut,
        ..params(1.0)
    };
    let (path, _) = scallop_finish(&seat, &square(6.0), &p).unwrap();
    let depth = |pass: &Vec<DVec3>| {
        pass.iter()
            .map(|q| 6.0 - q.x.abs().max(q.y.abs()))
            .fold(f64::MAX, f64::min)
    };
    let depths: Vec<f64> = passes(&path).iter().map(depth).collect();
    for w in depths.windows(2) {
        assert!(w[1] <= w[0] + 1e-6, "{depths:?}");
    }
    assert!(depths.last().unwrap().abs() < 1e-6);
}

/// A step's wall is cut by the passes themselves, round it at heights down
/// it; every point touches the part, resting on it or beside the wall, and is
/// never below where the tool rests there, and every cut between points is
/// within tolerance of it, seen in any direction: where the area's edge goes
/// over the wall's rounded top, nearly upright, a chord within the tolerance
/// of it sideways is further from it straight down.
#[test]
fn a_wall_is_cut_down_and_nothing_cuts_below_the_surface() {
    let mesh = synthetic::step(6.0, 20.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.5)).unwrap();
    let (path, report) = scallop_finish(&seat, &square(8.0), &params(0.8)).unwrap();
    assert!(report.is_clean(), "{report:?}");
    for m in path.moves() {
        let rest = seat.drop_at(m.to.x, m.to.y).unwrap();
        assert!(m.to.z >= rest - 1e-9, "{:?} is below {rest}", m.to);
        assert!(seat.machines(m.to, 0.01), "{:?} touches nothing", m.to);
    }
    // Down the upright face, beside it, the tool's radius out from it.
    let down: Vec<f64> = path
        .moves()
        .iter()
        .filter(|m| (m.to.x - 1.5).abs() < 0.01 && m.to.z > 0.2 && m.to.z < 4.3)
        .map(|m| m.to.z)
        .collect();
    assert!(down.len() > 10, "{} points down the wall", down.len());
    let mut prev: Option<DVec3> = None;
    for m in path.moves() {
        if m.role == MoveRole::Cut
            && let Some(a) = prev
        {
            for t in [0.25, 0.5, 0.75] {
                let q = a.lerp(m.to, t);
                // Where the tool rests anywhere within the tolerance of it,
                // seen from above.
                let floor = [DVec2::ZERO, DVec2::X, -DVec2::X, DVec2::Y, -DVec2::Y]
                    .iter()
                    .filter_map(|&d| {
                        let p = q.truncate() + d * 0.01;
                        seat.drop_at(p.x, p.y)
                    })
                    .fold(f64::MAX, f64::min);
                assert!(q.z >= floor - 0.01 - 1e-9, "{q:?} below {floor}");
            }
        }
        prev = Some(m.to);
    }
}

/// A strip whose middle rises more than half a stepover past its last pass
/// gets one more, near its middle.
#[test]
fn a_crest_gets_a_top_up() {
    let mesh = synthetic::plane(0.0, 60.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&flat(0.5)).unwrap();
    let strip = Region::rectangle(dvec2(-1.7, -20.0), dvec2(1.7, 20.0));
    let (path, report) = scallop_finish(&seat, &strip, &params(1.0)).unwrap();
    assert_eq!(report.top_ups, 1, "{report:?}");
    let nearest = passes(&path)
        .iter()
        .flatten()
        .filter(|q| q.y.abs() < 15.0)
        .map(|q| q.x.abs())
        .fold(f64::MAX, f64::min);
    assert!(
        nearest < 0.5,
        "nothing within half a stepover of the middle: {nearest}"
    );
}

#[test]
fn a_field_too_large_is_coarsened_then_refused() {
    let mesh = synthetic::plane(0.0, 20.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&flat(1.0)).unwrap();
    let coarse = ScallopParams {
        max_nodes: 2_000,
        ..params(1.0)
    };
    let (_, report) = scallop_finish(&seat, &square(8.0), &coarse).unwrap();
    assert!(report.coarsened && report.nodes <= 2_000, "{report:?}");
    let tiny = ScallopParams {
        max_nodes: 50,
        ..params(1.0)
    };
    assert!(matches!(
        scallop_finish(&seat, &square(8.0), &tiny),
        Err(StrategyError::FieldTooLarge { .. })
    ));
}

#[test]
fn rejects_unusable_parameters() {
    let mesh = synthetic::plane(0.0, 20.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&flat(1.0)).unwrap();
    for bad in [
        params(0.0),
        ScallopParams {
            tolerance: f64::NAN,
            ..params(1.0)
        },
        ScallopParams {
            slope_from: 1.0,
            slope_to: 0.5,
            ..params(1.0)
        },
        ScallopParams {
            slope_to: 2.0,
            ..params(1.0)
        },
    ] {
        assert!(scallop_finish(&seat, &square(5.0), &bad).is_err());
    }
}

/// The same passes on one thread or eight.
#[test]
fn is_deterministic() {
    let mesh = synthetic::uv_sphere(10.0, 60, 90);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    camcraft_toolpath::testing::same_on_one_and_eight(|| {
        scallop_finish(&seat, &disc(9.0), &params(0.8)).unwrap().0
    });
}

/// Stopped while it works, it ends there, stopped: it makes no passes.
#[test]
fn a_stopped_scallop_ends_stopped() {
    let mesh = synthetic::uv_sphere(10.0, 60, 90);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let control = camcraft_toolpath::control::Control::new(1);
    control.stop();
    let params = ScallopParams {
        watch: control.watch(0),
        ..params(0.5)
    };
    let found = scallop_finish(&seat, &disc(7.0), &params);
    assert_eq!(
        found.unwrap_err(),
        StrategyError::Stopped(camcraft_toolpath::control::Stopped)
    );
}

/// A plateau 6 high falling to a floor down a face at `degrees` from level,
/// along Y, its top edge at X0, the whole `half` across.
fn wall(degrees: f64, half: f64) -> camcraft_geom::mesh::TriMesh {
    let h = 6.0;
    let foot = if degrees >= 90.0 {
        0.0
    } else {
        h / degrees.to_radians().tan()
    };
    let v = vec![
        DVec3::new(-half, -half, h),
        DVec3::new(0.0, -half, h),
        DVec3::new(0.0, half, h),
        DVec3::new(-half, half, h),
        DVec3::new(foot, -half, 0.0),
        DVec3::new(half, -half, 0.0),
        DVec3::new(half, half, 0.0),
        DVec3::new(foot, half, 0.0),
    ];
    let t = vec![
        [0, 1, 2],
        [0, 2, 3],
        [4, 5, 6],
        [4, 6, 7],
        [1, 4, 7],
        [1, 7, 2],
    ];
    camcraft_geom::mesh::TriMesh::new(v, t).unwrap()
}

/// Down a wall, however steep, upright included, the passes are a stepover
/// apart along the surface the tool rides, over the edge, down the face and
/// round its foot onto the floor, and each is level along the wall. Measured
/// on that surface as the exact drop traces it across the wall, far from the
/// area's ends.
#[test]
fn down_a_wall_the_passes_are_a_stepover_apart_along_the_surface() {
    let (r, s) = (2.0, 0.5);
    for degrees in [90.0, 87.0, 84.0, 70.0, 50.0] {
        let mesh = wall(degrees, 40.0);
        let part = PartSurfaces::whole(DropCutter::new(&mesh));
        let seat = part.under(&ball(r)).unwrap();
        let area = Region::rectangle(dvec2(-3.0, -38.0), dvec2(36.0, 38.0));
        let (path, report) = scallop_finish(&seat, &area, &params(s)).unwrap();
        assert!(report.is_clean(), "{degrees}°: {report:?}");
        // The surface across the wall at Y0, and how far along it each point
        // of it is from the area's edge.
        let mut profile: Vec<(DVec2, f64)> = Vec::new();
        let mut x = -3.0;
        while x < 6.0 {
            let at = dvec2(x, seat.drop_at(x, 0.0).unwrap());
            let along = profile.last().map_or(0.0, |&(p, a)| a + p.distance(at));
            profile.push((at, along));
            x += 0.002;
        }
        let along = |q: DVec3| {
            let q = dvec2(q.x, q.z);
            profile
                .windows(2)
                .map(|w| {
                    let ((a, sa), (b, sb)) = (w[0], w[1]);
                    let t =
                        ((q - a).dot(b - a) / (b - a).length_squared().max(1e-18)).clamp(0.0, 1.0);
                    (q.distance(a.lerp(b, t)), sa + t * (sb - sa))
                })
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .unwrap()
        };
        let mut rings = Vec::new();
        for pass in passes(&path) {
            let near: Vec<(f64, f64)> = pass
                .iter()
                .filter(|q| q.y.abs() < 3.0 && q.x > -2.5 && q.x < 4.0)
                .map(|&q| along(q))
                .collect();
            if near.len() < 3 {
                continue;
            }
            for &(off, _) in &near {
                assert!(off < 0.01, "{degrees}°: a point {off} off the surface");
            }
            let mean = near.iter().map(|a| a.1).sum::<f64>() / near.len() as f64;
            let spread = near.iter().map(|a| (a.1 - mean).abs()).fold(0.0, f64::max);
            // Level to the field's distance across the triangles down the
            // wall, between its level vertices, some across the lattice and
            // some aslant it: within 0.03.
            assert!(spread < 0.03, "{degrees}°: a pass {spread} from level");
            rings.push(mean);
        }
        rings.sort_by(f64::total_cmp);
        assert!(rings.len() >= 15, "{degrees}°: {} passes", rings.len());
        for w in rings.windows(2) {
            let gap = w[1] - w[0];
            assert!(
                (gap - s).abs() < 0.05 * s,
                "{degrees}°: passes {gap} apart along the surface: {rings:?}"
            );
        }
    }
}

/// A sharp edge that is no ring round a hole, a step's top running right
/// across the area, is no break in the ground, though the tool rolls over it:
/// the ground is one field over all of it, as before strips were breaks, and
/// the rings cross the edge as they did (decision 0039).
#[test]
fn an_open_sharp_edge_is_no_break() {
    let mesh = synthetic::step(4.0, 12.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    let params = ScallopParams {
        order: PassOrder::InsideOut,
        ..params(0.5)
    };
    let area = square(10.0);
    let mut report = ScallopReport::default();
    let ground =
        super::sampled(&seat, &area, area.bounds().unwrap(), &params, &mut report).unwrap();
    let mut scratch = Vec::new();
    let rolls = (0..41)
        .filter(|&i| {
            let x = -2.0 + 0.1 * f64::from(i);
            seat.rest_in(x, 0.0, &mut scratch)
                .is_some_and(|(_, rolling)| rolling)
        })
        .count();
    assert!(
        rolls > 5,
        "the tool rolls over the step's edge at {rolls} places"
    );
    assert!(
        ground
            .edges()
            .iter()
            .all(|e| e.past != crate::ground::ROLLING),
        "an open edge broke the ground"
    );
    let fields = distance::Field::zones(&seat, &ground, &area, &params, &mut report);
    assert_eq!(fields.zones.len(), 1);
}

/// An egg, `half` long and half as wide, its blunt end at +X.
fn egg(half: f64) -> Contour {
    let points = (0..360)
        .map(|i| {
            let a = f64::from(i).to_radians();
            dvec2(
                half * a.cos(),
                0.5 * half * a.sin() * (1.0 + 0.15 * a.cos()),
            )
        })
        .collect();
    Contour::new(points).unwrap()
}

/// Inside out on a flat egg, the rings in from its edge stay smooth only so
/// far before they come to points at its ends; inside the last smooth one
/// the rings go out from a spine, the first pass, an open line midway
/// between the egg's two sides, its long axis, to within the grid's pitch
/// (decision 0040).
#[test]
fn a_flat_egg_is_ringed_out_from_its_spine() {
    let mesh = synthetic::plane(0.0, 30.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    let edge = egg(20.0);
    let area = Region::new(vec![edge.clone()]);
    let params = ScallopParams {
        order: PassOrder::InsideOut,
        ..params(0.5)
    };
    let (path, report) = scallop_finish(&seat, &area, &params).unwrap();
    assert!(report.is_clean(), "{report:?}");
    let found = passes(&path);
    let spine = &found[0];
    let (first, last) = (spine[0], spine[spine.len() - 1]);
    assert!(
        first.distance(last) > 5.0,
        "the first pass is no spine: {spine:?}"
    );
    for p in spine {
        assert!(
            p.y.abs() <= report.pitch,
            "the spine at {p} is off the egg's middle"
        );
    }
}

/// A level ring round a block standing on a floor, on the upright face of the
/// surface the tool rides beside the block's sides, its triangles upright to
/// a rounding: laid closed, every point at the ring's own height on the face,
/// a level move at that height, none dropped to the floor or the face's top.
#[test]
fn a_ring_on_an_upright_face_is_laid_closed_at_its_own_height() {
    use crate::lay::{LayParams, LayReport};
    use camcraft_geom::isoline;
    use camcraft_geom::trigrid::TriSurface;
    use camcraft_toolpath::cutter::surfaces::Group;
    let r = 2.0;
    let block = synthetic::cuboid(DVec3::new(-4.0, -4.0, 0.0), DVec3::new(4.0, 4.0, 5.0));
    let floor = synthetic::plane(0.0, 12.0);
    let part = PartSurfaces::grouped(vec![
        Group::new(block, Allowance::none(), true),
        Group::new(floor, Allowance::none(), true),
    ]);
    let seat = part.under(&ball(r)).unwrap();
    let area = square(9.0);
    let params = params(0.5);
    let mut report = ScallopReport::default();
    let ground =
        super::sampled(&seat, &area, area.bounds().unwrap(), &params, &mut report).unwrap();
    let mesh = &ground.mesh;
    let heights: Vec<f64> = (0..mesh.nodes())
        .map(|n| mesh.point(n).map_or(f64::NAN, |p| p.z))
        .collect();
    let sweep = LayParams {
        seed: params.stepover,
        tolerance: params.tolerance,
        max_cut_step: params.max_cut_step,
    };
    // The face stands from the floor to where the ball's middle is level
    // with the block's top, 3 up.
    for h in [0.7, 1.3, 2.1, 2.9] {
        let lines = isoline::lines(mesh, &heights, h, mesh.triangles().map(|(t, _)| t));
        assert_eq!(lines.len(), 1, "{h}");
        let ring = &lines[0];
        assert!(ring.closed, "{h}");
        let mut laid = LayReport::default();
        let runs = guided::sweep(
            &seat,
            &ground,
            (&ring.points, true),
            0.25 * params.tolerance,
            &sweep,
            &mut laid,
        );
        assert_eq!(runs.len(), 1, "{h}");
        assert!(runs[0].closed, "{h}");
        for p in &runs[0].points {
            assert!((p.z - h).abs() < 1e-9, "{h}: {p}");
            let out = (p.truncate().abs() - DVec2::splat(4.0))
                .max(DVec2::ZERO)
                .length();
            assert!((out - r).abs() < 1e-6, "{h}: {p} is {out} out");
        }
    }
}

/// A floor at the mouth of a channel a millimetre wider than the tool, 7 mm
/// wide, one wall of it going on past the mouth: the rings there come down off
/// one wall, cross the floor and go up the other, each broken from both, and
/// what is left on the floor is shorter than the tool's radius. The floor is
/// cut all along, a ring every stepover.
#[test]
fn the_floor_of_a_channel_little_wider_than_the_tool_is_cut() {
    let (lo, hi) = (dvec2(15.0, 20.0), dvec2(44.0, 38.0));
    let block = |x: [f64; 2], y: [f64; 2], top: f64| {
        synthetic::cuboid(DVec3::new(x[0], y[0], 0.0), DVec3::new(x[1], y[1], top))
    };
    let mesh = TriMesh::merged(&[
        &block([15.0, 38.0], [20.0, 38.0], 3.0),
        &block([24.0, 31.0], [30.0, 38.0], 8.0),
        &block([38.0, 44.0], [20.0, 30.0], 10.0),
        &block([38.0, 44.0], [30.0, 38.0], 6.0),
    ])
    .unwrap();
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(3.0)).unwrap();
    let p = params(0.6);
    let (path, report) = scallop_finish(&seat, &Region::rectangle(lo, hi), &p).unwrap();
    // Where the floor is cut across a line up the channel, 0.4 mm short of
    // where the ball meets the wall that goes on.
    let x = 34.6;
    let mut floor: Vec<f64> = vec![lo.y, hi.y];
    let mut from = DVec3::ZERO;
    for m in path.moves() {
        if m.role == MoveRole::Cut
            && from.z.max(m.to.z) < 3.0 + p.tolerance
            && from.x.min(m.to.x) <= x
            && from.x.max(m.to.x) >= x
        {
            floor.push(0.5 * (from.y + m.to.y));
        }
        from = m.to;
    }
    floor.sort_by(f64::total_cmp);
    let gap = floor.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    assert!(
        gap < 1.5 * p.stepover,
        "{gap} between {floor:?}, {report:?}"
    );
}

/// A channel little wider than the tool: 7 mm, right through a block, and
/// 6.5 mm, closed at one end. Near an open end the rings turn up the walls at
/// a slant, their runs over the floor broken from those up the walls where
/// neither is a plunge, and shorter than the tool's radius. The floor is cut
/// to each end, the rings a stepover apart, or two where they meet midway.
#[test]
fn a_narrow_channel_is_cut_to_its_ends() {
    for (wide, end) in [(7.0, 30.0), (6.5, 18.0)] {
        let block = |x: [f64; 2], y: [f64; 2], top: f64| {
            synthetic::cuboid(DVec3::new(x[0], y[0], 0.0), DVec3::new(x[1], y[1], top))
        };
        let past = 12.0 + wide;
        let mut blocks = vec![
            block([0.0, 12.0], [0.0, 30.0], 12.0),
            block([12.0, past], [0.0, end], 5.0),
            block([past, 34.0], [0.0, 30.0], 12.0),
        ];
        // How far the ball's middle goes along the channel.
        let mut last = end;
        if end < 30.0 {
            blocks.push(block([12.0, past], [end, 30.0], 12.0));
            last -= 3.0;
        }
        let mesh = TriMesh::merged(&blocks.iter().collect::<Vec<_>>()).unwrap();
        let part = PartSurfaces::whole(DropCutter::new(&mesh));
        let seat = part.under(&ball(3.0)).unwrap();
        let p = params(0.6);
        let area = Region::rectangle(dvec2(0.0, 0.0), dvec2(34.0, 30.0));
        let (path, report) = scallop_finish(&seat, &area, &p).unwrap();
        // Where the floor is cut across the middle of the channel.
        let x = 12.0 + 0.5 * wide;
        let mut floor: Vec<f64> = vec![0.0, last];
        let mut from = DVec3::ZERO;
        for m in path.moves() {
            if m.role == MoveRole::Cut
                && from.z.max(m.to.z) < 5.0 + p.tolerance
                && from.x.min(m.to.x) <= x
                && from.x.max(m.to.x) >= x
            {
                floor.push(0.5 * (from.y + m.to.y));
            }
            from = m.to;
        }
        floor.sort_by(f64::total_cmp);
        let gap = floor.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(
            gap < 2.1 * p.stepover,
            "{wide}: {gap} between {floor:?}, {report:?}"
        );
    }
}

/// A block standing up out of the Bottom, on a floor below it: from the
/// boundary in, the rings down its flank, beside it and nothing under the
/// tool to the Bottom, are cut first, from the top down, and the rings over
/// it after. Every point of those rings is a tool's radius out from the
/// block's upright sides, where the tool's side just touches them: dropped
/// there, the tool rests on the block's top edge or misses it and falls to
/// the floor, by rounding. Which rings are the flank's is known from how the
/// surface was built, not asked of a drop.
#[test]
fn outside_in_the_rings_down_a_flank_are_cut_first_from_the_top_down() {
    use camcraft_toolpath::cutter::surfaces::Group;
    let r = 2.0;
    let block = synthetic::cuboid(DVec3::new(-4.0, -4.0, 0.0), DVec3::new(4.0, 4.0, 5.0));
    let floor = synthetic::plane(0.0, 12.0);
    let part = PartSurfaces::grouped(vec![
        Group::new(block, Allowance::none(), true),
        Group::new(floor, Allowance::none(), true),
    ]);
    let seat = part.under(&ball(r)).unwrap();
    let p = ScallopParams {
        order: PassOrder::OutsideIn,
        bottom: 0.5,
        ..params(0.5)
    };
    let (path, report) = scallop_finish(&seat, &square(9.0), &p).unwrap();
    assert!(report.is_clean(), "{report:?}");
    // Each stretch of cutting, in order.
    let mut cuts: Vec<Vec<DVec3>> = Vec::new();
    let mut cutting = false;
    for m in path.moves() {
        let cut = m.role == MoveRole::Cut;
        if cut && !cutting {
            cuts.push(Vec::new());
        }
        if cut && let Some(c) = cuts.last_mut() {
            c.push(m.to);
        }
        cutting = cut;
    }
    // Down the flank: below where the ball's middle is level with the
    // block's top, a radius out from its sides.
    let out = |q: DVec3| {
        (q.truncate().abs() - DVec2::splat(4.0))
            .max(DVec2::ZERO)
            .length()
    };
    let down = |c: &[DVec3]| {
        c.iter()
            .all(|&q| (out(q) - r).abs() < 1e-6 && q.z < 3.0 - p.tolerance)
    };
    let flank = cuts.iter().take_while(|c| down(c)).count();
    assert!(flank >= 4, "{flank} rings first down the flank");
    assert!(
        cuts[flank..].iter().all(|c| !down(c)),
        "a ring down the flank cut after one over the block"
    );
    let heights: Vec<f64> = cuts[..flank]
        .iter()
        .map(|c| c.iter().map(|q| q.z).fold(f64::NEG_INFINITY, f64::max))
        .collect();
    for w in heights.windows(2) {
        assert!(w[1] < w[0] - 0.1, "down the flank at {heights:?}");
    }
    assert!(
        (heights[flank - 1] - p.bottom).abs() < p.tolerance,
        "the lowest down the flank at {heights:?}"
    );
}

/// A triangle of the surface the tool rides is steep where it stands
/// upright, where it leans a rounding past upright and faces down, and
/// where it has no plane, never gentle: the first two fall the way they
/// face, the last has no way down; a gentle one is gentle.
#[test]
fn an_upright_face_is_steep_however_it_rounds() {
    use camcraft_geom::surface::{Origin, Pieces, SurfaceMesh};
    let places = vec![
        // Upright, facing +X.
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.0, 1.0, 0.0),
        DVec3::new(0.0, 0.0, 1.0),
        // Leaning a rounding past upright, facing +X and down.
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.0, 1.0, 0.0),
        DVec3::new(1e-12, 0.0, 1.0),
        // No plane.
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.0, 1.0, 0.0),
        DVec3::new(0.0, 2.0, 0.0),
        // Gentle.
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(1.0, 0.0, 0.0),
        DVec3::new(0.0, 1.0, 0.1),
    ];
    let mesh = SurfaceMesh::of_pieces(
        Pieces {
            origin: vec![Origin::Level; places.len()],
            class: vec![0; places.len()],
            places,
            corners: vec![[0, 1, 2], [3, 4, 5], [6, 7, 8], [9, 10, 11]],
            whole: vec![false; 4],
            slots: vec![0; 4],
            spacing: 1.0,
        },
        0,
    );
    let x = Some(Some(DVec2::X));
    assert_eq!(guided::steep_at(&mesh, 0), x);
    assert_eq!(guided::steep_at(&mesh, 1), x);
    assert_eq!(guided::steep_at(&mesh, 2), Some(None));
    assert_eq!(guided::steep_at(&mesh, 3), None);
}
