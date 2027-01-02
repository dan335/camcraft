use super::*;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::path::toolpath::MoveRole;
use camcraft_toolpath::testing::{ball, dome, flat};
use glam::DVec3;
use glam::dvec2;

const TOLERANCE: f64 = 0.02;

fn passes(path: &RatedPath) -> Vec<Vec<DVec3>> {
    let mut out: Vec<Vec<DVec3>> = Vec::new();
    for m in path.moves() {
        match m.role {
            MoveRole::Link => out.push(vec![m.to]),
            _ => {
                if let Some(p) = out.last_mut() {
                    p.push(m.to);
                }
            }
        }
    }
    out
}

/// A pass's level, if every point of it is at it.
fn at_level(run: &[DVec3]) -> Option<f64> {
    let z = run.first()?.z;
    run.iter().all(|p| (p.z - z).abs() < 1e-12).then_some(z)
}

fn run(
    mesh: &TriMesh,
    tool: &EffectiveTool,
    params: &WaterlineParams,
) -> (RatedPath, WaterlineReport) {
    let part = PartSurfaces::whole(DropCutter::new(mesh));
    let mut reach = LevelReach::new(mesh, tool, params.tolerance).unwrap();
    let area = Region::rectangle(dvec2(-30.0, -30.0), dvec2(30.0, 30.0));
    waterline(&mut reach, &part.under(tool).unwrap(), &area, params).unwrap()
}

/// A 10 mm square boss, 5 mm tall.
fn boss() -> TriMesh {
    synthetic::cuboid(DVec3::new(-5.0, -5.0, 0.0), DVec3::new(5.0, 5.0, 5.0))
}

fn params(top: f64, bottom: f64, stepdown: f64) -> WaterlineParams {
    WaterlineParams {
        stepdown,
        top,
        bottom,
        tolerance: TOLERANCE,
        ..Default::default()
    }
}

#[test]
fn a_boss_has_a_ring_at_every_level_on_its_wall() {
    // A 10 mm square boss 5 mm tall on a plate.
    let mesh = boss();
    let tool = flat(1.5);
    let (path, report) = run(&mesh, &tool, &params(5.0, 0.0, 1.0));
    let passes = passes(&path);
    assert!(report.levels >= 5, "{report:?}");
    assert!(!passes.is_empty());
    for pass in &passes {
        let z = at_level(pass).expect("every pass at its level");
        assert!((0.0..=5.0 + 1e-9).contains(&z));
        // Each point is a tool radius off the boss's side, within tolerance.
        for p in pass {
            let d = (p.x.abs().max(p.y.abs())) - 5.0;
            let corner = (dvec2(p.x.abs(), p.y.abs()) - dvec2(5.0, 5.0)).max(DVec2::ZERO);
            let off = if corner.x > 0.0 && corner.y > 0.0 {
                corner.length()
            } else {
                d
            };
            assert!(
                (off - 1.5).abs() <= TOLERANCE,
                "{p} is {off} off the boss, not 1.5"
            );
        }
    }
}

/// How far `p` is off the 10 mm boss's side, seen from above.
fn off_boss(p: DVec3) -> f64 {
    let corner = (dvec2(p.x.abs(), p.y.abs()) - dvec2(5.0, 5.0)).max(DVec2::ZERO);
    if corner.x > 0.0 && corner.y > 0.0 {
        corner.length()
    } else {
        p.x.abs().max(p.y.abs()) - 5.0
    }
}

/// With two finishing passes half a millimetre apart and a spring pass, each
/// level has a ring a millimetre off the wall, then half a millimetre off,
/// both at the cutting feed, then the ring at the wall twice at the
/// finishing feed; without, the passes are as they were.
#[test]
fn finishing_passes_step_in_to_the_wall_at_each_level() {
    let mesh = boss();
    let tool = flat(1.5);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let params = WaterlineParams {
        ..params(5.0, 0.0, 2.5)
    };
    let off = [1.0, 0.5]
        .into_iter()
        .map(|d| {
            let grown = EffectiveTool::of(
                tool.base(),
                *tool.allowance() + Allowance::new(d, 0.0).unwrap(),
            )
            .unwrap();
            (d, part.under(&grown).unwrap())
        })
        .collect();
    let finishing = WallFinishing { off, repeat: true };
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let area = Region::rectangle(dvec2(-30.0, -30.0), dvec2(30.0, 30.0));
    let seat = part.under(&tool).unwrap();
    let (path, report) =
        finished_waterline(&mut reach, &seat, &area, &params, Some(&finishing)).unwrap();
    let (plain, plain_report) = waterline(&mut reach, &seat, &area, &params).unwrap();
    assert_eq!(report.levels, plain_report.levels);
    assert_eq!(report.rings, plain_report.rings);
    assert_eq!(report.passes, 4 * plain_report.passes, "{report:?}");

    // Each pass's distance off the wall and its feed, in the order cut.
    let cut: Vec<(f64, f64, Option<Rate>)> = {
        let mut out = Vec::new();
        for m in path.moves() {
            if m.role == MoveRole::Link {
                out.push((m.to.z, off_boss(m.to), None));
            } else if m.role == MoveRole::Cut
                && let Some(last) = out.last_mut()
            {
                last.2 = m.feed;
            }
        }
        out
    };
    let levels = usize::try_from(plain_report.levels).unwrap();
    assert_eq!(cut.len(), 4 * levels, "{cut:?}");
    for (i, level) in cut.chunks(4).enumerate() {
        let z = level[0].0;
        let want = [
            (1.5 + 1.0, Some(Rate::CUT)),
            (1.5 + 0.5, Some(Rate::CUT)),
            (1.5, Some(Rate::FINISHING)),
            (1.5, Some(Rate::FINISHING)),
        ];
        for (&(at, off, feed), (want_off, want_feed)) in level.iter().zip(want) {
            assert_eq!(at, z, "level {i}: {level:?}");
            assert!((off - want_off).abs() <= TOLERANCE, "level {i}: {level:?}");
            assert_eq!(feed, want_feed, "level {i}: {level:?}");
        }
    }
    // Every point of every pass is as far off the wall as its pass's start.
    let wants = [2.5, 2.0, 1.5, 1.5];
    for (k, pass) in passes(&path).iter().enumerate() {
        for &p in pass {
            assert!(
                (off_boss(p) - wants[k % 4]).abs() <= TOLERANCE,
                "pass {k}: {p} is {} off",
                off_boss(p)
            );
        }
    }
    assert!(
        passes(&plain)
            .iter()
            .flatten()
            .all(|&p| (off_boss(p) - 1.5).abs() <= TOLERANCE)
    );
}

/// Round two bosses, each boss's finishing passes are cut together, those
/// off its wall and then the one at it, before the tool goes to the other:
/// once from one to the other at each level, as without them.
#[test]
fn each_walls_finishing_passes_are_cut_together() {
    let a = synthetic::cuboid(DVec3::new(-15.0, -5.0, 0.0), DVec3::new(-5.0, 5.0, 5.0));
    let b = synthetic::cuboid(DVec3::new(5.0, -5.0, 0.0), DVec3::new(15.0, 5.0, 5.0));
    let mesh = TriMesh::merged(&[&a, &b]).unwrap();
    let tool = flat(1.5);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let params = params(5.0, 0.0, 2.5);
    let grown = EffectiveTool::of(
        tool.base(),
        *tool.allowance() + Allowance::new(0.5, 0.0).unwrap(),
    )
    .unwrap();
    let finishing = WallFinishing {
        off: vec![(0.5, part.under(&grown).unwrap())],
        repeat: false,
    };
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let area = Region::rectangle(dvec2(-30.0, -30.0), dvec2(30.0, 30.0));
    let seat = part.under(&tool).unwrap();
    let (path, report) =
        finished_waterline(&mut reach, &seat, &area, &params, Some(&finishing)).unwrap();
    // Which boss each pass goes round, in the order cut.
    let sides: Vec<bool> = passes(&path).iter().map(|p| p[0].x < 0.0).collect();
    let levels = usize::try_from(report.levels).unwrap();
    assert_eq!(sides.len() as u64, report.passes);
    assert_eq!(sides.len(), 4 * levels, "{sides:?}");
    let crossings = sides.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(
        crossings < 2 * levels,
        "{crossings} crossings in {} levels: {sides:?}",
        report.levels
    );
    for pair in sides.chunks(2) {
        assert_eq!(pair[0], pair[1], "a boss's two passes together: {sides:?}");
    }
}

/// A block 5 high with a notch exactly as wide as the tool, 6 mm, open at
/// its edge Y-10, 6 mm deep, between X-3 and X3.
fn notched() -> TriMesh {
    let left = synthetic::cuboid(DVec3::new(-15.0, -10.0, 0.0), DVec3::new(-3.0, 10.0, 5.0));
    let right = synthetic::cuboid(DVec3::new(3.0, -10.0, 0.0), DVec3::new(15.0, 10.0, 5.0));
    let back = synthetic::cuboid(DVec3::new(-3.0, -4.0, 0.0), DVec3::new(3.0, 10.0, 5.0));
    TriMesh::merged(&[&left, &right, &back]).unwrap()
}

/// Out of the notch's mouth, where the tool's centre rounds its two corners
/// on circles 3 mm round them that meet at X0: a point 0.02 mm into the
/// left one, 0.5 mm out of the mouth, is pulled out onto it, though the
/// point the reach out takes it to is in the right one. Before, it was not
/// pulled at all, and a chord with its middle there was kept straight
/// through the corner.
#[test]
fn a_point_in_a_neck_narrower_than_the_reach_is_pulled_out_of_it() {
    let mesh = notched();
    let tool = flat(3.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&tool).unwrap();
    let mut puller = Puller {
        seat: &seat,
        z: 2.5,
        reach_by: 0.2,
        tolerance: 0.05,
        scratch: Vec::new(),
    };
    let y = -10.5;
    // Where the circles round the corners cross Y-10.5, either side of X0.
    let edge = -3.0 + (9.0_f64 - 0.25).sqrt();
    let p = dvec2(edge - 0.02, y);
    let inward = dvec2(-1.0, 0.0);
    assert!(puller.touches(p));
    assert!(puller.touches(p - inward * puller.reach_by), "the far side");
    let on = puller.onto(p, inward).expect("pulled out of the near side");
    assert!(!puller.touches(on), "{on}");
    assert!((on.x - edge).abs() < 0.05 * PULL_TO + 1e-6, "{on} {edge}");
    assert!((on.y - y).abs() < 1e-12, "{on}");
}

/// The notch exactly as wide as the tool, cut level by level: every move
/// keeps out of the part to the tolerance.
#[test]
fn a_notch_the_tools_width_is_followed_to_the_tolerance() {
    use camcraft_toolpath::cutter::keep_out::KeepOut;
    let mesh = notched();
    let tool = flat(3.0);
    let tolerance = 0.05;
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&tool).unwrap();
    let mut reach = LevelReach::new(&mesh, &tool, tolerance).unwrap();
    let area = Region::rectangle(dvec2(-30.0, -30.0), dvec2(30.0, 30.0));
    let params = WaterlineParams {
        tolerance,
        ..params(5.0, 0.0, 1.0)
    };
    let (path, report) = waterline(&mut reach, &seat, &area, &params).unwrap();
    assert!(report.passes >= 5, "{report:?}");
    let keep = KeepOut::new(&seat, tolerance);
    let moves = path.moves();
    let mut from = moves[0].to;
    let mut into = Vec::new();
    for m in moves {
        if m.role != MoveRole::Rapid && !m.role.is_unplanned() && !keep.keeps_out(from, m) {
            into.push((from, m.to));
        }
        from = m.to;
    }
    assert!(
        into.is_empty(),
        "{} move(s) into the part: {into:?}",
        into.len()
    );
}

#[test]
fn every_point_is_where_the_tool_first_touches() {
    let mesh = dome();
    let tool = ball(2.0);
    let cutter = DropCutter::new(&mesh);
    let (path, report) = run(&mesh, &tool, &params(9.0, 0.5, 1.0));
    assert!(report.pulled > 0, "{report:?}");
    for pass in passes(&path) {
        for &p in &pass {
            let h = cutter.drop_at(&tool, p.x, p.y).unwrap();
            // Clear, and touching within the tolerance.
            assert!(h <= p.z + 1e-9, "{p} is in the part: {h}");
            assert!(p.z - h <= TOLERANCE, "{p} is {} off the part", p.z - h);
        }
    }
}

#[test]
fn a_coarse_region_still_puts_every_point_on_the_part() {
    let mesh = dome();
    let tool = ball(2.0);
    let cutter = DropCutter::new(&mesh);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    // Bands and arcs ten times coarser than the tolerance asked for.
    let mut reach = LevelReach::new(&mesh, &tool, 10.0 * TOLERANCE).unwrap();
    let area = Region::rectangle(dvec2(-30.0, -30.0), dvec2(30.0, 30.0));
    let (path, report) = waterline(
        &mut reach,
        &part.under(&tool).unwrap(),
        &area,
        &params(9.0, 0.5, 1.0),
    )
    .unwrap();
    assert!(report.passes > 5, "{report:?}");
    for pass in passes(&path) {
        for w in pass.windows(2) {
            let (a, b) = (w[0], w[1]);
            // Each point clear of the part and touching it within the
            // tolerance; a chord between, as any pass's, within the
            // tolerance of it either way.
            for p in [a, b] {
                let h = cutter.drop_at(&tool, p.x, p.y).unwrap();
                assert!(h <= p.z + 1e-9, "{p} is in the part: {h}");
                assert!(p.z - h <= TOLERANCE, "{p} is {} off the part", p.z - h);
            }
            // Measured across the chord, as a wall's is: on a steep one a
            // hair across is a long way up or down.
            let m = a.midpoint(b);
            let across = (b - a).truncate().normalize().perp() * TOLERANCE;
            let clear = |q: glam::DVec2| {
                cutter
                    .drop_at(&tool, q.x, q.y)
                    .is_none_or(|h| h <= m.z + 1e-9)
            };
            let (here, left, right) = (m.truncate(), m.truncate() + across, m.truncate() - across);
            assert!(
                clear(here) || clear(left) || clear(right),
                "{m} is more than the tolerance into the part"
            );
            assert!(
                !clear(left) || !clear(right),
                "{m} is more than the tolerance off the part"
            );
        }
    }
}

/// Kept to the part's outline grown by the tool, as a boundary with the tool
/// outside the part is, every ring runs right along the area's edge: and is
/// still there whole at every level, though the coarse region it is found on
/// puts it past the edge before it is pulled onto the part.
#[test]
fn a_ring_along_the_areas_edge_is_kept_whole() {
    let mesh = boss();
    let tool = flat(1.5);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let mut reach = LevelReach::new(&mesh, &tool, 10.0 * TOLERANCE).unwrap();
    let outline = Region::rectangle(dvec2(-5.0, -5.0), dvec2(5.0, 5.0));
    let area = outline.offset(1.5, TOLERANCE / 2.0);
    let (path, report) = waterline(
        &mut reach,
        &part.under(&tool).unwrap(),
        &area,
        &params(5.0, 0.0, 1.0),
    )
    .unwrap();
    assert_eq!(report.fragments, 0, "{report:?}");
    let passes = passes(&path);
    assert_eq!(
        passes.len() as u64,
        report.levels,
        "one ring a level: {report:?}"
    );
    for pass in &passes {
        // All the way round: as long as the boss's outline grown by the tool.
        let length: f64 = pass.windows(2).map(|w| w[0].distance(w[1])).sum();
        let round = 4.0 * 10.0 + std::f64::consts::TAU * 1.5;
        assert!(length > round - 1.0, "{length} of {round}: {report:?}");
    }
}

#[test]
fn climbing_goes_round_the_part_clockwise() {
    let mesh = boss();
    let tool = flat(1.5);
    let (path, _) = run(&mesh, &tool, &params(5.0, 0.0, 2.5));
    for pass in passes(&path) {
        let flat: Vec<DVec2> = pass.iter().map(|p| p.truncate()).collect();
        let area = camcraft_geom::contour::Contour::new(flat)
            .unwrap()
            .signed_area();
        assert!(area < 0.0, "a climbing ring round a boss goes clockwise");
    }
}

#[test]
fn a_slope_range_leaves_the_shallow_top() {
    let mesh = dome();
    let tool = ball(1.0);
    let all = run(&mesh, &tool, &params(9.9, 0.5, 0.5)).1;
    let steep = run(
        &mesh,
        &tool,
        &WaterlineParams {
            slope_from: 45f64.to_radians(),
            ..params(9.9, 0.5, 0.5)
        },
    );
    assert!(steep.1.outside_slope > 0, "{:?}", steep.1);
    for pass in passes(&steep.0) {
        // Steeper than 45 degrees on a hemisphere is below its radius / √2.
        assert!(pass[0].z < 10.0 / 2f64.sqrt() + 0.5, "{:?}", pass[0]);
    }
    assert!(steep.1.passes < all.passes);
}

/// Beside an outside wall there is nothing under the tool on one side: the
/// wall is upright, so a range that stops short of upright leaves it out.
#[test]
fn a_slope_range_leaves_the_upright_outside() {
    let mesh = boss();
    for tool in [ball(1.0), flat(1.5)] {
        let gentle = WaterlineParams {
            slope_to: 60f64.to_radians(),
            ..params(4.0, 0.0, 1.0)
        };
        let (path, report) = run(&mesh, &tool, &gentle);
        assert_eq!(passes(&path), Vec::<Vec<DVec3>>::new(), "{report:?}");
        assert!(report.outside_slope > 0, "{report:?}");
        let steep = WaterlineParams {
            slope_from: 60f64.to_radians(),
            ..params(4.0, 0.0, 1.0)
        };
        let (path, report) = run(&mesh, &tool, &steep);
        assert_eq!(passes(&path).len(), 4, "{report:?}");
    }
}

#[test]
fn by_area_cuts_each_boss_all_the_way_down_first() {
    let left = synthetic::cuboid(DVec3::new(-11.0, -3.0, 0.0), DVec3::new(-5.0, 3.0, 4.0));
    let right = synthetic::cuboid(DVec3::new(5.0, -3.0, 0.0), DVec3::new(11.0, 3.0, 4.0));
    let mesh = TriMesh::merged(&[&left, &right]).unwrap();
    let tool = flat(1.0);
    let by_area = WaterlineParams {
        order: ContourOrder::ByArea,
        ..params(4.0, 0.0, 1.0)
    };
    let (path, _) = run(&mesh, &tool, &by_area);
    let sides: Vec<bool> = passes(&path).iter().map(|p| p[0].x > 0.0).collect();
    let changes = sides.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(changes, 1, "{sides:?}");
}

/// By area, the next piece is the one whose highest pass starts nearest: an
/// open pass cut one way only starts at its first point, however near its
/// last.
#[test]
fn by_area_goes_to_the_piece_whose_pass_starts_nearest() {
    let open = |a: DVec2, b: DVec2| Run {
        points: vec![a.extend(0.0), b.extend(0.0)],
        closed: false,
        first: Vec::new(),
    };
    // Each level's passes, one group, at the walls.
    let by_level = vec![
        vec![Vec::new()],
        vec![vec![
            (0, open(dvec2(10.0, 0.0), dvec2(0.0, 0.0))),
            (1, open(dvec2(4.0, 0.0), dvec2(5.0, 0.0))),
        ]],
    ];
    let at = Some(DVec2::ZERO);
    assert_eq!(nearest_island(&by_level, at, false), Some(1));
    assert_eq!(nearest_island(&by_level, at, true), Some(0));
    assert_eq!(nearest_island(&[vec![Vec::new()]], at, true), None);
}

/// A boundary across a straight wall leaves a stretch of two points, one
/// where it crosses the ring either side, each pulled onto the part as any
/// other.
#[test]
fn a_straight_stretch_of_two_points_is_pulled_onto_the_part() {
    let mesh = boss();
    let tool = flat(1.5);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    // Across the boss's wall at x = 5 alone.
    let area = Region::rectangle(dvec2(0.0, -3.0), dvec2(30.0, 3.0));
    let (path, report) = waterline(
        &mut reach,
        &part.under(&tool).unwrap(),
        &area,
        &params(5.0, 0.0, 1.0),
    )
    .unwrap();
    assert!(report.passes >= 5, "{report:?}");
    assert_eq!(report.unpulled, 0, "{report:?}");
    for pass in passes(&path) {
        assert_eq!(pass.len(), 2, "{pass:?}");
        for p in pass {
            assert!((p.x - 6.5).abs() <= TOLERANCE, "{p} is not on the wall");
        }
    }
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn is_deterministic() {
    let mesh = dome();
    let tool = ball(2.0);
    let p = params(9.0, 0.5, 1.0);
    camcraft_toolpath::testing::same_on_one_and_eight(|| run(&mesh, &tool, &p).0);
}

/// With a ramp, each level is reached from the one above down the wall, along
/// its own ring, as a smooth transition goes: never up, never steeper
/// than the ramp, and with no link between; and each level is still cut once
/// all round at its height, as long as without the ramp.
#[test]
fn levels_are_joined_by_ramping_down_the_wall() {
    let mesh = boss();
    let tool = flat(1.5);
    let angle = 2f64.to_radians();
    let ramped = WaterlineParams {
        ramp: Some(angle),
        ..params(5.0, 0.0, 1.0)
    };
    let (path, report) = run(&mesh, &tool, &ramped);
    assert!(report.levels >= 5, "{report:?}");
    let moves = path.moves();
    let links = moves.iter().filter(|m| m.role == MoveRole::Link).count();
    assert_eq!(links, 1, "only into the first level");
    let mut at = moves[0].to;
    let mut ramps = 0;
    for m in &moves[1..] {
        if m.role == MoveRole::Transition {
            let drop = at.z - m.to.z;
            let across = at.truncate().distance(m.to.truncate());
            assert!(drop >= -1e-9, "up at {m:?}");
            assert!(
                drop <= across * angle.tan() + 1e-9,
                "steeper than the ramp at {m:?}"
            );
            ramps += 1;
        } else {
            assert_eq!(m.to.z, at.z, "a cut off its level at {m:?}");
        }
        at = m.to;
    }
    assert!(ramps > 0);

    // Cut at each level, as far as without the ramp.
    let cut_by_level = |path: &RatedPath| {
        let mut out: Vec<(f64, f64)> = Vec::new();
        let mut at = None;
        for m in path.moves() {
            if let (Some(a), MoveRole::Cut) = (at, m.role) {
                let d = DVec3::distance(a, m.to);
                match out.iter_mut().find(|(z, _)| (*z - m.to.z).abs() < 1e-9) {
                    Some((_, l)) => *l += d,
                    None => out.push((m.to.z, d)),
                }
            }
            at = Some(m.to);
        }
        out
    };
    let plain = run(&mesh, &tool, &params(5.0, 0.0, 1.0)).0;
    let (with, without) = (cut_by_level(&path), cut_by_level(&plain));
    assert_eq!(with.len(), without.len());
    for ((z, a), (w, b)) in with.iter().zip(&without) {
        assert_eq!(z, w);
        assert!((a - b).abs() < 1e-6, "level {z}: {a} cut where {b} was");
    }
}

/// Each ring says what it is: closed round the boss, at its level, the part
/// on its right as it climbs; cut both ways, its side is not told.
#[test]
fn a_ring_says_its_level_and_side() {
    use camcraft_toolpath::path::toolpath::{Hand, Lay};
    let mesh = boss();
    let tool = flat(1.5);
    for (direction, hand) in [
        (CutDirection::Climb, Some(Hand::Right)),
        (CutDirection::Conventional, Some(Hand::Left)),
        (CutDirection::BothWays, None),
    ] {
        let p = WaterlineParams {
            direction,
            ramp: None,
            ..params(5.0, 0.0, 2.5)
        };
        let (path, _) = run(&mesh, &tool, &p);
        assert!(path.pass_list().count() > 1);
        for pass in path.pass_list() {
            let z = pass.join_moves.first().unwrap().to.z;
            assert_eq!(pass.facts.lay, Some(Lay::AtLevel(z)), "{direction:?}");
            assert_eq!(pass.facts.hand, hand, "{direction:?}");
            assert_eq!(pass.facts.closed, Some(true), "{direction:?}");
        }
    }
}

/// A 20 by 10 mm boss, 4 mm tall: its long sides along X.
fn long_boss() -> TriMesh {
    synthetic::cuboid(DVec3::new(-10.0, -5.0, 0.0), DVec3::new(10.0, 5.0, 4.0))
}

/// Read against the grain along X with a clockwise spindle, climbing: each
/// weak corner (+X+Y, −X−Y) first, at every level one after another from
/// the top down, each from past the corner along its end a diameter on,
/// then a millimetre off the wall; then the rings once round each from
/// halfway along a long side. Without the grain read, as before.
#[test]
fn with_the_grain_read_the_weak_corners_are_cut_first_down_every_level_then_the_rings() {
    let mesh = long_boss();
    let tool = flat(1.5);
    let grain = WallGrain {
        grain: DVec2::X,
        clockwise: true,
    };
    let read = WaterlineParams {
        walls: Some(grain),
        ..params(4.0, 0.0, 2.0)
    };
    let (path, report) = run(&mesh, &tool, &read);
    let passes = passes(&path);
    let levels = usize::try_from(report.levels).unwrap();
    assert_eq!(report.walls.passes, report.levels, "{report:?}");
    assert_eq!(report.walls.weak, 2 * report.levels);
    assert_eq!(report.walls.first, 2 * report.levels);
    assert_eq!(passes.len(), 3 * levels);
    let (firsts, rings) = passes.split_at(2 * levels);
    let past = 1.5 + camcraft_toolpath::path::walls::PAST;
    let run_on = camcraft_toolpath::path::walls::FIRST_RUN * 1.5;
    for corner in firsts.chunks(levels) {
        let s = corner[0][0].x.signum();
        for (k, cut) in corner.iter().enumerate() {
            // The same corner at each level, going down.
            let z = cut[0].z;
            assert!(cut.iter().all(|p| p.z == z), "{cut:?}");
            if k > 0 {
                assert!(z < corner[k - 1][0].z, "{corner:?}");
            }
            // Down the +X end from above +X+Y, or up the −X end from below
            // −X−Y, the tool's radius and a millimetre past the corner.
            let (along, off) = (cut[cut.len() - 2], cut[cut.len() - 1]);
            let wall = &cut[..cut.len() - 1];
            assert!(
                wall.iter().all(|p| (p.x - s * 11.5).abs() < TOLERANCE),
                "{cut:?}"
            );
            assert!((cut[0].y - s * (5.0 + past)).abs() < TOLERANCE, "{cut:?}");
            assert!((along.y - s * (5.0 - run_on)).abs() < TOLERANCE, "{along}");
            assert!(
                (off.x - s * 12.5).abs() < TOLERANCE && (off.y - along.y).abs() < TOLERANCE,
                "{off}"
            );
        }
    }
    assert_ne!(firsts[0][0].x.signum(), firsts[levels][0].x.signum());
    for round in rings {
        // Round from the middle of a long side, and back to it.
        let start = round[0];
        assert!(
            start.x.abs() < 0.5 && (start.y.abs() - 6.5).abs() < TOLERANCE,
            "{start}"
        );
        assert!(round.last().unwrap().truncate().distance(start.truncate()) < 1e-9);
    }
    let (_, plain) = run(&mesh, &tool, &params(4.0, 0.0, 2.0));
    assert_eq!(plain.walls, WallCount::default());
    assert_eq!(plain.passes, report.levels);
}
