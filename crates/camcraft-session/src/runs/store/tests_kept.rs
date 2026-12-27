//! What a run hands back from the keep is what a run made afresh makes, bit
//! for bit, on every strategy (decision 0127): its case run with a keep,
//! then with each setting that first reaches a stage after its strategy's
//! own paths changed, alone and all together, then changed back, each run
//! with the same keep and held to the run of the same job with none. And
//! that it is handed back: what each run was planned as, what the keep made
//! for it and what it handed back are held to where the setting first
//! reaches ([`reaches`]), so a run that makes everything afresh fails.
//!
//! The test of the stages' views (camcraft-engine's `run::tests_views`) holds
//! that no stage reads what the operation it is given leaves out; this holds
//! that no stage reads what its key leaves out, by whatever way it reads it:
//! the operation's own settings read outside the view (`machine_shapes` and
//! `grain_shapes` of the operation as it is, its picks, boundary, outline,
//! surfaces and heights), the job, the machine, the material. Where it
//! fails, a key leaves out what its stage reads: the key is wrong, never the
//! test.

use std::sync::Arc;

use camcraft_engine::run::{Made, Plan};
use camcraft_geom::topology::Body;
use camcraft_job::Job;
use camcraft_toolpath::threads::Threads;

use super::*;
use crate::runs::stage;
use crate::{Model, Models, Ran, run_setup_watched};

mod feeds;

/// The cases, the very ones camcraft-engine's test of the views runs.
#[allow(dead_code)] // Each reader of it reads its own part.
mod cases {
    use camcraft_engine as cc;
    include!("../../../../camcraft-engine/src/run/views_cases.rs");
}
use cases::{FED_ON, LATER, STRATEGIES, case, offered};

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

/// The machine a case is run for: the one it is fed on, or none.
fn machine(job: &Job) -> Option<&str> {
    job.machines.contains_key(FED_ON).then_some(FED_ON)
}

/// Setup 0 of `job` run for its machine with `models`, as `plans` say, what
/// the tool meets read, its material on a coarser grid, on which a run costs
/// a fraction: but for the circular pocket's, whose feed against the grain
/// moves nothing on it.
fn run(job: &Job, models: &Models<'_>, plans: &[Plan]) -> Ran {
    let control = camcraft_toolpath::control::Control::new(job.setups[0].operations.len());
    control.read_chips();
    if job.setups[0].operations[0].strategy.name() != "circular" {
        control.simulate_coarsely();
    }
    run_setup_watched(
        job,
        0,
        machine(job),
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
/// operation's plan was, how it came to be, and the run.
fn kept(store: &mut SetupStore, job: &Job, models: &Models<'_>) -> (&'static str, Made, Ran) {
    let now = |m: Option<&str>| stage::keys(job, 0, m, models, &[]).map(Arc::new);
    let plans = store.plans(job.setups[0].operations.len(), machine(job), None, &now);
    let ran = run(job, models, &plans);
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    let plan = match plans.first() {
        Some(Plan::Generate) => "generate",
        Some(Plan::Make(_)) => "make",
        Some(Plan::Relink(..)) => "relink",
        Some(Plan::Keep(_)) => "keep",
        Some(Plan::Skip) => "skip",
        None => "none",
    };
    (plan, ran.result.operations[0].made, ran)
}

/// How often the keep was asked for an operation's target, its paths and its
/// passes: how many of each it made, and how many it handed back. Passes a
/// run links again are taken from it without being counted.
type Asked = ([u64; 3], [u64; 3]);

/// What `keep` has been asked for so far.
fn asked(keep: &camcraft_toolpath::keep::Keep) -> Asked {
    let counts = ["target", "paths", "passes"].map(|what| keep.counts(what));
    (counts.map(|c| c.made), counts.map(|c| c.kept))
}

/// How often `keep` was asked for an operation linked and cut (decision
/// 0131): how often it was made, and how often handed back.
fn cuts(keep: &camcraft_toolpath::keep::Keep) -> (u64, u64) {
    let counts = keep.counts("cut");
    (counts.made, counts.kept)
}

/// What was asked between `before` and `after`.
fn between(before: Asked, after: Asked) -> Asked {
    let less = |a: [u64; 3], b: [u64; 3]| std::array::from_fn(|i| a[i] - b[i]);
    (less(after.0, before.0), less(after.1, before.1))
}

/// What a changed setting first reaches, given what the runs before it in
/// the test left in the keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reaches {
    /// The linking: its passes are handed back, and nothing is made.
    Linked,
    /// Its passes: what it cuts and its paths are handed back.
    Passes,
    /// Its own paths read it, so everything is made again.
    Paths,
    /// The one exception: a setting its own paths do not read that makes
    /// them again all the same. The holder kept clear where it was not adds
    /// the machine's nose to the tool kept off the fixtures, which a
    /// strategy's paths read by way of the machine, so the key of every
    /// strategy's paths holds whether it is there (decision 0127, 4). What
    /// it cuts is handed back.
    PathsByTheNose,
}

impl Reaches {
    /// What the run is planned as, how it says its operation came to be, and
    /// what the keep is asked for it.
    fn expected(self) -> (&'static str, Made, Asked) {
        match self {
            Reaches::Linked => ("relink", Made::Relinked, ([0, 0, 0], [0, 0, 0])),
            Reaches::Passes => ("make", Made::Replanned, ([0, 0, 1], [1, 1, 0])),
            Reaches::Paths => ("make", Made::Generated, ([1, 1, 1], [0, 0, 0])),
            Reaches::PathsByTheNose => ("make", Made::Generated, ([0, 1, 1], [1, 0, 0])),
        }
    }
}

/// What setting `name` of [`LATER`], or every one of them together, first
/// reaches in `strategy`. Written out here, not read from the strategy's row
/// or the operation's views, so that one of those wrong is found.
fn reaches(strategy: &str, name: &str) -> Reaches {
    let leads = matches!(
        strategy,
        "profile" | "pocket" | "bore" | "circular" | "thread"
    );
    let entry = matches!(
        strategy,
        "adaptive" | "adaptive-2d" | "profile" | "contour" | "ramp" | "slot"
    );
    let holder = matches!(strategy, "adaptive" | "pocket-clearing");
    // How far its smoothing may move its paths is room they keep.
    let smoothing = matches!(strategy, "adaptive" | "adaptive-2d");
    let paths_where = |read| {
        if read {
            Reaches::Paths
        } else {
            Reaches::Linked
        }
    };
    match name {
        "smoothing" if smoothing => Reaches::Paths,
        "smoothing" | "feed optimization" | "order" | "reverse" => Reaches::Passes,
        "clearance height" | "retract height" | "retraction" => Reaches::Linked,
        "lead radius" | "leads" => paths_where(leads),
        "entry, the first other"
        | "entry, the second other"
        | "ramp angle"
        | "helix diameter"
        | "ramp stepdown" => paths_where(entry),
        // From off, which only this one of the settings is.
        "holder trimmed" if !holder => Reaches::PathsByTheNose,
        "holder trimmed" => Reaches::Paths,
        // The nose was there for the run before it with the holder trimmed,
        // whose passes these are where its paths do not read the holder.
        "holder pulled away" => paths_where(holder),
        // The holder as the run before left it, pulled away, so those paths
        // are handed back unless they read another of the settings.
        "every one" if leads || entry => Reaches::Paths,
        "every one" => Reaches::Passes,
        _ => panic!("{name}: say what it first reaches"),
    }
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

/// `made` and `fresh`, runs of one job, are the same in all that is read of
/// them, `what` saying which: the programs, what each operation reports, warns
/// of and met, the stock after each and what it is called, and the checks.
/// Only how each came to be is left out.
fn same_run(made: &Ran, fresh: &Ran, what: &str) {
    same(&programs(made), &programs(fresh), what);
    let (a, b) = (&made.result, &fresh.result);
    for (x, y) in a.operations.iter().zip(&b.operations) {
        let who = format!("{what}: {}", y.name);
        assert_eq!(x.path, y.path, "{who}'s passes");
        assert!(y.engagement.is_some(), "{who}: nothing read");
        assert!(x.engagement == y.engagement, "{who}: what the tool met");
        assert_eq!(x.plunges, y.plunges, "{who}: its plunges");
        let read = |op: &camcraft_engine::run::OperationResult| {
            let mut op = op.clone();
            op.path = Arc::default();
            op.planned = None;
            op.engagement = None;
            op.made = Made::Generated;
            format!("{op:?}")
        };
        assert_eq!(read(x), read(y), "{who}: its report");
    }
    assert!(
        a.keyframes == b.keyframes,
        "{what}: the stock after each operation"
    );
    assert_eq!(a.named, b.named, "{what}: what the stock is called");
    assert_eq!(a.verify, b.verify, "{what}: verified");
    assert_eq!(made.warnings, fresh.warnings, "{what}: warnings");
    assert_eq!(
        format!("{:?} {:?}", made.checks, made.cards),
        format!("{:?} {:?}", fresh.checks, fresh.cards),
        "{what}: its checks and scorecards"
    );
}

/// The test of strategy `strategy`: every run the bits of one made afresh,
/// and planned, made and handed back as [`reaches`] says; changed back,
/// every run keeps the operation as linked and makes nothing. All that is
/// not as it says is told at once.
fn holds(strategy: &str) {
    let (on, job) = case(strategy);
    let model = model_of(on.body());
    let models: Models<'_> = [(on.model(), &model)].into_iter().collect();
    let afresh = run(&job, &models, &[]);
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let (plan, made, base) = kept(&mut store, &job, &models);
    assert_eq!(
        (plan, made, asked(&keep)),
        Reaches::Paths.expected(),
        "{strategy} as it is"
    );
    same_run(&base, &afresh, &format!("{strategy} as it is"));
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
    let mut wrong = Vec::new();
    for (name, changed) in changes {
        let before = asked(&keep);
        let (plan, how, made) = kept(&mut store, &changed, &models);
        let got = (plan, how, between(before, asked(&keep)));
        same_run(
            &made,
            &run(&changed, &models, &[]),
            &format!("{strategy} with {name}"),
        );
        let reaches = reaches(strategy, name);
        if got != reaches.expected() {
            wrong.push(format!(
                "{name} reaches {reaches:?}: {got:?}, not {:?}",
                reaches.expected()
            ));
        }
        let before = asked(&keep);
        let (plan, how, made) = kept(&mut store, &job, &models);
        same_run(
            &made,
            &afresh,
            &format!("{strategy} with {name} changed back"),
        );
        let got = (plan, how, between(before, asked(&keep)).0);
        if got != ("keep", Made::Kept, [0; 3]) {
            wrong.push(format!("{name} changed back: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{strategy}:\n{}", wrong.join("\n"));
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
    grain_finish: camcraft_job::GRAIN_FINISH,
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
