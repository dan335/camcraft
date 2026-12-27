//! A feed changed makes no strategy's paths again (decision 0130): every
//! strategy's case, with everything on that works one feed out by another,
//! run with a keep, then with each feed, and each thing only a feed is
//! worked out from, changed alone, each run held to the bits of one made
//! afresh; and what each run made and what it handed back, counted. And, its
//! moves not fitted and not eased by the grain, a feed changed moves nothing:
//! every move goes where it went, the material after it is the same, and the
//! operation is not linked, cut or read again (decision 0131).

use std::sync::Arc;

use camcraft_engine::run::Made;
use camcraft_job::{Job, Preset, StockToLeave, StrategySpec};
use camcraft_toolpath::path::toolpath::MoveRole;

use super::cases::{self, FED_ON, FEEDS, STRATEGIES, case, with_feeds_read};
use super::*;
use crate::runs::stage;
use crate::{Models, Ran};

/// A change to a job by which a feed comes to another number, or by which it
/// is worked out, beside the operation's own feeds ([`FEEDS`]), and whether
/// it is the machine's, which only what is fed from the cut reads.
type Change = (&'static str, bool, fn(&mut Job));

/// The one of [`CHANGES`] that what the tool met is read with.
const FLUTES: &str = "the tool's flutes";

const CHANGES: [Change; 6] = [
    (FLUTES, false, |job| {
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
///   turned from the grain ([`camcraft_toolpath::path::grain`]): round the hole,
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
        let (before, cut) = (asked(&keep), cuts(&keep));
        let (plan, how, made) = kept(&mut store, &changed, &models);
        let got = (plan, how, between(before, asked(&keep)));
        same_run(
            &made,
            &run(&changed, &models, &[]),
            &format!("{strategy} with {name}"),
        );
        if programs(&made) != programs(&first) {
            moved.push(name);
        }
        // Fitted or eased by its feeds, it may go elsewhere; where it goes
        // where it went it is cut again only to read it with other flutes.
        let cut_again = cuts(&keep).0 > cut.0;
        if went(&made) == went(&first) && cut_again != (name == FLUTES) {
            wrong.push(format!(
                "{name}: cut again {cut_again}, going where it went"
            ));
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
    let op = &first.result.operations[0];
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
    // Made with a keep that holds nothing yet, and so afresh.
    let mut store = SetupStore::new(Arc::default());
    let keep = Arc::clone(store.kept_in());
    let (_, made, was) = kept(&mut store, &base, &models);
    assert_eq!(
        made,
        Made::Generated,
        "{strategy}, neither fitted nor eased"
    );
    let now = run(&changed, &models, &[]);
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

    // And so, with a keep, it is not linked, cut or read again: every feed
    // changed at once, but the flutes, which what it met is read with.
    let mut changed = base.clone();
    for (_, set) in FEEDS {
        set(&mut changed.setups[0].operations[0]);
    }
    for (_, _, set) in CHANGES.iter().filter(|(name, _, _)| *name != FLUTES) {
        set(&mut changed);
    }
    assert_eq!(cuts(&keep), (1, 0), "{strategy}: cut once");
    let (_, how, now) = kept(&mut store, &changed, &models);
    let what = format!("{strategy}, neither fitted nor eased, every feed changed");
    assert_eq!(how, Made::Replanned, "{what}");
    assert_eq!(cuts(&keep), (1, 1), "{what}: cut again");
    same_run(&now, &run(&changed, &models, &[]), &what);
    assert_ne!(programs(&was), programs(&now), "{what}");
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
    at: (&Job, usize),
    models: &Models<'_>,
    from: &[&Ran],
) -> (Ran, Asked) {
    alone(store, at, None, models, from)
}

/// As [`one_of`], or, for operation `only`, it alone.
fn alone(
    store: &mut SetupStore,
    (job, index): (&Job, usize),
    only: Option<usize>,
    models: &Models<'_>,
    from: &[&Ran],
) -> (Ran, Asked) {
    let starts: Vec<&crate::runs::stage::SetupKeys> = from.iter().map(|r| &r.keys).collect();
    let now = |m: Option<&str>| stage::keys(job, index, m, models, &starts).map(Arc::new);
    let count = job.setups[index].operations.len();
    let plans = store.plans(count, Some(FED_ON), only, &now);
    let keep = Arc::clone(store.kept_in());
    let before = asked(&keep);
    let control = camcraft_toolpath::control::Control::new(count);
    control.simulate_coarsely();
    control.read_chips();
    let ran = crate::run_setup_from(
        job,
        (index, Some(FED_ON)),
        models,
        &plans,
        (crate::LaidOut::Nothing, from),
        &control,
        &camcraft_toolpath::threads::Threads::all().unwrap(),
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
            let keep: Arc<camcraft_toolpath::keep::Keep> = Arc::default();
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
            // What is read of it too: that what it starts from passed.
            same_run(now, fresh, &format!("{what}, fitted {fitted}"));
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

/// Both setups of [`after_another`], and in the first a finish over the bowl
/// after its two clearings, smoothed, cut by the grain and its holder pulled
/// away from the stock: what works its moves out on the stock as it stands.
fn then_finished() -> (cases::On, Job) {
    let (on, mut job) = after_another(false);
    let (_, finish) = case(camcraft_job::GRAIN_FINISH);
    let finish = with_feeds_read(finish, true);
    let mut op = finish.setups[0].operations[0].clone();
    op.name = "finish".into();
    let ball = op.tool.clone().unwrap();
    job.tools.insert(ball.clone(), finish.tools[&ball].clone());
    let (_, pulled) = LATER
        .iter()
        .find(|(name, _)| *name == "holder pulled away")
        .unwrap();
    pulled(&mut op);
    job.setups[0].operations.push(op);
    (on, job)
}

/// On a setup of two clearings and a finish that is smoothed, cut by the
/// grain and keeps its holder clear, with a setup after it: whatever changes,
/// every run is the bits of one made afresh. A feed of the first clearing
/// changed, nothing is linked or cut again, in either setup. More stock left
/// by it, the finish after it, its own passes as they were, is cut again, as
/// the stock before it is another. And the first clearing run alone at
/// another feed, the two after it are put back as they were cut.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_cut_is_kept_only_over_the_stock_it_was_cut_into() {
    let (on, job) = then_finished();
    let model = model_of(on.body());
    let models: Models<'_> = [(on.model(), &model)].into_iter().collect();
    let stores = || {
        let keep: Arc<camcraft_toolpath::keep::Keep> = Arc::default();
        [SetupStore::new(Arc::clone(&keep)), SetupStore::new(keep)]
    };
    let mut kept_in = stores();
    let keep = Arc::clone(kept_in[0].kept_in());
    let [(first, _), _] = both(&mut kept_in, &job, &models);
    let finish = &first.result.operations[2];
    assert!(finish.path.len() > 20, "{:?}", finish.warnings);
    assert_eq!(cuts(&keep), (4, 0), "each cut once");
    let of = |i: usize, set: fn(&mut camcraft_job::Operation)| {
        let mut changed = job.clone();
        set(&mut changed.setups[0].operations[i]);
        changed
    };
    let against = |[(a, _), (b, _)]: &[(Ran, Asked); 2], changed: &Job, what: &str| {
        let [(x, _), (y, _)] = both(&mut stores(), changed, &models);
        same_run(a, &x, &format!("{what}: the first setup"));
        same_run(b, &y, &format!("{what}: the second setup"));
    };

    let what = "the first clearing's feed";
    let changed = of(0, |op| op.passes.feed = 1111.0);
    let now = both(&mut kept_in, &changed, &models);
    assert_eq!(cuts(&keep), (4, 3), "{what}: cut again");
    assert_ne!(programs(&now[0].0), programs(&first), "{what}");
    against(&now, &changed, what);

    let what = "the finish's feed";
    let changed = of(2, |op| op.passes.feed = 1111.0);
    let read = keep.counts("grain").made;
    assert!(read > 0, "nothing read against the grain");
    let now = both(&mut kept_in, &changed, &models);
    assert_eq!(keep.counts("grain").made, read, "{what}: read again");
    assert_ne!(programs(&now[0].0), programs(&first), "{what}");
    against(&now, &changed, what);

    // Other stock before the finish, its own passes the very same.
    let what = "more stock left by the first clearing";
    let changed = of(0, |op| op.passes.stock_to_leave.radial = 1.5);
    let now = both(&mut kept_in, &changed, &models);
    against(&now, &changed, what);
    let what = "more stock left by the second";
    let changed = of(1, |op| op.passes.stock_to_leave.axial = 0.8);
    let before = cuts(&keep);
    let now = both(&mut kept_in, &changed, &models);
    assert_eq!(now[0].0.result.operations[2].made, Made::Relinked, "{what}");
    assert!(cuts(&keep).0 >= before.0 + 2, "{what}: not cut again");
    against(&now, &changed, what);

    // The finish above reads the stock to keep its holder clear, so other
    // stock is another path. With its holder let be, it goes where it went
    // over whatever stands before it: only the name of the stock tells its
    // cut, and its reading against the grain, from the ones before.
    for by_the_grain in [false, true] {
        let what = format!("other stock under one path, by the grain {by_the_grain}");
        let mut plain = job.clone();
        let op = &mut plain.setups[0].operations[2];
        op.passes.holder = Default::default();
        op.passes.use_grain = by_the_grain;
        let [(was, _), _] = both(&mut kept_in, &plain, &models);
        plain.setups[0].operations[1].passes.stock_to_leave.axial = 0.8;
        let now = both(&mut kept_in, &plain, &models);
        let finish = |ran: &Ran| ran.result.operations[2].clone();
        let (a, b) = (finish(&was), finish(&now[0].0));
        assert_eq!(b.made, Made::Relinked, "{what}");
        assert!(a.engagement != b.engagement, "{what}: the same stock met");
        against(&now, &plain, &what);
    }

    // Back as it was, and the first alone at another feed.
    let [(as_it_was, _), _] = both(&mut kept_in, &job, &models);
    let changed = of(0, |op| op.passes.feed = 1222.0);
    let (alone, _) = alone(&mut kept_in[0], (&changed, 0), Some(0), &models, &[]);
    assert_eq!(made(&alone), [Made::Replanned, Made::Kept, Made::Kept]);
    let frames = as_it_was
        .result
        .keyframes
        .iter()
        .zip(&alone.result.keyframes);
    assert!(
        frames.skip(1).all(|(a, b)| Arc::ptr_eq(a, b)),
        "the two after it cut again"
    );
    let [(fresh, _), _] = both(&mut stores(), &changed, &models);
    same_run(&alone, &fresh, "the first alone");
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
