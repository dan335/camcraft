//! What a run hands back from the keep is what a run made afresh makes, bit
//! for bit, on every strategy (decision 0127): its case run with a keep,
//! then with each setting that first reaches a stage after its strategy's
//! own paths changed, alone and all together, then changed back, each run
//! with the same keep and held to the run of the same job with none.
//!
//! The test of the stages' views (camcraft-core's `run::tests_views`) holds
//! that no stage reads what the operation it is given leaves out; this holds
//! that no stage reads what its key leaves out, by whatever way it reads it:
//! the operation's own settings read outside the view (`machine_shapes` and
//! `grain_shapes` of the operation as it is, its picks, boundary, outline,
//! surfaces and heights), the job, the machine, the material. Where it
//! fails, a key leaves out what its stage reads: the key is wrong, never the
//! test.

use std::sync::Arc;

use camcraft_core::job::Job;
use camcraft_core::run::Plan;
use camcraft_core::threads::Threads;
use camcraft_geom::topology::Body;

use super::*;
use crate::{Model, Models, Ran, run_setup_watched, stage};

/// The cases, the very ones camcraft-core's test of the views runs.
mod cases {
    use camcraft_core as cc;
    include!("../../../camcraft-core/src/run/views_cases.rs");
}
use cases::{LATER, STRATEGIES, case, offered};

/// `body` as a model the job makes, loaded from no file.
fn model_of(body: Body) -> Model {
    Model {
        file: Arc::new(body.clone()),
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

/// Setup 0 of `job` run for no machine with `models`, as `plans` say.
fn run(job: &Job, models: &Models<'_>, plans: &[Plan]) -> Ran {
    let control = camcraft_core::control::Control::new(job.setups[0].operations.len());
    run_setup_watched(
        job,
        0,
        None,
        models,
        plans,
        crate::LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap()
}

/// Each operation's moves as their debug text has them, so that the bits of
/// every number count.
fn programs(ran: &Ran) -> Vec<String> {
    ran.result
        .operations
        .iter()
        .map(|o| format!("{:?}", o.path.moves()))
        .collect()
}

/// Setup 0 of `job` run as `store` plans it, and kept in it: what the first
/// operation's plan was, and the programs.
fn kept(store: &mut SetupStore, job: &Job, models: &Models<'_>) -> (&'static str, Vec<String>) {
    let now = |m: Option<&str>| stage::keys(job, 0, m, models, &[]).map(Arc::new);
    let plans = store.plans(job.setups[0].operations.len(), None, None, &now);
    let ran = run(job, models, &plans);
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    let plan = match plans.first() {
        Some(Plan::Generate) => "generate",
        Some(Plan::Make(_)) => "make",
        Some(Plan::Relink(_)) => "relink",
        Some(Plan::Keep(_)) => "keep",
        Some(Plan::Skip) => "skip",
        None => "none",
    };
    (plan, programs(&ran))
}

/// How many of each stage the keep has handed back.
fn handed(keep: &camcraft_core::keep::Keep) -> [u64; 4] {
    ["target", "paths", "passes", "linked"].map(|what| keep.counts(what).kept)
}

/// `made` and `fresh` are the same programs, `what` saying which.
fn same(made: &[String], fresh: &[String], what: &str) {
    assert_eq!(made.len(), fresh.len(), "{what}: how many operations");
    for (i, (a, b)) in made.iter().zip(fresh).enumerate() {
        // Where they part, and a little of each from there.
        let at = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
        let from = at.saturating_sub(80);
        assert!(
            a == b,
            "{what}: operation {i} parts at byte {at} of {} and {}: kept ...{}..., afresh ...{}...",
            a.len(),
            b.len(),
            a.get(from..(at + 160).min(a.len())).unwrap_or(""),
            b.get(from..(at + 160).min(b.len())).unwrap_or(""),
        );
    }
}

/// The test of strategy `strategy`. What each run was planned as and what
/// the keep handed back for it (what it cuts, its paths, its passes, it
/// linked) is printed, a line for the strategy; changed back, every run
/// keeps the operation as linked.
fn holds(strategy: &str) {
    let (on, job) = case(strategy);
    let model = model_of(on.body());
    let models: Models<'_> = [(on.model(), &model)].into_iter().collect();
    let afresh = programs(&run(&job, &models, &[]));
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let (plan, base) = kept(&mut store, &job, &models);
    assert_eq!(plan, "make", "{strategy}");
    same(&base, &afresh, &format!("{strategy} as it is"));
    let mut all = job.clone();
    let mut changes: Vec<(&str, Job)> = Vec::new();
    for (name, set) in LATER {
        if !offered(name, &job.setups[0].operations[0]) {
            continue;
        }
        let mut one = job.clone();
        set(&mut one.setups[0].operations[0]);
        set(&mut all.setups[0].operations[0]);
        changes.push((name, one));
    }
    changes.push(("every one", all));
    let mut rows = Vec::new();
    for (name, changed) in changes {
        let before = handed(&keep);
        let (plan, made) = kept(&mut store, &changed, &models);
        let after = handed(&keep);
        let got: Vec<u64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
        same(
            &made,
            &programs(&run(&changed, &models, &[])),
            &format!("{strategy} with {name}"),
        );
        let (back, made) = kept(&mut store, &job, &models);
        same(
            &made,
            &afresh,
            &format!("{strategy} with {name} changed back"),
        );
        assert_eq!(back, "keep", "{strategy} with {name} changed back");
        rows.push(format!("{name} {plan} {got:?}"));
    }
    eprintln!("kept {strategy}: {}", rows.join(", "));
}

/// One test for each strategy, so that each says for itself what it found.
macro_rules! each_strategy {
    ($($test:ident: $strategy:expr,)*) => {
        $(
            #[test]
            #[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
            fn $test() {
                holds($strategy);
            }
        )*
        /// Every strategy has its test here.
        #[test]
        fn every_strategy_is_held() {
            let held: std::collections::BTreeSet<&str> = [$($strategy),*].into_iter().collect();
            let all: std::collections::BTreeSet<&str> = STRATEGIES.into_iter().collect();
            assert_eq!(held, all);
        }
    };
}

each_strategy! {
    parallel: "parallel",
    scallop: "scallop",
    spiral_3d: "3d-spiral",
    grain_finish: camcraft_core::job::GRAIN_FINISH,
    contour: "contour",
    ramp: "ramp",
    pencil: "pencil",
    project: "project",
    morph: "morph",
    flat: "flat",
    spiral: "spiral",
    radial: "radial",
    morphed_spiral: "morphed-spiral",
    pocket_clearing: "pocket-clearing",
    adaptive: "adaptive",
    profile: "profile",
    pocket: "pocket",
    face: "face",
    drill: "drill",
    bore: "bore",
    circular: "circular",
    thread: "thread",
    slot: "slot",
    trace: "trace",
    chamfer_2d: "chamfer-2d",
    engrave: "engrave",
    adaptive_2d: "adaptive-2d",
}
