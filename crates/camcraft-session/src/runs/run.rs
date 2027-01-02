//! Running a setup: the one engine path, and the one verification policy.

use camcraft_engine::run::{
    Left, Made, OperationResult, Plan, Progress, RunError, SetupResult, Stage, StrategyDetail,
    leftover_limit, run_prepared_from, standing_of,
};
use camcraft_engine::world::World;
use camcraft_job::{Job, JobError};
use camcraft_toolpath::control::{Control, Timings};
use camcraft_toolpath::cutter::assembly::Assembly;
use camcraft_toolpath::path::motion::Planned;
use camcraft_toolpath::threads::Threads;
use std::sync::Arc;

use camcraft_engine::setup::{Prepared, prepare_standing};
use camcraft_geom::shadow::Shadow;
use camcraft_geom::timer::StageTime;

use crate::checks::chips::{self, Worked};
use crate::checks::{self, Checks, Finding, Group, Level, scorecard, timing};
use crate::runs::stage::{self, SetupKeys};
use crate::{Models, SessionError, sheet_notes};

/// A setup, run: generated for a machine, or for none.
#[derive(Debug, Clone)]
pub struct Ran {
    /// The machine it was generated for, by name: none where it was for no
    /// machine. Its programs are for the programs on this machine only.
    pub machine: Option<String>,
    /// What the engine produced.
    pub result: SetupResult,
    /// The setup laid out as it ran: its part as the setup machined it, its
    /// models merged, turned and measured from its work zero; shared with
    /// the setup as made ready it was run from, and with what was worked out from it.
    pub prepared: Arc<Prepared>,
    /// What happened, in order, for a log.
    pub notes: Vec<String>,
    /// Everything worth a person's attention: the setup's and its models'.
    pub warnings: Vec<String>,
    /// What the checks found. The gate is "no failures here".
    pub checks: Checks,
    /// Each adaptive clearing operation's scorecard, where the run read what
    /// its tools met (decision 0069): nothing while it goes.
    pub cards: Vec<scorecard::Card>,
    /// Whether the run got to the end: every operation made, the material
    /// verified and the checks run. What a run tells while it goes is not,
    /// and never passes ([`Ran::passed`]).
    pub finished: bool,
    /// What each stage of it was worked out from ([`stage::keys`]), as it was
    /// given: the job, the machine, the models as loaded and where they
    /// stand, and the runs it started from.
    pub keys: SetupKeys,
    /// What each stage of the run took, the run's own and each operation's
    /// (decision 0126): read by the report and the log, never by what is
    /// posted.
    pub timings: Timings,
}

/// What a setup's run tells as it goes ([`run_setup_watched`]).
#[derive(Debug, Clone)]
pub enum Underway {
    /// It has started on a [`Stage`].
    Stage(Stage),
    /// What it has made so far: every operation made, in order, with the
    /// material after each, drawn against the part as the finished result
    /// will be; neither verified nor checked, so not [`Ran::finished`].
    SoFar(Box<Ran>),
}

/// The one engine path: setup `index` of `job`, with its models, on every
/// core ([`Threads::all`]), generated for the machine of the first
/// program that writes it ([`Job::first_machine`]); [`run_setup_watched`]
/// is told which. A setup that starts from what others left
/// ([`Job::starts`]) runs after each of them, each run once for the machine
/// [`start_machine`] gives; only its own run is given back.
pub fn run_setup(job: &Job, index: usize, models: &Models<'_>) -> Result<Ran, SessionError> {
    run_setup_planned(job, index, models, &[], &mut |_| {})
}

/// As [`run_setup`], on `threads` and only on them.
pub fn run_setup_on(
    job: &Job,
    index: usize,
    models: &Models<'_>,
    threads: &Threads,
) -> Result<Ran, SessionError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    run_after_starts(
        job,
        (index, job.first_machine(index)),
        models,
        &[],
        &Control::new(operations),
        threads,
        &mut |_| {},
    )
}

/// As [`run_setup_planned`], on a coarse grid ([`Control::simulate_coarsely`]):
/// for a test that asks what a run is made of, says or posts, or whether two
/// are the same, and never how well one cut.
#[cfg(test)]
pub(crate) fn run_setup_coarsely(
    job: &Job,
    index: usize,
    models: &Models<'_>,
    plans: &[Plan],
) -> Result<Ran, SessionError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    let control = Control::new(operations);
    control.simulate_coarsely();
    run_after_starts(
        job,
        (index, job.first_machine(index)),
        models,
        plans,
        &control,
        &Threads::all().map_err(RunError::from)?,
        &mut |_| {},
    )
}

/// Whether setup `index` of `job` can run for `machine`, by name, where it is
/// for one, and if not, why. One that starts from a setup with nothing to
/// generate cannot ([`Job::check_starts_generate`]).
///
/// Only the operations the run will work out or keep are checked, those for which
/// `runs` holds by their place: one it skips is left out, and may be unfinished.
/// [`run_setup_planned`] asks this before computing anything, and the app asks it
/// to say why a run is not offered, so the two cannot disagree. The app asks every
/// frame, so it says which operations run without building the plans themselves.
pub fn check_runnable(
    job: &Job,
    index: usize,
    machine: Option<&str>,
    runs: &dyn Fn(usize) -> bool,
) -> Result<(), JobError> {
    job.check_common()?;
    job.check_setup_where(index, runs)?;
    job.check_starts_generate(index)?;
    if let (Some(name), Some(setup)) = (machine, job.setups.get(index)) {
        job.check_machine(&format!("setup '{}'", setup.name), name)?;
    }
    Ok(())
}

/// As [`run_setup`], doing with each operation what `plans` says, by its place
/// (see [`run_prepared_planned`]), and telling `progress` each [`Stage`] as it
/// starts. Only the operations that will run are checked beforehand. On
/// every core.
pub fn run_setup_planned(
    job: &Job,
    index: usize,
    models: &Models<'_>,
    plans: &[Plan],
    progress: &mut dyn FnMut(Stage),
) -> Result<Ran, SessionError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    let control = Control::new(operations);
    let threads = Threads::all().map_err(RunError::from)?;
    run_after_starts(
        job,
        (index, job.first_machine(index)),
        models,
        plans,
        &control,
        &threads,
        &mut |u| {
            if let Underway::Stage(stage) = u {
                progress(stage);
            }
        },
    )
}

/// The machine the run of setup `earlier` is for that a setup generated for
/// `machine` starts from: `machine`, where a machine cuts `earlier`
/// on it ([`Job::machines_of`]), and otherwise the machine `earlier` is
/// shown as generated for ([`Job::first_machine`]).
pub fn start_machine<'a>(
    job: &'a Job,
    earlier: usize,
    machine: Option<&'a str>,
) -> Option<&'a str> {
    if job.machines_of(earlier).contains(&machine) {
        machine
    } else {
        job.first_machine(earlier)
    }
}

/// Setup `index` of `job` for `machine` as [`run_setup_from`] runs it, as
/// `plans` says, after every setup it starts from, each run once, afresh,
/// for the machine [`start_machine`] gives: what `control` and `underway`
/// are told is of the setup's own run, which alone is given back.
fn run_after_starts(
    job: &Job,
    (index, machine): (usize, Option<&str>),
    models: &Models<'_>,
    plans: &[Plan],
    control: &Control,
    threads: &Threads,
    underway: &mut dyn FnMut(Underway),
) -> Result<Ran, SessionError> {
    // Refused before the setups it starts from are run for nothing.
    job.check_starts_generate(index)?;
    let mut before: Vec<Ran> = Vec::new();
    // In the order they run: each starts from those before it.
    for earlier in job.starts(index)? {
        let operations = job.setups.get(earlier).map_or(0, |s| s.operations.len());
        let from: Vec<&Ran> = before.iter().collect();
        // On the same grid as the run that starts from it.
        let its = Control::new(operations);
        if control.simulates_coarsely() {
            its.simulate_coarsely();
        }
        let ran = run_setup_from(
            job,
            (earlier, start_machine(job, earlier, machine)),
            models,
            &[],
            (LaidOut::Nothing, &from),
            &its,
            threads,
            &mut |_| {},
        )?;
        before.push(ran);
    }
    let from: Vec<&Ran> = before.iter().collect();
    run_setup_from(
        job,
        (index, machine),
        models,
        plans,
        (LaidOut::Nothing, &from),
        control,
        threads,
        underway,
    )
}

/// What a run can take of its setup laid out already, rather than lay it out
/// again and work out afresh what is worked out from the part alone.
#[derive(Debug, Clone, Default)]
pub enum LaidOut {
    /// Nothing: it is laid out afresh.
    #[default]
    Nothing,
    /// The part's shadow from above, already cast in the setup's turned
    /// frame, as
    /// [`Prepared::turned_shadow`](camcraft_engine::setup::Prepared::turned_shadow)
    /// gives it for the same models turned the same way.
    Shadow(Arc<Shadow>),
    /// The setup laid out as the job has it now, with whatever has been
    /// worked out from its part already ([`Prepared`]).
    Prepared(Arc<Prepared>),
}

/// As [`run_setup_planned`], generated for `machine`, by name, or for none,
/// as `control` lets it and telling it how far each operation has got, and
/// telling `underway` each stage it starts and what it has made so far, each
/// time an operation is made. Stopped, it ends with
/// an error that [`SessionError::is_stopped`]; what it made before was told.
/// What of the setup is laid out already is `laid_out`. All its work, its
/// checks' included, is done on `threads`.
///
/// It is given nothing to start from: a setup that starts from what others
/// left is refused ([`RunError::StartNotMade`]), and run by
/// [`run_setup_from`].
#[allow(clippy::too_many_arguments)]
pub fn run_setup_watched(
    job: &Job,
    index: usize,
    machine: Option<&str>,
    models: &Models<'_>,
    plans: &[Plan],
    laid_out: LaidOut,
    control: &Control,
    threads: &Threads,
    underway: &mut dyn FnMut(Underway),
) -> Result<Ran, SessionError> {
    run_setup_from(
        job,
        (index, machine),
        models,
        plans,
        (laid_out, &[]),
        control,
        threads,
        underway,
    )
}

/// As [`run_setup_watched`], a setup that starts from what others left
/// ([`Job::starts`]) starting from what their runs among `from` left, each
/// found by its setup's name: each must be there. Its material is carried
/// from them as the engine carries it ([`run_prepared_from`]), kept with its
/// setup made ready, so a run from `laid_out` as an earlier one of the same setup was,
/// from the same runs, keeps what it keeps without cutting it again. Its
/// checks fail (CC116) where any of them did not pass ([`Ran::passed`]). A
/// setup that starts from fresh blocks runs as [`run_setup_watched`] runs
/// it, whatever `from` holds.
#[allow(clippy::too_many_arguments)]
pub fn run_setup_from(
    job: &Job,
    (index, machine): (usize, Option<&str>),
    models: &Models<'_>,
    plans: &[Plan],
    (laid_out, from): (LaidOut, &[&Ran]),
    control: &Control,
    threads: &Threads,
    underway: &mut dyn FnMut(Underway),
) -> Result<Ran, SessionError> {
    // Validation happens before anything is computed, so a bad job fails on its own
    // terms rather than part-way through an operation.
    check_runnable(job, index, machine, &|i| {
        !matches!(plans.get(i), Some(Plan::Skip))
    })?;
    let keys = keys_from(job, (index, machine), models, from)?;
    let notes = first_notes(job, (index, machine), models)?;
    let bodies = models.bodies(job, index);
    underway(Underway::Stage(Stage::Preparing));
    // Laid out on its stock as what it starts from left it (decision 0108):
    // a layout made before that was known, or of other material, is laid
    // out again, its part's shadow kept.
    let lefts: Vec<Left> = from.iter().filter_map(|r| r.result.left()).collect();
    let standing = standing_of(job, index, &lefts)?;
    let laid = |turned: Option<&Shadow>| -> Result<Arc<Prepared>, SessionError> {
        let prepared =
            threads.install(|| prepare_standing(job, index, &bodies, standing.as_deref()))?;
        if let Some(turned) = turned {
            prepared.adopt_shadow(turned);
        }
        Ok(Arc::new(prepared))
    };
    // Timed as the run's stage `prepare` (decision 0126).
    let preparing = control.timer().start("prepare");
    let prepared = match laid_out {
        LaidOut::Prepared(prepared) if prepared.stands_on(standing.as_deref()) => prepared,
        LaidOut::Prepared(other) => laid(other.turned_shadow().as_ref())?,
        LaidOut::Shadow(turned) => laid(Some(&turned))?,
        LaidOut::Nothing => laid(None)?,
    };
    preparing.end();
    let model_warnings = model_warnings(job, index, models);
    // What it has made so far, grown as each operation is made.
    let mut so_far: Option<SetupResult> = None;
    // The world keeps its answers where the plans keep the stages of the
    // work, under the key they give for what shapes the part; or in a keep
    // of its own, for this run alone.
    let world = match plans.iter().find_map(Plan::stages) {
        Some(stages) => World::new(
            Arc::clone(&stages.keep),
            stages.world,
            job,
            &prepared,
            &bodies,
        ),
        None => World::alone(job, &prepared, &bodies),
    };
    let result = run_prepared_from(
        &world,
        index,
        machine.and_then(|m| job.spec(m)),
        &lefts,
        plans,
        control,
        threads,
        &mut |p| match p {
            Progress::Stage(stage) => underway(Underway::Stage(stage)),
            Progress::Begun(begun) => so_far = Some(begun.clone()),
            Progress::Made {
                op,
                after,
                named,
                stood,
                ..
            } => {
                let Some(result) = so_far.as_mut() else {
                    return;
                };
                result.operations.push(op.clone());
                result.keyframes.push(std::sync::Arc::clone(after));
                result.named.push(named);
                result.stood.push(stood.clone());
                let mut warnings = result.warnings(camcraft_job::say::Lengths(job.unit));
                warnings.extend(model_warnings.iter().cloned());
                underway(Underway::SoFar(Box::new(Ran {
                    machine: machine.map(str::to_string),
                    result: result.clone(),
                    prepared: Arc::clone(&prepared),
                    notes: notes.clone(),
                    warnings,
                    checks: Checks::default(),
                    cards: Vec::new(),
                    finished: false,
                    keys: keys.clone(),
                    timings: control.timings(),
                })));
            }
        },
    )?;
    // Cut tool by tool, its operations are read off in the order cut
    // (decision 0122).
    let cut = result.as_cut(job);
    read_off(
        &cut,
        (index, machine),
        models,
        (result, prepared),
        (from, keys),
        (notes, model_warnings),
        (control, threads),
        underway,
    )
}

/// The keys of what setup `index` of `job` is made from for `machine`
/// ([`stage::keys`]), with its models: each setup it starts from as its
/// run among `from` was made.
fn keys_from(
    job: &Job,
    (index, machine): (usize, Option<&str>),
    models: &Models<'_>,
    from: &[&Ran],
) -> Result<SetupKeys, SessionError> {
    let starts: Vec<&SetupKeys> = job
        .starts(index)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| job.setups.get(e))
        .filter_map(|s| from.iter().find(|r| r.result.setup == s.name))
        .map(|r| &r.keys)
        .collect();
    Ok(stage::keys(job, index, machine, models, &starts).ok_or(JobError::NoSetups)?)
}

/// What a run of setup `index` of `job` for `machine` notes first: what it
/// is, and where each part of its sheets stands, so what was cut is on
/// record.
fn first_notes(
    job: &Job,
    (index, machine): (usize, Option<&str>),
    models: &Models<'_>,
) -> Result<Vec<String>, SessionError> {
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    let mut notes = vec![format!(
        "setup '{}': {} operation(s), tolerance {} mm{}",
        setup.name,
        setup.operations.len(),
        job.tolerance,
        machine.map_or_else(String::new, |m| format!(", for machine '{m}'"))
    )];
    if let Some(layout) = job.layout_of(setup) {
        for stock in &layout.stocks {
            if let Some(sheet) = models.arrangement().sheet(&layout.name, &stock.name) {
                notes.extend(sheet_notes(sheet));
            }
        }
    }
    Ok(notes)
}

/// What setup `index`'s models warn of, each named.
fn model_warnings(job: &Job, index: usize, models: &Models<'_>) -> Vec<String> {
    let mut warnings = Vec::new();
    for m in job.models_for(index) {
        if let Some(model) = models.get(m.name.as_str()) {
            warnings.extend(model.warnings.iter().map(|w| format!("{}: {w}", m.name)));
        }
    }
    warnings
}

/// What is read off a run of setup `index` of `job` for `machine`, whose
/// results the engine made, `result`, laid out as `prepared`, from the runs
/// `from` and what `keys` are the keys of: each operation planned on the
/// machine and its chips and power worked out, each adaptive operation's
/// scorecard, the summary added to `notes`, and the checks, `underway` told
/// it has started on them. What [`run_setup_from`] does once the engine has
/// made the run, and [`read_again`] alone. Each part of it is timed within
/// the stage `read off` on `control`'s timer, and the run given what every
/// stage `control` timed took (decision 0126).
#[allow(clippy::too_many_arguments)]
fn read_off(
    job: &Job,
    (index, machine): (usize, Option<&str>),
    models: &Models<'_>,
    (result, prepared): (SetupResult, Arc<Prepared>),
    (from, keys): (&[&Ran], SetupKeys),
    (mut notes, model_warnings): (Vec<String>, Vec<String>),
    (control, threads): (&Control, &Threads),
    underway: &mut dyn FnMut(Underway),
) -> Result<Ran, SessionError> {
    let reading = control.timer().start("read off");
    let timer = control.timer().within("read off");
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    let bodies = models.bodies(job, index);
    // Each operation planned on the machine and its chips worked out once,
    // for the report and the checks alike.
    let motion = timing::motion_of(job, machine);
    let stock = chips::Stock::of(job, setup, &result.places, &result.stocks);
    let worked = timer.time("chips and timing", || {
        threads.install(|| {
            Worked::all(
                &result.operations,
                &result.keyframes,
                motion.map(|(_, m)| m),
                &stock,
            )
        })
    });
    // Each adaptive operation's scorecard, where its tool's meeting was
    // read (decision 0069).
    let cards = timer.time("scorecard", || {
        threads.install(|| scorecard::cards(job, index, &result, &prepared.part, &worked, false))
    });
    notes.extend(summary(
        &result,
        &worked,
        &cards,
        (
            motion.map(|(name, _)| name),
            machine.and_then(|m| job.spec(m)),
        ),
    ));

    // What it started from, and from which machine's run of each.
    let started: Vec<&Ran> = result
        .started_from
        .iter()
        .filter_map(|name| from.iter().copied().find(|r| r.result.setup == *name))
        .collect();
    if !started.is_empty() {
        let pitch = result.keyframes.first().map_or(0.0, |k| k.pitch());
        let each: Vec<String> = started
            .iter()
            .map(|r| match &r.machine {
                Some(m) => format!("'{}' (its run for machine '{m}')", r.result.setup),
                None => format!("'{}'", r.result.setup),
            })
            .collect();
        notes.insert(
            1,
            format!(
                "starts from what {} left, carried onto a grid of {pitch:.4} mm",
                each.join(" then ")
            ),
        );
    }

    underway(Underway::Stage(Stage::Checking));
    let checking = timer.start("checks");
    let mut checks = threads.install(|| {
        checks::check(
            job,
            index,
            machine,
            (&prepared, &bodies, models.arrangement()),
            (&result.operations, &worked),
            (&result.verify, &result.leftover),
            (result.verify_budget, result.leftover_limit),
            &model_warnings,
            &timer.within("checks"),
        )
    });
    // CC258: stock standing where the part has an opening no tool fits.
    if let Some(found) = checks::opened(
        &result.opened,
        result.openings.as_deref(),
        camcraft_job::say::Lengths(job.unit),
    ) {
        checks.add_to_setup(found);
    }
    // CC259 and CC260: tabs that hold too little, outlines with none.
    for found in checks::tabs_hold(result.tabs.as_ref(), camcraft_job::say::Lengths(job.unit)) {
        checks.add_to_setup(found);
    }
    // CC121 and CC261: a model cut loose with nothing to hold it, and a
    // fixture over stock cut away.
    let paths: Vec<&camcraft_toolpath::path::toolpath::Toolpath> =
        result.operations.iter().map(|op| &*op.path).collect();
    for (op, found) in checks::workholding::findings(
        &result.workholding,
        setup.held_from_below,
        &paths,
        camcraft_job::say::Lengths(job.unit),
    ) {
        checks.add_to(op, found);
    }
    // CC122, CC263 and CC265: the dowel pins it bores the holes for or is
    // located on.
    for (op, found) in checks::pins::findings(
        job,
        index,
        &prepared,
        &result.operations,
        camcraft_job::say::Lengths(job.unit),
    ) {
        checks.add_to(op, found);
    }
    // CC116: what it starts from passed, or it is not to be run.
    if !started.is_empty() {
        let failed: Vec<&str> = started
            .iter()
            .filter(|r| !r.passed())
            .map(|r| r.result.setup.as_str())
            .collect();
        checks.add_to_setup(checks::started_from(&result.started_from, &failed));
    }
    // CC262: the operations cut tool by tool, and which moved.
    if let Some(found) = checks::by_tool::grouped(job, index, &result) {
        notes.push(checks::by_tool::note(&found));
        checks.add_to_setup(found);
    }
    // CC257: a later program zeroed on a top an earlier one cut away.
    if let Some(cut) = crate::posting::post::cut_zero(job, index, machine, &result) {
        checks.add_to_setup(cut);
    }
    checking.end();
    let mut warnings = result.warnings(camcraft_job::say::Lengths(job.unit));
    warnings.extend(model_warnings);
    reading.end();
    Ok(Ran {
        machine: machine.map(str::to_string),
        result,
        prepared,
        notes,
        warnings,
        checks,
        cards,
        finished: true,
        keys,
        timings: control.timings(),
    })
}

/// Whether `kept`, a run of setup `index` of `job`, can be read again alone
/// ([`read_again`]) where `now` are the keys of the setup as it is now for
/// the machine `kept` was for: nothing the engine makes of it has changed,
/// only what is read off it. It ran to the end; it is for the same machine;
/// the setup is laid out as it was, from the same material, on the same
/// grid, and has the same operations, each standing as the run made it and
/// having made paths; each tool is held on the machine as it was; and the
/// material is held to the same leftover as it was ([`leftover_limit`]),
/// which what the stock is made of decides. A material, the machine's
/// motion or spindle, or the post changed, and nothing else, is such a
/// change, where no operation's moves read the machine.
pub fn reads_alone(job: &Job, index: usize, now: &SetupKeys, kept: &Ran) -> bool {
    let cut = kept.result.as_cut(job);
    let job: &Job = &cut;
    let Some(setup) = job.setups.get(index) else {
        return false;
    };
    let ops = &kept.result.operations;
    let count = setup.operations.len();
    let machine = kept.machine.as_deref().and_then(|m| job.spec(m));
    let pitch = kept.result.keyframes.first().map(|k| k.pitch());
    kept.finished
        && kept.machine.as_deref() == now.machine()
        && kept.keys.machine() == now.machine()
        && ops.len() == count
        && kept.keys.operations() == count
        && now.against(&kept.keys).standing().iter().all(|&s| s)
        && setup.operations.iter().zip(ops).all(|(op, made)| {
            made.made.has_paths()
                && job.tool_for(op).is_some_and(|spec| {
                    made.assembly.as_ref() == Some(&Assembly::of(spec, machine))
                })
        })
        && pitch.is_some_and(|p| {
            leftover_limit(job, setup, p).to_bits() == kept.result.leftover_limit.to_bits()
        })
}

/// Setup `index` of `job` for `machine` made again from `kept`, its last
/// run for that machine, where only what is read off it has changed
/// ([`reads_alone`]): its operations, their paths and the material after
/// each, as `kept` made them, each kept ([`Made::Kept`]), and everything
/// read off them read again, as a run that keeps every operation reads it
/// ([`run_setup_from`]), without the engine putting the material back
/// operation by operation. `from` are the runs of the setups it starts
/// from, as for [`run_setup_from`]; its work is done on `threads`, and
/// `underway` is told when it starts on the checks. `None` where more than
/// what is read off it has changed, and a run must make it.
pub fn read_again(
    job: &Job,
    (index, machine): (usize, Option<&str>),
    models: &Models<'_>,
    (kept, from): (&Ran, &[&Ran]),
    threads: &Threads,
    underway: &mut dyn FnMut(Underway),
) -> Option<Result<Ran, SessionError>> {
    if let Err(e) = check_runnable(job, index, machine, &|_| true) {
        return Some(Err(e.into()));
    }
    // Cut tool by tool, the order was found from the passes, which a run
    // finds again (decision 0122).
    if !kept.result.order.is_empty() {
        return None;
    }
    let keys = match keys_from(job, (index, machine), models, from) {
        Ok(keys) => keys,
        Err(e) => return Some(Err(e)),
    };
    if !reads_alone(job, index, &keys, kept) {
        return None;
    }
    let notes = match first_notes(job, (index, machine), models) {
        Ok(notes) => notes,
        Err(e) => return Some(Err(e)),
    };
    let mut result = kept.result.clone();
    for op in &mut result.operations {
        op.made = Made::Kept;
    }
    result.threads = threads.count();
    // Nothing is worked out or cut: only what is read off is timed.
    let control = Control::new(result.operations.len());
    Some(read_off(
        job,
        (index, machine),
        models,
        (result, Arc::clone(&kept.prepared)),
        (from, keys),
        (notes, model_warnings(job, index, models)),
        (&control, threads),
        underway,
    ))
}

/// How many of an operation's largest stages its line in the log names
/// ([`Ran::timing_lines`]).
pub const LARGEST: usize = 4;

/// Stage `s` as a line in the log says it: its name and wall time, and
/// where its work was timed piece by piece, its thread time and how many
/// threads that kept busy on the average; or, metered only, its thread time
/// and how many calls.
fn said(s: &StageTime) -> String {
    let secs = |d: std::time::Duration| d.as_secs_f64();
    match (s.wall, s.busy) {
        (Some(wall), Some(busy)) if secs(wall) > 0.0 => format!(
            "{} {:.2} s ({:.2} s on threads, {:.1} at once)",
            s.stage,
            secs(wall),
            secs(busy),
            secs(busy) / secs(wall)
        ),
        (Some(wall), _) => format!("{} {:.2} s", s.stage, secs(wall)),
        (None, Some(busy)) => format!(
            "{} {:.2} s on threads in {} call(s)",
            s.stage,
            secs(busy),
            s.pieces
        ),
        (None, None) => s.stage.clone(),
    }
}

/// A line per operation, with a line for its chips after it where it was
/// cut, and one for the verdict, from what was `worked` out of each, one for
/// each operation in order, and an adaptive one's two lines of its
/// scorecard where it has one among `cards`; where the machine it is generated for says
/// how it moves, `machine`, each operation's time on it beside its time at
/// the feeds asked, its chips at the speeds it reaches, and a line for the
/// whole setup; in a metal, what each asks of the spindle, `def`, and its
/// tool.
fn summary(
    result: &SetupResult,
    worked: &[Worked],
    cards: &[scorecard::Card],
    (machine, def): (Option<&str>, Option<&camcraft_job::Machine>),
) -> Vec<String> {
    let mut out: Vec<String> = result
        .operations
        .iter()
        .zip(worked)
        .enumerate()
        .flat_map(|(i, (op, w))| {
            let line = operation_line(op, machine.zip(w.planned.as_ref()));
            let card = cards
                .iter()
                .find(|c| c.op == i)
                .map(|c| scorecard::lines(&op.name, c, machine));
            let [first, second] = card.map_or([None, None], |[a, b]| [Some(a), Some(b)]);
            [
                Some(line),
                adaptive_line(op),
                first,
                second,
                chips::line(op, w.chips.as_ref(), machine),
                checks::power::line(op, w, (machine, def)),
            ]
            .into_iter()
            .flatten()
        })
        .collect();
    if let Some(name) = machine {
        out.push(timing::setup_time(
            name,
            worked.iter().filter_map(|w| w.planned.as_ref()),
        ));
    }
    out.push(format!(
        "verified: {} column(s) compared, gouges {}, deepest {:.3} mm, budget {:.3} mm",
        result.verify.compared,
        result.verify.gouged,
        result.verify.deepest_gouge_mm,
        result.verify_budget
    ));
    out.push(format!("worked on {} thread(s)", result.threads));
    out
}

/// The run's line for `op`, with its time on a machine where it was planned
/// on one: the machine's name and the path as it makes it.
fn operation_line(op: &OperationResult, timed: Option<(&str, &Planned)>) -> String {
    match op.made {
        Made::Skipped => format!("{}: not generated", op.name),
        Made::Disabled => format!("{}: turned off", op.name),
        Made::Generated | Made::Replanned | Made::Relinked | Made::Kept => format!(
            "{}: {} passes, {} links stayed down, {} ramped, {} down a helix, \
                 removed {:.0} mm3, travel saved {:.0}%, rapid contacts {}{}{}{}{}{}{}{}{}{}",
            op.name,
            op.passes,
            op.links.stayed_down,
            op.links.ramps,
            op.links.helixes,
            op.sim.removed_mm3,
            op.travel_saved * 100.0,
            op.sim.rapid_contacts,
            match &op.detail {
                StrategyDetail::Adaptive(r) | StrategyDetail::Adaptive2d(r) if r.slots > 0 =>
                    format!(", {} slot(s) along an area's middle", r.slots),
                _ => String::new(),
            },
            leads_line(&op.links),
            op.smoothing.map_or(String::new(), |f| format!(
                ", smoothed {} moves to {} ({} arcs)",
                f.before, f.after, f.arcs
            )),
            op.corners.map_or(String::new(), |c| format!(
                ", slowed at {} corners and {} arcs, {:.0} mm",
                c.corners, c.arcs, c.slowed
            )),
            op.grain_ways.as_ref().map_or(String::new(), ways_line),
            op.grain_eased.as_ref().map_or(String::new(), eased_line),
            op.detail.walls().map_or(String::new(), walls_line),
            match op.made {
                Made::Kept => ", kept from before",
                Made::Replanned => ", its paths kept from before",
                Made::Relinked => ", its passes kept from before",
                _ => "",
            },
            timed.map_or(String::new(), |(name, planned)| timing::operation_time(
                name, planned
            ))
        ),
    }
}

/// What the run's line says of its closed passes round walls read against
/// the grain (*Use grain direction*): how many, started on long grain; their
/// weak corners, of the outside ones; and how many corners were cut first, and
/// how many had no room to be.
fn walls_line(c: camcraft_toolpath::path::walls::WallCount) -> String {
    let room = if c.no_room > 0 {
        format!(", {} with no room past its corner", c.no_room)
    } else {
        String::new()
    };
    format!(
        ", {} closed {} started where most along the grain, {} of {} outside corners weak, {} of them cut \
         first{room}",
        c.passes,
        if c.passes == 1 { "pass" } else { "passes" },
        c.weak,
        c.corners,
        c.first
    )
}

/// What the run's line says of turning a finish that cuts both ways by the
/// grain (*Use grain direction*): how far it cut conventional against the
/// grain as laid, how many rings and passes it turned and stretches it cut
/// backwards, the links that added, and how far is still so.
fn ways_line(w: &camcraft_toolpath::path::grain::ways::Ways) -> String {
    if w.conventional <= 0.0 {
        return ", nothing cut conventional against the grain to turn".to_string();
    }
    format!(
        ", turned {} ring(s) and {} pass(es) and cut {} stretch(es) backwards, {:.0} mm, \
         {} lifted link(s) added, so that {:.0} of {:.0} mm cut conventional against the grain \
         is still so",
        w.rings, w.passes, w.stretches, w.length, w.links, w.left, w.conventional
    )
}

/// What the run's line says of easing the feeds against the grain
/// (*Use grain direction*): how far of what it cuts against it is cut
/// slower, how slow, how much longer at the feeds asked, and how far the
/// floor held, or that there was none.
fn eased_line(e: &camcraft_toolpath::path::grain::Eased) -> String {
    let floor = if !e.floor {
        "; no floor, the tool's flutes or the spindle's speed not given, so the share alone"
            .to_string()
    } else if e.held > 0.0 {
        format!(
            "; {:.0} mm held faster than asked, the chip no thinner than an edge cuts",
            e.held
        )
    } else {
        String::new()
    };
    match e.slowest {
        Some((slowest, _)) if e.eased > 0.0 => format!(
            ", eased {:.0} of {:.0} mm cut against the grain, as slow as {slowest:.0} mm/min, \
             {:.1} s longer at the feeds asked{floor}",
            e.eased, e.against, e.longer
        ),
        _ => format!(
            ", none of {:.0} mm cut against the grain eased{floor}",
            e.against
        ),
    }
}

/// What the run's line says of the leads off the part (decision 0065): how
/// many went along the part's normal, and how many had no room and went
/// upright instead, where any did either.
fn leads_line(links: &camcraft_toolpath::path::linker::LinkReport) -> String {
    match (links.leads_off_the_part, links.leads_without_room) {
        (0, 0) => String::new(),
        (off, 0) => format!(", {off} lead(s) off the part"),
        (off, none) => format!(", {off} lead(s) off the part, {none} upright for want of room"),
    }
}

/// The run's line for an adaptive clearing operation `op` it made, 3D or
/// 2D: how often each of its guards, caps and fallbacks changed the path,
/// those that did, what it could reach and left, and the most a step of its
/// steering took on against the target and the limit (decision 0066).
fn adaptive_line(op: &OperationResult) -> Option<String> {
    let (StrategyDetail::Adaptive(r) | StrategyDetail::Adaptive2d(r)) = &op.detail else {
        return None;
    };
    if matches!(op.made, Made::Skipped | Made::Disabled) {
        return None;
    }
    let g = &r.guards;
    let hit: Vec<String> = g
        .counts()
        .filter(|(_, n)| *n > 0)
        .map(|(guard, n)| format!("{} {n}", guard.name()))
        .collect();
    let share = |a: f64, b: f64| if b > 0.0 { a / b } else { 0.0 };
    // The moves fed slower for taking more than the load along themselves.
    let slowed = match r.slowed.least {
        Some((least, at)) => format!(
            "; {} move(s), {:.0} mm, fed slower for a cut wider than the load, the slowest \
             at {:.0}% of the feed set, at X{:.3} Y{:.3} Z{:.3}",
            r.slowed.moves,
            r.slowed.length,
            least * 100.0,
            at.x,
            at.y,
            at.z
        ),
        None => String::new(),
    };
    Some(format!(
        "{}: adaptive's guards: {}; left {}, {} it could reach; the most a \
         step took on {:.2} of the target, {:.2} of the limit{slowed}",
        op.name,
        if hit.is_empty() {
            "none hit".to_string()
        } else {
            hit.join(", ")
        },
        camcraft_job::say::Lengths::MM.some_area(r.left_mm2, 1),
        camcraft_job::say::Lengths::MM.some_volume(r.left_mm3, 1),
        share(g.largest, g.target),
        share(g.largest, g.limit),
    ))
}

/// How a setup got past the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passed {
    /// It verified.
    Verified,
    /// It did not, and the caller insisted.
    Forced,
}

impl Ran {
    /// Whether it may be posted: it got to the end, it verified, and no check
    /// fails.
    pub fn passed(&self) -> bool {
        self.finished && self.result.is_clean() && self.checks.passed()
    }

    /// Where its time went, for the log (decision 0126): a line for the
    /// run's own stages, then one for each operation worked out or cut, in
    /// the order cut, with its time and its [`LARGEST`] largest stages, each
    /// a stage with none within it.
    pub fn timing_lines(&self) -> Vec<String> {
        let r = &self.result;
        let run: Vec<String> = self
            .timings
            .run
            .iter()
            .filter(|s| !s.stage.contains('/'))
            .map(said)
            .collect();
        // Not "setup 'name':", which begins the setup's own line.
        let mut lines = vec![format!(
            "timings: the run of setup '{}', {}",
            r.setup,
            run.join(", ")
        )];
        for (place, op) in r.operations.iter().enumerate() {
            let listed = r.order.get(place).copied().unwrap_or(place);
            let Some(stages) = self
                .timings
                .operations
                .get(listed)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            // Its own time: every stage at the top but the wait for it,
            // which its planning, timed apart, overlaps.
            let total: f64 = stages
                .iter()
                .filter(|s| !s.stage.contains('/') && s.stage != "wait")
                .filter_map(|s| s.wall)
                .map(|d| d.as_secs_f64())
                .sum();
            let inner = |s: &StageTime| {
                let within = format!("{}/", s.stage);
                !stages.iter().any(|o| o.stage.starts_with(&within))
            };
            // Waiting is no work of its own.
            let mut leaves: Vec<&StageTime> = stages
                .iter()
                .filter(|s| inner(s) && s.stage != "wait")
                .collect();
            leaves.sort_by_key(|s| std::cmp::Reverse(s.weight()));
            let largest: Vec<String> = leaves.into_iter().take(LARGEST).map(said).collect();
            lines.push(format!(
                "timings: '{}' {total:.2} s; largest: {}",
                op.name,
                largest.join(", ")
            ));
        }
        lines
    }

    /// What a person is to look at before running it, as the app counts it,
    /// marks it and lists it: the checks' failures, then their warnings and
    /// the operations' own, those each said after its operation as the
    /// checks title it. The operations' own are no check's, but they are
    /// warnings all the same.
    pub fn to_look_at(&self) -> ToLookAt<'_> {
        let of = |level: Level| -> Vec<(&Group, &Finding)> {
            self.checks
                .groups
                .iter()
                .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
                .filter(|(_, f)| f.level == level)
                .collect()
        };
        let own = self
            .result
            .operations
            .iter()
            .enumerate()
            .flat_map(|(i, op)| {
                let title = self
                    .checks
                    .groups
                    .iter()
                    .find(|g| g.op == Some(i))
                    .map_or_else(|| format!("{}. {}", i + 1, op.name), |g| g.title.clone());
                op.warnings.iter().map(move |w| Warned::Operation {
                    title: title.clone(),
                    said: w,
                })
            });
        ToLookAt {
            failures: of(Level::Fail),
            warnings: of(Level::Warn)
                .into_iter()
                .map(|(g, f)| Warned::Check(g, f))
                .chain(own)
                .collect(),
        }
    }
}

/// What a person is to look at in a setup's run ([`Ran::to_look_at`]): the
/// one count of its failures and its warnings that the app's dock, its tree
/// and its Checks window all take theirs from.
#[derive(Debug, Clone)]
pub struct ToLookAt<'a> {
    /// The checks' failures, with the group each is in.
    pub failures: Vec<(&'a Group, &'a Finding)>,
    /// The checks' warnings, then the operations' own.
    pub warnings: Vec<Warned<'a>>,
}

/// One warning of a setup's run.
#[derive(Debug, Clone)]
pub enum Warned<'a> {
    /// A check's, with the group it is in.
    Check(&'a Group, &'a Finding),
    /// An operation's own, given as it was made: `said` after `title`, the
    /// operation as the checks title it ("1. rough").
    Operation {
        /// The operation, as the checks title it.
        title: String,
        /// What it warned of.
        said: &'a str,
    },
}

impl Warned<'_> {
    /// It in a line: where it is, and what.
    pub fn line(&self) -> String {
        match self {
            Warned::Check(g, f) => format!("{}: {}", g.title, f.message),
            Warned::Operation { title, said } => format!("{title}: {said}"),
        }
    }
}

/// The one verification policy: no program from a setup that did not verify, or
/// that any check fails, unless the caller insists.
pub fn gate(ran: &Ran, force: bool) -> Result<Passed, SessionError> {
    if ran.passed() {
        Ok(Passed::Verified)
    } else if force {
        Ok(Passed::Forced)
    } else {
        Err(SessionError::Refused)
    }
}

mod order;
pub use order::{SetupRun, run_setups};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_sheets;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::float_cmp
)]
mod tests_standing;
