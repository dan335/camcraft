//! camcraft's 3D finishing on `fixtures/step/ops_3d.step`: a 60 x 40 x 20 mm
//! block centred on the origin, its bottom at Z0, with a pocket 38 x 26 and 10
//! deep from (-26, -13) to (12, 13), its -X wall drafted 15°, its corner at
//! (12, -13) R5 and the other three sharp, its floor at Z10 and its floor's
//! edges R4; a dome 14 across and 5 tall on its floor about (-8, 0); and the
//! block's top edge at +X rounded R8. The stock is 5 mm round the part and
//! level with its top, and work zero at the model's origin.
//!
//! Every job here roughs the part first with a new Adaptive and a 6 mm flat,
//! leaving half a millimetre, then finishes it with one new operation, `finish`,
//! changed as its test says: with a 6 mm ball, but where a test names the
//! 12 mm ball or, for Flat, the 6 mm flat, each at 18,000 rev/min and
//! 1500 mm/min, plunging and ramping at 500. The roughing is the same in every
//! job, so it is run once and kept for them all.

use std::sync::{Arc, OnceLock};

use camcraft_engine::run::{Kept, Plan};
use camcraft_job::{
    FeatureRef, Job, Operation, ProjectDirection, StrategySpec, SurfaceAction, SurfaceGroup,
};
use camcraft_toolpath::path::toolpath::MoveRole;
use glam::{DVec2, DVec3};

use super::{Recorded, here, measure, passed, run};
use crate::test_support::fixture;
use crate::{Ran, job_text, load_models, models_of, parse_job, run_setup_planned};

/// The part, its stock and setup, the roughing flat and the two balls, with no
/// operations.
fn base() -> String {
    format!(
        r#"
version = 1
tolerance = 0.01

[tools.flat6]
kind = "flat"
diameter = 6.0
rpm = 18000
flutes = 3
flute_length = 20.0
shoulder_length = 20.0
shank_diameter = 6.0
overall_length = 63.0
stickout = 22.5

[tools.ball6]
kind = "ball"
diameter = 6.0
rpm = 18000
flutes = 3
flute_length = 20.0
shoulder_length = 20.0
shank_diameter = 6.0
overall_length = 63.0
stickout = 22.5

[tools.ball12]
kind = "ball"
diameter = 12.0
rpm = 18000
flutes = 3
flute_length = 25.0
shoulder_length = 25.0
shank_diameter = 12.0
overall_length = 76.0
stickout = 27.5

[[model]]
name = "part"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "top"
models = ["part"]
# Held from below (decision 0123): the roughing cuts the part free of the block, so CC121
# notes the hold rather than fails.
held_from_below = true
stocks = ["block"]
post = "masso"
"#,
        fixture("ops_3d.step")
            .display()
            .to_string()
            .replace('\\', "/")
    )
}

/// A point on the part.
fn on_part(at: [f64; 3]) -> FeatureRef {
    FeatureRef {
        model: "part".into(),
        index: 0,
        at,
    }
}

/// A job that roughs the part and then finishes it with `tool` by `strategy`:
/// a new operation but for `change`, read back, so its expressions are worked
/// out as a job read from disk has them.
fn job(strategy: &str, tool: &str, change: impl FnOnce(&mut Operation)) -> Job {
    let mut job = parse_job(&base(), "ops_3d").unwrap();
    let make = |name: &str, strategy: &str, tool: &str| {
        let spec = job.tools.get(tool);
        let mut op = Operation::fresh(
            name,
            StrategySpec::named(strategy).unwrap(),
            (Some(tool.to_string()), spec, None),
        );
        op.passes.feed = 1500.0;
        op
    };
    // The roughing is the finishes' stock, not what is held here: its load
    // is held at 0.4 of the tool and its levels at its stepdown, as a new
    // one was before decision 0064, so that what the finishes are given to
    // finish does not move with roughing's defaults.
    let mut rough = make("rough", "adaptive", "flat6");
    rough
        .expressions
        .insert("passes.stepover".into(), "tool_diameter * 0.4".into());
    rough.expressions.remove("passes.fine_stepdown");
    rough.passes.fine_stepdown = None;
    let mut finish = make("finish", strategy, tool);
    change(&mut finish);
    job.setups[0].operations.extend([rough, finish]);
    parse_job(&job_text(&job).unwrap(), "ops_3d").unwrap()
}

/// The roughing every job here starts with, and the job as far as it: run
/// once, for them all.
static ROUGHED: OnceLock<(Job, Kept)> = OnceLock::new();

/// `job`'s roughing, its first operation, as the one run of it made it, with
/// the material it left, for a run of `job` to keep rather than work out
/// again ([`Plan::Keep`]). Every job here starts with the same roughing of the
/// same part, stock and setup, and nothing after an operation changes what it
/// makes, so it is the same computation.
fn roughed(job: &Job) -> Kept {
    let mut prefix = job.clone();
    prefix.setups[0].operations.truncate(1);
    let (first, kept) = ROUGHED.get_or_init(|| {
        let ran = run(&prefix);
        let kept = Kept {
            result: ran.result.operations[0].clone(),
            between: ran.result.between(0),
        };
        (prefix.clone(), kept)
    });
    assert_eq!(
        &prefix, first,
        "every job here starts with the same roughing"
    );
    kept.clone()
}

/// `job` run after the kept roughing, every check passed, and its finish
/// clean and as `recorded`: the run, for what else a test holds of it.
fn holds(job: &Job, recorded: &Recorded) -> Ran {
    let loaded = load_models(job, here(), &[0]).unwrap();
    let kept = roughed(job);
    let after = kept.between.as_ref().map(|b| Arc::clone(&b.after));
    let plans = [Plan::Keep(Box::new(kept)), Plan::Generate];
    let ran = run_setup_planned(job, 0, &models_of(&loaded), &plans, &mut |_| {}).unwrap();
    // The material the roughing left, put back as it was, not cut again.
    let put_back = after.as_ref().zip(ran.result.keyframes.get(1));
    assert!(put_back.is_some_and(|(a, b)| Arc::ptr_eq(a, b)));
    passed(&ran);
    let finish = measure(job, &ran, "finish");
    finish.clean();
    finish.as_recorded(recorded);
    ran
}

/// The area each closed pass of `ran`'s finish goes round, seen from above, in
/// square millimetres, as the linked path cuts it: above nothing where it
/// runs anticlockwise, below where it runs clockwise. An open pass, which
/// ends more than a millimetre from where it starts, is left out.
fn loops(ran: &Ran) -> Vec<f64> {
    let mut passes: Vec<Vec<DVec2>> = Vec::new();
    let mut at = DVec3::ZERO;
    let mut cutting = false;
    for m in ran.result.operations[1].path.moves() {
        if m.role == MoveRole::Cut {
            if !cutting {
                passes.push(vec![at.truncate()]);
            }
            let along = m.chords(at, 0.01);
            let pass = passes.last_mut().unwrap();
            pass.extend(along.iter().map(|p| p.truncate()));
        }
        cutting = m.role == MoveRole::Cut;
        at = m.to;
    }
    passes
        .iter()
        .filter(|p| p[0].distance(p[p.len() - 1]) < 1.0)
        .map(|p| p.windows(2).map(|w| w[0].perp_dot(w[1])).sum::<f64>() / 2.0)
        .collect()
}

/// The faces grouped, each by a point on it: the dome's top, the pocket's
/// floor and the block's top.
const DOME: [f64; 3] = [-8.0, 0.0, 15.0];
const FLOOR: [f64; 3] = [5.0, 5.0, 10.0];
const TOP: [f64; 3] = [-28.0, 18.0, 20.0];

/// A group of the face at `at`, machined or avoided as `action`, with offsets
/// `(radial, axial)`.
fn group(action: SurfaceAction, at: [f64; 3], (radial, axial): (f64, f64)) -> SurfaceGroup {
    SurfaceGroup {
        action,
        radial,
        axial,
        faces: vec![on_part(at)],
    }
}

/// The face at `at` avoided, `offsets` sideways and down.
fn avoiding(at: [f64; 3], offsets: (f64, f64)) -> impl FnOnce(&mut Operation) {
    move |op| {
        op.surfaces
            .groups
            .push(group(SurfaceAction::Avoid, at, offsets));
    }
}

/// The model avoided, the pocket's floor alone machined.
fn floor_alone(op: &mut Operation) {
    op.surfaces.model.action = SurfaceAction::Avoid;
    op.surfaces
        .groups
        .push(group(SurfaceAction::Machine, FLOOR, (0.0, 0.0)));
}

/// Nothing changed from a new operation.
fn new(_: &mut Operation) {}

/// The part's flats are its faces the file says are planes lying level, the
/// floor at Z10 and the top at Z20. The dome's top, at Z15, is a top and no
/// flat: its top triangles lie within half a degree of level, and it is a
/// sphere. The flats and tops together are the levels the triangles alone
/// found, which roughing adds.
#[test]
fn the_flats_are_the_level_planes() {
    let job = job("flat", "flat6", new);
    let loaded = load_models(&job, here(), &[0]).unwrap();
    let models = models_of(&loaded);
    let prepared = camcraft_engine::setup::prepare(&job, 0, &models.bodies(&job, 0)).unwrap();
    let flats = prepared.flat_heights(job.tolerance, false);
    let with_tops = prepared.flat_heights(job.tolerance, true);
    let alone = camcraft_strategy::adaptive::flat_heights(&prepared.part, job.tolerance);
    eprintln!("flats {flats:?}, with tops {with_tops:?}, from the triangles alone {alone:?}");
    let at = |levels: &[f64], z: f64| levels.iter().any(|f| (f - z).abs() < 0.01);
    assert_eq!(flats.len(), 2);
    assert!(at(&flats, 10.0) && at(&flats, 20.0));
    assert_eq!(with_tops.len(), alone.len());
    for (a, b) in with_tops.iter().zip(&alone) {
        assert!((a - b).abs() < 1e-9, "{with_tops:?} against {alone:?}");
    }
    assert!(at(&with_tops, 15.0));
}

// Ramp: down every wall and slope in laps, a stepdown apart.

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_new_ramp() {
    holds(
        &job("ramp", "ball6", new),
        &Recorded {
            lifts: 3,
            fed: 6105.8,
            lowest: 0.0,
            most_left: 8.1907,
            left: 241.8,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_ramp_two_millimetres_a_lap() {
    let step2 = |op: &mut Operation| op.passes.stepdown = Some(2.0);
    holds(
        &job("ramp", "ball6", step2),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the dome's top, at Z15, is
        // no flat, and the laps between levels are spaced without a level
        // there.
        &Recorded {
            lifts: 3,
            fed: 3377.0,
            lowest: 0.0,
            most_left: 8.4134,
            left: 378.7,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_ramp_at_half_a_degree() {
    let gentle = |op: &mut Operation| op.linking.ramp_angle = 0.5;
    holds(
        &job("ramp", "ball6", gentle),
        &Recorded {
            lifts: 3,
            fed: 6572.7,
            lowest: 0.0,
            most_left: 8.1907,
            left: 230.7,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_ramp_avoiding_the_dome() {
    let avoid = avoiding(DOME, (1.0, 1.0));
    holds(
        &job("ramp", "ball6", avoid),
        &Recorded {
            lifts: 4,
            fed: 5901.7,
            lowest: 0.0,
            most_left: 8.1907,
            left: 764.3,
        },
    );
}

// Pencil: along the valleys where the ball touches two faces at once.

/// With the 12 mm ball, larger than the floor's R4 fillets and the R5 corner,
/// it touches twice all round the pocket's floor, a radius from its walls, up
/// its corners and round the dome's foot.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_new_pencil() {
    holds(
        &job("pencil", "ball12", new),
        &Recorded {
            lifts: 1,
            fed: 223.2,
            lowest: 10.0,
            most_left: 8.699,
            left: 1590.3,
        },
    );
}

/// With the 6 mm ball, which fits the fillets, it touches twice round the
/// dome's foot and up the sharp corners only.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_pencil_with_a_ball_that_fits_the_fillets() {
    holds(
        &job("pencil", "ball6", new),
        &Recorded {
            lifts: 1,
            fed: 136.2,
            lowest: 10.0,
            most_left: 8.1764,
            left: 2398.0,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_pencil_at_forty_degrees() {
    let forty = |op: &mut Operation| {
        if let StrategySpec::Pencil {
            bitangency_angle, ..
        } = &mut op.strategy
        {
            *bitangency_angle = 40.0;
        }
    };
    holds(
        &job("pencil", "ball12", forty),
        // Recorded anew when a pass's leads turned to the part's normal
        // (decision 0065): it feeds 0.65% more,
        // and leaves the same within 0.2%.
        &Recorded {
            lifts: 1,
            fed: 215.4,
            lowest: 10.0,
            most_left: 8.699,
            left: 1590.8,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_pencil_with_two_stepovers() {
    let two = |op: &mut Operation| {
        if let StrategySpec::Pencil { stepovers, .. } = &mut op.strategy {
            *stepovers = 2;
        }
    };
    holds(
        &job("pencil", "ball6", two),
        // Recorded anew when a pass's leads turned to the part's normal and
        // the link across and down went no lower than either end (decision
        // 0065): it lifts twice as before, and feeds 0.45% less,
        // and leaves the same within 0.2%.
        &Recorded {
            lifts: 2,
            fed: 723.7,
            lowest: 10.0,
            most_left: 8.1764,
            left: 1011.7,
        },
    );
}

// Project: along curves picked on the part.

/// The curves projected, each edge by a point on it: the dome's foot, the
/// circle where it meets the floor; the floor's edge, the loop at Z10 where
/// the fillets round it start, its five edges from the one along +Y; and the
/// round's lower edge along the block's side at X30, open.
const CURVES: [[f64; 3]; 7] = [
    [-15.0, 0.0, 10.0],
    [-6.13, 9.0, 10.0],
    [-20.251, 0.0, 10.0],
    [-6.63, -9.0, 10.0],
    [7.707, -8.707, 10.0],
    [8.0, 0.5, 10.0],
    [30.0, 0.0, 12.0],
];

/// A Project along [`CURVES`], but for `change`.
fn projecting(change: impl FnOnce(&mut Operation)) -> impl FnOnce(&mut Operation) {
    move |op| {
        op.selection.edges = CURVES.iter().map(|&at| on_part(at)).collect();
        change(op);
    }
}

#[test]
fn a_new_project() {
    let ran = holds(
        &job("project", "ball6", projecting(new)),
        &Recorded {
            lifts: 3,
            fed: 209.9,
            lowest: 10.0,
            most_left: 9.1441,
            left: 1452.5,
        },
    );
    // The dome's foot and the floor's edge, clockwise; the round's edge is
    // open.
    let turned = loops(&ran);
    assert_eq!(turned.len(), 2, "{turned:?}");
    assert!(turned.iter().all(|a| *a < 0.0), "{turned:?}");
}

#[test]
fn a_project_the_other_way() {
    let other = |op: &mut Operation| {
        if let StrategySpec::Project { direction, .. } = &mut op.strategy {
            *direction = ProjectDirection::OtherWay;
        }
    };
    let ran = holds(
        &job("project", "ball6", projecting(other)),
        &Recorded {
            lifts: 3,
            fed: 209.9,
            lowest: 10.0,
            most_left: 9.1441,
            left: 1452.5,
        },
    );
    // Anticlockwise, where a new one's are clockwise.
    let turned = loops(&ran);
    assert_eq!(turned.len(), 2, "{turned:?}");
    assert!(turned.iter().all(|a| *a > 0.0), "{turned:?}");
}

#[test]
fn a_project_a_millimetre_up() {
    let raised = |op: &mut Operation| {
        if let StrategySpec::Project { axial_offset, .. } = &mut op.strategy {
            *axial_offset = 1.0;
        }
    };
    holds(
        &job("project", "ball6", projecting(raised)),
        &Recorded {
            lifts: 3,
            fed: 205.7,
            lowest: 11.0,
            most_left: 9.1441,
            left: 2175.3,
        },
    );
}

/// With the 12 mm ball, which rides up the fillets and the walls along the
/// floor's edge.
#[test]
fn a_project_with_the_larger_ball() {
    holds(
        &job("project", "ball12", projecting(new)),
        &Recorded {
            lifts: 3,
            fed: 211.7,
            lowest: 13.026,
            most_left: 8.8204,
            left: 3353.1,
        },
    );
}

// Morph: passes laid between two curves picked on the part.

/// The dome's foot, then the floor's edge, both closed.
const CLOSED: [[f64; 3]; 6] = [
    [-15.0, 0.0, 10.0],
    [-6.13, 9.0, 10.0],
    [-20.251, 0.0, 10.0],
    [-6.63, -9.0, 10.0],
    [7.707, -8.707, 10.0],
    [8.0, 0.5, 10.0],
];

/// The R8 round's upper edge, along the top at X22, then its lower edge,
/// along the block's side at X30, both open.
const ROUND: [[f64; 3]; 2] = [[22.0, 0.0, 20.0], [30.0, 0.0, 12.0]];

/// A Morph between the curves `picked`, but for `change`.
fn morphing(
    picked: &[[f64; 3]],
    change: impl FnOnce(&mut Operation),
) -> impl FnOnce(&mut Operation) {
    let edges: Vec<FeatureRef> = picked.iter().map(|&at| on_part(at)).collect();
    move |op| {
        op.selection.edges = edges;
        change(op);
    }
}

#[test]
fn a_new_morph() {
    let ran = holds(
        &job("morph", "ball6", morphing(&CLOSED, new)),
        &Recorded {
            lifts: 1,
            fed: 2315.1,
            lowest: 10.0,
            most_left: 9.1441,
            left: 1456.3,
        },
    );
    // Each pass the other way from the one before.
    let turned = loops(&ran);
    assert!(turned.len() > 10, "{turned:?}");
    assert!(turned.windows(2).all(|w| w[0] * w[1] < 0.0), "{turned:?}");
}

/// Every pass clockwise.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_morph_one_way() {
    let one_way = |op: &mut Operation| {
        if let StrategySpec::Morph { direction, .. } = &mut op.strategy {
            *direction = ProjectDirection::OneWay;
        }
    };
    let ran = holds(
        &job("morph", "ball6", morphing(&CLOSED, one_way)),
        &Recorded {
            lifts: 1,
            fed: 2312.7,
            lowest: 10.0,
            most_left: 9.1441,
            left: 1456.3,
        },
    );
    let turned = loops(&ran);
    assert!(turned.len() > 10, "{turned:?}");
    assert!(turned.iter().all(|a| *a < 0.0), "{turned:?}");
}

#[test]
fn a_morph_between_open_curves() {
    holds(
        &job("morph", "ball6", morphing(&ROUND, new)),
        &Recorded {
            lifts: 1,
            fed: 1017.1,
            lowest: 16.549,
            most_left: 9.1441,
            left: 3959.6,
        },
    );
}

// Parallel: passes along one direction, seen from above, with faces machined
// and avoided.

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_new_parallel() {
    holds(
        &job("parallel", "ball6", new),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        &Recorded {
            lifts: 1,
            fed: 10984.7,
            lowest: 10.0,
            most_left: 8.1792,
            left: 158.6,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_parallel_avoiding_the_dome() {
    let avoid = avoiding(DOME, (1.0, 1.0));
    holds(
        &job("parallel", "ball6", avoid),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        // Recorded anew when a pass's leads turned to the part's normal and
        // the link across and down went no lower than either end (decision
        // 0065): it lifts 8 times where it lifted 10 before, and feeds 0.2% more,
        // and leaves the same within 0.2%.
        // Recorded anew when SolidCraft's kernel came to mesh the part (decision
        // 0118): it lifts 7 times where it lifted 8, round the dome it keeps
        // clear of, feeds 0.3% less and leaves 0.2% less.
        // Recorded anew when the floor between walls wider than a stepover
        // came to be cut by the passes, not left to the rings round the walls
        // (decision 0014): it lifts 8 times, feeds 0.2% more and leaves the
        // same.
        &Recorded {
            lifts: 8,
            fed: 10019.3,
            lowest: 10.0,
            most_left: 8.1789,
            left: 634.5,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_parallel_avoiding_the_dome_without_clearance() {
    let avoid = avoiding(DOME, (0.0, 0.0));
    holds(
        &job("parallel", "ball6", avoid),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        // Recorded anew when a pass's leads turned to the part's normal and
        // the link across and down went no lower than either end (decision
        // 0065): it lifts 5 times where it lifted 9 before, and feeds 0.3% less,
        // and leaves the same within 0.2%.
        // Recorded anew when SolidCraft's kernel came to mesh the part (decision
        // 0118): it lifts 4 times where it lifted 5, round the dome it
        // keeps clear of, feeds 0.1% less and leaves the same.
        // Recorded anew when the floor between walls wider than a stepover
        // came to be cut by the passes, not left to the rings round the walls
        // (decision 0014): it lifts 6 times, feeds 0.4% more and leaves 0.2%
        // less.
        &Recorded {
            lifts: 6,
            fed: 10113.9,
            lowest: 10.0,
            most_left: 8.1789,
            left: 350.2,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_parallel_machining_the_floor_alone() {
    holds(
        &job("parallel", "ball6", floor_alone),
        // Recorded anew when a pass's leads turned to the part's normal
        // (decision 0065): it lifts 3 times fewer and feeds 2.5% less,
        // and leaves the same within 0.2%.
        &Recorded {
            lifts: 6,
            fed: 980.6,
            lowest: 10.0,
            most_left: 9.1441,
            left: 1575.2,
        },
    );
}

/// The floor machined with 0.5 mm of stock of its own each way, which the
/// roughing had left it at already.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_parallel_leaving_stock_on_the_floor() {
    let leave = |op: &mut Operation| {
        op.surfaces
            .groups
            .push(group(SurfaceAction::Machine, FLOOR, (0.5, 0.5)));
    };
    holds(
        &job("parallel", "ball6", leave),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        // Recorded anew when the floor between walls wider than a stepover
        // came to be cut by the passes, not left to the rings round the walls
        // (decision 0014): it goes 6 microns lower beside the floor and feeds
        // 0.1% more.
        &Recorded {
            lifts: 1,
            fed: 10826.5,
            lowest: 10.374,
            most_left: 8.1789,
            left: 403.2,
        },
    );
}

/// The block's top avoided, 2 mm down: neither cut, nor rolled over at its
/// edges into the pocket.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_parallel_avoiding_the_top() {
    let avoid = avoiding(TOP, (0.0, 2.0));
    holds(
        &job("parallel", "ball6", avoid),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        &Recorded {
            lifts: 3,
            fed: 5790.2,
            lowest: 10.0,
            most_left: 8.4754,
            left: 163.1,
        },
    );
}

// Scallop: passes a constant distance apart along the surface.

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_new_scallop() {
    holds(
        &job("scallop", "ball6", new),
        // Recorded anew when Scallop's ground became the tool's surface built
        // from exact crossings (decision 0050): with the rings down the walls
        // found by level moves, it feeds 1.4% less.
        &Recorded {
            lifts: 1,
            fed: 9819.1,
            lowest: 10.0,
            most_left: 8.1845,
            left: 160.8,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_scallop_avoiding_the_dome() {
    let avoid = avoiding(DOME, (1.0, 1.0));
    holds(
        &job("scallop", "ball6", avoid),
        // Recorded anew when Scallop's ground became the tool's surface built
        // from exact crossings (decision 0050): it lifts once fewer and feeds
        // 0.4% less, and leaves 0.3% more. And again when the surface's places
        // nearer than it resolves them were made one (decision 0050, 2026-11-25):
        // once fewer again, 0.15% less fed and 0.03% more left.
        // Recorded anew when a pass's leads turned to the part's normal
        // (decision 0065): it feeds 0.03% less and leaves the same within
        // 0.2%. It lifts for the same two links as before, but one of them,
        // its lead now ending lower over less material, feeds up only to the
        // safe distance above it and rapids the rest of the way, where it fed
        // all the way up: counted as one more rapid straight up.
        &Recorded {
            lifts: 3,
            fed: 8764.7,
            lowest: 10.0,
            most_left: 8.1845,
            left: 635.3,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_scallop_machining_the_floor_alone() {
    holds(
        &job("scallop", "ball6", floor_alone),
        &Recorded {
            lifts: 3,
            fed: 889.1,
            lowest: 10.0,
            most_left: 9.1441,
            left: 1607.3,
        },
    );
}

// 3D spiral: one continuous spiral over the part, its turns the shape of its
// edges and changing gradually between.

/// One spiral from the middle of the pocket out, over the block's top and
/// down its outside to the Bottom. The pocket's sharp corners are edges that
/// are no flat between two rolling strips, so it turns sharply crossing them,
/// and the checks say so at the sharpest's move.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_new_3d_spiral() {
    let ran = holds(
        &job("3d-spiral", "ball6", new),
        // It feeds 70% more than a new Scallop: its turns close up where the
        // bands they follow narrow, as the block's top round the pocket does,
        // from 18 mm wide on one side to 4 on the other. Recorded anew when its
        // ground came to end on the boundary's own line (decision 0051,
        // 2026-11-25), where it went 0.11 mm past it at most on the lattice's
        // steps: every turn moves by up to 0.18 mm as the blend over the band
        // changes with its border, it feeds 0.5% less, and it leaves 2.4% more,
        // its most left the same. And when its ground came to be sampled only
        // as finely as it needs and its turns to be found from the blend's
        // slope and fitted to the spiral as measured (decision 0128): it feeds
        // 0.9% more and leaves the same within 0.1%.
        &Recorded {
            lifts: 1,
            fed: 16695.6,
            lowest: 10.0,
            most_left: 8.1852,
            left: 157.9,
        },
    );
    let sharp = ran
        .checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .find(|f| f.code == "CC227");
    assert!(
        sharp.is_some_and(|f| f.at_move.is_some() && f.message.contains("turns sharply")),
        "{:?}",
        ran.checks
    );
}

// Spiral: one spiral about the part's middle, seen from above.

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_new_spiral() {
    holds(
        &job("spiral", "ball6", new),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        &Recorded {
            lifts: 2,
            fed: 10712.6,
            lowest: 10.0,
            most_left: 8.1792,
            left: 161.8,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_spiral_avoiding_the_dome() {
    let avoid = avoiding(DOME, (1.0, 1.0));
    holds(
        &job("spiral", "ball6", avoid),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the walls after the finish
        // no longer ring the dome's top, at Z15, as a flat.
        // Recorded anew when a pass's leads turned to the part's normal and
        // the link across and down went no lower than either end (decision
        // 0065): it lifts 6 times where it lifted 9 before, and feeds 0.3% less,
        // and leaves the same within 0.2%.
        // Recorded anew when SolidCraft's kernel came to mesh the part (decision
        // 0118): it lifts 7 times where it lifted 6, round the dome it keeps
        // clear of, feeds 0.1% more and leaves 0.5% less.
        &Recorded {
            lifts: 7,
            fed: 9759.0,
            lowest: 10.0,
            most_left: 8.1789,
            left: 635.0,
        },
    );
}

// Contour: level rings round the part, a stepdown apart.

#[test]
fn a_new_contour() {
    holds(
        &job("contour", "ball6", new),
        &Recorded {
            lifts: 15,
            fed: 6254.9,
            lowest: 0.0,
            most_left: 8.1911,
            left: 270.3,
        },
    );
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_contour_avoiding_the_dome() {
    let avoid = avoiding(DOME, (1.0, 1.0));
    holds(
        &job("contour", "ball6", avoid),
        // Recorded anew when SolidCraft's kernel came to mesh the part (decision
        // 0118): it feeds 0.4% less and leaves 0.8% less.
        &Recorded {
            lifts: 13,
            fed: 5968.7,
            lowest: 0.0,
            most_left: 8.1908,
            left: 750.4,
        },
    );
}

// Flat: the level faces cleared with a flat end mill.

#[test]
fn a_new_flat() {
    holds(
        &job("flat", "flat6", new),
        // Recorded anew when the flats became the faces the file says are
        // level planes (decision 0044, stage 3): the dome's top, at Z15, is a
        // top and no flat, so Flat no longer cuts a ring there, and this
        // job's rough, its flat areas off, leaves its slab over the crown.
        // With them on the rough takes the crown and Flat leaves nothing
        // there, as the passes job's flat does.
        &Recorded {
            lifts: 4,
            fed: 1359.4,
            lowest: 10.0,
            most_left: 9.1441,
            left: 3692.5,
        },
    );
}

#[test]
fn a_flat_avoiding_the_dome() {
    let avoid = avoiding(DOME, (1.0, 1.0));
    holds(
        &job("flat", "flat6", avoid),
        &Recorded {
            lifts: 4,
            fed: 1332.3,
            lowest: 10.0,
            most_left: 9.1441,
            left: 3974.9,
        },
    );
}
