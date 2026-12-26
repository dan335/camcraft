//! No stage of an operation's work reads what its view of the operation
//! leaves out ([decision 0127]): every strategy's program, with each setting
//! that first reaches a later stage set well away from its default, alone
//! and all together, is the very program made with every stage given all of
//! the operation's settings ([`Control::see_whole`]).
//!
//! A fresh run gives every stage its view too, so a stage that read what its
//! view blanks would not hand back a stale answer: it would quietly make
//! another program than one made without views, which a test of kept against
//! fresh cannot see. This one can. Where it fails, a stage reads what the
//! table says it does not: the table or the stage is wrong, never the test.
//!
//! [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use camcraft_geom::topology::Body;

use super::*;
use crate::path::toolpath::MoveRole;
use cases::{FED_ON, FEEDS, LATER, STRATEGIES, case, offered, with_feeds_read};

/// The cases, which camcraft-session's tests of what is kept read too.
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod cases {
    use crate as cc;
    include!("views_cases.rs");
}

/// Each operation's moves as `job`, cut out of `body`, makes them, every
/// one as its debug text has it, so that the bits of every number count;
/// with each stage given its view, or, `whole`, all of the operation's
/// settings. What is wrong, as text.
fn programs(
    job: &Job,
    (model, body): (&str, &Body),
    whole: bool,
) -> Result<Vec<(String, usize)>, String> {
    let bodies: Bodies<'_> = [(model, body)].into_iter().collect();
    let threads = Threads::all().map_err(|e| e.to_string())?;
    let prepared = threads
        .install(|| crate::setup::prepare(job, 0, &bodies))
        .map_err(|e| e.to_string())?;
    let control = Control::new(job.setups[0].operations.len());
    control.simulate_coarsely();
    if whole {
        control.see_whole();
    }
    let result = run_prepared_planned(
        &World::alone(job, &prepared, &bodies),
        0,
        job.machine(Some(FED_ON)),
        &[],
        &control,
        &threads,
        &mut |_| {},
    )
    .map_err(|e| e.to_string())?;
    Ok(result
        .operations
        .iter()
        .map(|o| {
            let moves = o.path.moves();
            let feeds = moves.iter().filter(|m| m.role != MoveRole::Rapid).count();
            (format!("{moves:?}"), feeds)
        })
        .collect())
}

/// `job` makes the same program through the stages as with every stage
/// given everything, `what` saying which settings it was given.
fn alike(job: &Job, body: (&str, &Body), what: &str) -> Programs {
    let staged = programs(job, body, false).unwrap_or_else(|e| panic!("{what}: {e}"));
    let whole = programs(job, body, true).unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(staged.len(), whole.len(), "{what}: how many operations");
    for (i, ((a, _), (b, _))) in staged.iter().zip(&whole).enumerate() {
        // Where they part, and a little of each from there.
        let at = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
        let from = at.saturating_sub(80);
        assert!(
            a == b,
            "{what}: operation {i} parts at byte {at} of {} and {}: through the stages \
             ...{}..., given everything ...{}...",
            a.len(),
            b.len(),
            a.get(from..(at + 160).min(a.len())).unwrap_or(""),
            b.get(from..(at + 160).min(b.len())).unwrap_or(""),
        );
    }
    staged
}

/// Each operation's moves as their debug text has them, and how many feed.
type Programs = Vec<(String, usize)>;

/// The test of strategy `strategy`: its program as it is, with each later
/// setting alone, and with every one of them, is the program made without
/// views. As it is, it must feed, every one of the settings together must
/// move it, and each setting [`MOVES`] says moves it must, or the test would
/// hold nothing: a setting that moves no program holds no stage to its
/// view. What each setting moved is printed, a line for the strategy.
fn holds(strategy: &str) {
    let (on, job) = case(strategy);
    let made = on.body();
    let body = (on.model(), &made);
    let base = alike(&job, body, &format!("{strategy} as it is"));
    assert!(
        base.iter().all(|(_, feeds)| *feeds > 0),
        "{strategy} feeds nowhere as it is"
    );
    let mut all = job.clone();
    let mut moved = Vec::new();
    for (name, set) in LATER {
        if !offered(name, &job.setups[0].operations[0]) {
            continue;
        }
        let mut one = job.clone();
        let before = format!("{:?}", one.setups[0].operations[0]);
        set(&mut one.setups[0].operations[0]);
        assert_ne!(
            format!("{:?}", one.setups[0].operations[0]),
            before,
            "{strategy}: {name} is a new operation's"
        );
        if alike(&one, body, &format!("{strategy} with {name}")) != base {
            moved.push(name);
        }
        set(&mut all.setups[0].operations[0]);
    }
    let every = alike(&all, body, &format!("{strategy} with every one"));
    eprintln!(
        "moved {strategy}: {}",
        LATER
            .iter()
            .map(|(name, _)| format!(
                "{name} {}",
                if !offered(name, &job.setups[0].operations[0]) {
                    "not offered"
                } else if moved.contains(name) {
                    "yes"
                } else {
                    "no"
                }
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(
        every != base,
        "{strategy}: every setting together moves nothing"
    );
    // And with every feed set, each number worked out by another on: its
    // own paths are given none of them.
    let mut fed = with_feeds_read(job.clone(), true);
    let before = alike(&fed, body, &format!("{strategy} with its feeds read"));
    for (_, set) in FEEDS {
        set(&mut fed.setups[0].operations[0]);
    }
    let after = alike(&fed, body, &format!("{strategy} with every feed changed"));
    assert!(
        before != after,
        "{strategy}: every feed changed moves nothing"
    );
    for (name, strategies) in MOVES {
        assert!(
            !strategies.contains(&strategy) || moved.contains(&name),
            "{strategy}: {name} moves nothing"
        );
    }
}

/// For each setting in [`LATER`], the strategies whose program it moves in
/// their case here, as a run of these tests found them (2026-12-21). Where a
/// strategy is not named, the setting moved nothing of its program: most
/// often as no stage of its reads it (the leads, but for those whose own
/// passes have leads; how it goes into material, where it goes into none),
/// or as the case gives it nothing to change (the order of a single pass).
const MOVES: [(&str, &[&str]); 16] = [
    (
        "smoothing",
        &[
            "3d-spiral",
            "adaptive",
            "adaptive-2d",
            "chamfer-2d",
            "contour",
            "engrave",
            "face",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket-clearing",
            "profile",
            "project",
            "radial",
            "ramp",
            "scallop",
            "slot",
            "spiral",
            "trace",
        ],
    ),
    (
        "feed optimization",
        &[
            "chamfer-2d",
            "face",
            "flat",
            "morphed-spiral",
            "parallel",
            "pocket",
            "pocket-clearing",
            "profile",
            "radial",
            "scallop",
            "spiral",
            "trace",
        ],
    ),
    ("order", &["morphed-spiral", "parallel", "radial", "spiral"]),
    ("reverse", &["morphed-spiral", "scallop", "spiral"]),
    (
        "clearance height",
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
    ("retract height", &["engrave", "thread"]),
    (
        "retraction",
        &[
            "3d-spiral",
            "adaptive",
            "adaptive-2d",
            "bore",
            "circular",
            "contour",
            "drill",
            "engrave",
            "face",
            "grain-finish",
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
        ],
    ),
    (
        "lead radius",
        &[
            "3d-spiral",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "project",
            "radial",
            "spiral",
        ],
    ),
    ("leads", &["bore", "circular", "profile", "thread"]),
    ("entry, the first other", &["profile"]),
    (
        "entry, the second other",
        &["adaptive", "adaptive-2d", "pocket-clearing", "profile"],
    ),
    (
        "ramp angle",
        &[
            "adaptive",
            "adaptive-2d",
            "face",
            "pocket",
            "pocket-clearing",
        ],
    ),
    (
        "helix diameter",
        &["adaptive", "adaptive-2d", "pocket-clearing"],
    ),
    (
        "ramp stepdown",
        &[
            "adaptive",
            "adaptive-2d",
            "pocket",
            "pocket-clearing",
            "slot",
        ],
    ),
    (
        "holder trimmed",
        &[
            "3d-spiral",
            "adaptive",
            "contour",
            "face",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket-clearing",
            "project",
            "radial",
            "ramp",
            "scallop",
            "spiral",
        ],
    ),
    (
        "holder pulled away",
        &[
            "3d-spiral",
            "adaptive",
            "contour",
            "face",
            "flat",
            "grain-finish",
            "morph",
            "morphed-spiral",
            "parallel",
            "pencil",
            "pocket-clearing",
            "project",
            "radial",
            "ramp",
            "scallop",
            "spiral",
        ],
    ),
];

/// Every setting moves the program of some strategy, so that each holds a
/// stage to its view somewhere.
#[test]
fn every_setting_moves_some_program() {
    for (name, _) in LATER {
        assert!(
            MOVES.iter().any(|(n, s)| *n == name && !s.is_empty()),
            "{name} moves no strategy's program"
        );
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
            let all: std::collections::BTreeSet<&str> =
                super::tests_table::STRATEGIES.into_iter().collect();
            assert_eq!(held, all);
            let cased: std::collections::BTreeSet<&str> = STRATEGIES.into_iter().collect();
            assert_eq!(cased, all, "the cases");
        }
    };
}

each_strategy! {
    parallel: "parallel",
    scallop: "scallop",
    spiral_3d: "3d-spiral",
    grain_finish: crate::job::GRAIN_FINISH,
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
