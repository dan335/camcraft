use super::*;
use crate::cutter::allowance::Allowance;
use crate::cutter::dropcutter::DropCutter;
use camcraft_geom::synthetic;
use camcraft_job::tool_shape::{Ball, Bullnose, Flat};
use glam::dvec2;

#[test]
fn a_flat_mill_is_one_band() {
    let b = bands(&Flat::new(3.0).unwrap(), 0.025).unwrap();
    assert_eq!(
        b,
        vec![Band {
            height: 0.0,
            radius: 3.0,
            slack: 0.0,
        }]
    );
}

/// Every band's radius is at least the cutter's anywhere in it, and at most a
/// step more than the least.
#[test]
fn bands_bound_the_profile_from_above_within_a_step() {
    let step = 0.05;
    let tools: Vec<Box<dyn ToolProfile>> = vec![
        Box::new(Ball::new(3.0).unwrap()),
        Box::new(Bullnose::new(3.5, 0.5).unwrap()),
        Box::new(Bullnose::new(4.0, 1.7).unwrap()),
    ];
    for tool in &tools {
        let b = bands(tool.as_ref(), step).unwrap();
        for (k, band) in b.iter().enumerate() {
            let top = b.get(k + 1).map_or(band.height + 10.0, |n| n.height);
            for i in 0..=200 {
                let h = band.height + (top - band.height) * f64::from(i) / 200.0;
                // The top of each band belongs to the next.
                if i == 200 && k + 1 < b.len() {
                    continue;
                }
                let r = tool.radius_at(h);
                assert!(
                    r <= band.radius + 1e-12,
                    "band {k} at {h}: {r} > {}",
                    band.radius
                );
                assert!(
                    band.radius - r <= step + 1e-9,
                    "band {k} at {h}: {r} vs {}",
                    band.radius
                );
            }
        }
    }
}

/// The oracle: the forbidden region is where the drop-cutter's answer is above
/// the level, to within the band step and the arc padding, and never short of it.
fn agrees_with_drop_cutter(mesh: &TriMesh, tool: &EffectiveTool, levels: &[f64], half: f64) {
    let tolerance = 0.05;
    let mut reach = LevelReach::new(mesh, tool, tolerance).unwrap();
    let dc = DropCutter::new(mesh);
    let slack = reach.overstates() + 0.002;
    let n = 61;
    for &z in levels {
        let f = reach.forbidden(z).unwrap();
        let core = f.offset(-slack, reach.arc_tolerance());
        let mut forbidden_seen = 0;
        for i in 0..n {
            for j in 0..n {
                // Off the lattice the region is aligned with, deliberately.
                let x = -half + 2.0 * half * (f64::from(i) + 0.37) / f64::from(n);
                let y = -half + 2.0 * half * (f64::from(j) + 0.61) / f64::from(n);
                let p = dvec2(x, y);
                let zcl = dc.drop_at(tool, x, y);
                if zcl.is_some_and(|h| h > z + 1e-6) {
                    forbidden_seen += 1;
                    assert!(
                        f.contains(p),
                        "z {z}: ({x:.3}, {y:.3}) has Zcl {zcl:?} but is allowed"
                    );
                }
                if core.contains(p) {
                    assert!(
                        zcl.is_some_and(|h| h > z - 1e-6),
                        "z {z}: ({x:.3}, {y:.3}) is forbidden by more than the \
                             slack but Zcl is {zcl:?}"
                    );
                }
            }
        }
        assert!(forbidden_seen > 0, "z {z}: the test saw nothing forbidden");
    }
}

#[test]
fn a_flat_mill_on_a_sphere_agrees_with_the_drop_cutter() {
    let mesh = synthetic::uv_sphere(8.0, 60, 90);
    let tool = EffectiveTool::new(&Flat::new(2.0).unwrap(), Allowance::none()).unwrap();
    agrees_with_drop_cutter(&mesh, &tool, &[6.0, 2.0, -1.0], 12.0);
}

#[test]
fn a_ball_on_a_sphere_agrees_with_the_drop_cutter() {
    let mesh = synthetic::uv_sphere(8.0, 60, 90);
    let tool = EffectiveTool::new(&Ball::new(2.0).unwrap(), Allowance::none()).unwrap();
    agrees_with_drop_cutter(&mesh, &tool, &[6.0, 2.0, -3.0], 12.0);
}

/// Stock to leave makes a bullnose of a flat mill and lifts the tip; both must
/// be read the way the drop-cutter reads them.
#[test]
fn stock_to_leave_agrees_with_the_drop_cutter() {
    let mesh = synthetic::uv_sphere(8.0, 60, 90);
    let tool =
        EffectiveTool::new(&Flat::new(2.0).unwrap(), Allowance::new(0.6, 0.3).unwrap()).unwrap();
    agrees_with_drop_cutter(&mesh, &tool, &[6.0, 2.0, -3.0], 12.0);
}

#[test]
fn a_step_agrees_with_the_drop_cutter() {
    let mesh = synthetic::step(8.0, 10.0);
    for tool in [
        EffectiveTool::new(&Flat::new(2.0).unwrap(), Allowance::none()).unwrap(),
        EffectiveTool::new(
            &Bullnose::new(2.0, 0.5).unwrap(),
            Allowance::isotropic(0.5).unwrap(),
        )
        .unwrap(),
    ] {
        agrees_with_drop_cutter(&mesh, &tool, &[7.0, 3.0], 9.0);
    }
}

#[test]
fn all_levels_at_once_are_each_level_alone() {
    let mesh = synthetic::uv_sphere(10.0, 40, 60);
    let tool = EffectiveTool::new(&Ball::new(3.0).unwrap(), Allowance::none()).unwrap();
    // A step smaller than the ball's corner, so level by level the shadows
    // would start again.
    let levels = [9.0, 8.0, 7.0, 7.0, 4.5, 1.0];
    let all = LevelReach::new(&mesh, &tool, 0.05)
        .unwrap()
        .forbidden_all(&levels)
        .unwrap();
    let mut one = LevelReach::new(&mesh, &tool, 0.05).unwrap();
    for (&z, region) in levels.iter().zip(&all) {
        let alone = one.forbidden(z).unwrap();
        let apart =
            alone.difference(region).unwrap().area() + region.difference(&alone).unwrap().area();
        assert!(apart < 1e-6, "level {z}: {apart} mm² apart");
    }
}

#[test]
fn nonsense_tolerances_are_refused() {
    let mesh = synthetic::plane(0.0, 5.0);
    let tool = EffectiveTool::new(&Flat::new(2.0).unwrap(), Allowance::none()).unwrap();
    for bad in [0.0, -1.0, f64::NAN] {
        assert!(LevelReach::new(&mesh, &tool, bad).is_err());
    }
}

/// What a test asks a reach: each asking answered as it is.
fn ask(reach: &mut LevelReach<'_>, asking: &Ask) -> Vec<Region> {
    match asking {
        Ask::One(z) => vec![reach.forbidden(*z).unwrap()],
        Ask::All(levels) => reach.forbidden_all(levels).unwrap(),
    }
}

/// A ball on a coarse sphere, cheap to ask often.
fn ball_on_a_sphere() -> (TriMesh, EffectiveTool) {
    let mesh = synthetic::uv_sphere(10.0, 16, 24);
    let tool = EffectiveTool::new(&Ball::new(3.0).unwrap(), Allowance::none()).unwrap();
    (mesh, tool)
}

/// A flat mill on two coarse spheres, the second smaller and beside the
/// first, so that their shadows below their middles overlap: where a level's
/// points depend on what the reach was asked before it.
fn flat_on_two_spheres() -> (TriMesh, EffectiveTool) {
    let first = synthetic::uv_sphere(10.0, 16, 24);
    let small = synthetic::uv_sphere(7.0, 14, 20);
    let beside = small
        .vertices()
        .iter()
        .map(|p| *p + glam::dvec3(6.0, 2.0, -1.0))
        .collect();
    let second = TriMesh::new(beside, small.triangles().to_vec()).unwrap();
    let mesh = TriMesh::merged(&[&first, &second]).unwrap();
    let tool = EffectiveTool::new(&Flat::new(3.0).unwrap(), Allowance::none()).unwrap();
    (mesh, tool)
}

/// The key a test gives the part its reaches are kept by.
fn part() -> Key {
    Writer::new("a test's part").done()
}

/// A reach of `tool` on `mesh` to `tolerance`, its answers kept in `keep`.
fn kept<'m>(
    mesh: &'m TriMesh,
    tool: &EffectiveTool,
    tolerance: f64,
    keep: &Arc<Keep>,
) -> LevelReach<'m> {
    LevelReach::new(mesh, tool, tolerance)
        .unwrap()
        .kept_in(Arc::clone(keep), part())
}

/// The rest of a tool: a shank just above its tip, at a height of its own,
/// so that a level asked after one a little above it asks for shadows below
/// those asked before.
fn shank(height: f64) -> [(f64, f64); 1] {
    [(4.0, height)]
}

/// A reach of `tool` on `mesh` to `tolerance` kept off it by the rest of the
/// tool too, `shank`.
fn with_rest<'m>(
    mesh: &'m TriMesh,
    tool: &EffectiveTool,
    tolerance: f64,
    shank: &[(f64, f64)],
) -> LevelReach<'m> {
    let rest = RestOfTool {
        cylinders: shank,
        slack: 0.5,
    };
    LevelReach::grouped([(mesh, *tool)], tolerance, Some(rest)).unwrap()
}

/// A reach kept off the part by the rest of its tool, the rest given as it
/// is made, answers as one that kept nothing, whatever was asked of it and
/// handed back as kept before: its shadows stand where they would had it
/// worked out every asking itself. And what was asked before changes the
/// points, so shadows left where they were would be caught.
#[test]
fn a_reach_held_by_the_rest_of_its_tool_answers_as_one_that_kept_nothing() {
    let (mesh, flat) = flat_on_two_spheres();
    let ball = EffectiveTool::new(&Ball::new(3.0).unwrap(), Allowance::none()).unwrap();
    let mut moved = 0;
    for tool in [&flat, &ball] {
        for first in [
            Ask::One(-1.0),
            Ask::One(-1.2),
            Ask::One(-1.5),
            Ask::All(vec![-0.5, -1.0]),
        ] {
            for then in [-2.0, -2.5, -3.0] {
                for height in [0.05, 0.1, 0.2, 0.3] {
                    let (then, shank) = (Ask::One(then), shank(height));
                    let mut cold = with_rest(&mesh, tool, 0.5, &shank);
                    ask(&mut cold, &first);
                    let worked_out = ask(&mut cold, &then);
                    let mut alone = with_rest(&mesh, tool, 0.5, &shank);
                    moved += usize::from(ask(&mut alone, &then) != worked_out);
                    let keep = Arc::new(Keep::default());
                    let kept_with_rest =
                        || with_rest(&mesh, tool, 0.5, &shank).kept_in(Arc::clone(&keep), part());
                    ask(&mut kept_with_rest(), &first);
                    let mut handed = kept_with_rest();
                    ask(&mut handed, &first);
                    assert_eq!(
                        ask(&mut handed, &then),
                        worked_out,
                        "after {first:?}, {then:?} with a shank {height} up"
                    );
                }
            }
        }
    }
    assert!(moved > 0, "what was asked before changed no point");
}

/// A reach whose asking failed, part way through, answers nothing more:
/// its shadows match no history, kept or not.
#[test]
fn a_reach_whose_asking_failed_answers_nothing_more() {
    let (mesh, tool) = ball_on_a_sphere();
    let keep = Arc::new(Keep::default());
    for mut reach in [
        LevelReach::new(&mesh, &tool, 0.5).unwrap(),
        kept(&mesh, &tool, 0.5, &keep),
    ] {
        ask(&mut reach, &Ask::All(vec![9.0, 8.0]));
        let failed = reach.asked(Ask::One(7.0), |against, arc| {
            forbidden_of(against, 7.0, arc)?;
            Err::<Level, _>(ReachError::Tolerance(-1.0))
        });
        assert!(failed.is_err());
        assert!(
            matches!(reach.forbidden(6.0), Err(ReachError::Spent)),
            "asked a level after it failed"
        );
        assert!(
            matches!(reach.forbidden_all(&[6.0, 5.0]), Err(ReachError::Spent)),
            "asked levels after it failed"
        );
    }
}

/// What the keep holds under a level's key that is not one region, as the
/// regions of levels asked together are not, is not taken for its answer,
/// even none of them: the region is worked out.
#[test]
fn a_level_is_never_answered_with_no_region() {
    let (mesh, tool) = ball_on_a_sphere();
    let worked_out = LevelReach::new(&mesh, &tool, 0.5)
        .unwrap()
        .forbidden(6.0)
        .unwrap();
    assert!(!worked_out.is_empty());
    let keep = Arc::new(Keep::default());
    let mut reach = kept(&mesh, &tool, 0.5, &keep);
    let key =
        reach
            .kept
            .as_ref()
            .unwrap()
            .key_after(&reach.against, reach.arc_tolerance, &Ask::One(6.0));
    keep.put("level", key, &Arc::new(Levels(Vec::new())));
    assert_eq!(reach.forbidden(6.0).unwrap(), worked_out);
}

/// Two reaches of one part that differ only in their tolerance, only in
/// the stock they leave, or only in the rest of the tool share no answer:
/// each is what that reach works out alone, and none is another's.
#[test]
fn reaches_that_differ_in_tolerance_stock_or_body_share_no_answer() {
    let (mesh, ball) = ball_on_a_sphere();
    let leaving =
        EffectiveTool::new(&Ball::new(3.0).unwrap(), Allowance::new(0.5, 0.25).unwrap()).unwrap();
    let levels = Ask::All(vec![9.0, 6.0, 3.0]);
    let reach = |tool: &EffectiveTool, tolerance: f64, body: bool, keep: Option<&Arc<Keep>>| {
        let shank = shank(0.3);
        let made = if body {
            with_rest(&mesh, tool, tolerance, &shank)
        } else {
            LevelReach::new(&mesh, tool, tolerance).unwrap()
        };
        match keep {
            Some(keep) => made.kept_in(Arc::clone(keep), part()),
            None => made,
        }
    };
    let each = [
        (&ball, 0.5, false),
        (&ball, 0.25, false),
        (&leaving, 0.5, false),
        (&ball, 0.5, true),
    ];
    let keep = Arc::new(Keep::default());
    let mut answers = Vec::new();
    for (n, &(tool, tolerance, body)) in each.iter().enumerate() {
        let alone = ask(&mut reach(tool, tolerance, body, None), &levels);
        let got = ask(&mut reach(tool, tolerance, body, Some(&keep)), &levels);
        assert_eq!(got, alone, "reach {n}");
        assert_eq!(
            keep.counts("level").made,
            u64::try_from(n + 1).unwrap(),
            "reach {n} was worked out"
        );
        answers.push(got);
    }
    for (a, first) in answers.iter().enumerate() {
        for (b, second) in answers.iter().enumerate().skip(a + 1) {
            assert_ne!(first, second, "reaches {a} and {b} answer alike");
        }
    }
}

/// Every order of every asking.
fn orders(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for shorter in orders(n - 1) {
        for at in 0..=shorter.len() {
            let mut order = shorter.clone();
            order.insert(at, n - 1);
            out.push(order);
        }
    }
    out
}

/// A reach asked levels alone and together, in every order, answers each
/// with the very points a reach that kept nothing gives, whatever the keep
/// holds before it: every start of the same order, or every other order
/// asked all the way.
#[test]
fn every_order_of_asking_is_answered_alike_whatever_the_keep_holds() {
    let (mesh, tool) = flat_on_two_spheres();
    let askings = [
        Ask::One(-1.5),
        Ask::One(-2.0),
        Ask::All(vec![-1.0, -2.0, -2.0]),
        Ask::One(3.0),
    ];
    let orders = orders(askings.len());
    assert_eq!(orders.len(), 24);
    let asked = |reach: &mut LevelReach<'_>, order: &[usize]| -> Vec<Vec<Region>> {
        order
            .iter()
            .map(|&i| ask(reach, askings.get(i).unwrap()))
            .collect()
    };
    let cold: Vec<Vec<Vec<Region>>> = orders
        .iter()
        .map(|order| asked(&mut LevelReach::new(&mesh, &tool, 0.5).unwrap(), order))
        .collect();
    for (order, cold) in orders.iter().zip(&cold) {
        for start in 0..=order.len() {
            let keep = Arc::new(Keep::default());
            asked(
                &mut kept(&mesh, &tool, 0.5, &keep),
                order.get(..start).unwrap(),
            );
            let got = asked(&mut kept(&mesh, &tool, 0.5, &keep), order);
            assert_eq!(&got, cold, "order {order:?}, its first {start} kept");
        }
        for other in &orders {
            let keep = Arc::new(Keep::default());
            asked(&mut kept(&mesh, &tool, 0.5, &keep), other);
            let got = asked(&mut kept(&mesh, &tool, 0.5, &keep), order);
            assert_eq!(&got, cold, "order {order:?} after {other:?}");
        }
    }
    // And what was asked before changes the points: so a keep that handed
    // back a level's region by the level alone would be caught above.
    let of_one: Vec<&Vec<Region>> = orders
        .iter()
        .zip(&cold)
        .map(|(order, got)| {
            let at = order.iter().position(|&i| i == 1).unwrap();
            got.get(at).unwrap()
        })
        .collect();
    assert!(
        of_one.windows(2).any(|two| two.first() != two.last()),
        "every order gives the same points for the level asked alone"
    );
}
