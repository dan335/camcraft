use std::path::Path;

use camcraft_core::path::toolpath::{MoveRole, Toolpath};
use camcraft_geom::arc::Arc;
use glam::{DVec3, dvec3};

use super::*;
use crate::checks::Checks;
use crate::{Ran, load_models, models_of, parse_job, run_setup};

/// The repository's folder of `kind` fixtures, `step` or `stl`.
fn fixtures(kind: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(kind)
        .display()
        .to_string()
        .replace('\\', "/")
}

/// `job`, read, its models loaded and its one setup run.
fn ran(job: &str) -> Ran {
    let job = parse_job(job, "foot").unwrap();
    let loaded = load_models(&job, Path::new("."), &[0]).unwrap();
    run_setup(&job, 0, &models_of(&loaded)).unwrap()
}

/// The CC256 findings of `checks`.
fn below(checks: &Checks) -> Vec<&Finding> {
    checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .filter(|f| f.code == "CC256")
        .collect()
}

/// The format and the tools of the jobs below: a 6 mm ball. A format-2 job
/// names its setup's models and stocks, each model where it stands.
const TOOLS: &str = r#"version = 2
tolerance = 0.05

[tools.ball-6]
kind = "ball"
diameter = 6.0
number = 1
rpm = 18000
flute_length = 30.0
shank_diameter = 6.0
stickout = 60.0
"#;

/// A finish of each strategy that finishes over the part with a Bottom and
/// needs nothing picked, its Bottom not given: the strategy's own. Pencil
/// needs a crease or a valley, which a model standing free has not.
const FINISHES: [&str; 4] = ["parallel", "spiral", "radial", "morphed-spiral"];

/// The setup `top`, its models `models`, in the stock round them, finished
/// by each of `strategies`.
fn finished(models: &str, names: &[&str], strategies: &[&str]) -> String {
    let mut text = format!(
        "{TOOLS}\n{models}\n[[stock]]\nname = \"block\"\nkind = \"around-models\"\n\
         margin = [6.0, 6.0, 1.0]\n\n[[setup]]\nname = \"top\"\nmodels = {names:?}\n\
         stocks = [\"block\"]\n"
    );
    for s in strategies {
        text.push_str(&format!(
            "\n[[setup.operation]]\nname = \"{s}\"\nstrategy = \"{s}\"\ntool = \"ball-6\"\n\
             passes = {{ stepover = 2.0, feed = 2000.0 }}\n"
        ));
    }
    text
}

/// Each finish of `ran` goes no lower than the models' bottom, the stock's
/// bottom too, where they stand, to a hundred-thousandth: no move of it, its
/// leads and links among them. It cuts, and no check says it goes below the
/// stock's bottom.
fn stays_above_the_foot(ran: &Ran, strategies: &[&str]) {
    let heights = ran.prepared.heights();
    assert!((heights.model_bottom - heights.stock_bottom).abs() < 1e-9);
    for (op, name) in ran.result.operations.iter().zip(strategies) {
        let mut lowest = f64::INFINITY;
        for (from, m) in op.path.steps() {
            let low = match (from, m.kind) {
                (Some(from), MoveKind::Arc(arc)) => arc.lowest(from, m.to),
                _ => m.to.z,
            };
            lowest = lowest.min(low);
        }
        assert!(
            op.path.moves().iter().any(|m| m.role == MoveRole::Cut),
            "{name} cuts nothing"
        );
        assert!(
            lowest >= heights.model_bottom - 1e-5,
            "{name} goes to Z{lowest:.4}, below the foot at Z{:.4}",
            heights.model_bottom
        );
    }
    assert!(below(&ran.checks).is_empty(), "{:?}", below(&ran.checks));
}

/// A cone and a wedge the job makes, standing on the stock's bottom with
/// nothing round their feet: a ball dropped beside a foot rests on its side
/// against the foot's edge, its tip up to its radius below it. Each finish
/// is kept above its Bottom, the models' bottom, and so are its leads.
#[test]
fn a_finish_round_a_made_shape_stays_above_its_foot() {
    let models = r#"
[[model]]
name = "cone"
shape = { kind = "cone", bottom = 30.0, top = 6.0, height = 20.0 }
transform = { position = [20.0, 20.0, 0.0] }

[[model]]
name = "wedge"
shape = { kind = "wedge", length = 30.0, width = 30.0, height = 20.0 }
transform = { position = [45.0, 5.0, 0.0] }
"#;
    let ran = ran(&finished(models, &["cone", "wedge"], &FINISHES));
    stays_above_the_foot(&ran, &FINISHES);
}

/// The same of a cone read from a STEP file and a wedge read from an STL
/// file: the mesh a model is read as makes no difference.
#[test]
fn a_finish_round_a_read_model_stays_above_its_foot() {
    let models = format!(
        r#"
[[model]]
name = "cone"
path = "{}/cone_point.step"

[[model]]
name = "wedge"
path = "{}/wedge.stl"
units = "mm"
"#,
        fixtures("step"),
        fixtures("stl"),
    );
    let strategies = &FINISHES[..3];
    let ran = ran(&finished(&models, &["cone", "wedge"], strategies));
    stays_above_the_foot(&ran, strategies);
}

/// A path that plunges 1.5 mm below the stock's bottom, cuts 10 mm along
/// there and comes back up.
fn plunged() -> Toolpath {
    let mut p = Toolpath::new();
    p.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
    p.feed_to(dvec3(0.0, 0.0, -1.5), MoveRole::Plunge, 300.0)
        .unwrap();
    p.feed_to(dvec3(10.0, 0.0, -1.5), MoveRole::Cut, 1000.0)
        .unwrap();
    p.feed_to(dvec3(10.0, 0.0, 10.0), MoveRole::Retract, 1000.0)
        .unwrap();
    p
}

/// In a job in inches CC256 says how deep, how much and where in inches,
/// to a place more than in millimetres.
#[test]
fn going_below_the_stock_is_said_in_the_jobs_unit() {
    let inch = camcraft_core::say::Lengths(camcraft_core::job::LengthUnit::Inch);
    let found = finding_of(&plunged(), (0.0, 0.0), 0.05, inch).unwrap();
    assert!(found.message.contains("up to 0.059 in below"), "{found:?}");
    assert!(found.detail.contains("About 0.5 in"), "{found:?}");
    assert!(
        found.detail.contains("goes to X0.0000 Y0.0000 Z-0.0591"),
        "{found:?}"
    );
    assert!(!found.message.contains("mm") && !found.detail.contains(" mm"));
}

/// A path that goes below the stock's bottom unasked is warned of: how deep
/// it goes, how much of it, and where it first does. Asked to go that deep,
/// by a Bottom given or a hole drilled through, it is not; nor is one that
/// goes no lower than the stock's bottom, less what counts as on it.
#[test]
fn going_below_the_stock_unasked_is_warned_of() {
    let found = finding_of(
        &plunged(),
        (0.0, 0.0),
        0.05,
        camcraft_core::say::Lengths::MM,
    )
    .unwrap();
    assert_eq!((found.code, found.level), ("CC256", Level::Warn));
    assert_eq!(found.at_move, Some(1));
    assert!(found.message.contains("up to 1.50 mm below"), "{found:?}");
    assert!(found.detail.contains("About 13 mm"), "{found:?}");
    assert!(
        found.detail.contains("goes to X0.000 Y0.000 Z-1.500"),
        "{found:?}"
    );
    // Asked to go that deep, or just as deep.
    assert!(
        finding_of(
            &plunged(),
            (-1.5, 0.0),
            0.05,
            camcraft_core::say::Lengths::MM
        )
        .is_none()
    );
    assert!(
        finding_of(
            &plunged(),
            (-1.46, 0.0),
            0.05,
            camcraft_core::say::Lengths::MM
        )
        .is_none()
    );
    assert!(
        finding_of(
            &plunged(),
            (-1.4, 0.0),
            0.05,
            camcraft_core::say::Lengths::MM
        )
        .is_some()
    );

    // A lead turning through its lowest point between two cuts at the
    // stock's bottom: its ends are on it, its middle 0.4 mm below, on a
    // circle 1.45 round a centre 1.05 above them.
    let (a, b) = (dvec3(0.0, 0.0, 0.0), dvec3(2.0, 0.0, 0.0));
    let centre = dvec3(1.0, 0.0, 1.05);
    let arc = Arc::about(centre, DVec3::Y, a, b, false, 1e-9).unwrap();
    assert!(
        (arc.lowest(a, b) + 0.4).abs() < 1e-9,
        "{}",
        arc.lowest(a, b)
    );
    let mut p = Toolpath::new();
    p.feed_to(a, MoveRole::Cut, 1000.0).unwrap();
    p.arc_to(b, arc, MoveRole::Lead, 1000.0).unwrap();
    let found = finding_of(&p, (0.0, 0.0), 0.05, camcraft_core::say::Lengths::MM).unwrap();
    assert_eq!(found.at_move, Some(1));
    assert!(found.message.contains("up to 0.40 mm"), "{found:?}");
}

/// The 2D block, its bottom at Z0 on the stock's bottom, cut out with a
/// Bottom 0.3 mm below the stock's and its hole through drilled 1 mm past
/// its far face: each goes below the stock's bottom as it is asked to, and
/// no check says it goes there unasked.
#[test]
fn a_cut_out_and_a_hole_through_are_asked_for() {
    let job = format!(
        r#"{TOOLS}
[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 2
rpm = 18000
flute_length = 25.0
shank_diameter = 6.0
stickout = 30.0

[tools.drill-16]
kind = "drill"
diameter = 16.0
angle = 118.0
number = 3
rpm = 3000
flute_length = 40.0
shank_diameter = 16.0
stickout = 45.0

[[model]]
name = "part"
path = "{}/ops_2d.step"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "top"
models = ["part"]
stocks = ["block"]

[[setup.operation]]
name = "hole"
strategy = "drill"
tool = "drill-16"
break_through = 1.0
selection = {{ edges = [{{ model = "part", index = 0, at = [-47.0, 35.0, 20.0] }}] }}

[[setup.operation]]
name = "cut out"
strategy = "profile"
tool = "flat-6"
heights = {{ bottom = {{ ref = "stock-bottom", offset = -0.3 }} }}
passes = {{ stepdown = 5.0, feed = 1500.0 }}
"#,
        fixtures("step"),
    );
    let ran = ran(&job);
    let stock = ran.prepared.heights().stock_bottom;
    let lowest = |name: &str| {
        let op = ran
            .result
            .operations
            .iter()
            .find(|o| o.name == name)
            .unwrap();
        op.path
            .moves()
            .iter()
            .map(|m| m.to.z)
            .fold(f64::INFINITY, f64::min)
    };
    assert!(lowest("hole") < stock - 1.0, "{}", lowest("hole"));
    assert!(
        (lowest("cut out") - (stock - 0.3)).abs() < 1e-6,
        "{}",
        lowest("cut out")
    );
    assert!(below(&ran.checks).is_empty(), "{:?}", below(&ran.checks));
}
