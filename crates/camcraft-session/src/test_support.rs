//! What every module's tests share: the small fixture job, run.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use camcraft_core::job::{Job, ModelDef, StrategySpec, ToolKind};

use crate::checks::{self, Checks};
use camcraft_core::control::Control;
use camcraft_core::threads::Threads;

use crate::{
    FinishSpec, LaidOut, Models, Ran, load_job_model, run_setup_watched, single_operation,
};

/// A STEP file from the repository's fixtures.
pub(crate) fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

fn hinge() -> ModelDef {
    ModelDef {
        expressions: Default::default(),
        box_size: None,
        name: "hinge".into(),
        path: fixture("hinge_jig.step").display().to_string(),
        units: None,
        transform: Default::default(),
    }
}

/// One finishing pass over the small hinge fixture, so tests run quickly.
pub(crate) fn small_job() -> Job {
    single_operation(
        &FinishSpec {
            strategy: StrategySpec::Parallel { angle: 0.0 },
            tool: ToolKind::Ball,
            corner: 0.0,
            diameter: 6.0,
            stepover: 2.0,
            stepdown: None,
            tolerance: 0.05,
            stock_radial: 0.0,
            stock_axial: 0.0,
            max_cut_step: 0.5,
            clearance: 5.0,
            feed: 1200.0,
            wcs: 54,
            rpm: 18000,
            number: 1,
        },
        hinge(),
    )
}

/// [`small_job`], run, what its tool meets read as it is cut
/// ([`Control::read_chips`]): once, by whichever test asks first, and each
/// given its own copy, as the run is the same whoever asks.
pub(crate) fn run_small() -> Ran {
    static RAN: LazyLock<Ran> = LazyLock::new(|| {
        let job = small_job();
        let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
        let models: Models<'_> = [("hinge", &model)].into_iter().collect();
        let ran = run_reading_chips(&job, &models);
        gouges_agree(&ran);
        ran
    });
    RAN.clone()
}

/// Setup 0 of `job` run with `models`, what each operation's tool meets read
/// as it is cut.
pub(crate) fn run_reading_chips(job: &Job, models: &Models<'_>) -> Ran {
    let control = Control::new(job.setups[0].operations.len());
    control.read_chips();
    let threads = Threads::all().unwrap();
    run_setup_watched(
        job,
        0,
        job.first_machine(0),
        models,
        &[],
        LaidOut::Nothing,
        &control,
        &threads,
        &mut |_| {},
    )
    .unwrap()
}

/// `job`'s first setup cut on machine `name`, one of the job's: its NC
/// programs say so, or one is made, `name`.
pub(crate) fn cut_on(job: &mut Job, name: &str) {
    let setup = job.setups[0].name.clone();
    if job.outputs_of(&setup).next().is_none() {
        let mut output = camcraft_core::job::NcProgram::new(name, name);
        output
            .setups
            .push(camcraft_core::job::OutputSetup::new(setup.clone()));
        job.outputs.push(output);
    }
    for o in job.outputs.iter_mut().filter(|o| o.includes(&setup)) {
        o.machine = name.to_string();
    }
}

/// What posting `job`'s first setup from `ran` into `dir` would write: as
/// the NC programs that write it on the machine it ran for say, or, where
/// none does, as one made for it, `test`. A run for no machine is posted as
/// on a machine `test` that says nothing but the default post, which a run
/// reads as it reads none.
pub(crate) fn plan_one(
    job: &Job,
    ran: &Ran,
    dir: &Path,
) -> Result<crate::Posting, crate::SessionError> {
    let mut job = job.clone();
    let mut ran = ran.clone();
    let setup = job.setups[0].name.clone();
    if ran.machine.is_none() {
        job.machines
            .entry("test".into())
            .or_insert_with(camcraft_core::job::Machine::default);
        ran.machine = Some("test".into());
    }
    let machine = ran.machine.clone().unwrap_or_default();
    if !job.outputs_of(&setup).any(|o| o.machine == machine) {
        let mut output = camcraft_core::job::NcProgram::new("test", machine.clone());
        output
            .setups
            .push(camcraft_core::job::OutputSetup::new(setup.clone()));
        job.outputs.push(output);
    }
    let outputs: Vec<_> = job
        .outputs
        .iter()
        .filter(|o| o.includes(&setup) && o.machine == machine)
        .collect();
    let ran = &ran;
    crate::plan_posting(
        &job,
        &outputs,
        &|i, m| (i == 0 && m == Some(machine.as_str())).then_some(ran),
        Path::new("."),
        Some(dir),
        None,
    )
}

/// A column of the material the grid finds below the part (CC107) is a cut
/// into the part, which the check of the part itself (CC112) finds too:
/// wherever a test runs both, they agree that way round.
pub(crate) fn gouges_agree(ran: &Ran) {
    if ran.result.verify.gouged == 0 {
        return;
    }
    let found = ran
        .checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .any(|f| f.code == "CC112" && f.level != checks::Level::Pass);
    assert!(
        found,
        "CC107 found a gouge and CC112 did not: {:?}",
        ran.checks
    );
}

/// What the checks are given worked out of `ops`, setup 0 of `job`'s
/// operations, as `ran` turned it, once, as a run works it out.
fn worked(
    job: &Job,
    ran: &Ran,
    ops: &[camcraft_core::run::OperationResult],
) -> Vec<crate::chips::Worked> {
    let motion = crate::timing::motion_of(job, job.first_machine(0)).map(|(_, m)| m);
    let stock = crate::chips::Stock::of(job, &job.setups[0], &ran.result.frame);
    crate::chips::Worked::all(ops, &ran.result.keyframes, motion, &stock)
}

/// Re-check a run of `job` after its first operation's path has been
/// tampered with.
pub(crate) fn recheck_job(
    job: &Job,
    ran: &Ran,
    tamper: impl FnOnce(&mut camcraft_core::path::toolpath::Toolpath),
) -> Checks {
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [(job.models[0].name.as_str(), &model)]
        .into_iter()
        .collect();
    let mut ops = ran.result.operations.clone();
    tamper(std::sync::Arc::make_mut(&mut ops[0].path));
    let worked = worked(job, ran, &ops);
    checks::check(
        job,
        0,
        job.first_machine(0),
        (
            &ran.prepared,
            &models.bodies(),
            camcraft_core::arrange::Arrangement::none(),
        ),
        (&ops, &worked),
        (&ran.result.verify, &ran.result.leftover),
        ran.result.verify_budget,
        &[],
    )
}

/// Re-check a run of [`small_job`] after its first operation's path has been
/// tampered with.
pub(crate) fn recheck(
    ran: &Ran,
    tamper: impl FnOnce(&mut camcraft_core::path::toolpath::Toolpath),
) -> Checks {
    recheck_job(&small_job(), ran, tamper)
}

/// Re-check a run of [`small_job`] with its first operation's report taken
/// to be `detail`.
pub(crate) fn recheck_as(ran: &Ran, detail: camcraft_core::run::StrategyDetail) -> Checks {
    let job = small_job();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [(job.models[0].name.as_str(), &model)]
        .into_iter()
        .collect();
    let mut ops = ran.result.operations.clone();
    ops[0].detail = detail;
    let worked = worked(&job, ran, &ops);
    checks::check(
        &job,
        0,
        job.first_machine(0),
        (
            &ran.prepared,
            &models.bodies(),
            camcraft_core::arrange::Arrangement::none(),
        ),
        (&ops, &worked),
        (&ran.result.verify, &ran.result.leftover),
        ran.result.verify_budget,
        &[],
    )
}
