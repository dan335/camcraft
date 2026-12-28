//! What the store keeps, links again and makes afresh after an edit: on the
//! small fixture, quickly; and on every held job, each run with the store
//! held to the run made afresh.

use std::path::Path;
use std::sync::Arc;

use camcraft_engine::run::{Made, Plan, reaches_passes, reaches_paths};
use camcraft_job::{
    HolderMode, HolderSegment, Job, Leads, Machine, Material, MaterialKind, Operation, Retraction,
    machine_shapes,
};
use camcraft_post::profile::Profile;
use camcraft_toolpath::keep::Keep;
use camcraft_toolpath::threads::Threads;

use super::*;
use crate::runs::stage;
use crate::test_support::{repo, small_job};
use crate::{
    Models, Ran, SetupRun, load_job_model, load_models, models_of, read_again, read_job,
    reads_alone, run_setup_watched, run_setups,
};
use camcraft_toolpath::control::Control;

/// What each plan is, by name.
fn kinds(plans: &[Plan]) -> Vec<&'static str> {
    plans
        .iter()
        .map(|p| match p {
            Plan::Generate => "generate",
            Plan::Make(_) => "make",
            Plan::Relink(..) => "relink",
            Plan::Keep(_) => "keep",
            Plan::Skip => "skip",
        })
        .collect()
}

/// [`small_job`] with its finish twice, the second named "again".
fn two_finishes() -> Job {
    let mut job = small_job();
    let mut again = job.setups[0].operations[0].clone();
    again.name = "again".into();
    job.setups[0].operations.push(again);
    job.validate().unwrap();
    job
}

/// A run of setup 0 of `job` for machine `machine`, with `models`, as `plans`
/// say, on a coarse grid: these tests hold one run to another, and never ask
/// how well either cut.
fn run(job: &Job, machine: Option<&str>, models: &Models<'_>, plans: &[Plan]) -> Ran {
    let control = Control::new(job.setups[0].operations.len());
    control.simulate_coarsely();
    run_setup_watched(
        job,
        0,
        machine,
        models,
        plans,
        crate::LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap()
}

/// A run kept whole is kept whole, with the material each operation left;
/// one changed is worked out again and the one after it linked again; cut
/// back to nothing, as the app cuts back a run an edit leaves nothing of,
/// the keep still holds the operations as linked, which are kept once the
/// edit is undone, and their passes, linked again where the keep has let
/// the linked go; and one
/// operation run alone keeps the other where it stands, cut again into what
/// is before it.
#[test]
fn a_run_is_kept_linked_again_or_made_as_it_stands() {
    let mut job = two_finishes();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let ran = run(&job, None, &models, &[]);
    let mut store = SetupStore::new(Arc::default());
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    let plans = |store: &SetupStore, job: &Job, only| {
        let now = |m: Option<&str>| stage::keys(job, 0, m, &models, &[]).map(Arc::new);
        store.plans(2, None, only, &now)
    };

    let kept = plans(&store, &job, None);
    assert_eq!(kinds(&kept), ["keep", "keep"]);
    assert!(
        kept.iter()
            .all(|p| matches!(p, Plan::Keep(k) if k.between.is_some()))
    );
    assert_eq!(kinds(&plans(&store, &job, Some(1))), ["keep", "relink"]);
    let Plan::Keep(k) = &plans(&store, &job, Some(1))[0] else {
        panic!("kept")
    };
    assert!(
        k.between.is_some(),
        "put back where the stock before it is the one it cut"
    );

    job.setups[0].operations[0].passes.feed += 100.0;
    assert_eq!(kinds(&plans(&store, &job, None)), ["make", "relink"]);
    assert_eq!(kinds(&plans(&store, &job, Some(1))), ["skip", "relink"]);

    store.cut_back(None, 0);
    job.setups[0].operations[0].passes.feed -= 100.0;
    assert_eq!(kinds(&plans(&store, &job, None)), ["keep", "keep"]);
    // Let go of the operations as linked, the passes still serve.
    let keep = Keep::default();
    let held = store.kept_in();
    let now = stage::keys(&job, 0, None, &models, &[]).unwrap();
    for i in 0..2 {
        let passes = now.stages(i).unwrap().passes;
        let planned: Arc<camcraft_engine::run::Planned> = held.get(&passes).unwrap();
        keep.put("passes", passes, &planned);
    }
    let only_passes = SetupStore::new(Arc::new(keep));
    assert_eq!(
        kinds(&plans(&only_passes, &job, None)),
        ["relink", "relink"]
    );
    job.tolerance *= 0.5;
    assert_eq!(kinds(&plans(&store, &job, None)), ["make", "make"]);
}

/// A run for one machine is kept by a run for another where the machine
/// changes nothing of it, and not where it does; what is kept for the
/// machine asked is asked first.
#[test]
fn a_run_for_another_machine_is_kept_where_the_machine_changes_nothing() {
    let mut job = two_finishes();
    for name in ["a", "b"] {
        job.machines.insert(name.into(), Machine::default());
    }
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let ran = run(&job, Some("a"), &models, &[]);
    let mut store = SetupStore::new(Arc::default());
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    let plans = |store: &SetupStore, job: &Job, machine| {
        let now = |m: Option<&str>| stage::keys(job, 0, m, &models, &[]).map(Arc::new);
        store.plans(2, machine, None, &now)
    };
    assert_eq!(kinds(&plans(&store, &job, Some("b"))), ["keep", "keep"]);
    assert_eq!(store.standing(2, Some("b"), &|_| None), Vec::<bool>::new());
    // The second trimmed to keep the rest of the tool off the material: the
    // machine changes it, and its passes.
    job.setups[0].operations[1].passes.holder.mode = HolderMode::Trim;
    assert_eq!(kinds(&plans(&store, &job, Some("b"))), ["keep", "make"]);
}

/// An operation as linked is kept in the keep by the key of everything it
/// was made from, the material it met among it: written the same however
/// it is asked; counted against the keep's bound; and never put there from
/// a run of one operation alone over material its key does not say, the
/// one before it left out, or the one before it made again while it was
/// cut again as it was. Each run is the run made afresh ([`run_keeping`]).
#[test]
fn an_operation_as_linked_is_kept_by_the_material_it_met() {
    let mut job = two_finishes();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let keys = stage::keys(&job, 0, None, &models, &[]).unwrap();
    for i in 0..2 {
        assert_eq!(keys.linked(i), keys.linked_starting_as(i, &keys));
    }
    assert_ne!(keys.linked(0), keys.linked(1));
    assert_eq!(keys.linked(2), None);

    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let (plans, ran) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "make"]);
    for i in 0..2 {
        assert!(keep.holds(&keys.linked(i).unwrap()), "operation {i}");
    }
    let passes: usize = (0..2)
        .map(|i| {
            let p: Arc<camcraft_engine::run::Planned> =
                keep.get(&keys.stages(i).unwrap().passes).unwrap();
            camcraft_toolpath::keep::Kept::bytes(&*p)
        })
        .sum();
    let linked: usize = ran
        .result
        .operations
        .iter()
        .enumerate()
        .map(|(i, op)| {
            camcraft_toolpath::keep::Kept::bytes(&camcraft_engine::run::Kept {
                result: op.clone(),
                between: ran.result.between(i),
            })
        })
        .sum();
    assert!(linked > 0);
    assert!(
        keep.held() >= passes + linked,
        "the operations as linked are counted in what the keep holds"
    );

    // The first's paths changed, and the second run alone: the first is
    // left out, so the second, linked over the stock as it came, is put
    // under no key; the whole run after it links it again.
    job.setups[0].operations[0].passes.stepover *= 1.5;
    let edited = job.clone();
    let now = |m: Option<&str>| stage::keys(&edited, 0, m, &models, &[]).map(Arc::new);
    let plans = store.plans(2, None, Some(1), &now);
    assert_eq!(kinds(&plans), ["skip", "relink"]);
    let alone = run(&job, None, &models, &plans);
    store.keep(&Arc::new(alone.keys.clone()), &alone.result);
    assert!(!keep.holds(&alone.keys.linked(1).unwrap()));
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "relink"]);

    // Changed again, and the first run alone: the second is kept as it
    // was, cut again into what the first leaves now, and put under no key;
    // the whole run after it keeps the first and links the second again.
    job.setups[0].operations[0].passes.stepover /= 1.5;
    job.setups[0].operations[0].passes.stepover *= 0.75;
    let edited = job.clone();
    let now = |m: Option<&str>| stage::keys(&edited, 0, m, &models, &[]).map(Arc::new);
    let plans = store.plans(2, None, Some(0), &now);
    assert_eq!(kinds(&plans), ["make", "keep"]);
    let alone = run(&job, None, &models, &plans);
    store.keep(&Arc::new(alone.keys.clone()), &alone.result);
    assert!(keep.holds(&alone.keys.linked(0).unwrap()));
    assert!(!keep.holds(&alone.keys.linked(1).unwrap()));
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["keep", "relink"]);
}

/// Every job held to its programs: its file, by where it is in the
/// repository.
const HELD: [&str; 12] = [
    "examples/rail-jig.camcraft",
    "examples/sheet.camcraft",
    "fixtures/jobs/ops-3d.camcraft",
    "fixtures/jobs/passes.camcraft",
    "fixtures/jobs/dish.camcraft",
    "fixtures/jobs/grain.camcraft",
    "fixtures/jobs/slotted.camcraft",
    "fixtures/jobs/two-sides.camcraft",
    "fixtures/jobs/clamped.camcraft",
    "fixtures/jobs/v-bit-avoid.camcraft",
    "fixtures/jobs/two-layouts.camcraft",
    "fixtures/jobs/four-places.camcraft",
];

/// Every setup of `job` run for each machine it is generated for, as the
/// command line runs them, what each tool meets read, keeping what `store`
/// keeps and keeping each run in it, on a coarse grid: for holding one run to
/// another. What is measured or timed is [`run_all_as_asked`].
pub(super) fn run_all(job: &Job, models: &Models<'_>, store: &mut Store) -> Vec<SetupRun> {
    run_all_told(job, models, store, &|control| {
        control.read_chips();
        control.simulate_coarsely();
    })
}

/// As [`run_all`], on the grid the job asks for.
fn run_all_as_asked(job: &Job, models: &Models<'_>, store: &mut Store) -> Vec<SetupRun> {
    run_all_told(job, models, store, &Control::read_chips)
}

/// Every setup run as [`run_all`] says, `asks` told each run's control.
fn run_all_told(
    job: &Job,
    models: &Models<'_>,
    store: &mut Store,
    asks: &dyn Fn(&Control),
) -> Vec<SetupRun> {
    let all: Vec<usize> = (0..job.setups.len()).collect();
    let machines = |i: usize| -> Vec<Option<String>> {
        job.machines_of(i)
            .into_iter()
            .map(|m| m.map(str::to_string))
            .collect()
    };
    run_setups(
        job,
        &all,
        &machines,
        models,
        (&Threads::all().unwrap(), asks),
        store,
        &mut |_| {},
    )
    .unwrap()
}

/// That `kept`, the runs made keeping what a store kept, are `fresh`, the
/// runs made afresh: the same runs, each with the same paths, the same
/// material left, and the same checks.
pub(super) fn alike(kept: &[SetupRun], fresh: &[SetupRun], what: &str) {
    assert_eq!(kept.len(), fresh.len(), "{what}");
    for ((k, a), (f, b)) in kept.iter().zip(fresh) {
        assert_eq!(k, f, "{what}");
        let who = format!("{what}: setup {} for {:?}", a.result.setup, k.1);
        assert_eq!(
            a.result.operations.len(),
            b.result.operations.len(),
            "{who}"
        );
        for (x, y) in a.result.operations.iter().zip(&b.result.operations) {
            assert_eq!(x.path, y.path, "{who}: {}'s paths", y.name);
        }
        assert!(
            a.result.keyframes.last().unwrap().unpack().unwrap()
                == b.result.keyframes.last().unwrap().unpack().unwrap(),
            "{who}: the material left"
        );
        assert_eq!(a.result.verify, b.result.verify, "{who}: verified");
        assert_eq!(a.checks, b.checks, "{who}: the checks");
    }
}

/// What each operation of each run was made as.
pub(super) fn made(runs: &[SetupRun]) -> Vec<(usize, Option<String>, Vec<Made>)> {
    runs.iter()
        .map(|((i, m), r)| {
            (
                *i,
                m.clone(),
                r.result.operations.iter().map(|o| o.made).collect(),
            )
        })
        .collect()
}

/// Whether setup `index` of `job` starts from what others left.
fn starts_from_others(job: &Job, index: usize) -> bool {
    !job.starts(index).unwrap_or_default().is_empty()
}

/// The last setup of `job` that no other starts from: what is changed of it
/// changes no other.
fn last_alone(job: &Job) -> usize {
    (0..job.setups.len())
        .rev()
        .find(|&i| (0..job.setups.len()).all(|j| !job.starts(j).unwrap_or_default().contains(&i)))
        .unwrap()
}

/// That `ran` is `other` in everything read off it, figure for figure: what
/// it notes, warns of and checks, its scorecards, its material verified and
/// left, and each operation as made, its paths, what its tool met and how
/// it was made.
fn same_read(ran: &Ran, other: &Ran, who: &str) {
    assert_eq!(ran.notes, other.notes, "{who}: notes");
    assert_eq!(ran.warnings, other.warnings, "{who}: warnings");
    assert_eq!(ran.checks, other.checks, "{who}: checks");
    assert_eq!(
        format!("{:?}", ran.cards),
        format!("{:?}", other.cards),
        "{who}: scorecards"
    );
    assert_eq!(ran.finished, other.finished, "{who}");
    assert_eq!(ran.keys, other.keys, "{who}: keys");
    assert_eq!(ran.machine, other.machine, "{who}");
    let (a, b) = (&ran.result, &other.result);
    assert_eq!(a.verify, b.verify, "{who}: verified");
    assert_eq!(
        format!("{:?}", a.leftover),
        format!("{:?}", b.leftover),
        "{who}: left over"
    );
    assert_eq!(a.leftover_limit, b.leftover_limit, "{who}");
    assert_eq!(a.verify_budget, b.verify_budget, "{who}");
    assert_eq!(a.started_from, b.started_from, "{who}");
    assert_eq!(a.threads, b.threads, "{who}");
    assert_eq!(a.keyframes.len(), b.keyframes.len(), "{who}");
    for (x, y) in a.keyframes.iter().zip(&b.keyframes) {
        assert!(
            Arc::ptr_eq(x, y) || x.unpack().unwrap() == y.unpack().unwrap(),
            "{who}: the material"
        );
    }
    assert_eq!(a.operations.len(), b.operations.len(), "{who}");
    let bare = |op: &camcraft_engine::run::OperationResult| {
        let mut op = op.clone();
        op.path = Arc::default();
        op.planned = None;
        op.engagement = None;
        op.plunges = None;
        format!("{op:?}")
    };
    for (x, y) in a.operations.iter().zip(&b.operations) {
        assert_eq!(x.path, y.path, "{who}: {}'s paths", y.name);
        assert_eq!(x.engagement, y.engagement, "{who}: {}", y.name);
        assert_eq!(x.plunges, y.plunges, "{who}: {}", y.name);
        assert_eq!(bare(x), bare(y), "{who}: {}", y.name);
    }
}

/// Each run of `runs`, `job` changed since `before` was made of it so that
/// only what is read off it may have changed: read again alone from its run
/// among `before` ([`read_again`]) where that is all that changed, and then
/// the same, figure for figure, as the run `runs` made of it, every
/// operation kept; and not read alone where more changed. How many were.
fn read_alone_as_run(
    job: &Job,
    models: &Models<'_>,
    (before, runs): (&[SetupRun], &[SetupRun]),
    what: &str,
) -> usize {
    let threads = Threads::all().unwrap();
    let mut alone = 0;
    for (((i, m), ran), (_, kept)) in runs.iter().zip(before) {
        let from: Vec<&Ran> = job
            .starts(*i)
            .unwrap()
            .iter()
            .filter_map(|&e| {
                let em = crate::start_machine(job, e, m.as_deref());
                runs.iter()
                    .find(|((j, n), _)| *j == e && n.as_deref() == em)
                    .map(|(_, r)| r)
            })
            .collect();
        let who = format!("{what}: setup {} for {m:?}", ran.result.setup);
        match read_again(
            job,
            (*i, m.as_deref()),
            models,
            (kept, &from),
            &threads,
            &mut |_| {},
        ) {
            Some(read) => {
                let read = read.unwrap();
                assert!(
                    ran.result.operations.iter().all(|o| o.made == Made::Kept),
                    "{who}: read alone where a run made something"
                );
                same_read(&read, ran, &who);
                alone += 1;
            }
            None => {
                let now = stage::keys(
                    job,
                    *i,
                    m.as_deref(),
                    models,
                    &from.iter().map(|r| &r.keys).collect::<Vec<_>>(),
                )
                .unwrap();
                assert!(!reads_alone(job, *i, &now, kept), "{who}");
            }
        }
    }
    alone
}

/// Each edit of a held job, made again keeping what a store kept of the job
/// as it was: the runs made are the runs made afresh, and what each
/// operation was made as is what the edit reaches.
///
/// - What the stocks are made of changed: every operation kept, nothing
///   made or linked again, where the setup starts from no other; and each
///   run read again alone where that is all that changed, the same, figure
///   for figure, as the run that keeps every operation. A setup that starts
///   from another is not read alone: what it starts from is held by what is
///   read of that one, its material among it.
/// - The feed of the last operation of a setup no other starts from: it
///   alone is made again, from its paths handed back (decision 0130).
/// - An operation added last to that setup, with a tool no narrower than
///   its others': it alone is made.
/// - Each machine's spindle nose made wide: every operation before the
///   first the machine can change kept, each after linked again or worked
///   out as the machine reaches its passes, where the setup starts from no
///   other. A job that names no machine is run for none, and the machine
///   edits change nothing of it: every operation kept, every run read alone.
/// - Each machine's spindle more powerful, and each machine's post another:
///   read again alone where no operation's moves read the machine, as the
///   run that keeps every operation reads it.
/// - The first operation of a setup another starts from changed: every
///   operation of that other worked out again, since it is laid out on the
///   stock as that setup left it (decision 0108).
///
/// `file` is what the job is called where something fails.
pub(super) fn edits_hold_of(file: &str, job: &Job, models: &Models<'_>) {
    let mut store = Store::default();
    let before = run_all(job, models, &mut store);
    // `edit` made to the job, run keeping what the store kept, and afresh:
    // the two the same; what each run made.
    let edited = |what: &str, edit: &dyn Fn(&mut Job)| {
        let mut job = job.clone();
        edit(&mut job);
        job.validate().unwrap();
        let kept = run_all(&job, models, &mut store.clone());
        let fresh = run_all(&job, models, &mut Store::default());
        alike(&kept, &fresh, &format!("{file}, {what}"));
        (job, kept)
    };

    // What the stocks are made of.
    let (changed, kept) = edited("the material", &|job| {
        for stock in job.layouts.iter_mut().flat_map(|l| &mut l.stocks) {
            let was = stock
                .material
                .unwrap_or(Material::of(MaterialKind::Hardwood));
            let kind = if was.kind == MaterialKind::Softwood {
                MaterialKind::Hardwood
            } else {
                MaterialKind::Softwood
            };
            stock.material = Some(Material {
                grain: was.grain,
                ..Material::of(kind)
            });
        }
    });
    for (i, m, made) in made(&kept) {
        if !starts_from_others(&changed, i) {
            assert!(
                made.iter().all(|&o| o == Made::Kept),
                "{file}, the material: setup {i} for {m:?}: {made:?}"
            );
        }
    }
    let alone = read_alone_as_run(&changed, models, (&before, &kept), "the material");
    let first = (0..job.setups.len())
        .filter(|&i| !starts_from_others(job, i))
        .map(|i| job.machines_of(i).len())
        .sum::<usize>();
    assert_eq!(
        alone, first,
        "{file}: every run that starts from no other read alone"
    );

    // What first reaches a later stage of an operation's work (decision
    // 0127), of every operation: its paths are handed back and its passes
    // made again, or its passes handed back and linked again, and the run
    // is the run made afresh.
    edited("order and smoothing", &|job| {
        for op in job.setups.iter_mut().flat_map(|s| &mut s.operations) {
            op.linking.reorder ^= true;
            op.linking.allow_reverse ^= true;
            op.passes.smoothing ^= true;
        }
    });
    edited("how each goes between cuts", &|job| {
        for op in job.setups.iter_mut().flat_map(|s| &mut s.operations) {
            op.heights.clearance.offset += 2.0;
            op.linking.retraction = match op.linking.retraction {
                Retraction::Minimum => Retraction::Full,
                Retraction::Full => Retraction::Minimum,
            };
        }
    });
    edited("the tabs", &|job| {
        for tabs in job.layouts.iter_mut().filter_map(|l| l.tabs.as_mut()) {
            tabs.width += 1.0;
        }
    });

    // The feed of the last operation of a setup no other starts from.
    let last = last_alone(job);
    let op = job.setups[last].operations.len() - 1;
    let (_, kept) = edited("a feed", &|job| {
        job.setups[last].operations[op].passes.feed += 100.0;
    });
    for (i, m, made) in made(&kept) {
        let made_again: Vec<usize> = (0..made.len()).filter(|&k| made[k] != Made::Kept).collect();
        let want = if i == last { vec![op] } else { Vec::new() };
        assert_eq!(
            made_again, want,
            "{file}, a feed: setup {i} for {m:?}: {made:?}"
        );
        if i == last {
            assert_eq!(made[op], Made::Replanned, "{file}, a feed");
        }
    }

    // An operation added last, with the last one's tool.
    let (_, kept) = edited("an operation added", &|job| {
        let mut added = job.setups[last].operations[op].clone();
        added.name = "added".into();
        job.setups[last].operations.push(added);
    });
    for (i, m, made) in made(&kept) {
        let made_again: Vec<usize> = (0..made.len()).filter(|&k| made[k] != Made::Kept).collect();
        let want = if i == last { vec![op + 1] } else { Vec::new() };
        assert_eq!(
            made_again, want,
            "{file}, an operation added: setup {i} for {m:?}"
        );
    }

    // Each machine's spindle nose made wide.
    let (changed, kept) = edited("a wide nose", &|job| {
        // Each its own: of two alike, the second is handed what the first made.
        for (machine, wide) in job.machines.values_mut().zip([40.0, 42.0, 44.0]) {
            machine.nose = vec![HolderSegment::cylinder(wide, 30.0)];
        }
    });
    for (i, m, made) in made(&kept) {
        if starts_from_others(&changed, i) {
            continue;
        }
        let ops = &changed.setups[i].operations;
        let want: Vec<Made> = (0..ops.len())
            .map(|k| {
                // A run for no machine is for none the edit changed.
                if m.is_none() || !reaches_paths(ops, k, machine_shapes) {
                    Made::Kept
                } else if reaches_passes(ops, k, machine_shapes) {
                    Made::Generated
                } else {
                    Made::Relinked
                }
            })
            .collect();
        assert_eq!(made, want, "{file}, a wide nose: setup {i} for {m:?}");
    }

    // Each machine's spindle more powerful; each machine's post another.
    let (changed, kept) = edited("a spindle", &|job| {
        for machine in job.machines.values_mut() {
            machine.power = Some(machine.power.unwrap_or(2.2) * 1.5);
        }
    });
    read_alone_as_run(&changed, models, (&before, &kept), "a spindle");
    let (changed, kept) = edited("a post", &|job| {
        for machine in job.machines.values_mut() {
            let other = Profile::builtin_names()
                .find(|&n| n != machine.post)
                .unwrap();
            machine.post = other.to_string();
        }
    });
    let alone = read_alone_as_run(&changed, models, (&before, &kept), "a post");
    assert_eq!(
        alone, first,
        "{file}: every run that starts from no other read alone"
    );

    // The first operation of a setup another starts from.
    if let Some(top) = (0..job.setups.len())
        .find(|&e| (0..job.setups.len()).any(|j| job.starts(j).unwrap().contains(&e)))
    {
        let (changed, kept) = edited("a start", &|job| {
            job.setups[top].operations[0].passes.stepover *= 0.9;
        });
        for (i, m, made) in made(&kept) {
            if !changed.starts(i).unwrap().contains(&top) {
                continue;
            }
            // A setup that starts from others is laid out on what they
            // left, its heights and work zero measured on the stock as it
            // stands (decision 0108): every one of its operations is made
            // again, whether or not it reads the start.
            let want = vec![Made::Generated; changed.setups[i].operations.len()];
            assert_eq!(made, want, "{file}, a start: setup {i} for {m:?}");
        }
    }
}

/// [`edits_hold_of`] the held job in `file`.
fn edits_hold(file: &str) {
    let path = repo(file);
    let job = read_job(&path).unwrap();
    let all: Vec<usize> = (0..job.setups.len()).collect();
    let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &all).unwrap();
    edits_hold_of(file, &job, &models_of(&loaded));
}

/// What a store holds of each held job's runs that the runs do not share
/// with it, in bytes, about: before it, the passes kept by their key, each
/// a key and a pointer to passes the run holds; with it, each operation's
/// result as made too, all but its paths, passes, what its tool met and the
/// material after it, which are shared. Beside it, how many moves the runs
/// hold, for scale.
/// `cargo test -p camcraft-session --lib runs::store::tests::what_a_store_holds -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run by hand: each held job run once"]
fn what_a_store_holds() {
    use camcraft_engine::run::{Contact, Kept, LeftBy};
    use std::mem::size_of;
    for file in HELD {
        let path = repo(file);
        let job = read_job(&path).unwrap();
        let all: Vec<usize> = (0..job.setups.len()).collect();
        let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &all).unwrap();
        let models = models_of(&loaded);
        let mut store = Store::default();
        let runs = run_all_as_asked(&job, &models, &mut store);
        let moves: usize = runs
            .iter()
            .flat_map(|(_, r)| &r.result.operations)
            .map(|o| o.path.moves().len())
            .sum();
        // What the keep holds: the stages of every operation's work.
        let passes = store.keep().held();
        let mut results = 0;
        for setup in store.setups.values() {
            for held in &setup.machines {
                for kept in held.last.iter().flat_map(|l| &l.made).flatten() {
                    let op = &kept.result;
                    results += size_of::<Option<Kept>>()
                        + op.name.capacity()
                        + op.tool_comment.capacity()
                        + op.warnings
                            .iter()
                            .map(|w| w.capacity() + size_of::<String>())
                            .sum::<usize>()
                        + op.contacts.capacity() * size_of::<Contact>()
                        + op.fixtures
                            .iter()
                            .map(|f| f.name.capacity() + size_of::<LeftBy>())
                            .sum::<usize>()
                        + op.assembly.as_ref().map_or(0, |a| format!("{a:?}").len());
                }
            }
        }
        println!(
            "{file}: {moves} moves held by its runs; the keep: {passes} bytes; the store's \
             results beside what they share: {results} bytes"
        );
    }
}

/// Where the time of a run goes, afresh and after the cutting feed of one
/// operation alone is changed, for each operation in turn, on the job the
/// feeds written after the paths (decision 0130) is judged by: what each
/// operation was made as, its own stages in seconds, and what the keep made
/// and handed back.
/// `cargo test --release -p camcraft-session --lib runs::store::tests::a_feed_changed_timed -- --ignored --nocapture`
#[test]
#[ignore = "a timing, run by hand: a feed changed on a large bowl"]
fn a_feed_changed_timed() {
    let file = "fixtures/bench/bowl-both.camcraft";
    let path = repo(file);
    let job = read_job(&path).unwrap();
    let all: Vec<usize> = (0..job.setups.len()).collect();
    let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &all).unwrap();
    let models = models_of(&loaded);
    let say = |what: &str, runs: &[SetupRun], keep: &Keep| {
        println!("{what}:");
        for (_, ran) in runs {
            println!("  run: {}", stages_said(&ran.timings.run));
            for (op, stages) in ran.result.operations.iter().zip(&ran.timings.operations) {
                println!("  {} {:?}: {}", op.name, op.made, stages_said(stages));
            }
        }
        println!("  the keep: {} bytes, {:?}", keep.held(), keep.all_counts());
    };
    let mut store = Store::default();
    let before = run_all_as_asked(&job, &models, &mut store);
    say("afresh", &before, store.keep());
    for op in 0..job.setups[0].operations.len() {
        let mut changed = job.clone();
        changed.setups[0].operations[op].passes.feed += 100.0;
        let mut kept = store.clone();
        let runs = run_all_as_asked(&changed, &models, &mut kept);
        let name = &job.setups[0].operations[op].name;
        say(
            &format!("the cutting feed of '{name}' changed"),
            &runs,
            kept.keep(),
        );
    }
}

/// Each of `stages` with the seconds it took, as the report gives them.
fn stages_said(stages: &[camcraft_geom::timer::StageTime]) -> String {
    let said: Vec<String> = stages
        .iter()
        .filter_map(|s| Some(format!("{} {:.2}", s.stage, s.wall?.as_secs_f64())))
        .collect();
    said.join(", ")
}

/// How long each held job takes, in seconds, run afresh, run again keeping
/// every operation after what its stocks are made of changed, and read again
/// alone after the same change, where it can be.
/// `cargo test --release -p camcraft-session --lib runs::store::tests::read_alone_timed -- --ignored --nocapture`
#[test]
#[ignore = "a timing, run by hand: each held job run three ways"]
fn read_alone_timed() {
    use std::time::Instant;
    let threads = Threads::all().unwrap();
    for file in HELD {
        let path = repo(file);
        let job = read_job(&path).unwrap();
        let all: Vec<usize> = (0..job.setups.len()).collect();
        let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &all).unwrap();
        let models = models_of(&loaded);
        let mut store = Store::default();
        let start = Instant::now();
        let before = run_all_as_asked(&job, &models, &mut store);
        let afresh = start.elapsed().as_secs_f64();
        let mut changed = job.clone();
        for stock in changed.layouts.iter_mut().flat_map(|l| &mut l.stocks) {
            let was = stock
                .material
                .unwrap_or(Material::of(MaterialKind::Hardwood));
            let kind = if was.kind == MaterialKind::Softwood {
                MaterialKind::Hardwood
            } else {
                MaterialKind::Softwood
            };
            stock.material = Some(Material {
                grain: was.grain,
                ..Material::of(kind)
            });
        }
        let start = Instant::now();
        let kept = run_all_as_asked(&changed, &models, &mut store);
        let keeping = start.elapsed().as_secs_f64();
        let start = Instant::now();
        let mut alone = 0;
        for ((i, m), ran) in &before {
            if starts_from_others(&changed, *i) {
                continue;
            }
            let read = read_again(
                &changed,
                (*i, m.as_deref()),
                &models,
                (ran, &[]),
                &threads,
                &mut |_| {},
            );
            alone += usize::from(read.is_some_and(|r| r.is_ok()));
        }
        let reading = start.elapsed().as_secs_f64();
        println!(
            "{file}: afresh {afresh:.2} s; keeping every operation {keeping:.2} s ({} runs); \
             read alone {reading:.2} s ({alone} runs)",
            kept.len()
        );
    }
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_the_rail_jig() {
    edits_hold(HELD[0]);
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn edits_hold_on_the_sheet() {
    edits_hold(HELD[1]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_ops_3d() {
    edits_hold(HELD[2]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_passes() {
    edits_hold(HELD[3]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_the_dish() {
    edits_hold(HELD[4]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_the_grain() {
    edits_hold(HELD[5]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_slotted() {
    edits_hold(HELD[6]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_two_sides() {
    edits_hold(HELD[7]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_clamped() {
    edits_hold(HELD[8]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_v_bit_avoid() {
    edits_hold(HELD[9]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_two_layouts() {
    edits_hold(HELD[10]);
}

#[test]
#[ignore = "deep: a small job stands in for it (scripts/by-hand.txt)"]
fn edits_hold_on_four_places() {
    edits_hold(HELD[11]);
}

/// How many of each stage of an operation's work `keep` has made: what it
/// cuts, its strategy's own paths, its passes ready to link.
fn stages_made(keep: &Keep) -> [u64; 3] {
    ["target", "paths", "passes"].map(|what| keep.counts(what).made)
}

/// Setup 0 of `job` run for `machine` as `store` plans it, and kept in it:
/// what each plan was, and the run. The run made afresh, keeping nothing, is
/// held to be the same run, path for path.
fn run_keeping(
    store: &mut SetupStore,
    job: &Job,
    machine: Option<&str>,
    models: &Models<'_>,
) -> (Vec<&'static str>, Ran) {
    let now = |m: Option<&str>| stage::keys(job, 0, m, models, &[]).map(Arc::new);
    let plans = store.plans(job.setups[0].operations.len(), machine, None, &now);
    let ran = run(job, machine, models, &plans);
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    let fresh = run(job, machine, models, &[]);
    for (kept, fresh) in ran.result.operations.iter().zip(&fresh.result.operations) {
        assert_eq!(kept.path, fresh.path, "{}'s paths", fresh.name);
    }
    (kinds(&plans), ran)
}

/// A run is made from the first stage a change reaches (decision 0127),
/// counted by what the keep made, not by time: the same job run again
/// makes nothing; an operation's order or smoothing changed, its paths are
/// handed back and its passes made again; a link setting changed, its
/// passes are handed back and only linked again; what shapes its paths
/// changed, every stage is made again. Each time the run is the run made
/// afresh.
#[test]
fn a_run_is_made_from_the_first_stage_a_change_reaches() {
    let mut job = two_finishes();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let all_made = |keep: &Keep| -> Vec<(&'static str, u64)> {
        keep.all_counts()
            .into_iter()
            .map(|(what, counts)| (what, counts.made))
            .collect()
    };

    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "make"]);
    assert_eq!(stages_made(&keep), [2, 2, 2]);

    // The same job again: every operation kept, and nothing of any kind
    // made.
    let before = all_made(&keep);
    let (plans, again) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["keep", "keep"]);
    assert!(
        again
            .result
            .operations
            .iter()
            .all(|op| op.made == Made::Kept)
    );
    assert_eq!(all_made(&keep), before, "a second run made something");

    // The first's order, then its smoothing: its paths handed back, its
    // passes made again; the second, cut after it, linked again.
    job.setups[0].operations[0].linking.reorder ^= true;
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "relink"]);
    assert_eq!(stages_made(&keep), [2, 2, 3], "the order");
    job.setups[0].operations[0].passes.smoothing ^= true;
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "relink"]);
    assert_eq!(stages_made(&keep), [2, 2, 4], "smoothing");

    // How it goes between cuts: its passes handed back, and linked again.
    let first = &mut job.setups[0].operations[0];
    first.linking.retraction = Retraction::Full;
    first.heights.clearance.offset += 2.0;
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["relink", "relink"]);
    assert_eq!(stages_made(&keep), [2, 2, 4], "a link setting");

    // What shapes its paths: every stage of it made again.
    job.setups[0].operations[0].passes.stepover *= 1.5;
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "relink"]);
    assert_eq!(stages_made(&keep), [3, 3, 5], "the stepover");
}

/// What a 3D spiral found of itself, and a Grain finish of its steep rings,
/// comes back whole with the paths kept: how far the spiral as laid is from
/// itself among it, which CC228 is raised by. On the held dish and grain
/// jobs' finishes alone: smoothed or not, the paths handed back and the
/// passes made again; then only linked again; each time the report is the
/// fresh run's, figure for figure.
#[test]
fn a_spirals_report_is_kept_with_its_paths() {
    use camcraft_engine::run::StrategyDetail;
    for (file, name) in [("dish", "spiral"), ("grain", "grain")] {
        let path = repo(&format!("fixtures/jobs/{file}.camcraft"));
        let mut job = read_job(&path).unwrap();
        job.setups[0].operations.retain(|op| op.name == name);
        assert_eq!(job.setups[0].operations.len(), 1, "{file}");
        let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &[0]).unwrap();
        let models = models_of(&loaded);
        let mut store = SetupStore::new(Arc::default());
        let keep = Arc::clone(store.kept_in());
        let told = |ran: &Ran| ran.result.operations[0].detail.clone();
        let (_, first) = run_keeping(&mut store, &job, None, &models);
        assert_eq!(stages_made(&keep), [1, 1, 1], "{file}");
        let held: Vec<f64> = match told(&first) {
            StrategyDetail::Spiral3d(r) => r.spirals.iter().map(|s| s.held).collect(),
            StrategyDetail::GrainFinish(r) => {
                let rings = r.rings.iter();
                rings
                    .flat_map(|ring| ring.spirals.iter().map(|s| s.held))
                    .collect()
            }
            other => panic!("{other:?}"),
        };
        assert!(!held.is_empty(), "{file}");
        assert!(held.iter().all(|&h| h > 0.0), "{file}: {held:?}");

        job.setups[0].operations[0].passes.smoothing ^= true;
        let (_, smoothed) = run_keeping(&mut store, &job, None, &models);
        assert_eq!(stages_made(&keep), [1, 1, 2], "{file}: smoothing");
        assert_eq!(told(&smoothed), told(&first), "{file}: smoothing");
        let fresh = run(&job, None, &models, &[]);
        assert_eq!(told(&smoothed), told(&fresh), "{file}: made afresh");

        job.setups[0].operations[0].heights.clearance.offset += 2.0;
        let (plans, linked) = run_keeping(&mut store, &job, None, &models);
        assert_eq!(plans, ["relink"], "{file}");
        assert_eq!(told(&linked), told(&first), "{file}: linked again");
    }
}

/// An adaptive clearing goes down and travels clear of the stock by as much
/// as smoothing may move a pass, so its paths are made with the smoothing:
/// changed, on or off or how far, they are made again, and the run is the
/// run made afresh ([`run_keeping`] holds it so). A link setting still
/// leaves them.
#[test]
fn an_adaptive_clearings_paths_are_made_again_when_its_smoothing_changes() {
    let path = repo("fixtures/jobs/slotted.camcraft");
    let mut job = read_job(&path).unwrap();
    let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &[0]).unwrap();
    let models = models_of(&loaded);
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let mut holds = |job: &Job, made: [u64; 3], what: &str| {
        run_keeping(&mut store, job, None, &models);
        assert_eq!(stages_made(&keep), made, "{what}");
    };
    holds(&job, [1, 1, 1], "first");
    job.setups[0].operations[0].passes.smoothing ^= true;
    holds(&job, [2, 2, 2], "smoothing");
    job.setups[0].operations[0].passes.smoothing = true;
    job.setups[0].operations[0].passes.smoothing_tolerance = Some(0.031);
    holds(&job, [3, 3, 3], "smoothing tolerance");
    job.setups[0].operations[0].heights.clearance.offset += 2.0;
    holds(&job, [3, 3, 3], "a link setting");
}

/// A layout's tabs changed: every operation is made again, since each cuts
/// what the ones before it left, but the paths of one that does not plan
/// round the tabs are handed back, and only its passes, which are lifted
/// over them, made again. On the facing and the profile of the held job
/// whose block asks for tabs.
#[test]
fn tabs_changed_keep_the_paths_of_what_does_not_plan_round_them() {
    let path = repo("fixtures/jobs/passes.camcraft");
    let mut job = read_job(&path).unwrap();
    let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &[0]).unwrap();
    let models = models_of(&loaded);
    let machine = job.machines_of(0)[0].map(str::to_string);
    let ops = job.setups[0].operations.len() as u64;
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let (plans, _) = run_keeping(&mut store, &job, machine.as_deref(), &models);
    assert!(plans.iter().all(|&p| p == "make"), "{plans:?}");
    assert_eq!(stages_made(&keep), [ops, ops, ops]);

    let mut changed = 0;
    for tabs in job.layouts.iter_mut().filter_map(|l| l.tabs.as_mut()) {
        tabs.width += 1.0;
        changed += 1;
    }
    assert!(changed > 0, "the job has tabs");
    let (plans, _) = run_keeping(&mut store, &job, machine.as_deref(), &models);
    assert!(plans.iter().all(|&p| p == "make"), "{plans:?}");
    assert_eq!(stages_made(&keep), [ops, ops, 2 * ops], "the tabs");
}

/// A lead, how an operation goes into material, or how far the rest of its
/// tool is kept clear, changed: its paths made again where its strategy's
/// own paths read it, as the strategy's row says, and its passes only
/// linked again where they do not (decision 0127). Counted by what the keep
/// made, on a strategy of each kind for each, in two setups of the held job
/// of many strategies, each run held to the run made afresh.
#[test]
fn a_link_setting_makes_the_paths_again_only_where_they_read_it() {
    let path = repo("fixtures/jobs/passes.camcraft");
    let whole = read_job(&path).unwrap();
    // Setup `name` of the job alone, with only the operations `ops`.
    let alone = |name: &str, ops: &[&str]| {
        let mut job = whole.clone();
        let at = job.setups.iter().position(|s| s.name == name).unwrap();
        let mut setup = job.setups.remove(at);
        setup
            .operations
            .retain(|op| ops.contains(&op.name.as_str()));
        assert_eq!(setup.operations.len(), ops.len(), "{name}");
        job.setups = vec![setup];
        for output in &mut job.outputs {
            output.setups.retain(|s| s.name == name);
        }
        job.outputs.retain(|o| !o.setups.is_empty());
        job.validate().unwrap();
        job
    };
    type Change = (&'static str, usize, bool, fn(&mut Operation));
    // What is changed, of which operation, whether its own paths read it.
    let c = |what, i, read, change: fn(&mut Operation)| -> Change { (what, i, read, change) };
    let setups: [(Job, Vec<Change>); 2] = [
        (
            alone("block", &["face", "profile-tabs"]),
            vec![
                c("a profile's leads", 1, true, |op| {
                    op.linking.leads = match op.linking.leads {
                        Some(_) => None,
                        None => Some(Leads::default()),
                    };
                }),
                c("a profile's ramp angle", 1, true, |op| {
                    op.linking.ramp_angle += 1.0;
                }),
            ],
        ),
        (
            alone("pocket", &["clear", "parallel-pulled"]),
            vec![
                c("a clearing's helix", 0, false, |op| {
                    op.linking.helix_diameter = Some(4.0);
                }),
                c("a clearing's shank clearance", 0, true, |op| {
                    op.passes.holder.shank_clearance += 0.5;
                }),
                c("a finish's shank clearance", 1, false, |op| {
                    op.passes.holder.shank_clearance += 0.5;
                }),
                c("a finish's lead radius", 1, false, |op| {
                    op.linking.lead_radius = Some(2.5);
                }),
            ],
        ),
    ];
    for (job, changes) in setups {
        let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &[0]).unwrap();
        let models = models_of(&loaded);
        let machine = job.machines_of(0)[0].map(str::to_string);
        let machine = machine.as_deref();
        let mut store = SetupStore::new(Arc::default());
        let keep = Arc::clone(store.kept_in());
        let (plans, _) = run_keeping(&mut store, &job, machine, &models);
        assert!(plans.iter().all(|&p| p == "make"), "{plans:?}");
        for (what, i, read, change) in changes {
            let mut changed = job.clone();
            change(&mut changed.setups[0].operations[i]);
            let before = stages_made(&keep);
            let (plans, _) = run_keeping(&mut store, &changed, machine, &models);
            let after = stages_made(&keep);
            let made: Vec<u64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
            if read {
                assert_eq!(plans[i], "make", "{what}: {plans:?}");
                assert_eq!(made, [1, 1, 1], "{what}: every stage of it made again");
            } else {
                assert_eq!(plans[i], "relink", "{what}: {plans:?}");
                assert_eq!(made, [0, 0, 0], "{what}: nothing made, only linked");
            }
            // Everything before it kept, everything after linked again.
            assert!(plans[..i].iter().all(|&p| p == "keep"), "{what}: {plans:?}");
            assert!(
                plans[i + 1..].iter().all(|&p| p == "relink"),
                "{what}: {plans:?}"
            );
        }
    }
}

/// An operation that clears what the operations before it left, run alone
/// while one before it is left out of the run, clears material that one has
/// not cut: what it is worked out from then is not what its key says, so
/// nothing of it is kept under its key, and the whole run after it works it
/// out again over what the one before it left, as a run made afresh does.
/// On the pocket of the held job whose setup clears it, a coarser clearing
/// put before its own and then changed.
#[test]
fn what_is_left_cleared_alone_is_not_kept_for_the_whole_run() {
    let path = repo("fixtures/jobs/passes.camcraft");
    let mut job = read_job(&path).unwrap();
    let at = job.setups.iter().position(|s| s.name == "pocket").unwrap();
    let mut setup = job.setups.remove(at);
    let clear = setup
        .operations
        .iter()
        .find(|op| op.name == "clear")
        .unwrap()
        .clone();
    assert!(clear.strategy.uses().rest, "it clears what is left");
    let mut first = clear.clone();
    first.name = "first".into();
    first.passes.stepdown = Some(6.0);
    first.passes.stock_to_leave.radial = 2.0;
    setup.operations = vec![first, clear];
    job.setups = vec![setup];
    for output in &mut job.outputs {
        output.setups.retain(|s| s.name == "pocket");
    }
    job.outputs.retain(|o| !o.setups.is_empty());
    job.validate().unwrap();
    let loaded = load_models(&job, &crate::files::fs::job_dir(&path), &[0]).unwrap();
    let models = models_of(&loaded);
    let machine = job.machines_of(0)[0].map(str::to_string);
    let machine = machine.as_deref();
    let mut store = SetupStore::new(Arc::default());
    let (plans, full) = run_keeping(&mut store, &job, machine, &models);
    assert_eq!(plans, ["make", "make"]);

    // The first changed, and the second run alone: the first is left out,
    // and the second clears the stock as it came.
    job.setups[0].operations[0].passes.stock_to_leave.radial = 1.0;
    let now = |m: Option<&str>| stage::keys(&job, 0, m, &models, &[]).map(Arc::new);
    let plans = store.plans(2, machine, Some(1), &now);
    assert_eq!(kinds(&plans), ["skip", "generate"]);
    let alone = run(&job, machine, &models, &plans);
    assert_eq!(alone.result.operations[0].made, Made::Skipped);
    assert_ne!(
        alone.result.operations[1].path, full.result.operations[1].path,
        "cleared alone, it clears more"
    );
    store.keep(&Arc::new(alone.keys.clone()), &alone.result);

    // The whole run: both worked out, the second over what the first left,
    // and the run is the run made afresh ([`run_keeping`] holds it to that).
    let (plans, _) = run_keeping(&mut store, &job, machine, &models);
    assert_eq!(plans, ["make", "make"]);
}

/// A run stopped while it works leaves nothing half made in the keep: the
/// run after it, handed whatever the stopped one kept, is the run made
/// afresh ([`run_keeping`] holds it to that).
#[test]
fn a_run_stopped_leaves_nothing_half_made() {
    let job = two_finishes();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let mut store = SetupStore::new(Arc::default());
    let now = |m: Option<&str>| stage::keys(&job, 0, m, &models, &[]).map(Arc::new);
    let plans = store.plans(2, None, None, &now);
    let control = Control::new(2);
    let stopped = run_setup_watched(
        &job,
        0,
        None,
        &models,
        &plans,
        crate::LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        // Stopped as soon as it says anything of its work.
        &mut |_| control.stop(),
    );
    assert!(stopped.is_err(), "the run was stopped");
    let (plans, _) = run_keeping(&mut store, &job, None, &models);
    assert_eq!(plans, ["make", "make"]);
}
