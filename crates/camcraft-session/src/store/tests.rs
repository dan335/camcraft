//! What the store keeps, links again and makes afresh after an edit, on the
//! small fixture.

use std::path::Path;
use std::sync::Arc;

use camcraft_core::job::{HolderMode, Job, Machine};
use camcraft_core::run::Plan;
use camcraft_core::threads::Threads;

use super::*;
use crate::test_support::small_job;
use crate::{Models, Ran, load_job_model, run_setup_watched, stage};
/// What each plan is, by name.
fn kinds(plans: &[Plan]) -> Vec<&'static str> {
    plans
        .iter()
        .map(|p| match p {
            Plan::Generate => "generate",
            Plan::Relink(_) => "relink",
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
/// say.
fn run(job: &Job, machine: Option<&str>, models: &Models<'_>, plans: &[Plan]) -> Ran {
    let control = camcraft_core::control::Control::new(job.setups[0].operations.len());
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
/// it keeps the passes, which serve once the edit is undone; and one
/// operation run alone keeps the other where it stands, cut again into what
/// is before it.
#[test]
fn a_run_is_kept_linked_again_or_made_as_it_stands() {
    let mut job = two_finishes();
    let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
    let models: Models<'_> = [("hinge", &model)].into_iter().collect();
    let ran = run(&job, None, &models, &[]);
    let mut store = SetupStore::new();
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    let plans = |store: &SetupStore, job: &Job, only| {
        let now = |m: Option<&str>| stage::keys(job, 0, m, &models, &[]).map(Arc::new);
        store.plans(2, None, only, &now)
    };

    let kept = plans(&store, &job, None);
    assert_eq!(kinds(&kept), ["keep", "keep"]);
    assert!(
        kept.iter()
            .all(|p| matches!(p, Plan::Keep(k) if k.after.is_some()))
    );
    assert_eq!(kinds(&plans(&store, &job, Some(1))), ["keep", "relink"]);
    let Plan::Keep(k) = &plans(&store, &job, Some(1))[0] else {
        panic!("kept")
    };
    assert!(k.after.is_none(), "cut again into what is before it");

    job.setups[0].operations[0].passes.feed += 100.0;
    assert_eq!(kinds(&plans(&store, &job, None)), ["generate", "relink"]);
    assert_eq!(kinds(&plans(&store, &job, Some(1))), ["skip", "relink"]);

    store.cut_back(None, 0);
    job.setups[0].operations[0].passes.feed -= 100.0;
    assert_eq!(kinds(&plans(&store, &job, None)), ["relink", "relink"]);
    job.tolerance *= 0.5;
    assert_eq!(kinds(&plans(&store, &job, None)), ["generate", "generate"]);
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
    let mut store = SetupStore::new();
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
    assert_eq!(kinds(&plans(&store, &job, Some("b"))), ["keep", "generate"]);
}
