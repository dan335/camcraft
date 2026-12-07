//! A job whose stock is a metal: what a new operation in it starts with, the
//! tolerance it takes, and that a file says all of it, whatever its stock.

use super::*;
use crate::load::metal::Metal;

const JOB: &str = r#"
version = 3
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1

[[model]]
name = "part"
box = [40.0, 30.0, 10.0]

[[stock]]
name = "block"
kind = "around-models"
material = { kind = "steel" }

[[setup]]
name = "top"
models = ["part"]
stocks = ["block"]

[[output]]
name = "mill"
machine = "mill"

[[output.setup]]
name = "top"

[machines.mill]
rough_conventional = true
"#;

fn job() -> Job {
    toml::from_str(JOB).unwrap()
}

/// A new operation of the strategy called `name`, made in setup 0 of `job`.
fn fresh(job: &Job, name: &str) -> Operation {
    let strategy = StrategySpec::named(name).unwrap();
    Operation::fresh_for("o", strategy, (None, None, None), MadeFor::of(job, 0))
}

/// In steel on a machine that roughs conventional, a new operation goes
/// into material down a helix where its strategy offers one, else along a
/// ramp, no steeper than steel's ramp; roughing leaves 0.2 mm each way and
/// cuts conventional, facing too; a finish is left as it was; and none has
/// tabs.
#[test]
fn a_new_operation_in_steel_starts_as_steel_wants() {
    let job = job();
    let made_for = MadeFor::of(&job, 0);
    let steel = Metal::of(MaterialKind::Steel, None).unwrap();
    assert_eq!(made_for.metal, Some(steel));
    assert!(made_for.rough_conventional);

    let adaptive = fresh(&job, "adaptive");
    assert_eq!(adaptive.linking.entry, Some(Entry::Helix));
    assert!(adaptive.linking.ramp_angle <= steel.ramp);
    assert_eq!(
        adaptive.passes.stock_to_leave,
        StockToLeave {
            radial: 0.2,
            axial: 0.2
        }
    );
    assert_eq!(
        adaptive.strategy.direction(),
        Some(CutDirection::Conventional)
    );
    assert!(adaptive.passes.tabs.is_none());

    // A profile, which plunges onto its lead in wood, goes down a helix; flat
    // finishing, which offers no helix, ramps.
    assert_eq!(fresh(&job, "profile").linking.entry, Some(Entry::Helix));
    assert_eq!(fresh(&job, "flat").linking.entry, Some(Entry::Ramp));
    let pocket = fresh(&job, "pocket-clearing");
    assert!(pocket.strategy.conventional());
    let StrategySpec::Face { direction, .. } = fresh(&job, "face").strategy else {
        panic!("not a face");
    };
    assert_eq!(direction, FaceDirection::Conventional);

    // A finish offers no entry, leaves nothing and keeps its own direction.
    let contour = fresh(&job, "contour");
    let wood = Operation::fresh(
        "o",
        StrategySpec::named("contour").unwrap(),
        (None, None, None),
    );
    assert_eq!(contour, wood);

    // On a machine that does not say, roughing climbs as in wood.
    let mut climbs = job.clone();
    climbs.machines.get_mut("mill").unwrap().rough_conventional = false;
    let adaptive = fresh(&climbs, "adaptive");
    let wood = Operation::fresh(
        "o",
        StrategySpec::named("adaptive").unwrap(),
        (None, None, None),
    );
    assert_eq!(adaptive.strategy, wood.strategy);
    assert_eq!(adaptive.passes.stock_to_leave.radial, 0.2);
}

/// A tool's preset that says what to leave is what is left, in a metal as
/// in wood.
#[test]
fn a_presets_stock_to_leave_still_wins() {
    let job = job();
    let preset = Preset {
        stock_to_leave: Some(StockToLeave {
            radial: 0.3,
            axial: 0.1,
        }),
        ..Preset::default()
    };
    let op = Operation::fresh_for(
        "o",
        StrategySpec::named("adaptive").unwrap(),
        (None, None, Some(&preset)),
        MadeFor::of(&job, 0),
    );
    assert_eq!(op.passes.stock_to_leave.radial, 0.3);
    assert_eq!(op.passes.stock_to_leave.axial, 0.1);
}

/// What a new operation starts with in a metal is written into the file:
/// read back with the stock made of wood, it is the same operation.
#[test]
fn a_file_says_what_a_metal_started_an_operation_with() {
    let mut job = job();
    let op = fresh(&job, "adaptive");
    job.setups[0].operations.push(op.clone());
    let text = toml::to_string(&job).unwrap();
    let wood = text.replace("kind = \"steel\"", "kind = \"hardwood\"");
    assert_ne!(wood, text);
    let read: Job = toml::from_str(&wood).unwrap();
    assert_eq!(read.setups[0].operations[0], op);
    // In wood, a new one starts as it always has.
    let wood_op = Operation::fresh_for(
        "o",
        StrategySpec::named("adaptive").unwrap(),
        (None, None, None),
        MadeFor::of(&read, 0),
    );
    assert_eq!(
        wood_op,
        Operation::fresh(
            "o",
            StrategySpec::named("adaptive").unwrap(),
            (None, None, None)
        )
    );
}

/// Material left is counted in a metal from two simulation cells or a tenth
/// of a millimetre, whichever is more; in wood, or a stock that does not
/// say, from a millimetre, as before.
#[test]
fn material_left_is_counted_finer_in_a_metal() {
    use crate::run::{LEFTOVER_LIMIT, leftover_limit};
    let mut job = job();
    let setup = job.setups[0].clone();
    assert_eq!(leftover_limit(&job, &setup, 0.02), 0.1);
    assert_eq!(leftover_limit(&job, &setup, 0.08), 0.16);
    job.stocks[0].material = Some(Material::of(MaterialKind::Hardwood));
    assert_eq!(leftover_limit(&job, &setup, 0.08), LEFTOVER_LIMIT);
    job.stocks[0].material = None;
    assert_eq!(leftover_limit(&job, &setup, 0.08), LEFTOVER_LIMIT);
}

/// A stock made a metal before the job has operations takes a metal's
/// tolerance, a finer one kept; once it has operations, it is left as it
/// is. A job of metal starts at a metal's.
#[test]
fn a_stock_made_a_metal_takes_a_metals_tolerance() {
    let mut job = job();
    assert_eq!(job.starting_tolerance(), METAL_TOLERANCE);
    assert!(job.fit_tolerance_to_metal());
    assert_eq!(job.tolerance, METAL_TOLERANCE);
    job.tolerance = 0.005;
    assert!(!job.fit_tolerance_to_metal());
    assert_eq!(job.tolerance, 0.005);
    job.tolerance = 0.05;
    let op = fresh(&job, "adaptive");
    job.setups[0].operations.push(op);
    assert!(!job.fit_tolerance_to_metal());
    assert_eq!(job.tolerance, 0.05);
    job.setups[0].operations.clear();
    job.stocks[0].material = Some(Material::of(MaterialKind::Hardwood));
    assert!(!job.fit_tolerance_to_metal());
    assert_eq!(job.starting_tolerance(), NEW_JOB_TOLERANCE);
}
