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
    crate::testing::read(JOB)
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
    let read: Job = crate::testing::read(&wood);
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
    job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Hardwood));
    assert_eq!(leftover_limit(&job, &setup, 0.08), LEFTOVER_LIMIT);
    job.layouts[0].stocks[0].material = None;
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
    job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Hardwood));
    assert!(!job.fit_tolerance_to_metal());
    assert_eq!(job.starting_tolerance(), NEW_JOB_TOLERANCE);
}

/// The depths that stand in where no preset says are wood's, word for word
/// as they always were, for wood, a board, a plastic or a stock that says
/// nothing; in a metal, its table's: a full-width cut and a pocket's level
/// a diameter deep in steel and brass and half of one in aluminium, and
/// roughing one and a half diameters in steel and brass and one in
/// aluminium ([decision 0083], stage 4).
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
#[test]
fn what_stands_in_for_a_preset_is_the_materials() {
    let wood = |name: &str| {
        StrategySpec::named(name)
            .unwrap()
            .default_expressions(StandIn::WOOD)
    };
    let has = |e: &[(&str, String)], setting: &str, text: &str| {
        e.iter().any(|(s, t)| *s == setting && t == text)
    };
    let adaptive = wood("adaptive");
    assert!(has(
        &adaptive,
        "passes.stepover",
        "Math.min(tool_diameter * tool_diameter * 0.25 / maximumStepdown; tool_diameter * 0.4)"
    ));
    assert!(has(
        &adaptive,
        "passes.stepdown",
        "Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)"
    ));
    assert!(has(
        &adaptive,
        "passes.fine_stepdown",
        "Math.min(tool_diameter * 0.25; maximumStepdown / 2)"
    ));
    assert!(has(
        &wood("pocket-clearing"),
        "passes.stepdown",
        "Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)"
    ));
    assert_eq!(StandIn::of(None), StandIn::WOOD);
    // An operation made with no metal is made as before.
    let plain = Operation::new("o", StrategySpec::named("adaptive").unwrap());
    let made = Operation::fresh_for(
        "o",
        StrategySpec::named("adaptive").unwrap(),
        (None, None, None),
        MadeFor::default(),
    );
    assert_eq!(plain.expressions, made.expressions);

    let of = |kind, grade| StandIn::of(Metal::of(kind, grade));
    for grade in Grade::ALL {
        assert_eq!(
            of(MaterialKind::Steel, Some(grade)),
            StandIn {
                full_width: 1.0,
                roughing: 1.5,
                pocket: 1.0
            }
        );
    }
    assert_eq!(of(MaterialKind::Brass, None), of(MaterialKind::Steel, None));
    assert_eq!(
        of(MaterialKind::Aluminium, None),
        StandIn {
            full_width: 0.5,
            roughing: 1.0,
            pocket: 0.5
        }
    );
    // A new adaptive operation in steel is written with steel's.
    let op = fresh(&job(), "adaptive");
    assert_eq!(
        op.expressions["passes.stepdown"],
        "Math.min(tool_fluteLength * 0.75; tool_diameter * 1.5)"
    );
    assert_eq!(
        op.expressions["passes.stepover"],
        "Math.min(tool_diameter * tool_diameter * 1 / maximumStepdown; tool_diameter * 0.4)"
    );
    assert_eq!(
        op.expressions["passes.fine_stepdown"],
        "Math.min(tool_diameter * 1; maximumStepdown / 2)"
    );
}

/// A preset says the material it is for: a steel that does not say its
/// grade is mild, on the preset's side as on the stock's; a grade is a
/// steel's alone, and a ramp's angle is between 0 and 90 degrees.
#[test]
fn a_preset_says_its_material() {
    let mild = Preset {
        name: "Mild steel".into(),
        material: Some(MaterialKind::Steel),
        ..Preset::default()
    };
    let steel = Material::of(MaterialKind::Steel);
    let graded = |g| Material {
        grade: Some(g),
        ..steel
    };
    assert!(mild.is_for(&steel));
    assert!(mild.is_for(&graded(Grade::Mild)));
    assert!(!mild.is_for(&graded(Grade::ToolAnnealed)));
    assert!(!mild.is_for(&Material::of(MaterialKind::Aluminium)));
    let tool = Preset {
        grade: Some(Grade::ToolAnnealed),
        ..mild.clone()
    };
    assert!(tool.is_for(&graded(Grade::ToolAnnealed)) && !tool.is_for(&steel));
    assert!(!Preset::default().is_for(&steel));

    let spec = |p: Preset| ToolSpec {
        presets: vec![p],
        ..ToolSpec::default()
    };
    assert!(spec(tool).check().is_empty());
    let wrong = spec(Preset {
        name: "w".into(),
        material: Some(MaterialKind::Brass),
        grade: Some(Grade::Mild),
        ramp_angle: Some(90.0),
        ..Preset::default()
    });
    let fields: Vec<&str> = wrong.check().iter().map(|e| e.field).collect();
    assert_eq!(fields, ["presets.ramp_angle", "presets.grade"]);

    // Written and read back, with the tool's coating.
    let written = ToolSpec {
        coating: Some(Coating::Altin),
        presets: vec![Preset {
            name: "Mild steel".into(),
            material: Some(MaterialKind::Steel),
            grade: Some(Grade::Mild),
            worked_out: true,
            ramp_angle: Some(3.0),
            ..Preset::default()
        }],
        ..ToolSpec::default()
    };
    let text = toml::to_string(&written).unwrap();
    assert!(text.contains("coating = \"altin\""), "{text}");
    assert!(text.contains("worked_out = true"), "{text}");
    let read: ToolSpec = toml::from_str(&text).unwrap();
    assert_eq!(read, written);
}

/// A preset's ramp angle is the operation's when the preset is chosen, and
/// only a value changed makes a worked-out preset's values another's.
#[test]
fn a_presets_ramp_angle_is_copied() {
    let preset = Preset {
        name: "p".into(),
        ramp_angle: Some(3.0),
        ..Preset::default()
    };
    let mut op = Operation::new("o", StrategySpec::named("adaptive").unwrap());
    op.apply_preset(&preset);
    assert_eq!(op.linking.ramp_angle, 3.0);
    let renamed = Preset {
        name: "q".into(),
        comment: "said otherwise".into(),
        worked_out: true,
        ..preset.clone()
    };
    assert!(preset.same_values(&renamed));
    assert!(!preset.same_values(&Preset {
        feed: Some(100.0),
        ..preset.clone()
    }));
}
