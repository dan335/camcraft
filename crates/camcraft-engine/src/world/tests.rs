#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use camcraft_geom::contour::Region;
use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use camcraft_job::{FeatureRef, SurfaceGroup};

use super::*;
use crate::run::{cutting_tool, run_prepared_planned};
use camcraft_job::testing::JOB;
use camcraft_toolpath::control::Control;
use camcraft_toolpath::threads::Threads;

/// The step, 5 high over `x <= 0` and 0 beyond, its wall at `x = 0`, with its
/// faces named: the plateau 0, the shelf 1 and the wall 2.
fn step() -> Body {
    Body::with_faces(synthetic::step(5.0, 10.0), vec![0, 0, 1, 1, 2, 2], 3).unwrap()
}

/// A point on the step's wall.
const WALL: [f64; 3] = [0.0, 0.0, 2.5];

/// `JOB` on the step, each of its two operations keeping `clearance` clear
/// of the wall, and both cut with the roughing tool, leaving the same stock.
fn avoiding_the_wall(clearance: f64) -> Job {
    let mut job: Job = toml::from_str(JOB).unwrap();
    job.tolerance = 0.1;
    let passes = job.setups[0].operations[0].passes.clone();
    for op in &mut job.setups[0].operations {
        op.tool = Some("rough".into());
        op.passes.stock_to_leave = passes.stock_to_leave;
        op.surfaces.groups.push(SurfaceGroup {
            action: SurfaceAction::Avoid,
            radial: clearance,
            axial: 0.0,
            faces: vec![FeatureRef {
                model: "dome".into(),
                index: 0,
                at: WALL,
            }],
        });
    }
    job
}

#[test]
fn two_operations_that_group_the_faces_alike_share_one_part() {
    let job = avoiding_the_wall(0.5);
    let other = avoiding_the_wall(0.75);
    let body = step();
    let bodies: Bodies<'_> = [("dome", &body)].into_iter().collect();
    let prepared = crate::setup::prepare(&job, 0, &bodies).unwrap();
    let world = World::alone(&job, &prepared, &bodies);
    let ops = &job.setups[0].operations;
    let rough = world.part(&ops[0].surfaces, &ops[0].name).unwrap();
    let finish = world.part(&ops[1].surfaces, &ops[1].name).unwrap();
    assert_eq!(rough.key(), finish.key());
    let counts = world.keep().counts("part");
    assert_eq!((counts.made, counts.kept), (1, 1));
    // Another clearance is another part.
    let wider = &other.setups[0].operations[0];
    let apart = world.part(&wider.surfaces, &wider.name).unwrap();
    assert_ne!(apart.key(), rough.key());
    assert_eq!(world.keep().counts("part").made, 2);
    // And the whole part is the layout's own, of which nothing is built.
    let whole = world.part(&Surfaces::default(), "whole").unwrap();
    assert_ne!(whole.key(), rough.key());
    assert_eq!(world.keep().counts("part").made, 2);
}

#[test]
fn the_same_tool_on_the_same_part_is_handed_each_level_worked_out_once() {
    let job = avoiding_the_wall(0.5);
    let body = step();
    let bodies: Bodies<'_> = [("dome", &body)].into_iter().collect();
    let prepared = crate::setup::prepare(&job, 0, &bodies).unwrap();
    let world = World::alone(&job, &prepared, &bodies);
    let ops = &job.setups[0].operations;
    let tool = cutting_tool(&job, &ops[0]).unwrap();
    assert_eq!(tool, cutting_tool(&job, &ops[1]).unwrap());
    let rough = world.part(&ops[0].surfaces, &ops[0].name).unwrap();
    let finish = world.part(&ops[1].surfaces, &ops[1].name).unwrap();
    let levels = [4.0, 3.0, 2.0];
    let mut first = world.level(&rough, &tool, job.tolerance, None).unwrap();
    let mut second = world.level(&finish, &tool, job.tolerance, None).unwrap();
    let one = first.forbidden_all(&levels).unwrap();
    let two = second.forbidden_all(&levels).unwrap();
    assert_eq!(one, two);
    assert!(one.iter().any(|r| !r.is_empty()));
    let counts = world.keep().counts("level");
    assert_eq!((counts.made, counts.kept), (1, 1));
    // Asked the same again after it, each further level is worked out once.
    assert_eq!(
        first.forbidden_all(&[1.0]).unwrap(),
        second.forbidden_all(&[1.0]).unwrap()
    );
    let counts = world.keep().counts("level");
    assert_eq!((counts.made, counts.kept), (2, 2));
    // A level asked alone is not the levels asked together: its points may
    // differ, so it is worked out for itself.
    let mut alone = world.level(&rough, &tool, job.tolerance, None).unwrap();
    alone.forbidden_all(&[4.0]).unwrap();
    assert_eq!(world.keep().counts("level").made, 3);
    // Another tolerance draws other regions.
    let mut finer = world
        .level(&rough, &tool, 0.5 * job.tolerance, None)
        .unwrap();
    finer.forbidden_all(&levels).unwrap();
    assert_eq!(world.keep().counts("level").made, 4);
}

#[test]
fn a_level_handed_back_as_kept_is_the_one_worked_out() {
    let job = avoiding_the_wall(0.5);
    let body = step();
    let bodies: Bodies<'_> = [("dome", &body)].into_iter().collect();
    let prepared = crate::setup::prepare(&job, 0, &bodies).unwrap();
    let ops = &job.setups[0].operations;
    let tool = cutting_tool(&job, &ops[0]).unwrap();
    let (high, low, lower) = ([4.5, 3.5], 2.25, [1.5, 0.75]);
    // Worked out, each in a world of its own, with nothing kept before it.
    let fresh = |levels: &dyn Fn(&mut LevelReach<'_>) -> Vec<Region>| {
        let world = World::alone(&job, &prepared, &bodies);
        let part = world.part(&ops[0].surfaces, &ops[0].name).unwrap();
        let mut reach = world.level(&part, &tool, job.tolerance, None).unwrap();
        levels(&mut reach)
    };
    let all = |reach: &mut LevelReach<'_>| {
        let mut out = reach.forbidden_all(&high).unwrap();
        out.extend(reach.forbidden_all(&[low]).unwrap());
        out.extend(reach.forbidden_all(&lower).unwrap());
        out
    };
    let worked_out = fresh(&all);
    // In one world: asked all the way down once, then again, every answer
    // kept; then by one that leaves the others' way after the first asking,
    // whose shadows must stand where they would had it worked that out.
    let world = World::alone(&job, &prepared, &bodies);
    let part = world.part(&ops[0].surfaces, &ops[0].name).unwrap();
    let mut first = world.level(&part, &tool, job.tolerance, None).unwrap();
    assert_eq!(all(&mut first), worked_out);
    let made = world.keep().counts("level").made;
    let mut again = world.level(&part, &tool, job.tolerance, None).unwrap();
    assert_eq!(all(&mut again), worked_out);
    assert_eq!(world.keep().counts("level").made, made);
    let turning = |reach: &mut LevelReach<'_>| {
        let mut out = reach.forbidden_all(&high).unwrap();
        out.extend(reach.forbidden_all(&lower).unwrap());
        out.extend(reach.forbidden_all(&[low]).unwrap());
        out
    };
    let mut third = world.level(&part, &tool, job.tolerance, None).unwrap();
    assert_eq!(turning(&mut third), fresh(&turning));
    assert_eq!(world.keep().counts("level").made, made + 2);
}

#[test]
fn a_run_of_two_operations_alike_builds_their_part_once() {
    let job = avoiding_the_wall(0.5);
    let body = step();
    let bodies: Bodies<'_> = [("dome", &body)].into_iter().collect();
    let prepared = crate::setup::prepare(&job, 0, &bodies).unwrap();
    let world = World::alone(&job, &prepared, &bodies);
    let run = |world: &World<'_>| {
        run_prepared_planned(
            world,
            0,
            None,
            &[],
            &Control::new(2),
            &Threads::all().unwrap(),
            &mut |_| {},
        )
        .unwrap()
    };
    let first = run(&world);
    assert_eq!(world.keep().counts("part").made, 1);
    let levels = world.keep().counts("level").made;
    assert!(levels > 0, "the clearing asks for levels");
    // Run again in the same world, nothing of the part is built or worked
    // out again, and the program is the same.
    let second = run(&world);
    assert_eq!(world.keep().counts("part").made, 1);
    assert_eq!(world.keep().counts("level").made, levels);
    for (a, b) in first.operations.iter().zip(&second.operations) {
        assert_eq!(a.path.moves(), b.path.moves());
    }
    // And the same as a run in a world that kept nothing.
    let apart = run(&World::alone(&job, &prepared, &bodies));
    for (a, b) in first.operations.iter().zip(&apart.operations) {
        assert_eq!(a.path.moves(), b.path.moves());
    }
}
