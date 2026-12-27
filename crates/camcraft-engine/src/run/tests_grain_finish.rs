//! Grain finishing the made-up bowl: lines along the stock's grain over its
//! floor and rim, then a spiral round its wall and one round its outside;
//! and nothing where the stock gives no grain.

use camcraft_strategy::grain_finish::{GrainFinishReport, Refused};
use camcraft_toolpath::path::toolpath::MoveRole;

use super::tests_bowl::bowl;
use super::*;

/// The 3D spiral's bowl job, its operation a grain finish, its stock's
/// material `material`.
fn job(material: &str) -> Job {
    camcraft_job::testing::read(&format!(
        r#"
version = 3
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 4.0

[[model]]
name = "bowl"
path = "bowl.stl"
units = "mm"

[[stock]]
name = "block"
kind = "around-models"
margin = [6.0, 6.0, 0.0]
{material}

[[setup]]
name = "top"
models = ["bowl"]
stocks = ["block"]

[[setup.operation]]
name = "finish"
strategy = "grain-finish"
tool = "ball"
passes = {{ stepover = 0.8, feed = 2000.0 }}
heights = {{ clearance = {{ ref = "stock-top", offset = 6.0 }}, bottom = {{ ref = "model-bottom", offset = 1.0 }} }}
"#
    ))
}

/// The bowl's job with `material`, run.
fn run(material: &str) -> SetupResult {
    let body = bowl();
    let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
    run_setup_coarsely(&job(material), 0, &bodies).unwrap()
}

/// The grain finish's report, `op`'s.
fn report(op: &OperationResult) -> &GrainFinishReport {
    let StrategyDetail::GrainFinish(r) = &op.detail else {
        panic!("{:?}", op.detail);
    };
    r
}

/// With the grain along Y, the floor's lines run along Y, and the rings
/// after them; the operation's name in a job file is the one kept for it.
#[test]
fn the_bowl_is_lines_along_the_grain_then_a_ring() {
    let ran = run(r#"material = { kind = "hardwood", grain = "y" }"#);
    let op = &ran.operations[0];
    let r = report(op);
    assert_eq!(r.refused, None);
    assert!(r.lines.passes > 0);
    assert!(!r.rings.is_empty(), "{r:?}");
    // Level cut moves on the floor, well inside its edge, run along Y.
    let mut at = op.path.moves()[0].to;
    let mut along = 0;
    for m in op.path.moves() {
        let floor = at.truncate().length() < 5.0 && m.to.truncate().length() < 5.0;
        if floor
            && m.role == MoveRole::Cut
            && (m.to.z - at.z).abs() < 1e-9
            && m.to.distance(at) > 0.5
        {
            assert!((m.to.x - at.x).abs() < 1e-9, "{at} to {}", m.to);
            along += 1;
        }
        at = m.to;
    }
    assert!(along > 0);
    assert_eq!(
        camcraft_job::StrategySpec::named(camcraft_job::GRAIN_FINISH).map(|s| s.name()),
        Some(camcraft_job::GRAIN_FINISH)
    );
}

/// Where the stock does not say which way its grain runs, it cuts nothing
/// and says why.
#[test]
fn no_grain_cuts_nothing() {
    let ran = run("");
    let op = &ran.operations[0];
    assert!(op.path.moves().is_empty());
    assert_eq!(report(op).refused, Some(Refused::NoGrain));
}
