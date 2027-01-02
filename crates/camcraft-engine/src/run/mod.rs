//! Running a setup: its operations in order, against one block of material.
//!
//! Every operation reads the stock as it currently stands and writes back what it
//! removed, so the next one never re-cuts cleared air. That ordering is the whole of
//! rest machining.
//!
//! Each operation is simulated as it runs, not at the end. A gouge in operation one
//! is worth knowing about before operation two is planned against the material it
//! left behind.
//!
//! A 3D operation whose boundary is its selection is kept to what its picked
//! faces and edges enclose ([`Picking::machining_boundary`]) as well as to the
//! stock's footprint. Picks nothing of the operation reads are kept, and never
//! found.

mod by_tool;
mod error;
mod fine;
mod gouge;
mod hold;
mod meant;
mod named;
mod opened;
mod operation;
mod pitch;
/// The material at any point in a finished job, for showing and for playback.
pub mod replay;
mod result;
mod start;
mod stood;
mod tabs;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
mod tests_bowl;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
mod tests_carry;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
mod tests_exact;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
mod tests_gouge;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests_grain_ease;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_grain_finish;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_groups;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_machines;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_pins;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_slotted;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_spiral_3d;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_surfaces;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_table;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_views;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use camcraft_job::{
    Curves, HeightContext, Holes, Job, JobError, Machine, Operation, Resolved, Setup, StrategySpec,
    ToolSpec, WorkStage,
};
use camcraft_sim::stock::{PackedStock, PartSurface, Stock};
use camcraft_strategy::adaptive::rest::Earlier;
use camcraft_strategy::morph_curves::MorphError;
use camcraft_toolpath::control::{Control, Watch};
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::cutter::assembly::Assembly;
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::fixtures::Fixtures;
use camcraft_toolpath::keep::Key;
use camcraft_toolpath::load::plunges::PlungeWatch;
use camcraft_toolpath::load::{Grains, Reading, Recorder};
use camcraft_toolpath::path::simadapt::sim_moves;
use camcraft_toolpath::threads::Threads;
use glam::DVec2;
use rayon::prelude::*;

use crate::setup::features::{FeatureError, Picking};
use crate::setup::{Bodies, Level, Prepared};
use crate::world::World;

pub use camcraft_job::machine_shapes;
pub use camcraft_toolpath::path::toolpath::PLUNGE_RATIO;
pub use error::RunError;
pub(crate) use error::in_op;
pub use fine::{FINE_CELLS, read_finely};
pub use gouge::{Gouges, Incursion, gouges};
pub use hold::{FOOT_DROP, Foot, LEAST_LOOSE, Loose, LooseModel, Workholding};
pub use meant::{Declared, MeantPart, declared};
pub use operation::{Planned, grain_shapes, reaches_passes, reaches_paths, start_shapes};
pub use result::{
    Between, CORNER, Contact, Kept, Left, LeftBy, Made, OperationResult, Plan, Progress,
    SetupResult, Skipped, Stage, Stages, Stood, StrategyDetail, TabHeld, TabsHeld, TopStands,
};
pub(crate) use start::StartKey;
pub use start::{prepare_from, standing_of};
pub use tabs::SetupTabs;

pub use by_tool::moved_up;
use operation::{
    Named, Target, Work, chamfers_picked, curves_picked, cut_operation, drill_holes,
    engravings_picked, heights_of, lay_operation, not_made, plan_laid, planar_areas, recipe,
    round_walls, slots_picked,
};
pub use pitch::narrowest_tool;
use pitch::{coarse_pitch, less_fine_pitch, sim_pitch};

/// Material further above the part than this, in millimetres, counts as left over.
///
/// Leftover is not a failure: it is material the run did not take, whether no
/// operation was asked to or the cutter could not get there. It is named
/// here so that anything drawing the material classifies it by the same rule the
/// verifier counts it by.
pub const LEFTOVER_LIMIT: f64 = 1.0;

/// The least a metal's material left over is counted from, in millimetres
/// ([`leftover_limit`]): a part in metal is held to tenths, not millimetres.
pub const METAL_LEFTOVER_LEAST: f64 = 0.1;

/// Material further above the part than this, in millimetres, counts as
/// left over in `setup` of `job`, its material simulated `sim_pitch` apart:
/// in a metal, two cells or [`METAL_LEFTOVER_LEAST`], whichever is more, as
/// the simulation cannot tell less than two cells from the part's edge
/// ([decision 0083]); in anything else, or where the stock does not say,
/// [`LEFTOVER_LIMIT`].
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
pub fn leftover_limit(job: &Job, setup: &Setup, sim_pitch: f64) -> f64 {
    if job.metal_of(setup).is_some() {
        (2.0 * sim_pitch).max(METAL_LEFTOVER_LEAST)
    } else {
        LEFTOVER_LIMIT
    }
}

/// Check, lay out and run setup `index` of `job`, with its models by name, on
/// every core.
#[cfg(test)]
pub(crate) fn run_setup(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
) -> Result<SetupResult, RunError> {
    run_setup_on(job, index, bodies, &Threads::all()?)
}

/// As [`run_setup`], on `threads`.
#[cfg(test)]
pub(crate) fn run_setup_on(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
    threads: &Threads,
) -> Result<SetupResult, RunError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    run_setup_controlled(job, index, bodies, threads, &Control::new(operations))
}

/// As [`run_setup`], on a coarse grid ([`Control::simulate_coarsely`]): for
/// a test that asks what path was made, and never how well it cut.
#[cfg(test)]
pub(crate) fn run_setup_coarsely(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
) -> Result<SetupResult, RunError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    let control = Control::new(operations);
    control.simulate_coarsely();
    run_setup_controlled(job, index, bodies, &Threads::all()?, &control)
}

/// As [`run_setup`], on a grid three times as coarse
/// ([`Control::simulate_less_finely`]): for a test that holds one run to
/// another, or asks whether the tool met something and not how much.
#[cfg(test)]
pub(crate) fn run_setup_less_finely(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
) -> Result<SetupResult, RunError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    let control = Control::new(operations);
    control.simulate_less_finely();
    run_setup_controlled(job, index, bodies, &Threads::all()?, &control)
}

/// As [`run_setup`], what the tool meets along each operation's path read
/// as it is cut ([`Control::read_chips`]).
#[cfg(test)]
pub(crate) fn run_setup_reading_chips(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
    threads: &Threads,
) -> Result<SetupResult, RunError> {
    let operations = job.setups.get(index).map_or(0, |s| s.operations.len());
    let control = Control::new(operations);
    control.read_chips();
    run_setup_controlled(job, index, bodies, threads, &control)
}

/// As [`run_setup`], on `threads`, as `control` asks.
#[cfg(test)]
fn run_setup_controlled(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
    threads: &Threads,
    control: &Control,
) -> Result<SetupResult, RunError> {
    job.check_common()?;
    job.check_setup(index)?;
    let prepared = threads.install(|| crate::setup::prepare(job, index, bodies))?;
    // For the first machine that cuts it, as the app shows it.
    let machine = job.first_machine(index).and_then(|m| job.spec(m));
    let result = run_prepared_planned(
        &World::alone(job, &prepared, bodies),
        index,
        machine,
        &[],
        control,
        threads,
        &mut |_| {},
    )?;
    gouges_agree(
        &result,
        &gouges_with(job, index, &prepared, bodies, &result)?,
    );
    Ok(result)
}

/// Each operation of setup `index` of `job`, as `result` made it, checked
/// against the part as its setup means to leave it ([`gouges`]): `None` for
/// one with no paths.
#[cfg(test)]
pub(crate) fn gouges_with(
    job: &Job,
    index: usize,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    result: &SetupResult,
) -> Result<Vec<Option<Gouges>>, RunError> {
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    let meant = MeantPart::of(job, index, prepared, bodies, &result.operations)?;
    let world = World::alone(job, prepared, bodies);
    setup
        .operations
        .iter()
        .zip(&result.operations)
        .map(|(spec, made)| {
            made.made
                .has_paths()
                .then(|| gouges(&world, spec, made, &meant))
                .transpose()
        })
        .collect()
}

/// The part as `op` meets it, laid out as `prepared` from `bodies`
/// ([`World::part`]): for a test to ask of it what a run does.
#[cfg(test)]
pub(crate) fn part_of<'p>(
    job: &'p Job,
    op: &Operation,
    prepared: &'p Prepared,
    bodies: &'p Bodies<'p>,
) -> PartSurfaces<'p> {
    #[allow(clippy::unwrap_used)]
    World::alone(job, prepared, bodies)
        .part(&op.surfaces, &op.name)
        .unwrap()
}

/// As [`gouges_with`], setup `index` laid out afresh from `bodies`: for a
/// test to check a run against a job changed since.
#[cfg(test)]
pub(crate) fn gouges_of(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
    result: &SetupResult,
) -> Result<Vec<Option<Gouges>>, RunError> {
    let prepared = crate::setup::prepare(job, index, bodies)?;
    gouges_with(job, index, &prepared, bodies, result)
}

/// Whether the check of the part finds any of `checked` cut into it.
#[cfg(test)]
pub(crate) fn any_into(checked: &[Option<Gouges>]) -> bool {
    checked.iter().flatten().any(|g| g.into_part.found())
}

/// A column of the material the grid finds below the part is a cut into the
/// part, which the check of the part itself finds too: wherever a test runs
/// both, they agree that way round.
#[cfg(test)]
pub(crate) fn gouges_agree(result: &SetupResult, checked: &[Option<Gouges>]) {
    let found = checked.iter().flatten().any(|g| g.into_part.found());
    assert!(
        result.verify.gouged == 0 || found,
        "the material is below the part ({:?}) but no cut into it was found: {checked:?}",
        result.verify
    );
}

/// The moves of the first operation of setup 0 of `job`, run on one thread
/// and on eight: the same, each run on as many as it was given. For the tests
/// that hold a run the same on any number of threads.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) fn same_on_one_and_eight(job: &Job, bodies: &Bodies<'_>) -> SetupResult {
    let on = |count: usize| {
        let ran = run_setup_reading_chips(job, 0, bodies, &Threads::new(count).unwrap()).unwrap();
        assert_eq!(ran.threads, count, "worked on the wrong threads");
        ran
    };
    let one = on(1);
    assert!(
        one.operations.first().is_some_and(|op| !op.path.is_empty()),
        "nothing to compare"
    );
    let eight = on(8);
    assert_eq!(
        one.operations.first().map(|op| &op.path),
        eight.operations.first().map(|op| &op.path),
        "one thread and eight disagree"
    );
    // And on what the tool met along it, which the chips are worked out from.
    assert_eq!(
        one.operations.first().map(|op| &op.engagement),
        eight.operations.first().map(|op| &op.engagement),
        "one thread and eight disagree on what the tool met"
    );
    assert!(
        one.operations
            .first()
            .and_then(|op| op.engagement.as_deref())
            .is_some_and(|e| !e.is_empty()),
        "nothing met to compare"
    );
    one
}

/// How much of an operation working out its passes is, as it says how far it
/// has got: the rest is linking them and cutting them into the material.
const PLANNING: f64 = 0.85;

/// Run every operation of setup `index` against its block of material, already
/// laid out in its frame, on `machine`, where it is cut on one: its spindle
/// nose holds a tool that has no holder of its own, and how fast it moves
/// caps feeds worked out from the cut. A setup is generated for a machine,
/// not with one of its own: what is a machine's is said on that machine
/// ([`camcraft_job::JobMachine`]).
///
/// It tells `progress` what it starts on and each operation as it is made
/// ([`Progress`]), and `control` how far each has got.
/// The job must have been checked. `bodies` are the models it was laid out
/// from, where picked faces and edges are found.
///
/// Each operation is done as `plans` says, by its place: an operation with no
/// plan is worked out, and one turned off is left out whatever its plan. Kept
/// operations are cut into the material again, so what comes after them is
/// planned against what they leave.
///
/// All of it is worked on `threads`, and only on them. Every operation's
/// passes that are worked out from the part alone are worked out at once,
/// each started on them as a piece of work of its own; one that clears what
/// the ones before it left ([`Uses::rest`](camcraft_job::Uses::rest)) waits for
/// them. Each is linked over the material and cut into it in order, as soon as
/// its passes and the ones before it are done, so the result is the same
/// however the threads go, and however many there are. Called from one of
/// `threads` itself, it works each operation out in turn instead, since
/// waiting there for one worked out at once would hold a thread it needs.
///
/// Stopped from an operation on (`control`), the run ends there with
/// [`RunError::Stopped`]: every operation before it was made, and told.
///
/// A setup that starts from what another left ([`Setup::starts_from`]) is
/// refused with [`RunError::StartNotMade`]: it is never run from fresh
/// blocks. [`run_prepared_from`] runs one.
pub fn run_prepared_planned(
    world: &World<'_>,
    index: usize,
    machine: Option<&Machine>,
    plans: &[Plan],
    control: &Control,
    threads: &Threads,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<SetupResult, RunError> {
    run_prepared_from(
        world,
        index,
        machine,
        &[],
        plans,
        control,
        threads,
        progress,
    )
}

/// As [`run_prepared_planned`], a setup that starts from what others left
/// ([`Setup::starts_from`]) starting from what `from` says they left, each
/// found by its name ([`SetupResult::left`]): every setup it starts from
/// ([`Job::starts`]) must be among them, or it is
/// [`RunError::StartNotMade`]. A setup that starts from fresh blocks runs as
/// [`run_prepared_planned`] runs it, whatever `from` holds.
///
/// Its first keyframe is the material carried from them ([`start`]), built
/// once for the same material left and kept with `prepared`: a run from the
/// same `Prepared`, from the same material, starts from the very same stock, so
/// an operation it keeps ([`Plan::Keep`]) is put back.
#[allow(clippy::too_many_arguments)]
pub fn run_prepared_from(
    world: &World<'_>,
    index: usize,
    machine: Option<&Machine>,
    from: &[Left],
    plans: &[Plan],
    control: &Control,
    threads: &Threads,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<SetupResult, RunError> {
    let (job, prepared, bodies) = (world.job(), world.prepared(), world.bodies());
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    // Laid out on the stock as what it starts from left it, or it would be
    // measured on stock that is not there.
    if !prepared.stands_on(start::standing_of(job, index, from)?.as_deref()) {
        return Err(RunError::StandsOtherwise(setup.name.clone()));
    }
    // The grid covers the blocks as bought, which the simulator lays and
    // carries what was removed from.
    let all = prepared.block_bounds();
    let lo = all.min.truncate();
    let hi = all.max.truncate();
    // Heights are measured on the stock as it stands (decision 0108).
    let ctx = prepared.heights();

    let narrowest = narrowest_tool(job, setup);
    let pitch = if control.simulates_coarsely() {
        coarse_pitch
    } else if control.simulates_less_finely() {
        less_fine_pitch
    } else {
        sim_pitch
    };
    let own_pitch = pitch(job.tolerance, hi - lo, narrowest);
    let blocks: Vec<(DVec2, DVec2, f64)> = prepared.stocks.iter().map(start::laid).collect();
    // What the operations read of each block: where it is, and its top as
    // it stands.
    let standing = prepared.blocks_read();
    // A millimetre under every block as bought: where a column's top falls
    // to when nothing is left in it.
    let floor = all.min.z - 1.0;
    let timer = control.timer();
    let stock_built = timer.start("stock");
    let carried = threads
        .install(|| start::carried(job, index, prepared, from, (&blocks, floor, own_pitch)))?;
    let started_from: Vec<String> = match carried {
        Some(_) => job
            .starts(index)?
            .iter()
            .filter_map(|&i| job.setups.get(i))
            .map(|s| s.name.clone())
            .collect(),
        None => Vec::new(),
    };
    // The grid's first cell and its pitch: a carried start's own, on the
    // grid of the setup it names where one lines up.
    let (mut stock, origin, sim_pitch) = match &carried {
        Some(start) => {
            let stock = (**start).clone();
            let (origin, pitch) = (stock.top().origin(), stock.top().pitch());
            (stock, origin, pitch)
        }
        None => (
            threads.install(|| Stock::from_boxes(&blocks, floor, own_pitch))?,
            lo,
            own_pitch,
        ),
    };
    let lefts: Vec<&Left> = started_from
        .iter()
        .filter_map(|s| from.iter().find(|l| l.setup == *s))
        .collect();
    let named = named::start(prepared, &lefts, (&blocks, floor, own_pitch));
    // What an operation worked out at once with the ones before it is given:
    // the stock uncut, which none of them reads.
    let uncut = stock.clone();
    let fixtures = Fixtures::of(&prepared.fixtures);
    let tabs = tabs::SetupTabs::of(job, index, prepared, &stock)?;
    stock_built.end();
    let shared = Shared {
        world,
        job,
        prepared,
        bodies,
        bounds: (lo, hi),
        blocks: &standing,
        heights: &ctx,
        machine,
        // The grain lies in the stock's XY, turned as each place turns its
        // layout.
        grain: job
            .grain_of(setup)
            .map_or(Level::One(None), |g| prepared.level(g.direction())),
        // Read sample by sample, block by block where places lay it
        // differently; a metal has none.
        grains: crate::setup::grains(
            &prepared.places,
            &prepared.stocks,
            job.grain_of(setup)
                .filter(|_| job.metal_of(setup).is_none())
                .map(|g| g.direction()),
        ),
        threads,
        started_from: &started_from,
        carried: carried.as_ref(),
        fixtures: &fixtures,
        tabs: &tabs,
        #[cfg(test)]
        whole: world.is_seen_whole(),
    };
    let plan_of = |i: usize| plans.get(i).unwrap_or(&Plan::Generate);
    // Cut tool by tool where the setup asks (decision 0122): every
    // operation worked out from the part alone is worked out first, to
    // find where each cuts, and cut as worked out.
    if setup.group_by_tool {
        for (i, op) in setup.operations.iter().enumerate() {
            if op.enabled && plan_of(i).makes() && !op.strategy.uses().rest {
                progress(Progress::Stage(Stage::Operation(i)));
            }
        }
    }
    let grouped = setup.group_by_tool.then(|| {
        timer.time("group by tool", || {
            by_tool::group(&shared, setup, &plan_of, &uncut, control)
        })
    });
    let order: Vec<usize> = grouped
        .as_ref()
        .map(|g| g.order.clone())
        .filter(|o| o.iter().enumerate().any(|(p, &i)| p != i))
        .unwrap_or_default();
    let mut ready = grouped.map(|g| g.ready).unwrap_or_default();
    let in_order = (!order.is_empty()).then(|| setup.in_order(&order));
    let cut: &Setup = in_order.as_ref().unwrap_or(setup);
    // Each operation as cut by its place as listed, which what the run is
    // told and tells is by.
    let listed = |p: usize| order.get(p).copied().unwrap_or(p);
    let plan_cut = |p: usize| plan_of(listed(p));
    // Smoothing strays from the passes by up to its tolerance, on top of the
    // job's: the total tolerance is the two together.
    let smoothing = setup
        .operations
        .iter()
        .filter_map(|op| op.smoothing(job.tolerance))
        .fold(0.0, f64::max);
    let budget = job.tolerance + smoothing + sim_pitch;

    // The part as each operation worked out here meets it, where it puts
    // faces in groups, asked for before any is worked out: each grouping
    // once, on a thread of its own, so operations worked out at once that
    // group the faces alike share the one. A fault is said by the operation
    // that meets it, when it is worked out.
    let mut groupings: Vec<&Operation> = Vec::new();
    for (p, op) in cut.operations.iter().enumerate() {
        let made_here = op.enabled && plan_cut(p).makes();
        if made_here
            && !op.surfaces.is_whole()
            && !groupings.iter().any(|o| o.surfaces == op.surfaces)
        {
            groupings.push(op);
        }
    }
    if !groupings.is_empty() {
        timer.time("part", || {
            threads.install(|| {
                groupings.par_iter().for_each(|op| {
                    let _ = world.part(&op.surfaces, &op.name);
                });
            });
        });
    }

    // This thread waits for what is worked out at once: never one of the
    // run's own, which the work may need.
    let at_once = !threads.is_current();
    let ran = threads.scope(|scope| {
        // Every operation worked out from the part alone, at once.
        let mut early: Vec<Option<Receiver<Planning<'_>>>> =
            cut.operations.iter().map(|_| None).collect();
        for (p, op) in cut.operations.iter().enumerate() {
            let i = listed(p);
            // Worked out already, to group them by tool.
            if let Some(planning) = ready.get_mut(i).and_then(Option::take) {
                let (tx, rx) = channel();
                let _ = tx.send(planning);
                if let Some(slot) = early.get_mut(p) {
                    *slot = Some(rx);
                }
                continue;
            }
            let made_here = op.enabled && plan_cut(p).makes();
            if !at_once || !made_here || op.strategy.uses().rest {
                continue;
            }
            let (tx, rx) = channel();
            if let Some(slot) = early.get_mut(p) {
                *slot = Some(rx);
            }
            let (shared, uncut) = (&shared, &uncut);
            let watch = control.watch(i).part(0.0, PLANNING);
            let stages = staged(plan_cut(p), setup);
            scope.spawn(move |_| {
                // Gone only if the run ended first, when the answer is wanted
                // by no one.
                let _ = tx.send(shared.plan(op, stages, watch, uncut, &[]));
            });
            progress(Progress::Stage(Stage::Operation(i)));
        }
        let ran = shared.run(
            (cut, &order),
            (plan_cut, &mut early),
            ((&mut stock, named), origin, sim_pitch, budget),
            control,
            progress,
        );
        // Whatever ended it, nothing still being worked out is wanted.
        if ran.is_err() {
            control.stop();
        }
        ran
    });
    let (operations, (keyframes, named, stood, workholding), base) = match ran {
        Ok(ran) => ran,
        Err(e) if e.is_stopped() => return Err(RunError::Stopped),
        Err(e) => return Err(e),
    };

    // The simulator resolves the surface on a grid, so it cannot be held finer than
    // one cell plus the chordal tolerance the paths were built to; and that holds
    // across as well as down, or every vertical wall is a gouge beside it.
    progress(Progress::Stage(Stage::Verifying));
    let verify_span = timer.start("verify");
    let limit = leftover_limit(job, setup, sim_pitch);
    let job_cut = in_order.as_ref().map(|cut| {
        let mut job = job.clone();
        if let Some(s) = job.setups.get_mut(index) {
            s.clone_from(cut);
        }
        job
    });
    let verifying = timer.within("verify");
    let meant = verifying.time("meant", || {
        declared(
            job_cut.as_ref().unwrap_or(job),
            index,
            prepared,
            bodies,
            &operations,
        )
    })?;
    let (part, verify, leftover, openings, opened) = threads.install(|| {
        // The part's openings, as it is drawn, not as an operation that cuts
        // past it means to leave it.
        let openings = verifying.time("openings", || {
            opened::openings(job, index, &ctx, &base, budget)
        });
        let opened = verifying.time("opened", || {
            openings
                .as_deref()
                .map_or_else(Vec::new, |o| stock.left_in(o, limit))
        });
        let part = verifying.time("part", || cut_past(cut, &meant, base, &keyframes))?;
        let part = Arc::new(part.reaching(budget));
        let verify = verifying.time("columns", || stock.verify(&part, budget, limit));
        // Where, only where there is any.
        let leftover = if verify.leftover > 0 {
            verifying.time("leftover", || stock.leftover_places(&part, budget, limit))
        } else {
            Vec::new()
        };
        Ok::<_, RunError>((part, verify, leftover, openings, opened))
    })?;
    verify_span.end();

    Ok(SetupResult {
        setup: setup.name.clone(),
        places: prepared.places.clone(),
        operations,
        part,
        verify,
        leftover,
        openings,
        opened,
        verify_budget: budget,
        leftover_limit: limit,
        stocks: prepared.stocks.clone(),
        standing: prepared.standing.clone(),
        stood,
        stock_min: lo,
        stock_max: hi,
        heights: ctx,
        keyframes,
        named,
        threads: threads.count(),
        started_from,
        tabs: tabs.held(&stock),
        workholding,
        order,
    })
}

/// The pin holes `prepared` bores for the setup located on them
/// ([`Prepared::pins`], decision 0125), each from the stock's top to its
/// bottom, which the operation's stock to leave down, as it resolved in `r`,
/// raises: none where there is no room for them, which the checks say
/// (CC122), or the setup bores none.
fn pin_holes(prepared: &Prepared, r: &Resolved) -> Vec<camcraft_strategy::round::Round> {
    let Some(pins) = &prepared.pins else {
        return Vec::new();
    };
    let Some(centres) = pins.centres() else {
        return Vec::new();
    };
    centres
        .iter()
        .map(|&at| camcraft_strategy::round::Round {
            at,
            radius: 0.5 * pins.hole,
            top: pins.top,
            bottom: pins.bottom + r.passes.stock_to_leave.axial,
            boss: false,
        })
        .collect()
}

/// An operation's passes, worked out, with what they were worked out with.
type Planning<'j> = Result<(Tooled<'j>, Arc<Planned>, Made), RunError>;

/// What an operation is worked out and cut with, found once for it: its tool,
/// as the job describes it and as it cuts, the part as its tool meets it,
/// what its heights resolve against, and every value its run uses
/// ([`Operation::resolve`]).
struct Tooled<'j> {
    spec: &'j ToolSpec,
    tool: EffectiveTool,
    surfaces: PartSurfaces<'j>,
    heights: HeightContext,
    resolved: Resolved,
}

/// What a setup's operations share while it runs.
struct Shared<'a> {
    /// The setup as laid out, asked everything an operation reads of the
    /// part.
    world: &'a World<'a>,
    job: &'a Job,
    prepared: &'a Prepared,
    bodies: &'a Bodies<'a>,
    bounds: (DVec2, DVec2),
    blocks: &'a [(DVec2, DVec2, f64)],
    heights: &'a HeightContext,
    /// The machine it is generated for, where there is one: its spindle nose
    /// holds a tool that has no holder of its own, or on a tool changer
    /// stands above one.
    machine: Option<&'a Machine>,
    /// How its places lay its stock's grain in its level: a unit vector
    /// along it where the stock gives one and every place lays it alike,
    /// looking down on its layout's top or its bottom.
    grain: Level,
    /// How its places lay its stock's grain, block by block where they lay
    /// it differently; none in a metal.
    grains: Grains,
    /// What all of it is worked on.
    threads: &'a Threads,
    /// The setups whose material it starts from, by name.
    started_from: &'a [String],
    /// The material it starts from, where it starts from what those setups
    /// left.
    carried: Option<&'a Arc<Stock>>,
    /// Its fixtures, which every move between cuts keeps clear of: none
    /// where it has none.
    fixtures: &'a Fixtures,
    /// Its tabs, which every operation leaves standing: none where its
    /// layouts ask for none.
    tabs: &'a tabs::SetupTabs,
    /// Whether every stage of an operation's work is given all of its
    /// settings ([`World::seen_whole`]).
    #[cfg(test)]
    whole: bool,
}

/// The material a run cuts into and what it is called ([`named`]), the first
/// cell and the pitch of the grid it is simulated on, and the budget it is
/// verified to.
type Material<'s> = ((&'s mut Stock, Key), DVec2, f64, f64);

/// The material after each operation, the first the stock uncut, what each is
/// called and what stood of it at each.
type Keyframes = (Vec<Arc<PackedStock>>, Vec<Key>, Vec<Stood>, Workholding);

impl<'a> Shared<'a> {
    /// Operation `op`'s work, with `tooled`, telling `watch`.
    fn work<'s>(
        &'s self,
        op: &'s Operation,
        tooled: &'s Tooled<'a>,
        before: &'s [Earlier],
        watch: Watch,
    ) -> Work<'s> {
        Work {
            before,
            world: self.world,
            job: self.job,
            name: &op.name,
            strategy: op.strategy.name(),
            recipe: recipe(&op.strategy),
            tool_name: op.tool.as_deref().unwrap_or_default(),
            machine_shapes: machine_shapes(op),
            grain_shapes: grain_shapes(op),
            spec: tooled.spec,
            tool: &tooled.tool,
            surfaces: &tooled.surfaces,
            heights: &tooled.heights,
            resolved: &tooled.resolved,
            prepared: self.prepared,
            bounds: self.bounds,
            blocks: self.blocks,
            watch,
            generated_for: self.machine,
            stock_grain: self.grain,
            stock_grains: &self.grains,
            carried: self.carried,
            fixtures: self.fixtures,
            tabs: self.tabs,
            went_round: (0..self.fixtures.len())
                .map(|_| std::sync::atomic::AtomicBool::new(false))
                .collect(),
        }
    }

    /// Work out `op`'s passes, telling `watch`, over `stock`, the material as
    /// it stands, and after `before`, the operations before it as cut, which
    /// only a strategy that clears what is left reads.
    ///
    /// Each stage of the work, what it cuts, its strategy's own paths and
    /// its passes, is asked of the keep by its key where `stages` gives
    /// them, and made where the keep does not hold it; made and kept nowhere
    /// where it gives none. Each is made from the operation as that stage
    /// sees it ([`WorkStage`]), which is what its key is written from
    /// ([decision 0127]).
    ///
    /// [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md
    fn plan(
        &self,
        op: &'a Operation,
        stages: Option<&Stages>,
        watch: Watch,
        stock: &Stock,
        before: &[Earlier],
    ) -> Planning<'a> {
        self.on_threads(op)?;
        // Timed as the operation's stage `plan`, its strategy's own stages
        // within `plan/passes` (decision 0126).
        let _plan = watch.timer().start("plan");
        let timer = watch.timer().within("plan");
        let picking_span = timer.start("pick");
        // A pick on a model with no copy placed finds nothing: every pick on
        // one is said to be, rather than left to read as nothing picked.
        if let Some(model) = self.only_unplaced(op) {
            return Err(in_op(&op.name)(FeatureError::NotPlaced(model.to_string())));
        }
        // A morph is between two curves, and a pick on a model of several
        // copies is on each: said, rather than left to read as more than two.
        if matches!(op.strategy, StrategySpec::Morph { .. })
            && let Some((model, copies)) = op.selection.iter().find_map(|r| {
                let n = self.prepared.seats(self.bodies, &r.model)?.len();
                (n > 1).then(|| (r.model.clone(), n))
            })
        {
            return Err(in_op(&op.name)(MorphError::Copies { model, copies }));
        }
        // Its picks, found once, however many of its settings read them.
        let picking = self.picking(op);
        let tooled = self.tooled(op, &picking)?;
        let as_paths = self.seen(&tooled.resolved, WorkStage::Paths);
        let as_passes = self.seen(&tooled.resolved, WorkStage::Passes);
        let seeing = |resolved| Work {
            resolved,
            ..self.work(op, &tooled, before, watch.within("plan/passes"))
        };
        // Its tool and its machine as its strategy's own paths see them.
        let (shaping_tool, shaping_machine) = (
            tooled.spec.as_shaping(),
            self.machine.map(Machine::as_shaping),
        );
        // What it cuts and its strategy's own paths are asked for only where
        // its passes are made: passes handed back are linked as they are.
        let mut picking_span = Some(picking_span);
        let mut paths_made = false;
        let (planned, passes_made) =
            asked(stages.map(|s| (s, s.passes)), "passes", &watch, || {
                let (target, _) = asked(stages.map(|s| (s, s.target)), "target", &watch, || {
                    self.target(op, &picking, &tooled, &as_paths)
                })?;
                if let Some(span) = picking_span.take() {
                    span.end();
                }
                let (laid, made) = asked(stages.map(|s| (s, s.paths)), "paths", &watch, || {
                    let work = Work {
                        spec: &shaping_tool,
                        generated_for: shaping_machine.as_ref(),
                        ..seeing(&as_paths)
                    };
                    lay_operation(&work, &target, stock, &timer)
                })?;
                paths_made = made;
                plan_laid(&seeing(&as_passes), &laid, &timer)
            })?;
        drop(picking_span);
        // How it came to be, as the report says: worked out; its passes
        // worked out again from its paths handed back; or its passes
        // handed back, to be linked again.
        let made = match (passes_made, paths_made) {
            (true, true) => Made::Generated,
            (true, false) => Made::Replanned,
            (false, _) => Made::Relinked,
        };
        Ok((tooled, planned, made))
    }

    /// What stage `stage` of an operation's work is given of `resolved`, its
    /// settings: its view of them ([`Resolved::seen_by`]); in a test that
    /// asks, all of them ([`World::seen_whole`]).
    fn seen(&self, resolved: &Resolved, stage: WorkStage) -> Resolved {
        #[cfg(test)]
        if self.whole {
            return resolved.clone();
        }
        resolved.seen_by(stage)
    }

    /// What `op` cuts, with `tooled`, its settings as `r` has them: its
    /// picks, `picking`, as its strategy reads them.
    fn target(
        &self,
        op: &Operation,
        picking: &Picking<'_>,
        tooled: &Tooled<'a>,
        r: &Resolved,
    ) -> Result<Target, RunError> {
        let (tool, heights) = (&tooled.tool, &tooled.heights);
        // A drilling operation's picked edges are its holes, and a 2D one's
        // outline is what it cuts round or clears, not a limit. What it picks
        // and the area it is kept to are read of the operation itself; every
        // value of its settings, as it resolves.
        let (named, uses) = (Named::of(op), r.uses);
        Ok(if op.locates.is_some() {
            // The pin holes its setup's Locate by asks for, where they go
            // (decision 0125): none where there is no room for them.
            Target::Rounds(pin_holes(self.prepared, r))
        } else if uses.boundary {
            let limit = picking
                .machining_boundary(&op.boundary, tool.cutter_radius())
                .map_err(in_op(&op.name))?;
            // A project's picks are the curves it runs along, and a morph's
            // those its passes are laid between, within its boundary.
            if uses.curves == Some(Curves::Traced) {
                Target::Along(
                    limit,
                    curves_picked(self.job, named, self.prepared, self.bodies)?,
                )
            } else {
                Target::Limit(limit)
            }
        } else if uses.outline {
            let (areas, narrow) = planar_areas(
                self.job,
                (named, r, op.outline),
                (picking, self.bodies),
                heights,
                tool,
            )?;
            Target::Areas(areas, narrow)
        } else if uses.holes == Some(Holes::Rims) {
            Target::Holes(drill_holes(
                self.job,
                (named, r),
                self.prepared,
                self.bodies,
                heights,
            )?)
        } else if uses.holes == Some(Holes::Walls) {
            Target::Rounds(round_walls(
                self.job,
                (named, r),
                self.prepared,
                self.bodies,
                heights,
            )?)
        } else if uses.curves == Some(Curves::Slots) {
            Target::Slots(slots_picked(
                self.job,
                (named, r),
                self.prepared,
                self.bodies,
                heights,
            )?)
        } else if uses.curves == Some(Curves::Traced) {
            Target::Curves(curves_picked(self.job, named, self.prepared, self.bodies)?)
        } else if uses.curves == Some(Curves::Chamfered) {
            Target::Chamfers(chamfers_picked(
                self.job,
                named,
                self.prepared,
                self.bodies,
            )?)
        } else if uses.curves == Some(Curves::Engraved) {
            Target::Engravings(engravings_picked(
                self.job,
                named,
                self.prepared,
                self.bodies,
            )?)
        } else {
            // Facing works from the stock alone.
            Target::Limit(None)
        })
    }

    /// That `op`'s work, here, is on the run's threads, whatever started it.
    fn on_threads(&self, op: &Operation) -> Result<(), RunError> {
        if self.threads.is_current() {
            Ok(())
        } else {
            Err(RunError::OffThreads {
                op: op.name.clone(),
            })
        }
    }

    /// `op`'s passes, `planned`, linked over `stock` and cut into it, and the
    /// material after, packed, with what it is called, as the material before
    /// is called `before`: on the run's threads, telling `watch`. Asked of the
    /// keep `plan` gives, where it gives one.
    fn cut(
        &self,
        (op, plan): (&Operation, &Plan),
        tooled: &Tooled<'a>,
        planned: &Arc<Planned>,
        (stock, before): (&mut Stock, &Key),
        watch: &Watch,
    ) -> Result<(OperationResult, (Arc<PackedStock>, Key)), RunError> {
        self.threads.install(|| {
            let work = self.work(op, tooled, &[], Watch::default());
            watch.timer().time("cut", || {
                cut_operation(&work, planned, plan.stages(), (stock, before), watch)
            })
        })
    }

    /// The model every pick `op` reads is on, where it has picks it reads and
    /// all are on models with no copy placed: the first of them.
    fn only_unplaced<'o>(&self, op: &'o Operation) -> Option<&'o str> {
        if !(op.cuts_selection() || op.heights.measured_from_selection()) {
            return None;
        }
        let unplaced = |model: &str| {
            self.prepared
                .seats(self.bodies, model)
                .is_some_and(|seats| seats.is_empty())
        };
        let mut picks = op.selection.iter().map(|r| r.model.as_str());
        let first = picks.next()?;
        (unplaced(first) && picks.all(unplaced)).then_some(first)
    }

    /// What `op` picks on the part, found when first asked.
    fn picking(&self, op: &'a Operation) -> Picking<'a> {
        Picking::new(
            &op.selection,
            self.prepared,
            self.bodies,
            self.job.tolerance,
        )
    }

    /// What `op` is worked out and cut with: its tool, the part as it meets
    /// it ([`World::part`]), its heights, resolved against its picks, and
    /// every value its run uses, resolved for its tool on the machine.
    fn tooled(&self, op: &Operation, picking: &Picking<'_>) -> Result<Tooled<'a>, RunError> {
        let (spec, tool) = tool_of(self.job, op)?;
        let resolved = op.resolve(spec, self.job, self.machine);
        let heights = heights_of((&op.name, &resolved.heights), picking, self.heights)?;
        Ok(Tooled {
            spec,
            tool,
            surfaces: self.world.part(&op.surfaces, &op.name)?,
            heights,
            resolved,
        })
    }

    /// Cut each of `setup`'s operations into the material in order, each as
    /// `plan_of` says, those worked out already (`early`) waited for, telling
    /// `progress` each as it is made. Where its operations are in an
    /// order other than listed, `order` gives each one's place as listed,
    /// which `control` and `progress` are told by. Each operation's result, the material
    /// after each, and the part as the simulator sees it.
    fn run<'p>(
        &self,
        (setup, order): (&'a Setup, &[usize]),
        (plan_of, early): (
            impl Fn(usize) -> &'p Plan,
            &mut [Option<Receiver<Planning<'a>>>],
        ),
        ((stock, first_named), origin, sim_pitch, budget): Material<'_>,
        control: &Control,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<(Vec<OperationResult>, Keyframes, PartSurface), RunError> {
        let job = self.job;
        let (lo, hi) = self.bounds;
        // The part as the simulator sees it: worked out while the operations'
        // passes are, and what a result is drawn against from its first.
        let starting = control.timer().start("start");
        let (base, first, stood_first, mut holding) = self.threads.install(|| {
            let base = (*self.prepared.part_surface_on(origin, sim_pitch)?).clone();
            let stood = stood::stood_of(stock, self.prepared, job.tolerance);
            // What holds its models, and what its fixtures stand on, as it
            // starts (decision 0123).
            let holding = hold::Holding::new(self.prepared, &base, stock, job.tolerance)?;
            Ok::<_, RunError>((base, Arc::new(PackedStock::pack(stock)), stood, holding))
        })?;
        starting.end();
        let mut keyframes = vec![first];
        // What the material is called as it stands, and was at each keyframe.
        let mut now_named = first_named;
        let mut named = vec![first_named];
        let mut stood = vec![stood_first];
        let begun = SetupResult {
            setup: setup.name.clone(),
            places: self.prepared.places.clone(),
            operations: Vec::new(),
            part: Arc::new(base.clone().reaching(budget)),
            verify: Default::default(),
            leftover: Vec::new(),
            openings: None,
            opened: Vec::new(),
            verify_budget: budget,
            leftover_limit: leftover_limit(job, setup, sim_pitch),
            stocks: self.prepared.stocks.clone(),
            standing: self.prepared.standing.clone(),
            stood: stood.clone(),
            stock_min: lo,
            stock_max: hi,
            heights: *self.heights,
            keyframes: keyframes.clone(),
            named: named.clone(),
            threads: self.threads.count(),
            started_from: self.started_from.to_vec(),
            tabs: None,
            workholding: Workholding::default(),
            order: order.to_vec(),
        };
        progress(Progress::Begun(&begun));

        let mut operations: Vec<OperationResult> = Vec::with_capacity(setup.operations.len());
        // Whether an operation the job has on was left out of the run so far.
        let mut left_out = false;
        for (p, op) in setup.operations.iter().enumerate() {
            // Told by its place as listed.
            let i = order.get(p).copied().unwrap_or(p);
            let watch = control.watch(i);
            if watch.stopped() {
                return Err(RunError::Stopped);
            }
            let plan = if op.enabled { plan_of(p) } else { &Plan::Skip };
            match plan {
                Plan::Skip => {
                    left_out |= op.enabled;
                    let made = if op.enabled {
                        Made::Skipped
                    } else {
                        Made::Disabled
                    };
                    // What it would have cut with, resolved as a run of it
                    // would: what a figure of it reads.
                    let spec = job.tool_for(op);
                    let resolved = spec.map(|t| op.resolve(t, job, self.machine));
                    operations.push(not_made(op, (resolved.as_ref(), spec), made));
                    // Nothing cut: the material is as it was, and so is its
                    // keyframe and what it is called.
                    let same = match keyframes.last() {
                        Some(last) => Arc::clone(last),
                        None => self.threads.install(|| Arc::new(PackedStock::pack(stock))),
                    };
                    keyframes.push(same);
                }
                Plan::Keep(kept) => {
                    progress(Progress::Stage(Stage::Cutting(i)));
                    let _keeping = watch.timer().start("keep");
                    let (made, (after, called)) = self.threads.install(|| {
                        keep(
                            job,
                            (op, self.machine),
                            kept,
                            watch.reads_chips(),
                            (stock, &now_named),
                        )
                    })?;
                    keyframes.push(after);
                    now_named = called;
                    operations.push(made);
                }
                Plan::Relink(planned, _) => {
                    progress(Progress::Stage(Stage::Cutting(i)));
                    let tooled = self
                        .threads
                        .install(|| self.tooled(op, &self.picking(op)))?;
                    let (mut made, (after, called)) =
                        self.cut((op, plan), &tooled, planned, (stock, &now_named), &watch)?;
                    made.made = Made::Relinked;
                    operations.push(made);
                    keyframes.push(after);
                    now_named = called;
                }
                Plan::Generate | Plan::Make(_) => {
                    let planned = match early.get_mut(p).and_then(Option::take) {
                        // Worked out at once with the ones before it: how
                        // long the run waited for it here.
                        Some(rx) => watch.timer().time("wait", || {
                            rx.recv().unwrap_or_else(|_| {
                                Err(RunError::Lost {
                                    op: op.name.clone(),
                                })
                            })
                        }),
                        None => {
                            progress(Progress::Stage(Stage::Operation(i)));
                            let stock: &Stock = stock;
                            let made = &operations;
                            self.threads.install(|| {
                                let before = if op.strategy.uses().rest {
                                    earlier(job, setup, made)?
                                } else {
                                    Vec::new()
                                };
                                // Cleared from material an operation before it
                                // was left out of: kept under no key.
                                let stages = staged(plan, setup)
                                    .filter(|_| !(left_out && op.strategy.uses().rest));
                                self.plan(op, stages, watch.part(0.0, PLANNING), stock, &before)
                            })
                        }
                    };
                    let (tooled, planned, how) = planned?;
                    progress(Progress::Stage(Stage::Cutting(i)));
                    let (mut made, (after, called)) = self.cut(
                        (op, plan),
                        &tooled,
                        &planned,
                        (stock, &now_named),
                        &watch.part(PLANNING, 1.0),
                    )?;
                    made.made = how;
                    operations.push(made);
                    keyframes.push(after);
                    now_named = called;
                }
            }
            // What stands after it: as before it where it cut nothing.
            let now = match plan {
                Plan::Skip => stood.last().cloned(),
                _ => None,
            };
            let now = match now {
                Some(same) => same,
                None => self.threads.install(|| {
                    let timer = watch.timer();
                    // And what it cut loose, and what the fixtures stand on,
                    // by its place in the order cut, as the result's
                    // operations are (decision 0122).
                    timer.time("holding", || holding.after(p, stock));
                    timer.time("stood", || {
                        stood::stood_of(stock, self.prepared, job.tolerance)
                    })
                }),
            };
            stood.push(now);
            named.push(now_named);
            watch.report(1.0);
            if let (Some(op), Some(after), Some(now)) =
                (operations.last(), keyframes.last(), stood.last())
            {
                progress(Progress::Made {
                    index: i,
                    op,
                    after,
                    named: now_named,
                    stood: now,
                });
            }
            // Made, it is drawn as made: what it showed while worked out goes.
            control.forget_shown(i);
        }
        Ok((operations, (keyframes, named, stood, holding.done()), base))
    }
}

/// The keys `plan` gives for the stages of an operation's work, in `setup`:
/// none where the setup is cut tool by tool (decision 0122), since an
/// operation that clears what is left then clears what operations listed
/// after it left too, which its keys do not hold.
fn staged<'p>(plan: &'p Plan, setup: &Setup) -> Option<&'p Stages> {
    plan.stages().filter(|_| !setup.group_by_tool)
}

/// A stage of an operation's work, named `what`: asked of the keep of
/// `stages` by the key beside them, and made by `make` where the keep does
/// not hold it; made and kept nowhere where there are none. A make
/// the run was stopped in leaves nothing kept, whatever it came to. With
/// whether it was made here, rather than handed back.
fn asked<T: camcraft_toolpath::keep::Kept>(
    stages: Option<(&Stages, Key)>,
    what: &'static str,
    watch: &Watch,
    make: impl FnOnce() -> Result<T, RunError>,
) -> Result<(Arc<T>, bool), RunError> {
    match stages {
        Some((stages, key)) => {
            let mut made = false;
            let it = stages.keep.get_or_make(what, key, || {
                made = true;
                let it = make()?;
                if watch.stopped() {
                    return Err(RunError::Stopped);
                }
                Ok(it)
            })?;
            Ok((it, made))
        }
        None => make().map(|it| (Arc::new(it), true)),
    }
}

/// Operation `op` as `kept` from an earlier run, and the material after it,
/// cut on `machine`, with what that material is called. The material it left
/// is put back where the material before it, `stock`, is what it cut, being
/// called the same (`before`), and the tool is held as it was; else it is cut
/// again, into `stock`, what the tool meets read again where the run reads it
/// (`chips`). Kept from a run for another
/// machine that holds the tool otherwise, its moves are as they were, since
/// it is kept only where the machine cannot change them
/// ([`machine_shapes`]), and what the rest of the tool meets is read anew as
/// this one holds it ([`held_anew`](operation::held_anew)).
fn keep(
    job: &Job,
    (op, machine): (&Operation, Option<&Machine>),
    kept: &Kept,
    chips: bool,
    (stock, before): (&mut Stock, &Key),
) -> Result<(OperationResult, (Arc<PackedStock>, Key)), RunError> {
    let mut made = kept.result.clone();
    made.made = Made::Kept;
    let (spec, tool) = tool_of(job, op)?;
    let held_alike = made.assembly.as_ref() == Some(&Assembly::of(spec, machine));
    // What the tool met is read where this run reads it, whatever the run
    // it was kept from did: kept without it, it is cut again to read it.
    let read_alike = !chips || made.engagement.is_some();
    let put_back = kept.between.as_ref().filter(|b| {
        b.before == *before && held_alike && read_alike && b.after.restore(stock).is_some()
    });
    if let Some(b) = put_back {
        return Ok((made, (Arc::clone(&b.after), b.after_named)));
    }
    let after_named = named::cut(before, &made.path, &tool);
    if held_alike {
        // Cut again into other material, it meets other material: what
        // it meets is read again as it cuts.
        let mut recorder = Recorder::if_read(chips, tool.base(), spec.flutes, stock);
        let mut plunges = PlungeWatch::if_watched(spec, &tool);
        let sim = sim_moves(&made.path);
        let mut reading =
            Reading::new(recorder.as_mut(), made.path.moves(), 0).with_plunges(plunges.as_mut());
        made.sim = stock.apply_watched(&sim, &tool, &mut reading);
        made.engagement = recorder.map(|r| Arc::new(r.finish()));
        made.plunges = plunges.map(|w| Arc::new(w.finish()));
    } else {
        // Held otherwise, it is kept from a run for another machine, or
        // for this one with another nose: kept only where the machine
        // cannot change its moves, as whoever asked for it kept must
        // have seen to. Kept on the machine it was made for, as most
        // are, it never comes here, whatever the machine shapes.
        debug_assert!(
            !machine_shapes(op),
            "'{}' is kept from a run for a machine that holds its tool otherwise, and the machine shapes its moves",
            op.name
        );
        // As this run resolves it, which is as the run it was kept from
        // did: the machine reaches what it resolves to only where it
        // shapes its moves.
        let r = op.resolve(spec, job, machine);
        operation::held_anew((job, &r), (spec, &tool), machine, &mut made, (stock, chips));
    }
    let after = Arc::new(PackedStock::pack(stock));
    Ok((made, (after, after_named)))
}

/// The part as the setup's operations mean to leave it, on the grid: cut
/// past where one with negative stock to leave cut, and lowered to what each
/// declares it cuts ([`declared`]: a 2D chamfer's bevels, a thread's walls
/// moved out) where it cut, each then no gouge there and nowhere else.
/// Where each cut is the material it took down, between the stock before it
/// and after (`keyframes`).
fn cut_past(
    setup: &Setup,
    meant: &[Vec<Declared>],
    mut part: PartSurface,
    keyframes: &[Arc<PackedStock>],
) -> Result<PartSurface, RunError> {
    for (i, op) in setup.operations.iter().enumerate() {
        if !op.enabled {
            continue;
        }
        let leave = op.stock_to_leave();
        let (radial, axial) = (-leave.radial.min(0.0), -leave.axial.min(0.0));
        let meant = meant.get(i).filter(|cuts| !cuts.is_empty());
        if radial == 0.0 && axial == 0.0 && meant.is_none() {
            continue;
        }
        let (Some(before), Some(after)) = (keyframes.get(i), keyframes.get(i + 1)) else {
            continue;
        };
        let (before, after) = (before.unpack()?, after.unpack()?);
        let (before, after) = (before.top(), after.top());
        let cut = |ix: u32, iy: u32| matches!((before.get(ix, iy), after.get(ix, iy)), (Some(b), Some(a)) if a < b - 1e-6);
        if radial != 0.0 || axial != 0.0 {
            part = part.cut_past(radial, axial, cut);
        }
        if let Some(cuts) = meant {
            let lowest =
                |p: glam::DVec2| cuts.iter().filter_map(|c| c.height_at(p)).reduce(f64::min);
            part = part.lowered(lowest, cut);
        }
    }
    Ok(part)
}

/// The tool an operation cuts with: the job's cutter, grown by the stock to
/// leave it cuts with to find where the tip goes, and swept as it is.
///
/// The one place this is built, so a replay of the material sweeps exactly the
/// tool the run did.
pub fn cutting_tool(job: &Job, op: &Operation) -> Result<EffectiveTool, RunError> {
    tool_of(job, op).map(|(_, tool)| tool)
}

/// The operations of `setup` made so far (`made`), as cut, each with the real
/// tool it was cut with: what a rest operation clears after.
fn earlier(job: &Job, setup: &Setup, made: &[OperationResult]) -> Result<Vec<Earlier>, RunError> {
    setup
        .operations
        .iter()
        .zip(made)
        .filter(|(_, r)| !r.path.is_empty())
        .map(|(op, r)| {
            let (_, tool) = tool_of(job, op)?;
            Ok(Earlier {
                path: Arc::clone(&r.path),
                cutter: *tool.base(),
            })
        })
        .collect()
}

/// The tool `op` names, both as the job describes it and as it cuts
/// ([`cutting_tool`]), looked up and built once.
fn tool_of<'j>(job: &'j Job, op: &Operation) -> Result<(&'j ToolSpec, EffectiveTool), RunError> {
    let spec = job.tool_for(op).ok_or_else(|| unknown_tool(op))?;
    let base = spec.build()?;
    let leave = op.stock_to_leave();
    let leave = Allowance::new(leave.radial, leave.axial)?;
    Ok((spec, EffectiveTool::of(&base, leave)?))
}

fn unknown_tool(op: &Operation) -> JobError {
    match &op.tool {
        Some(tool) => JobError::UnknownTool {
            op: op.name.clone(),
            tool: tool.clone(),
        },
        None => JobError::NoTool {
            op: op.name.clone(),
        },
    }
}
