//! A feed changed makes no strategy's paths again (decision 0130): every
//! strategy's case, with everything on that works one feed out by another,
//! run with a keep, then with each feed, and each thing only a feed is
//! worked out from, changed alone, each run held to the bits of one made
//! afresh; and what each run made and what it handed back, counted. And, its
//! moves not fitted and not eased by the grain, a feed changed moves nothing:
//! every move goes where it went, and the material after it is the same.

use std::sync::Arc;

use camcraft_core::job::{Job, Preset};
use camcraft_core::path::toolpath::MoveRole;
use camcraft_core::run::Made;

use super::cases::{FED_ON, FEEDS, STRATEGIES, case, with_feeds_read};
use super::*;
use crate::Models;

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
///   ground. The other finishes leave only faces along the grain or square to
///   it, which are neither with it nor against it. A clearing, a drilling, a
///   thread, a slot and an engraving are not eased (`Uses::grain`).
/// - The spindle's speed and the tool's flutes are read by that easing alone,
///   for the slowest a stretch may go before its chip is too thin:
///   `0.03 mm * speed * flutes / lead`, `lead` the share of the chip it
///   takes. At 18,000 a minute and two flutes that is 1,080 mm/min at the
///   least. A stretch goes at the share asked or at that, whichever is more,
///   and never over the feed it had.
///   - `bore` and `trace`, fed at 1,200, are nowhere eased: that slowest is
///     over 1,200 all along. So neither a lesser share nor a third flute,
///     which raises it, moves them, and a slower spindle, which lowers it,
///     does.
///   - `profile`, fed at 1,200, is eased, but everywhere to that slowest and
///     nowhere to the share, so the share moves nothing, and the flutes and
///     the spindle do.
///   - `morphed-spiral`, fed at 2,000, goes nowhere at that slowest: it is
///     either under the share, which rules, or over the feed the stretch
///     had, and at 7,777 a minute it is so still. A third flute lifts it over
///     the share somewhere.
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
fn went(ran: &crate::Ran) -> Vec<String> {
    ran.result
        .operations
        .iter()
        .flat_map(|o| o.path.moves())
        .map(|m| format!("{:?} {:?} {:?}", m.to, m.kind, m.role))
        .collect()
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
