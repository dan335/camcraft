use super::*;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_toolpath::cutter::allowance::EffectiveTool;
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::testing::{ball, dome, flat};
use glam::dvec2;

const TOLERANCE: f64 = 0.02;

/// Each pass: its points, the first the link to it.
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

fn run(mesh: &TriMesh, tool: &EffectiveTool, params: &RampParams) -> (RatedPath, RampReport) {
    let part = PartSurfaces::whole(DropCutter::new(mesh));
    let mut reach = LevelReach::new(mesh, tool, params.tolerance).unwrap();
    let area = Region::rectangle(dvec2(-30.0, -30.0), dvec2(30.0, 30.0));
    ramp(&mut reach, &part.under(tool).unwrap(), &area, params).unwrap()
}

/// A 10 mm square boss, 5 mm tall.
fn boss() -> TriMesh {
    synthetic::cuboid(DVec3::new(-5.0, -5.0, 0.0), DVec3::new(5.0, 5.0, 5.0))
}

fn params(top: f64, bottom: f64, stepdown: f64) -> RampParams {
    RampParams {
        stepdown,
        top,
        bottom,
        tolerance: TOLERANCE,
        ..Default::default()
    }
}

fn xy_length(points: &[DVec3]) -> f64 {
    points
        .windows(2)
        .map(|w| w[0].truncate().distance(w[1].truncate()))
        .sum()
}

/// Down a boss's wall in one pass, never going up, a stepdown each time round,
/// and once round at its foot.
#[test]
fn a_wall_is_gone_down_in_one_pass_a_stepdown_each_time_round() {
    let mesh = boss();
    let tool = flat(1.5);
    let (path, report) = run(&mesh, &tool, &params(5.0, 0.0, 1.0));
    assert_eq!(report.walls, 1, "{report:?}");
    let passes = passes(&path);
    assert_eq!(passes.len(), 1, "{report:?}");
    let pass = &passes[0];
    // From the Top, down to the foot, never up.
    assert!((pass[0].z - 5.0).abs() < 1e-9, "{:?}", pass[0]);
    assert!(pass.last().unwrap().z.abs() < 1e-9);
    assert!(pass.windows(2).all(|w| w[1].z <= w[0].z + 1e-9));
    // The ring is the boss and the tool's radius, round: 40 + 3 pi.
    let lap = 40.0 + 2.0 * std::f64::consts::PI * 1.5;
    // Five times round going down, and once at the foot.
    let length = xy_length(pass);
    assert!(
        (length - 6.0 * lap).abs() < 0.02 * lap,
        "{length} for {lap}"
    );
    let level: f64 = pass
        .windows(2)
        .filter(|w| w[0].z.abs() < 1e-9 && w[1].z.abs() < 1e-9)
        .map(|w| w[0].truncate().distance(w[1].truncate()))
        .sum();
    assert!(
        (level - lap).abs() < 0.02 * lap,
        "{level} at the foot for {lap}"
    );
    // Every point a tool radius off the boss's side, within the tolerance.
    for p in pass {
        let c = dvec2(p.x.abs(), p.y.abs()) - dvec2(5.0, 5.0);
        let off = if c.x > 0.0 && c.y > 0.0 {
            c.length()
        } else {
            c.x.max(c.y)
        };
        assert!((off - 1.5).abs() <= TOLERANCE, "{p} is {off} off the boss");
    }
}

/// Going down a dome, the tool is on the part at every height it passes, never
/// in it: the ring below, clear of the part above its level, is pulled in to
/// where the tool first touches at the height it is at.
#[test]
fn going_down_a_dome_the_tool_is_on_the_part_all_the_way() {
    let mesh = dome();
    let tool = ball(2.0);
    let cutter = DropCutter::new(&mesh);
    let (path, report) = run(&mesh, &tool, &params(9.0, 0.5, 1.0));
    assert_eq!(report.walls, 1, "{report:?}");
    assert!(report.pulled > 0, "{report:?}");
    let pass = &passes(&path)[0];
    // Below the first ring's level, every point is on the part, measured
    // across the surface, out from the dome's axis, as a wall is: clear of it
    // half a tolerance further out, which allows for a wall starting or a step
    // ending partway along a ring's chord (contour's rings keep their chords to
    // a quarter of the tolerance, and are thinned by another quarter after),
    // and touching it a tolerance further in. Measured up or down, a point a
    // micron off near the dome's upright foot would read a hundredth.
    let first = 8.0;
    let mut on = 0;
    for &p in pass.iter().filter(|p| p.z <= first) {
        let out = p.truncate().normalize();
        let at = |by: f64| {
            let q = p.truncate() + out * by;
            cutter.drop_at(&tool, q.x, q.y).unwrap()
        };
        assert!(at(0.5 * TOLERANCE) <= p.z + 1e-9, "{p} is in the part");
        assert!(at(-TOLERANCE) > p.z, "{p} is off the part");
        on += 1;
    }
    assert!(on > 100, "{on} points checked");
    // And it falls no steeper than the ramp angle, and on the dome's flank
    // no steeper than a stepdown round the ring below.
    let tan = 2f64.to_radians().tan();
    for w in pass.windows(2) {
        let run = w[0].truncate().distance(w[1].truncate());
        if run > 1e-6 {
            assert!(w[0].z - w[1].z <= tan * run + 1e-6, "{w:?}");
        }
    }
}

/// Two bosses are two walls, each its own pass, the second gone once round at
/// its top level before going on down, as every wall but the first is.
#[test]
fn every_wall_but_the_first_is_gone_round_at_its_top() {
    let left = synthetic::cuboid(DVec3::new(-15.0, -5.0, 0.0), DVec3::new(-5.0, 5.0, 5.0));
    let right = synthetic::cuboid(DVec3::new(5.0, -5.0, 0.0), DVec3::new(15.0, 5.0, 5.0));
    let mesh = TriMesh::merged(&[&left, &right]).unwrap();
    let tool = flat(1.5);
    let (path, report) = run(&mesh, &tool, &params(5.0, 0.0, 1.0));
    assert_eq!(report.walls, 2, "{report:?}");
    let passes = passes(&path);
    assert_eq!(passes.len(), 2);
    let lap = 40.0 + 2.0 * std::f64::consts::PI * 1.5;
    let at_top = |pass: &[DVec3]| -> f64 {
        pass.windows(2)
            .filter(|w| (w[0].z - 4.0).abs() < 1e-9 && (w[1].z - 4.0).abs() < 1e-9)
            .map(|w| w[0].truncate().distance(w[1].truncate()))
            .sum()
    };
    assert!(at_top(&passes[0]) < 0.05 * lap, "{}", at_top(&passes[0]));
    assert!(
        (at_top(&passes[1]) - lap).abs() < 0.02 * lap,
        "{}",
        at_top(&passes[1])
    );
}

/// A block with a notch in from its front, its floor at a level of its own and
/// a tower on the thin wall beside it: the way down starts round the tower, and
/// goes round inside the notch to its floor; the ring below goes round the
/// block's outside, nearest through the thin wall. The tool goes over the wall
/// from the one to the other, never through, having been round the floor beside
/// the walls at its level.
#[test]
fn from_a_notch_to_the_ring_below_its_floor_it_goes_over_the_walls() {
    let of = |x: [f64; 2], y: [f64; 2], top: f64| {
        synthetic::cuboid(DVec3::new(x[0], y[0], 0.0), DVec3::new(x[1], y[1], top))
    };
    let blocks = [
        of([-15.0, 9.0], [-15.0, 15.0], 3.0),
        of([-15.0, -5.0], [-15.0, 0.0], 5.0),
        of([-15.0, 9.0], [0.0, 15.0], 5.0),
        of([5.0, 9.0], [-15.0, 0.0], 5.0),
        of([5.0, 9.0], [-6.0, 4.0], 8.0),
    ];
    let mesh = TriMesh::merged(&blocks.iter().collect::<Vec<_>>()).unwrap();
    let tool = flat(1.5);
    let ramps = RampParams {
        flats: vec![3.0, 5.0, 8.0],
        ..params(8.0, 0.0, 1.0)
    };
    let (path, report) = run(&mesh, &tool, &ramps);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&tool).unwrap();
    let keep = KeepOut::new(&seat, 2.0 * TOLERANCE);
    let passes = passes(&path);
    for pass in &passes {
        for w in pass.windows(2) {
            assert!(keep.clear(w[0], w[1]), "{w:?} is in the part: {report:?}");
        }
    }
    // Both are cut: the notch's floor beside its walls, and the block's foot
    // all round.
    let cut = |p: DVec2, z: f64| {
        passes.iter().flat_map(|pass| pass.windows(2)).any(|w| {
            (w[0].z - z).abs() < 1e-9
                && (w[1].z - z).abs() < 1e-9
                && distance_to_segment(p, w[0].truncate(), w[1].truncate()) < 2.0 * TOLERANCE
        })
    };
    for p in [dvec2(-3.5, -8.0), dvec2(0.0, -1.5), dvec2(3.5, -8.0)] {
        assert!(cut(p, 3.0), "{p}: {report:?}");
    }
    for p in [dvec2(-16.5, 0.0), dvec2(10.5, 0.0), dvec2(0.0, 16.5)] {
        assert!(cut(p, 0.0), "{p}: {report:?}");
    }
}

/// A flat face elsewhere on the part, as a pocket's floor, puts a level on a
/// slope at its height: the tool goes down past it with no lap there, as there
/// is no ledge.
#[test]
fn a_slope_at_the_height_of_a_flat_face_elsewhere_gets_no_lap() {
    let level = 2.25;
    let ramps = RampParams {
        flats: vec![level],
        ..params(4.0, 0.5, 1.0)
    };
    let (path, report) = run(&dome(), &ball(2.0), &ramps);
    let level_there: f64 = passes(&path)
        .iter()
        .flat_map(|pass| pass.windows(2))
        .filter(|w| w.iter().all(|p| (p.z - level).abs() < 1e-9))
        .map(|w| w[0].distance(w[1]))
        .sum();
    assert!(level_there < 1.0, "{level_there} mm: {report:?}");
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn is_deterministic() {
    let mesh = dome();
    let tool = ball(2.0);
    let p = params(9.0, 0.5, 1.0);
    camcraft_toolpath::testing::same_on_one_and_eight(|| run(&mesh, &tool, &p).0);
}
