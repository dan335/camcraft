//! *Use grain direction* on the made-up bowl, finished by contour: its feeds
//! eased through the walls it cuts against the stock's grain, and nothing
//! else of it changed; nothing eased where the stock gives no grain; and
//! never so slow the chip comes under the thinnest an edge cuts.

use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};

use super::tests_bowl::bowl;
use super::*;

/// The bowl finished by contour with a 4 mm ball, its stock's material
/// `material`, the tool's own lines `tool`, the operation's passes asking
/// `passes` beside its stepdown and feed.
fn job(material: &str, tool: &str, passes: &str) -> Job {
    camcraft_job::testing::read(&format!(
        r#"
version = 3
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 4.0
{tool}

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
strategy = "contour"
tool = "ball"
passes = {{ stepdown = 2.0, feed = 2000.0{passes} }}
heights = {{ clearance = {{ ref = "stock-top", offset = 6.0 }}, bottom = {{ ref = "model-bottom", offset = 1.0 }} }}
"#
    ))
}

const MAPLE: &str = r#"material = { kind = "hardwood", grain = "x" }"#;
const ON: &str = ", use_grain = true";

/// The bowl's job, run.
fn run(job: &Job) -> OperationResult {
    let body = bowl();
    let bodies: Bodies<'_> = [("bowl", &body)].into_iter().collect();
    run_setup_coarsely(job, 0, &bodies)
        .unwrap()
        .operations
        .remove(0)
}

/// How long `path` is, every move of it.
fn lengths(path: &Toolpath) -> f64 {
    path.steps()
        .filter_map(|(from, m)| from.map(|f| m.length(f)))
        .sum()
}

/// With the switch on, the cuts through the walls against the grain are fed
/// slower, none slower than half the feed, and easing moves nothing: every
/// point the path has with the feed against the grain left at the cutting
/// feed is still on it, in order, and it is as long. (The switch also
/// starts each ring on long grain, decision 0097's stage 4, so the path
/// with it off is not the one to hold it to.)
#[test]
fn against_the_grain_is_eased_and_nothing_moves() {
    assert!(run(&job(MAPLE, "", "")).grain_eased.is_none());
    let off = run(&job(
        MAPLE,
        "",
        ", use_grain = true, against_grain_feed = 100",
    ));
    let on = run(&job(MAPLE, "", ON));
    let eased = on.grain_eased.unwrap();
    assert!(eased.against > 0.0, "{eased:?}");
    assert!(
        eased.eased > 0.0 && eased.eased <= eased.against + 1e-9,
        "{eased:?}"
    );
    assert!(eased.longer > 0.0, "{eased:?}");
    // No flutes, no floor: the share alone.
    assert_eq!(eased.held, 0.0, "{eased:?}");
    let (slowest, _) = eased.slowest.unwrap();
    assert!((1000.0..2000.0).contains(&slowest), "{slowest}");
    assert!(eased.mean.eased < eased.mean.asked, "{eased:?}");

    assert!((lengths(&on.path) - lengths(&off.path)).abs() < 1e-6);
    let mut points = on.path.moves().iter().map(|m| m.to);
    for m in off.path.moves() {
        assert!(
            points.any(|p| p.distance(m.to) < 1e-9),
            "{:?} is not on it",
            m.to
        );
    }
    // Only cuts are fed otherwise, and none faster than asked.
    for m in on.path.moves() {
        if m.role != MoveRole::Cut {
            continue;
        }
        let f = m.feed.unwrap();
        assert!((1000.0..=2000.0).contains(&f), "{m:?}");
    }
    assert!(on.path.moves().len() >= off.path.moves().len());
}

/// Where the stock gives no grain, or is a metal, nothing is eased: the
/// path is the one the switch off makes.
#[test]
fn without_a_grain_nothing_is_eased() {
    for material in [
        r#"material = { kind = "hardwood" }"#,
        r#"material = { kind = "aluminium" }"#,
    ] {
        let on = run(&job(material, "", ON));
        assert!(on.grain_eased.is_none(), "{material}");
        let off = run(&job(material, "", ""));
        assert_eq!(on.path.moves(), off.path.moves(), "{material}");
    }
}

/// With its flutes and speed known, a stretch is never eased so far that
/// its largest chip comes under the thinnest an edge cuts: at 18 000 rpm and
/// two flutes, half the feed is a chip thinner than that wherever the edge
/// takes less than its whole lead, so the floor holds some of it faster.
#[test]
fn the_floor_holds_where_the_chip_would_rub() {
    let on = run(&job(MAPLE, "flutes = 2\nrpm = 18000", ON));
    let eased = on.grain_eased.unwrap();
    assert!(eased.held > 0.0, "{eased:?}");
    assert!(eased.mean.eased > eased.mean.share, "{eased:?}");
    // Not one cut slower than the chip allows: 0.03 mm a tooth at its
    // largest lead of one is 1 080 mm/min.
    let (slowest, _) = eased.slowest.unwrap();
    assert!(slowest >= 1080.0 - 1e-6, "{slowest}");
}
