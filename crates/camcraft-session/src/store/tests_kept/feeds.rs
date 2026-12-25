//! A feed changed makes no strategy's paths again (decision 0130): every
//! strategy's case, with everything on that works one feed out by another,
//! run with a keep, then with each feed, and each thing only a feed is
//! worked out from, changed alone, each run held to the bits of one made
//! afresh; and what each run made and what it handed back, counted. And, its
//! moves not fitted and not eased by the grain, a feed changed moves nothing:
//! every move goes where it went, and the material after it is the same.

use std::sync::Arc;

use camcraft_core::job::{Job, Preset, StockToLeave, StrategySpec};
use camcraft_core::path::toolpath::MoveRole;
use camcraft_core::run::Made;

use super::cases::{self, FED_ON, FEEDS, STRATEGIES, case, with_feeds_read};
use super::*;
use crate::{Models, Ran, stage};

/// A change to a job by which a feed comes to another number, or by which it
/// is worked out, beside the operation's own feeds ([`FEEDS`]), and whether
/// it is the machine's, which only what is fed from the cut reads.
type Change = (&'static str, bool, fn(&mut Job));

const CHANGES: [Change; 6] = [
    ("the tool's flutes", false, |job| {
        for tool in job.tools.values_mut() {
            tool.flutes = Some(tool.flutes.unwrap_or(2) + 1);
        }
    }),
    ("a preset's feed", false, |job| {
        for tool in job.tools.values_mut() {
            tool.presets =
                vec![toml::from_str::<Preset>("name = \"Oak\"\nfeed = 900.0\n").unwrap()];
        }
    }),
    ("the preset it was given its feeds from", false, |job| {
        job.setups[0].operations[0].preset = Some("Oak".into());
    }),
    ("the cutting feed by an expression", false, |job| {
        let op = &mut job.setups[0].operations[0];
        op.passes.feed = 1234.0;
        op.expressions
            .insert("passes.feed".into(), "617 * 2".into());
    }),
    ("the machine's fastest feed", true, |job| {
        job.machines.get_mut(FED_ON).unwrap().fastest_feed = Some(1900.0);
    }),
    ("the machine's top speeds", true, |job| {
        let motion = job.machines.get_mut(FED_ON).unwrap().motion.as_mut();
        motion.unwrap().top_speed = [2300.0, 1700.0, 900.0];
    }),
];

/// What a run of an operation whose feed changed is: worked out from its
/// paths handed back, its passes made and nothing else.
const FED_AGAIN: (&str, Made, Asked) = ("make", Made::Replanned, ([0, 0, 1], [1, 1, 0]));

/// The strategies whose case here each change moves the program of. The lists
/// are what a run of these tests printed (2026-12-24), so that they hold a
/// change to go on reaching the programs it reached; each was then held
/// against the code that reads the setting, which says why:
///
/// - The cutting feed, given as a number or by an expression, is every cut's:
///   all but a drilling's, which only goes down and out. The finishing feed
///   is the last finishing pass's of a contour, a pocket and a profile; a
///   bore's one finishing pass goes at the cutting feed (`round_params`).
/// - The plunge feed is every straight way down's, the ramp feed a ramp's or
///   a helix's, and the retract feed every way out's. A face, a pocket
///   clearing and a slot have no straight way down here, and only what goes
///   down a ramp or a helix has the ramp feed.
/// - The feed at corners is a cut's where it turns by more than the angle
///   given, for the strategies that may be slowed there
///   (`Uses::feed_optimization`): but not a pencil, a projection, a morph or
///   a slot here, each pass of which is straight along a ridge or the slot.
/// - The feed against the grain eases a cut where the surface it leaves is
///   turned from the grain ([`camcraft_core::path::grain`]): round the hole,
///   the bowl, a corner of an outline, or a pass that curves over open
///   ground. A pencil, a projection, a morph and a chamfer cut nothing
///   against the grain here. A parallel, a scallop, a contour and a ramp cut
///   2 to 4 mm against it, and none of that is eased or held; why has not
///   been measured. A clearing, a drilling, a thread, a slot and an engraving
///   are not eased (`Uses::grain`).
/// - The spindle's speed and the tool's flutes are read by that easing alone,
///   for the slowest a stretch may go before its chip is too thin:
///   `0.03 mm * speed * flutes / lead`, `lead` the share of the chip it
///   takes. At 18,000 a minute and two flutes that is 1,080 mm/min at the
///   least. A stretch goes at the share asked or at that, whichever is more,
///   and never over the feed it had.
///   - `bore` and `trace`, fed at 1,200, are nowhere eased: that slowest is
///     over 1,200 along all but 0.015 mm of what a bore cuts against the
///     grain and along 0.43 of a trace's 1.09 mm; why the rest is not eased
///     has not been measured. So neither a lesser share nor a third flute,
///     which raises it, moves them, and a slower spindle, which lowers it,
///     does.
///   - `profile`, fed at 1,200, is eased, but everywhere to that slowest and
///     nowhere to the share, so the share moves nothing, and the flutes and
///     the spindle do.
///   - `morphed-spiral`, fed at 2,000, goes nowhere at that slowest: it is
///     under the share, which rules, and at 7,777 a minute it is so still. A
///     third flute lifts it over the share somewhere.
///
///   For the first three [`FLOORED`] holds that it is that slowest which
///   hides the share.
/// - How fast the machine goes is read where a clearing is fed from the cut,
///   which only the adaptive clearings are.
/// - A preset moves nothing, and is in no list: it is where an operation's
///   settings came from, and only the settings are read.
const MOVES: [(&str, &[&str]); 12] = [
    (
        "cutting feed",
        &[
            "3d-spiral",
            "adaptive",
            "adaptive-2d",
            "bore",
            "chamfer-2d",
            "circular",
            "contour",
            "engrave",
            "face",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket",
            "pocket-clearing",
            "profile",
            "project",
            "radial",
            "ramp",
            "scallop",
            "slot",
            "spiral",
            "thread",
            "trace",
        ],
    ),
    ("finishing feed", &["contour", "pocket", "profile"]),
    (
        "plunge feed",
        &[
            "3d-spiral",
            "adaptive",
            "adaptive-2d",
            "bore",
            "chamfer-2d",
            "circular",
            "contour",
            "drill",
            "engrave",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket",
            "profile",
            "project",
            "radial",
            "ramp",
            "scallop",
            "spiral",
            "thread",
            "trace",
        ],
    ),
    (
        "ramp feed",
        &[
            "adaptive",
            "adaptive-2d",
            "face",
            "pocket",
            "pocket-clearing",
            "slot",
        ],
    ),
    (
        "retract feed",
        &[
            "3d-spiral",
            "adaptive",
            "adaptive-2d",
            "bore",
            "chamfer-2d",
            "circular",
            "contour",
            "drill",
            "engrave",
            "face",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket",
            "pocket-clearing",
            "profile",
            "project",
            "radial",
            "ramp",
            "scallop",
            "slot",
            "spiral",
            "thread",
            "trace",
        ],
    ),
    (
        "corner feed",
        &[
            "chamfer-2d",
            "contour",
            "face",
            "flat",
            "morphed-spiral",
            "parallel",
            "pocket",
            "pocket-clearing",
            "profile",
            "radial",
            "ramp",
            "scallop",
            "spiral",
            "trace",
        ],
    ),
    (
        "feed against the grain",
        &[
            "3d-spiral",
            "circular",
            "flat",
            "grain-finish",
            "morphed-spiral",
            "radial",
            "spiral",
        ],
    ),
    (
        "spindle speed",
        &[
            "3d-spiral",
            "bore",
            "circular",
            "flat",
            "grain-finish",
            "profile",
            "radial",
            "spiral",
            "trace",
        ],
    ),
    (
        "the tool's flutes",
        &[
            "3d-spiral",
            "circular",
            "flat",
            "grain-finish",
            "morphed-spiral",
            "profile",
            "radial",
            "spiral",
        ],
    ),
    (
        "the cutting feed by an expression",
        &[
            "3d-spiral",
            "adaptive",
            "adaptive-2d",
            "bore",
            "chamfer-2d",
            "circular",
            "contour",
            "engrave",
            "face",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket",
            "pocket-clearing",
            "profile",
            "project",
            "radial",
            "ramp",
            "scallop",
            "slot",
            "spiral",
            "thread",
            "trace",
        ],
    ),
    ("the machine's fastest feed", &["adaptive", "adaptive-2d"]),
    ("the machine's top speeds", &["adaptive", "adaptive-2d"]),
];

/// The strategies whose feed against the grain moves nothing here only
/// because the slowest a stretch may go hides it (see [`MOVES`]).
const FLOORED: [&str; 3] = ["bore", "profile", "trace"];

/// The test of strategy `strategy`.
fn holds(strategy: &str) {
    let (on, job) = case(strategy);
    let model = model_of(on.body());
    let models: Models<'_> = [(on.model(), &model)].into_iter().collect();
    let read = strategy.starts_with("adaptive");
    let (mut wrong, mut moved) = (Vec::new(), Vec::new());

    let base = with_feeds_read(job.clone(), true);
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let (_, made, first) = kept(&mut store, &base, &models);
    assert_eq!(made, Made::Generated, "{strategy} as it is");
    let feeds = FEEDS.iter().map(|&(name, set)| {
        let mut one = base.clone();
        set(&mut one.setups[0].operations[0]);
        (name, false, one)
    });
    let others = CHANGES.iter().map(|&(name, machines, set)| {
        let mut one = base.clone();
        set(&mut one);
        (name, machines, one)
    });
    for (name, machines, changed) in feeds.chain(others).collect::<Vec<_>>() {
        // The finishing feed of a strategy that has no finishing passes.
        if changed == base {
            continue;
        }
        let before = asked(&keep);
        let (plan, how, made) = kept(&mut store, &changed, &models);
        let got = (plan, how, between(before, asked(&keep)));
        same(
            &made,
            &programs(&run(&changed, &models, &[])),
            &format!("{strategy} with {name}"),
        );
        if made != first {
            moved.push(name);
        }
        let expected = if machines && !read {
            // Not its to read: the operation as it was linked.
            ("keep", Made::Kept, ([0; 3], [0; 3]))
        } else {
            FED_AGAIN
        };
        if got != expected {
            wrong.push(format!("{name}: {got:?}, not {expected:?}"));
        }
    }
    eprintln!("moved {strategy}: {}", moved.join(", "));
    // What the lists of `MOVES` are explained by: the ways its moves go, and
    // what easing did, in millimetres.
    let ran = run(&base, &models, &[]);
    let op = &ran.result.operations[0];
    let of = |role| op.path.moves().iter().filter(|m| m.role == role).count();
    eprintln!(
        "read {strategy}: {} plunges, {} ramps, {} retracts; against the grain, eased, held: {:?}",
        of(MoveRole::Plunge),
        of(MoveRole::Ramp),
        of(MoveRole::Retract),
        op.grain_eased.map(|e| (e.against, e.eased, e.held)),
    );
    assert!(wrong.is_empty(), "{strategy}:\n{}", wrong.join("\n"));
    for (name, strategies) in MOVES {
        assert!(
            !strategies.contains(&strategy) || moved.contains(&name),
            "{strategy}: {name} moves nothing"
        );
    }
    if FLOORED.contains(&strategy) {
        // With the flutes not known no stretch has a slowest, and the share
        // rules.
        let mut unknown = base.clone();
        for tool in unknown.tools.values_mut() {
            tool.flutes = None;
        }
        let mut less = unknown.clone();
        less.setups[0].operations[0].passes.against_grain_feed = 35.0;
        assert_ne!(
            programs(&run(&unknown, &models, &[])),
            programs(&run(&less, &models, &[])),
            "{strategy}: the feed against the grain moves nothing with no slowest feed either"
        );
    }

    // Neither fitted nor eased, every one of them at once goes where it went.
    let base = with_feeds_read(job, false);
    let mut changed = base.clone();
    for (_, set) in FEEDS {
        set(&mut changed.setups[0].operations[0]);
    }
    for (_, _, set) in CHANGES {
        set(&mut changed);
    }
    let (was, now) = (run(&base, &models, &[]), run(&changed, &models, &[]));
    assert_ne!(
        programs(&was),
        programs(&now),
        "{strategy}: no feed changed"
    );
    assert_eq!(went(&was), went(&now), "{strategy}: a feed moved it");
    assert!(
        was.result.keyframes == now.result.keyframes,
        "{strategy}: a feed changed the material left"
    );
}

/// Where every move of a run goes and how, but for how fast: as debug text,
/// so that the bits of every number count.
fn went(ran: &Ran) -> Vec<String> {
    ran.result
        .operations
        .iter()
        .flat_map(|o| o.path.moves())
        .map(|m| format!("{:?} {:?} {:?}", m.to, m.kind, m.role))
        .collect()
}

/// What a later clearing and a later setup read of an operation whose feed
/// changed (decision 0130): the bowl cleared fed from the cut, what that left
/// cleared closer with a smaller tool after it, and a second setup, starting
/// from the first, clearing the same bowl to size. Each leaves half a
/// millimetre or more, over the floor and the walls, for the next to cut.
fn after_another(fitted: bool) -> (cases::On, Job) {
    let left = |leave| StockToLeave {
        radial: leave,
        axial: leave,
    };
    let (on, job) = case("adaptive");
    let mut job = with_feeds_read(job, false);
    job.setups[0].operations[0].passes.smoothing = fitted;
    job.setups[0].operations[0].passes.stock_to_leave = left(1.0);
    let mut smaller = job.tools["rough"].clone();
    smaller.diameter = 3.0;
    smaller.number = 7;
    job.tools.insert("smaller".into(), smaller);
    let mut rest = job.setups[0].operations[0].clone();
    rest.name = "rest".into();
    rest.tool = Some("smaller".into());
    rest.passes.stepover = 1.0;
    rest.passes.stepdown = Some(2.0);
    rest.passes.smoothing = false;
    rest.passes.stock_to_leave = left(0.5);
    if let StrategySpec::Adaptive { rest_machining, .. } = &mut rest.strategy {
        *rest_machining = true;
    }
    job.setups[0].operations.push(rest.clone());
    let mut again = job.setups[0].clone();
    again.name = "again".into();
    again.starts_from = Some(job.setups[0].name.clone());
    rest.name = "closer".into();
    rest.passes.stock_to_leave = Default::default();
    if let StrategySpec::Adaptive { rest_machining, .. } = &mut rest.strategy {
        *rest_machining = false;
    }
    again.operations = vec![rest];
    job.setups.push(again);
    (on, job)
}

/// Both setups of `job` run, the first as `stores` plan it and the second
/// from what it left, and kept: each run, and what each setup's keep was
/// asked for it.
fn both(stores: &mut [SetupStore; 2], job: &Job, models: &Models<'_>) -> [(Ran, Asked); 2] {
    let first = one_of(&mut stores[0], (job, 0), models, &[]);
    let second = one_of(&mut stores[1], (job, 1), models, &[&first.0]);
    [first, second]
}

/// Setup `index` of `job` run from `from` as `store` plans it, and kept.
fn one_of(
    store: &mut SetupStore,
    (job, index): (&Job, usize),
    models: &Models<'_>,
    from: &[&Ran],
) -> (Ran, Asked) {
    let starts: Vec<&crate::stage::SetupKeys> = from.iter().map(|r| &r.keys).collect();
    let now = |m: Option<&str>| stage::keys(job, index, m, models, &starts).map(Arc::new);
    let count = job.setups[index].operations.len();
    let plans = store.plans(count, Some(FED_ON), None, &now);
    let keep = Arc::clone(store.kept_in());
    let before = asked(&keep);
    let ran = crate::run_setup_from(
        job,
        (index, Some(FED_ON)),
        models,
        &plans,
        (crate::LaidOut::Nothing, from),
        &camcraft_core::control::Control::new(count),
        &camcraft_core::threads::Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap();
    store.keep(&Arc::new(ran.keys.clone()), &ran.result);
    (ran, between(before, asked(&keep)))
}

/// How each operation of a run came to be.
fn made(ran: &Ran) -> Vec<Made> {
    ran.result.operations.iter().map(|o| o.made).collect()
}

/// A clearing whose feeds changed, its moves not fitted, leaves the material
/// it left: the clearing of what it left after it has its passes handed back
/// and is linked again, and a setup that starts from theirs is kept as it was
/// cut, its checks read again. Fitted, moves are fitted by their feeds, so
/// both are worked out again. Each run is the bits of one made afresh.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_feed_changed_reaches_what_comes_after_only_where_moves_are_fitted() {
    for fitted in [false, true] {
        let (on, job) = after_another(fitted);
        let model = model_of(on.body());
        let models: Models<'_> = [(on.model(), &model)].into_iter().collect();
        let stores = || {
            let keep: Arc<camcraft_core::keep::Keep> = Arc::default();
            [SetupStore::new(Arc::clone(&keep)), SetupStore::new(keep)]
        };
        let mut kept_in = stores();
        let [(first, _), (second, _)] = both(&mut kept_in, &job, &models);
        // A case too small to tell anything is told from a failure.
        for (which, op) in [
            ("the first setup's rest", &first.result.operations[1]),
            ("the second setup", &second.result.operations[0]),
        ] {
            let moves = op.path.len();
            eprintln!("fitted {fitted}: {which} makes {moves} moves");
            assert!(
                moves > 20,
                "too small a case, fitted {fitted}: {which} makes {moves} moves: {:?}",
                op.warnings
            );
        }

        let mut changed = job.clone();
        let op = &mut changed.setups[0].operations[0];
        for (_, set) in FEEDS {
            set(op);
        }
        let [(first_now, asked_first), (second_now, asked_second)] =
            both(&mut kept_in, &changed, &models);
        let [(first_fresh, _), (second_fresh, _)] = both(&mut stores(), &changed, &models);
        for (what, now, fresh) in [
            ("the first setup", &first_now, &first_fresh),
            ("the second setup", &second_now, &second_fresh),
        ] {
            same(
                &programs(now),
                &programs(fresh),
                &format!("{what}, fitted {fitted}"),
            );
            assert!(
                now.result.keyframes == fresh.result.keyframes,
                "{what}, fitted {fitted}: the material left"
            );
            // What is read of it too: that what it starts from passed.
            assert_eq!(
                format!("{:?}", now.checks),
                format!("{:?}", fresh.checks),
                "{what}, fitted {fitted}: its checks"
            );
        }
        assert_ne!(programs(&first), programs(&first_now), "the feed changed");
        if fitted {
            assert_eq!(made(&first_now), [Made::Replanned, Made::Generated]);
            assert_eq!(asked_first, ([0, 1, 2], [2, 1, 0]));
            assert_eq!(made(&second_now), [Made::Generated]);
            assert_eq!(asked_second, ([1, 1, 1], [0, 0, 0]));
        } else {
            assert_eq!(made(&first_now), [Made::Replanned, Made::Relinked]);
            assert_eq!(asked_first, FED_AGAIN.2);
            assert_eq!(made(&second_now), [Made::Kept]);
            assert_eq!(asked_second, ([0; 3], [0; 3]));
        }
    }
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
