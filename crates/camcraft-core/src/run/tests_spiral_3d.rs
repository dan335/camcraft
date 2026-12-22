//! 3D spiral finishing round a bowl with a flat rim: one spiral from the
//! floor's peak out, up the inside wall, over the rim and down the outside
//! to the Bottom, and once round there.

use std::sync::LazyLock;

use super::tests_bowl::{FLOOR, RIM, SKIRT, bowl, radii, ringed};
use super::*;
use crate::path::toolpath::MoveRole;
use crate::strategy::spiral_3d::{Spiral3dReport, SpiralFound};
use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::topology::Body;
use glam::{DVec2, DVec3, dvec2};

/// Its 4 mm ball, a stepover of 0.8, down to a millimetre above the base.
const JOB: &str = r#"
version = 3
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 4.0
number = 1

[[model]]
name = "bowl"
path = "bowl.stl"
units = "mm"

[[stock]]
name = "block"
kind = "around-models"
margin = [6.0, 6.0, 0.0]

[[setup]]
name = "top"
models = ["bowl"]
stocks = ["block"]

[[setup.operation]]
name = "finish"
strategy = "3d-spiral"
tool = "ball"
passes = { stepover = 0.8, feed = 2000.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 }, bottom = { ref = "model-bottom", offset = 1.0 } }
"#;

const STEPOVER: f64 = 0.8;
const BOTTOM: f64 = 1.0;

/// The job, its operation's settings as `own` gives them after its name.
fn job(own: &str) -> Job {
    crate::testing::read(&JOB.replace(
        "strategy = \"3d-spiral\"\n",
        &format!("strategy = \"3d-spiral\"\n{own}\n"),
    ))
}

/// The bowl's job, its operation's settings as `own` gives them, run.
fn run_bowl(own: &str) -> SetupResult {
    let body = bowl();
    let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
    run_setup(&job(own), 0, &bodies).unwrap()
}

/// The bowl's job as it stands, run on one thread and on eight, the two
/// the same: once, by whichever test asks first.
fn plain() -> &'static SetupResult {
    static RAN: LazyLock<SetupResult> = LazyLock::new(|| {
        let body = bowl();
        let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
        same_on_one_and_eight(&job(""), &bodies)
    });
    &RAN
}

/// The bowl's job cut conventionally: once, by whichever test asks first.
fn conventional() -> &'static SetupResult {
    static RAN: LazyLock<SetupResult> = LazyLock::new(|| run_bowl("direction = \"conventional\""));
    &RAN
}

/// The passes of `path`, each its cut points from where it starts.
fn passes(path: &crate::path::toolpath::Toolpath) -> Vec<Vec<DVec3>> {
    let mut out: Vec<Vec<DVec3>> = Vec::new();
    let mut at = path.moves()[0].to;
    let mut cutting = false;
    for m in path.moves() {
        if m.role == MoveRole::Cut {
            if !cutting {
                out.push(vec![at]);
            }
            out.last_mut().unwrap().push(m.to);
        }
        cutting = m.role == MoveRole::Cut;
        at = m.to;
    }
    out
}

/// The spiral's report, `op`'s.
fn report(op: &OperationResult) -> &Spiral3dReport {
    let StrategyDetail::Spiral3d(r) = &op.detail else {
        panic!("{:?}", op.detail);
    };
    r
}

/// The one spiral of `op`'s report.
fn only(op: &OperationResult) -> &SpiralFound {
    let r = report(op);
    let [s] = &r.spirals[..] else {
        panic!("{} spirals: {r:?}", r.spirals.len());
    };
    s
}

/// The revolutions about `c` along `points`, from nought at the first.
fn unwound(points: &[DVec3], c: DVec2) -> Vec<f64> {
    let mut acc = 0.0;
    let mut out = vec![0.0];
    for w in points.windows(2) {
        let (a, b) = (w[0].truncate() - c, w[1].truncate() - c);
        acc += a.perp_dot(b).atan2(a.dot(b)) / std::f64::consts::TAU;
        out.push(acc);
    }
    out
}

/// Round the bowl from the floor's peak out: one pass with no link in it;
/// nothing gouged; its three bands, the rim flat between, and no false peak
/// among them; nowhere farther from itself a revolution before than the
/// stepover, to within 2%; the rim flat's two edges each between two turns
/// that run along it, and the last turn on the Bottom all round; no change
/// of direction over 5° from one move to the next farther than 15 mm from
/// the peak, but on the inside wall's creases (below); the same on one
/// thread and on eight.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_bowl_is_cut_in_one_spiral() {
    let result = plain();
    let op = &result.operations[0];
    assert_eq!(result.verify.gouged, 0);
    assert_eq!(op.sim.rapid_contacts, 0);
    let r = only(op);
    assert_eq!((r.passes, r.bands, r.flats), (1, 3, 1), "{r:?}");
    assert_eq!((r.off_spiral, r.backward, r.sharp), (0, 0, 0), "{r:?}");
    assert!(r.apart.1 <= 1.01 * STEPOVER, "{r:?}");
    let all = passes(&op.path);
    assert_eq!(all.len(), 1, "{} passes", all.len());
    let pass = &all[0];
    let peak = r.peak.unwrap();
    let c = peak.truncate();

    // Each point from one revolution out to one short of the last: how far
    // the turn one revolution in is.
    let theta = unwound(pass, c);
    let total = *theta.last().unwrap();
    let mut widest = (0.0_f64, DVec3::ZERO);
    let mut looked = 0;
    let mut over = Vec::new();
    for (j, &p) in pass.iter().enumerate() {
        let t = theta[j];
        if t < 1.0 || t > total - 1.0 {
            continue;
        }
        let from = theta.partition_point(|&x| x < t - 1.0 - 1.0 / 6.0);
        let to = theta.partition_point(|&x| x <= t - 1.0 + 1.0 / 6.0);
        let d = (from..to.min(pass.len() - 1))
            .map(|k| closest_point_on_segment(p, pass[k], pass[k + 1]).distance(p))
            .fold(f64::INFINITY, f64::min);
        looked += 1;
        if d > 1.03 * STEPOVER {
            over.push((d, p, t));
        }
        if d > widest.0 {
            widest = (d, p);
        }
    }
    assert!(looked > 1000, "{looked} looked at");
    // Where the step from one turn to the next changes quickly, as across
    // the foot of this bowl's inside wall, 87° steep, the spiral between two
    // turns, at levels between theirs, is no farther from itself a revolution
    // before than the stepover, to a hundredth: the count of turns, taken
    // from the least slope of its blend, holds it there as first drawn, and
    // as cut, laid on the part. Counts that have to be made steeper are held
    // by `strategy::spiral_3d`'s
    // `the_spiral_as_laid_is_within_the_stepover_of_itself`.
    assert!(r.apart.1 <= 1.01 * STEPOVER, "{r:?}");
    assert!(
        widest.0 <= 1.02 * STEPOVER,
        "turns {widest:?} apart; {} of {looked} over 3%, the first few {:?}",
        over.len(),
        over.iter().step_by(over.len() / 8 + 1).collect::<Vec<_>>()
    );

    // Away from the peak, no move turns more than 5° from the one before,
    // but on the inside wall, whose triangles are each a twisted strip
    // between the floor's edge and the rim's split in two, meeting in a
    // crease the ball cannot roll into: where it touches there its
    // positions turn some 5° at each crease, every 2° round, and the spiral
    // laid on them turns with them; measured, 6.1° at the most.
    let mut sharpest = [(0.0_f64, DVec3::ZERO); 2];
    for w in pass.windows(3) {
        if w[1].truncate().distance(c) <= 15.0 {
            continue;
        }
        let (u, v) = ((w[1] - w[0]).normalize(), (w[2] - w[1]).normalize());
        let angle = u.dot(v).clamp(-1.0, 1.0).acos().to_degrees();
        let p = w[1];
        let wall = radii(p.y.atan2(p.x))[1];
        let on_wall = p.z > FLOOR + 0.1 && p.z < RIM - 0.1 && p.truncate().length() < wall;
        let s = &mut sharpest[usize::from(on_wall)];
        if angle > s.0 {
            *s = (angle, p);
        }
    }
    assert!(
        sharpest[0].0 <= 5.0 && sharpest[1].0 <= 6.5,
        "turns {sharpest:?} away from the peak, off the inside wall and on it"
    );

    // The rim flat's edges, where the ball's tip leaves it: each within half
    // a stepover of a turn running along it; the Bottom, beside the skirt,
    // on the last turn.
    let nearest = |p: DVec3| {
        pass.windows(2)
            .map(|w| {
                let q = closest_point_on_segment(p, w[0], w[1]);
                (q.distance(p), (w[1] - w[0]).truncate().normalize())
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    };
    let tol = 0.05;
    for k in 0..90 {
        let theta = std::f64::consts::TAU * f64::from(k) / 90.0;
        let way = dvec2(theta.cos(), theta.sin());
        let [_, wall, rim, skirt] = radii(theta);
        let next = radii(theta + 1e-4);
        for (i, r) in [(1, wall), (2, rim)] {
            let edge = (way * r).extend(RIM);
            let tangent = ((dvec2((theta + 1e-4).cos(), (theta + 1e-4).sin()) * next[i]) - way * r)
                .normalize();
            let (d, dir) = nearest(edge);
            assert!(
                d <= 0.5 * STEPOVER + tol,
                "{d} from the rim's edge at {edge}"
            );
            let angle = dir.dot(tangent).abs().clamp(0.0, 1.0).acos().to_degrees();
            assert!(
                angle < 10.0,
                "a turn at {angle}° to the rim's edge at {edge}"
            );
        }
        let foot = (way * (skirt + 2.0)).extend(BOTTOM);
        let (d, _) = nearest(foot);
        // Smoothed within a fiftieth of the stepover of where it lay.
        assert!(d <= tol + STEPOVER / 50.0, "{d} from the Bottom at {foot}");
    }
}

/// The bowl's inside wall rises from its floor up to 87° steep, and the
/// ball leaves a fillet in the corner between them. A column of the material
/// on the wall's face at its foot holds the fillet's height, while its own
/// part height is a point down the face, which falls some 16 mm in a
/// millimetre: by the column alone it is left over, though what stands there
/// is less than the check's reach from the face. Read across, as the check
/// reads it, such a column is not counted, and only such columns: the fillet
/// on the floor beside the wall is still counted, no column is counted that
/// the column alone does not count, and away from the wall's foot every
/// counted column is measured from its own height.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_foot_of_the_inside_wall_is_read_across() {
    let result = plain();
    let part = &result.part;
    let stock = result.keyframes.last().unwrap().unpack().unwrap();
    let field = stock.top();
    let judged = part.lookup(field, LEFTOVER_LIMIT);
    let (mut dropped, mut kept, mut wrong) = (0, 0, Vec::new());
    for iy in 0..field.ny() {
        for ix in 0..field.nx() {
            let (Some(p), Some(h)) = (field.position(ix, iy), field.get(ix, iy)) else {
                continue;
            };
            let (Some(own), Some((top, _))) = (
                part.top_at(ix, iy),
                judged(ix, iy, p, h, result.verify_budget),
            ) else {
                continue;
            };
            let [floor, ..] = radii(p.y.atan2(p.x));
            let at_foot = (p.length() - floor).abs() < 0.1;
            let by_column = h - own > LEFTOVER_LIMIT;
            let counted = h - top > LEFTOVER_LIMIT;
            match (by_column, counted) {
                (true, false) if at_foot => dropped += 1,
                (true, true) if at_foot || (top - own).abs() < 1e-12 => kept += 1,
                (false, false) => {}
                _ => wrong.push((p, h, own, top)),
            }
        }
    }
    assert!(
        dropped > 0 && kept > 0,
        "{dropped} not counted, {kept} counted"
    );
    assert!(
        wrong.is_empty(),
        "{} read otherwise: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
    assert_eq!(u64::try_from(kept).unwrap(), result.verify.leftover);
}

/// From the outside in, it is the same path the other way round: climbing,
/// the path that from the middle out cuts conventionally, so that it goes
/// round the inside wall the way it is asked.
#[test]
fn outside_in_is_the_same_path_reversed() {
    let outward = passes(&conventional().operations[0].path);
    let mut inward = passes(&run_bowl("order = \"outside-in\"").operations[0].path);
    assert_eq!((outward.len(), inward.len()), (1, 1));
    inward[0].reverse();
    let (a, b) = (&outward[0], &inward[0]);
    let differ = a.iter().zip(b.iter()).position(|(p, q)| p != q);
    assert!(
        a.len() == b.len() && differ.is_none(),
        "{} and {} points, first differing at {differ:?}: {:?} and {:?}; ends {:?} {:?} and {:?} {:?}",
        a.len(),
        b.len(),
        differ.map(|i| a[i]),
        differ.map(|i| b[i]),
        a.first(),
        a.last(),
        b.first(),
        b.last()
    );
}

/// Climbing on the inside wall with a clockwise spindle it goes round
/// anticlockwise, the wall on its right; conventional, clockwise.
#[test]
fn it_goes_round_as_its_direction_asks_of_the_inside_wall() {
    let round = |result: &SetupResult| {
        let op = &result.operations[0];
        let c = only(op).peak.unwrap().truncate();
        let pass = &passes(&op.path)[0];
        *unwound(pass, c).last().unwrap()
    };
    let climb = round(plain());
    let conventional = round(conventional());
    assert!(climb > 50.0, "{climb} revolutions");
    assert!(conventional < -50.0, "{conventional} revolutions");
}

/// A bowl whose inside comes to a point at either end, seen from above:
/// down its inside wall the turns go round a corner there, and the spiral is
/// cut, saying where it turns sharply and by how much.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn sharp_corners_are_cut_and_said() {
    let floor = |t: f64| 12.0 - 5.0 * t.sin().abs();
    let wall = move |t: f64| floor(t) + 3.0;
    let rim = move |t: f64| wall(t) + 3.0;
    let skirt = move |t: f64| rim(t) + 4.0;
    let body: Body = ringed(
        &[
            (&floor, 2.0),
            (&wall, RIM),
            (&rim, RIM),
            (&skirt, SKIRT),
            (&skirt, 0.0),
        ],
        &[1, 2, 3, 3],
        4,
    );
    let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
    let result = run_setup(&job(""), 0, &bodies).unwrap();
    let op = &result.operations[0];
    assert_eq!(result.verify.gouged, 0);
    let r = only(op);
    let (angle, at) = r.sharpest.unwrap();
    assert!(r.sharp > 0 && angle > 30.0, "{r:?}");
    assert!(at.y.abs() < 1.0, "sharpest at {at}");
    let said = op
        .warnings
        .iter()
        .find(|w| w.contains("turns sharply"))
        .unwrap_or_else(|| panic!("{:?}", op.warnings));
    assert!(said.contains(&format!("{angle:.0}°")), "{said}");
}

/// It takes no faces to machine or avoid, and goes round one way only.
#[test]
fn faces_and_both_ways_are_refused() {
    let grouped = format!(
        "{JOB}\n[[setup.operation.surfaces.group]]\naction = \"avoid\"\n\n\
         [[setup.operation.surfaces.group.faces]]\nmodel = \"bowl\"\nindex = 0\nat = [1.0, 0.0, 2.0]\n"
    );
    let grouped: Job = crate::testing::read(&grouped);
    let e = grouped.validate().unwrap_err().to_string();
    assert!(
        e.contains("surface groups") && e.contains("3d-spiral"),
        "{e}"
    );
    let e = job("direction = \"both-ways\"")
        .validate()
        .unwrap_err()
        .to_string();
    assert!(e.contains("both-ways") && e.contains("3d-spiral"), "{e}");
}

/// `fixtures/stl/dish.stl`, the part the held example job
/// `fixtures/jobs/dish.camcraft` roughs and finishes with a 3D spiral, is this
/// made-up bowl written as binary STL, byte for byte: an 80-byte header of
/// noughts, the count, and each triangle with a normal of noughts, its corners
/// as single floats and no attribute. `CAMCRAFT_FIXTURE=write` writes it.
#[test]
fn the_dish_fixture_is_this_bowl() {
    let body = bowl();
    let mesh = body.mesh();
    let mut bytes = vec![0_u8; 80];
    bytes.extend(u32::try_from(mesh.len()).unwrap().to_le_bytes());
    for i in 0..mesh.len() {
        bytes.extend([0_u8; 12]);
        for v in mesh.triangle(i).unwrap() {
            for c in [v.x, v.y, v.z] {
                #[allow(clippy::cast_possible_truncation)]
                bytes.extend((c as f32).to_le_bytes());
            }
        }
        bytes.extend([0_u8; 2]);
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/dish.stl");
    if std::env::var("CAMCRAFT_FIXTURE").is_ok_and(|v| v == "write") {
        std::fs::write(&path, &bytes).unwrap();
    }
    let kept = std::fs::read(&path).unwrap();
    assert!(
        kept == bytes,
        "{} is not the bowl as written: write it again with CAMCRAFT_FIXTURE=write",
        path.display()
    );
}

/// Its corners are not slowed, though a job asks: corner feeds take one side
/// of the passes as the material's for the whole operation, and its one pass
/// has the material on one side round a hollow and on the other round a
/// boss. Asked, they slowed into a pointed hollow's corners but let be 36 of
/// the 37 sharp turns into a notched boss's.
#[test]
fn its_corners_are_not_slowed() {
    assert!(
        !job("").setups[0].operations[0]
            .strategy
            .uses()
            .feed_optimization
    );
    let mut asked = job("");
    asked.setups[0].operations[0].passes.feed_optimization =
        Some(crate::job::FeedOptimization::default());
    asked.validate().unwrap();
    let body = bowl();
    let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
    let result = run_setup(&asked, 0, &bodies).unwrap();
    let op = &result.operations[0];
    assert_eq!(op.corners, None);
    assert!(
        op.path
            .moves()
            .iter()
            .filter(|m| m.role == MoveRole::Cut)
            .all(|m| m.feed == Some(2000.0)),
        "a cut slowed"
    );
}

/// A block `hx` by `hy` either way and 25 high, its faces found from its
/// triangles as an STL file's are, with a hollow `a` by `b` across and 20
/// deep, its flat floor `floor` of the way out ([`crate::testing::hollow`]);
/// the stock round it with no margin, the bowl's job with a 6 mm ball:
/// finished in one spiral from the floor's peak, over the hollow, the block's
/// top and down its sides to the Bottom, nothing gouged, nowhere wider than
/// the stepover.
///
/// The stock's side is the part's, so the sweep's edge, the stock and the
/// tool's radius, is exactly where the ball beside the block's upright sides
/// last touches them, the flank of the ground. The area ended there, and on
/// that line rounding put the flank's vertices either side of the boundary
/// and dropped the tool at its nodes to touch or not: the ground was cut into
/// slivers up the flank, and the spiral refused, "the band's borders meet at
/// a vertex". Its area reaches a tolerance past the sweep now, as it does past
/// where the tool leaves the part (`past_contact_area`).
fn a_plain_hollow((a, b): (f64, f64), (hx, hy): (f64, f64), floor: f64) {
    let body = Body::derived(crate::testing::hollow(a, b, hx, hy, floor));
    let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
    let job: Job = crate::testing::read(
        &JOB.replace("diameter = 4.0", "diameter = 6.0")
            .replace("margin = [6.0, 6.0, 0.0]", "margin = [0.0, 0.0, 0.0]"),
    );
    let result = run_setup(&job, 0, &bodies).unwrap();
    let op = &result.operations[0];
    assert_eq!(result.verify.gouged, 0);
    let r = only(op);
    assert_eq!(r.passes, 1, "{r:?}");
    assert_eq!((r.off_spiral, r.backward, r.sharp), (0, 0, 0), "{r:?}");
    assert!(r.apart.1 <= 1.01 * STEPOVER, "{r:?}");
    assert!(r.peak.unwrap().truncate().length() < 1.0, "{r:?}");
    let all = passes(&op.path);
    assert_eq!(all.len(), 1, "{} passes", all.len());
    // It ends once round on the Bottom, beside the block, the ball touching
    // its side.
    let last = *all[0].last().unwrap();
    let off = dvec2((last.x.abs() - hx).max(0.0), (last.y.abs() - hy).max(0.0)).length();
    assert!(
        (last.z - BOTTOM).abs() < 0.01 && (off - 3.0).abs() < 0.05,
        "ends at {last}, {off} off the block"
    );
}

/// A round hollow 80 across in a block 100 by 100, with a flat floor 16
/// across.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_round_hollow_in_a_block_is_one_spiral() {
    a_plain_hollow((40.0, 40.0), (50.0, 50.0), 0.2);
}

/// An oval hollow 100 by 60 in a block 130 by 90, with no flat floor.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn an_oval_hollow_in_a_block_is_one_spiral() {
    a_plain_hollow((50.0, 30.0), (65.0, 45.0), 0.0);
}
