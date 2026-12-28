//! A setup generated for two machines: what the machine can change of an
//! operation's moves, and what a run for the second takes from the first.

use super::*;
use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use camcraft_job::testing::JOB;
use camcraft_job::{HolderMode, HolderSegment, NcProgram, OutputSetup};
use camcraft_toolpath::cutter::assembly::PieceKind;

/// The dome's job, its roughing tool held short, cut on two machines: one
/// whose spindle nose is wide, which comes down onto the block, and one that
/// says nothing of its nose.
fn on_two_machines() -> Job {
    let mut job: Job = toml::from_str(JOB).unwrap();
    let tool = job.tools.get_mut("rough").unwrap();
    tool.flute_length = Some(3.0);
    tool.stickout = Some(4.0);
    job.machines.insert(
        "wide".into(),
        Machine {
            spindle: "ER20".into(),
            nose: vec![HolderSegment::cylinder(35.0, 20.0)],
            ..Machine::default()
        },
    );
    job.machines.insert("bare".into(), Machine::default());
    for name in ["wide", "bare"] {
        let mut output = NcProgram::new(name, name);
        output.setups.push(OutputSetup::new("top"));
        job.outputs.push(output);
    }
    job
}

/// Setup 0 of `job` on the dome, generated for `machine` as `plans` say.
fn run_for(job: &Job, machine: &str, plans: &[Plan]) -> SetupResult {
    let body = Body::derived(synthetic::uv_sphere(8.0, 100, 140));
    let bodies: Bodies<'_> = [("dome", &body)].into_iter().collect();
    let threads = Threads::all().unwrap();
    let prepared = threads
        .install(|| crate::setup::prepare(job, 0, &bodies))
        .unwrap();
    let control = Control::new(job.setups[0].operations.len());
    control.read_chips();
    control.simulate_coarsely();
    run_prepared_planned(
        &World::alone(job, &prepared, &bodies),
        0,
        job.machine(Some(machine)),
        plans,
        &control,
        &threads,
        &mut |_| {},
    )
    .unwrap()
}

/// Operation `i` as `other`, a run for another machine, made it, kept with
/// the material after it: what a run for this machine takes of it where the
/// machine cannot change its paths, as the session's store decides.
fn kept_from(other: &SetupResult, i: usize) -> Plan {
    Plan::Keep(Box::new(Kept {
        result: other.operations[i].clone(),
        between: other.between(i),
    }))
}

/// That `shared` is `fresh` in everything it made: the same moves, what the
/// rest of the tool met and how it is held, what was said, what was cut and
/// met, and the material verified alike.
fn alike(shared: &SetupResult, fresh: &SetupResult) {
    assert_eq!(shared.operations.len(), fresh.operations.len());
    for (s, f) in shared.operations.iter().zip(&fresh.operations) {
        let op = &f.name;
        assert_eq!(s.path, f.path, "{op}: the moves");
        assert_eq!(
            s.contacts, f.contacts,
            "{op}: what the rest of the tool met"
        );
        assert_eq!(s.assembly, f.assembly, "{op}: how the tool is held");
        assert_eq!(s.warnings, f.warnings, "{op}: what is said");
        assert_eq!(s.sim, f.sim, "{op}: what was cut");
        assert_eq!(s.engagement, f.engagement, "{op}: what the tool met");
        assert_eq!(s.passes, f.passes, "{op}: its passes");
    }
    assert_eq!(shared.verify, fresh.verify, "verified alike");
}

/// With no holder setting and no feed from the cut, the machine changes no
/// operation's moves: the second machine's run keeps both of the first's,
/// reads what the rest of the tool meets as it holds it, and is the run
/// worked out afresh for it. The wide nose meets the block on the first
/// machine and not on the second, and each run says its own.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_second_machine_keeps_what_it_cannot_change() {
    let job = on_two_machines();
    let ops = &job.setups[0].operations;
    assert!(ops.iter().all(|op| !machine_shapes(op)));
    let wide = run_for(&job, "wide", &[]);
    let fresh = run_for(&job, "bare", &[]);
    let plans: Vec<Plan> = (0..ops.len()).map(|i| kept_from(&wide, i)).collect();
    let shared = run_for(&job, "bare", &plans);
    assert!(shared.operations.iter().all(|o| o.made == Made::Kept));
    alike(&shared, &fresh);

    let nose = |r: &SetupResult| {
        r.operations[0]
            .contacts
            .iter()
            .any(|c| c.piece == PieceKind::Nose)
    };
    assert!(nose(&wide), "the wide nose meets the block");
    assert!(!nose(&shared), "the bare machine has no nose to meet it");
    assert_ne!(wide.operations[0].warnings, shared.operations[0].warnings);
}

/// Trimming the finish to keep the rest of the tool off the material, the
/// machine can change its moves: the second machine keeps the roughing and
/// works the finish out for itself, and is still the run worked out afresh.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn an_operation_the_machine_can_change_is_worked_out_for_each() {
    let mut job = on_two_machines();
    job.setups[0].operations[1].passes.holder.mode = HolderMode::Trim;
    let ops = &job.setups[0].operations;
    assert!(!machine_shapes(&ops[0]) && machine_shapes(&ops[1]));
    assert!(!reaches_paths(ops, 0, machine_shapes));
    assert!(reaches_paths(ops, 1, machine_shapes));
    let wide = run_for(&job, "wide", &[]);
    let plans = [kept_from(&wide, 0), Plan::Generate];
    let shared = run_for(&job, "bare", &plans);
    assert_eq!(shared.operations[0].made, Made::Kept);
    assert_eq!(shared.operations[1].made, Made::Generated);
    alike(&shared, &run_for(&job, "bare", &[]));
}

/// After an operation the machine can change, one it cannot that works from
/// the part alone has its passes linked again, over the material this run
/// leaves; one that clears what the operations before it left is worked out
/// again, since what it clears after is not the same.
#[test]
fn what_follows_a_change_the_machine_makes_is_linked_or_worked_out_again() {
    let job: Job = toml::from_str(JOB).unwrap();
    let mut ops = job.setups[0].operations.clone();
    ops[0].passes.holder.mode = HolderMode::Trim;
    assert!(reaches_paths(&ops, 1, machine_shapes));
    assert!(
        !reaches_passes(&ops, 1, machine_shapes),
        "a parallel finish"
    );
    let mut rest = ops[0].clone();
    rest.strategy = StrategySpec::named("adaptive").unwrap();
    rest.passes.holder.mode = HolderMode::Off;
    ops.push(rest.clone());
    let uses_rest = rest.strategy.uses().rest;
    assert_eq!(reaches_passes(&ops, 2, machine_shapes), uses_rest);
    // Turned off, an operation changes nothing that follows it.
    ops[0].enabled = false;
    assert!(!reaches_paths(&ops, 1, machine_shapes));
}

/// The moves read the machine only through [`Work::machine`], which gives
/// it only where [`machine_shapes`] says it can change them, and what is read
/// of them through [`Work::held_on`]: the field holding it is named nowhere
/// else in the run. A use of the machine added anywhere else fails here, to
/// be said in [`machine_shapes`] and read through [`Work::machine`].
///
/// [`Work::machine`]: super::operation::Work
/// [`Work::held_on`]: super::operation::Work
#[test]
fn the_moves_read_the_machine_only_where_it_can_change_them() {
    let named = named_in_run("generated_for");
    // Where it is held; where it is given, whole and, to a strategy's own
    // paths, as they see it (`Machine::as_shaping`); and the two ways it is
    // read.
    assert_eq!(
        named.len(),
        5,
        "the machine is named outside Work::machine and Work::held_on:\n{}",
        named.join("\n")
    );
}

/// The moves read the stock's grain only through [`Work::grain`] and
/// [`Work::grains`], which give it only where [`grain_shapes`] says it can
/// change them, a grain finish's and a finish's that uses the grain's
/// direction: the fields holding it are named nowhere else in the run. And
/// the paths after either follow the grain too, through the material it
/// leaves.
///
/// [`Work::grain`]: super::operation::Work
/// [`Work::grains`]: super::operation::Work
#[test]
fn the_moves_read_the_grain_only_where_it_can_change_them() {
    let named = named_in_run("stock_grain");
    // Where each of the two is held, where it is given, and where it is
    // read.
    assert_eq!(
        named.len(),
        6,
        "the grain is named outside Work::grain and Work::grains:\n{}",
        named.join("\n")
    );
    let job: Job = toml::from_str(JOB).unwrap();
    let mut ops = job.setups[0].operations.clone();
    assert!(ops.iter().all(|op| !grain_shapes(op)));
    ops[0].strategy = StrategySpec::named(camcraft_job::GRAIN_FINISH).unwrap();
    assert!(grain_shapes(&ops[0]));
    assert!(reaches_paths(&ops, 1, grain_shapes));
    assert!(!reaches_passes(&ops, 1, grain_shapes), "a parallel finish");
    // A finish asked to use the grain's direction, its feeds eased against
    // it; not a roughing, which has no such switch.
    let mut finish = job.setups[0].operations[1].clone();
    assert!(!grain_shapes(&finish));
    finish.passes.use_grain = true;
    assert!(grain_shapes(&finish));
    finish.strategy = StrategySpec::named("adaptive").unwrap();
    assert!(!grain_shapes(&finish));
}

/// Each line of the run's code, its tests left out, that names `field`
/// outside a comment: where it is, and the line.
fn named_in_run(field: &str) -> Vec<String> {
    let run = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/run");
    let mut files = Vec::new();
    let mut dirs = vec![run];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("tests")
            {
                files.push(path);
            }
        }
    }
    assert!(files.iter().any(|f| f.ends_with("operation.rs")));
    let mut named: Vec<String> = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if !code.starts_with("//") && code.contains(field) {
                named.push(format!("{}:{}: {code}", file.display(), n + 1));
            }
        }
    }
    named
}
