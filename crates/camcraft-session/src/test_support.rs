//! What every module's tests share: the small fixture job, run.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use camcraft_engine::run::OperationResult;
use camcraft_job::{Job, ModelDef, StrategySpec, ToolKind};
use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
use glam::DVec3;

use crate::checks::{self, Checks};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::threads::Threads;

use crate::{
    FinishSpec, LaidOut, Models, Ran, load_job_model, run_setup_watched, single_operation,
};

/// A file of the repository, from its root.
pub(crate) fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// The cutting moves of `path`, each from where the one before it ended.
pub(crate) fn cuts(path: &Toolpath) -> Vec<(DVec3, DVec3)> {
    path.steps()
        .filter(|(_, m)| matches!(m.role, MoveRole::Cut | MoveRole::Ramp))
        .filter_map(|(from, m)| Some((from?, m.to)))
        .collect()
}

/// How far `p` is from the nearest of `moves`.
pub(crate) fn off(p: DVec3, moves: &[(DVec3, DVec3)]) -> f64 {
    moves
        .iter()
        .map(|&(a, b)| {
            let ab = b - a;
            let t = if ab.length_squared() > 0.0 {
                ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            p.distance(a + ab * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The small job's finishing pass, a 6 mm ball at 1200 mm/min, its tool
/// given `flutes`, its spindle at `rpm`.
pub(crate) fn small_op(flutes: Option<u32>, rpm: u32) -> OperationResult {
    let mut op = run_small().result.operations[0].clone();
    std::sync::Arc::make_mut(op.engagement.as_mut().unwrap()).flutes = flutes;
    op.rpm = rpm;
    op
}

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
        shape: None,
        body: None,
        name: "hinge".into(),
        path: fixture("hinge_jig.step").display().to_string(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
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
/// ([`Control::read_chips`]), its material on a grid three times as coarse as
/// the job's, on which a run costs a fraction: once, by whichever test asks first, and each
/// given its own copy, as the run is the same whoever asks.
pub(crate) fn run_small() -> Ran {
    static RAN: LazyLock<Ran> = LazyLock::new(|| {
        let job = small_job();
        let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
        let models: Models<'_> = [("hinge", &model)].into_iter().collect();
        let ran = run_reading_chips_less_finely(&job, &models);
        gouges_agree(&ran);
        ran
    });
    RAN.clone()
}

/// Setup 0 of `job` run with `models`, what each operation's tool meets read
/// as it is cut.
pub(crate) fn run_reading_chips(job: &Job, models: &Models<'_>) -> Ran {
    reading_chips(job, models, &Control::new(job.setups[0].operations.len()))
}

/// As [`run_reading_chips`], its material on a grid three times as coarse
/// ([`Control::simulate_less_finely`]).
pub(crate) fn run_reading_chips_less_finely(job: &Job, models: &Models<'_>) -> Ran {
    let control = Control::new(job.setups[0].operations.len());
    control.simulate_less_finely();
    reading_chips(job, models, &control)
}

/// `job`'s first setup run under `control`, its chips read.
fn reading_chips(job: &Job, models: &Models<'_>, control: &Control) -> Ran {
    control.read_chips();
    let threads = Threads::all().unwrap();
    run_setup_watched(
        job,
        0,
        job.first_machine(0),
        models,
        &[],
        LaidOut::Nothing,
        control,
        &threads,
        &mut |_| {},
    )
    .unwrap()
}

/// `job`'s first setup cut on machine `name` and no other: on the job's of that
/// name, or, where it has none, on the one that cuts it, called that, or on one
/// made to.
pub(crate) fn cut_on(job: &mut Job, name: &str) {
    let setup = job.setups[0].name.clone();
    if job.machine(name).is_none() {
        match job.machines.iter_mut().find(|m| m.cuts(&setup)) {
            Some(m) => m.name = name.to_string(),
            None => job.put_machine(name, Default::default()),
        }
    }
    let mut program = None;
    for m in job.machines.iter_mut().filter(|m| m.name != name) {
        program = m.program(&setup).cloned().or(program);
        m.programs.retain(|p| p.setup != setup);
    }
    let m = job.machine_mut(name).unwrap();
    if !m.cuts(&setup) {
        m.programs
            .push(program.unwrap_or_else(|| camcraft_job::Program::new(setup)));
    }
}

/// What posting `job`'s first setup from `ran` into `dir` would write: as its
/// program on the machine it ran for says, or, where there is none, as one made
/// for it. A run for no machine is posted as on a machine `test` that says
/// nothing but the default post, which a run reads as it reads none.
pub(crate) fn plan_one(
    job: &Job,
    ran: &Ran,
    dir: &Path,
) -> Result<crate::Posting, crate::SessionError> {
    let mut job = job.clone();
    let mut ran = ran.clone();
    let setup = job.setups[0].name.clone();
    let machine = ran.machine.get_or_insert_with(|| "test".into()).clone();
    if job.machine(&machine).is_none() {
        job.put_machine(&machine, Default::default());
    }
    if job.program(&machine, &setup).is_none() {
        let on = job.machine_mut(&machine).unwrap();
        on.programs.push(camcraft_job::Program::new(setup.clone()));
    }
    let programs: Vec<_> = job.program(&machine, &setup).into_iter().collect();
    let ran = &ran;
    crate::plan_posting(
        &job,
        &programs,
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
    ops: &[camcraft_engine::run::OperationResult],
) -> Vec<checks::chips::Worked> {
    let motion = checks::timing::motion_of(job, job.first_machine(0)).map(|(_, m)| m);
    let stock =
        checks::chips::Stock::of(job, &job.setups[0], &ran.result.places, &ran.result.stocks);
    checks::chips::Worked::all(ops, &ran.result.keyframes, motion, &stock)
}

/// Re-check a run of `job` after its first operation's path has been
/// tampered with.
pub(crate) fn recheck_job(
    job: &Job,
    ran: &Ran,
    tamper: impl FnOnce(&mut camcraft_toolpath::path::toolpath::Toolpath),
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
            &models.bodies(job, 0),
            camcraft_engine::arrange::Arrangement::none(),
        ),
        (&ops, &worked),
        (&ran.result.verify, &ran.result.leftover),
        (ran.result.verify_budget, ran.result.leftover_limit),
        &[],
        &camcraft_geom::timer::Timer::default(),
    )
}

/// Re-check a run of [`small_job`] after its first operation's path has been
/// tampered with.
pub(crate) fn recheck(
    ran: &Ran,
    tamper: impl FnOnce(&mut camcraft_toolpath::path::toolpath::Toolpath),
) -> Checks {
    recheck_job(&small_job(), ran, tamper)
}

/// Re-check a run of [`small_job`] with its first operation's report taken
/// to be `detail`.
pub(crate) fn recheck_as(ran: &Ran, detail: camcraft_engine::run::StrategyDetail) -> Checks {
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
            &models.bodies(&job, 0),
            camcraft_engine::arrange::Arrangement::none(),
        ),
        (&ops, &worked),
        (&ran.result.verify, &ran.result.leftover),
        (ran.result.verify_budget, ran.result.leftover_limit),
        &[],
        &camcraft_geom::timer::Timer::default(),
    )
}

/// `body` as a model the job makes, loaded from no file.
pub(crate) fn model_of(body: camcraft_geom::topology::Body) -> crate::Model {
    crate::Model {
        file: std::sync::Arc::new(body.clone()),
        own: None,
        measured: Default::default(),
        bounds: body.mesh().bounds().unwrap(),
        body,
        path: String::new(),
        content: None,
        units: "mm".into(),
        notes: Vec::new(),
        warnings: Vec::new(),
        bodies: Vec::new(),
    }
}
