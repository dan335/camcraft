//! No stage of an operation's work reads what its view of the operation
//! leaves out ([decision 0127]): every strategy's program, with each setting
//! that first reaches a later stage set well away from its default, alone
//! and all together, is the very program made with every stage given all of
//! the operation's settings ([`World::seen_whole`]).
//!
//! A fresh run gives every stage its view too, so a stage that read what its
//! view blanks would not hand back a stale answer: it would quietly make
//! another program than one made without views, which a test of kept against
//! fresh cannot see. This one can. Where it fails, a stage reads what the
//! table says it does not: the table or the stage is wrong, never the test.
//!
//! The last stage, the passes linked and cut into the stock ([decision
//! 0131]), is given no view: its key is written from all it is given. So
//! that a setting its key leaves out is found here too, every run through
//! the stages of one strategy asks for it of one keep, which hands back what
//! was cut with other settings wherever the key is the same, while every
//! stage before it is made afresh. The passes' reading against the grain,
//! keyed the same way, is held with it. And beside the moves, what the operation
//! reports, what its tool met and the stock it left are compared.
//!
//! [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md
//! [decision 0131]: ../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md

use camcraft_geom::topology::Body;

use super::*;
use camcraft_job::HolderMode;
use camcraft_job::entries::{self, Entry, Kind, LeftOut};
use camcraft_job::settings::{at, put};
use camcraft_toolpath::keep::{Keep, Writer};
use camcraft_toolpath::path::toolpath::MoveRole;
use toml::{Table, Value};

use cases::{FED_ON, FEEDS, LATER, STRATEGIES, case, offered, with_feeds_read};

/// The cases, which camcraft-session's tests of what is kept read too.
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod cases {
    use crate as cc;
    include!("views_cases.rs");
}

/// What one strategy's runs through the stages keep their cuts in.
#[derive(Default)]
struct Cuts {
    keep: Arc<Keep>,
    /// How many runs have asked, so that each has keys of its own for the
    /// stages before.
    runs: std::cell::Cell<usize>,
}

impl Cuts {
    /// The stages of the next run's one operation: no key but its cut's is
    /// one any other run has.
    fn next(&self) -> Stages {
        self.runs.set(self.runs.get() + 1);
        let key = |what| Writer::new(what).count(self.runs.get()).done();
        Stages {
            keep: Arc::clone(&self.keep),
            world: Writer::new("the case's part").done(),
            target: key("target"),
            paths: key("paths"),
            passes: key("passes"),
        }
    }
}

/// Each operation's moves as `job`, cut out of `body`, makes them, every
/// one as its debug text has it, so that the bits of every number count, and
/// after them what else it came to; with each stage given its view and the
/// last asked of `cuts`, or, with none, all of the operation's settings and
/// everything made. What is wrong, as text.
fn programs(
    job: &Job,
    (model, body): (&str, &Body),
    cuts: Option<&Cuts>,
) -> Result<Programs, String> {
    let bodies: Bodies<'_> = [(model, body)].into_iter().collect();
    let threads = Threads::all().map_err(|e| e.to_string())?;
    let prepared = threads
        .install(|| crate::setup::prepare(job, 0, &bodies))
        .map_err(|e| e.to_string())?;
    let control = Control::new(job.setups[0].operations.len());
    control.read_chips();
    // On a large stock's grid the pocket clearing's retraction moves nothing.
    if job.setups[0].operations[0].strategy.name() == "pocket-clearing" {
        control.simulate_less_finely();
    } else {
        control.simulate_coarsely();
    }
    let stages = cuts.map(Cuts::next);
    let world = match &stages {
        Some(s) => World::new(Arc::clone(&s.keep), s.world, job, &prepared, &bodies),
        None => World::alone(job, &prepared, &bodies).seen_whole(),
    };
    let plans: Vec<Plan> = stages.into_iter().map(Plan::Make).collect();
    let result = run_prepared_planned(
        &world,
        0,
        job.spec(FED_ON),
        &plans,
        &control,
        &threads,
        &mut |_| {},
    )
    .map_err(|e| e.to_string())?;
    let left = result.keyframes.iter().skip(1);
    Ok(result
        .operations
        .iter()
        .zip(left)
        .map(|(o, left)| {
            let moves = o.path.moves();
            let feeds = moves.iter().filter(|m| m.role != MoveRole::Rapid).count();
            let heights = (o.clearance_z, o.stood_z);
            let rest = (&o.links, &o.sim, &o.contacts, &o.plunges, &o.warnings);
            Program {
                moves: format!("{moves:?}"),
                rest: format!("{rest:?} {heights:?}"),
                met: o.engagement.clone(),
                left: Arc::clone(left),
                feeds,
            }
        })
        .collect())
}

/// `job` makes the same program through the stages, its cut asked of `cuts`,
/// as with every stage given everything, `what` saying which settings it was
/// given.
fn alike(job: &Job, body: (&str, &Body), cuts: &Cuts, what: &str) -> Programs {
    let staged = programs(job, body, Some(cuts)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let whole = programs(job, body, None).unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(staged.len(), whole.len(), "{what}: how many operations");
    let texts = |p: &Programs| -> Vec<String> {
        p.iter()
            .map(|p| format!("{} and {}", p.moves, p.rest))
            .collect()
    };
    for (i, (a, b)) in staged.iter().zip(&whole).enumerate() {
        assert!(a.met.is_some(), "{what}: operation {i}: nothing read");
        assert!(a.met == b.met, "{what}: operation {i}: what its tool met");
        assert!(a.left == b.left, "{what}: operation {i}: the stock it left");
    }
    for (i, (a, b)) in texts(&staged).iter().zip(&texts(&whole)).enumerate() {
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

/// What each operation made.
type Programs = Vec<Program>;

/// What one operation made, as debug text.
struct Program {
    moves: String,
    /// What it reports.
    rest: String,
    /// What its tool met, and the stock it left: compared as they are, being
    /// too long to show.
    met: Option<Arc<camcraft_toolpath::load::Engagement>>,
    left: Arc<PackedStock>,
    /// How many of its moves feed.
    feeds: usize,
}

/// Whether two programs' moves are the same.
fn same_moves(a: &Programs, b: &Programs) -> bool {
    a.iter().map(|p| &p.moves).eq(b.iter().map(|p| &p.moves))
}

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
    let cuts = Cuts::default();
    let base = alike(&job, body, &cuts, &format!("{strategy} as it is"));
    assert!(
        base.iter().all(|p| p.feeds > 0),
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
        let with = alike(&one, body, &cuts, &format!("{strategy} with {name}"));
        if !same_moves(&with, &base) {
            moved.push(name);
        }
        set(&mut all.setups[0].operations[0]);
    }
    let every = alike(&all, body, &cuts, &format!("{strategy} with every one"));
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
        !same_moves(&every, &base),
        "{strategy}: every setting together moves nothing"
    );
    // And with every feed set, each number worked out by another on: its
    // own paths are given none of them.
    let mut fed = with_feeds_read(job.clone(), true);
    let before = alike(
        &fed,
        body,
        &cuts,
        &format!("{strategy} with its feeds read"),
    );
    for (_, set) in FEEDS {
        set(&mut fed.setups[0].operations[0]);
    }
    let after = alike(
        &fed,
        body,
        &cuts,
        &format!("{strategy} with every feed changed"),
    );
    assert!(
        !same_moves(&before, &after),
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

/// A value for the setting of `entry` that `now`, what an operation has
/// there, is not: none for a group, whose settings are each given.
fn another(entry: &Entry, now: Option<&Value>) -> Option<Value> {
    Some(match entry.kind {
        Kind::Number(..) => match now.and_then(Value::as_float) {
            Some(x) => Value::Float(1.5 * x + 0.3),
            None if entry.path == "passes.finishing.passes" => Value::Integer(2),
            None => Value::Float(0.3),
        },
        Kind::Choice(names) => {
            let left_out = match entry.left_out {
                LeftOut::Is(entries::Value::Name(n)) => Some(n),
                _ => None,
            };
            let now = now.and_then(Value::as_str).or(left_out);
            Value::String(names.iter().find(|n| now != Some(**n))?.to_string())
        }
        Kind::Switch => Value::Boolean(!now.and_then(Value::as_bool).unwrap_or(false)),
        _ => return None,
    })
}

/// What the entries say an operation does not read ([`Operation::unread`],
/// decision 0144) it does not: each strategy's program is the same, move for
/// move, with every such setting given at once. How the shaft and the holder
/// are kept clear is given by itself, as the links between the cuts are made
/// by it whatever the strategy: the cuts are the same. Every strategy has
/// something it does not read.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn what_is_told_unread_changes_nothing() {
    for strategy in STRATEGIES {
        let (on, job) = case(strategy);
        let made = on.body();
        let made_with = |job: &Job, what: &str| {
            programs(job, (on.model(), &made), None).unwrap_or_else(|e| panic!("{what}: {e}"))
        };
        let base = made_with(&job, strategy);
        let op = &job.setups[0].operations[0];
        let had = Table::try_from(op).unwrap();
        let (mut given, mut holding) = (had.clone(), None);
        for e in entries::all().filter(|e| e.of.has(strategy) && e.path != "passes.holder.mode") {
            // Faces to machine are refused, not read past.
            if e.reads(op) || e.path.starts_with("surfaces") {
                continue;
            }
            if let Some(v) = another(e, at(&had, e.path)) {
                put(&mut given, e.path, Some(v));
            }
        }
        for mode in [HolderMode::Trim, HolderMode::PullAway, HolderMode::Fail] {
            let mut held = op.clone();
            held.passes.holder.mode = mode;
            if held
                .unread()
                .iter()
                .any(|e| e.path.starts_with("passes.holder"))
            {
                holding = Some(held);
                break;
            }
        }
        // Each told group is read as a whole.
        let with = |op: Operation, what: &str| {
            let mut job = job.clone();
            job.setups[0].operations[0] = op;
            made_with(&job, what)
        };
        let given: Operation =
            (Value::Table(given).try_into()).unwrap_or_else(|e| panic!("{strategy}: {e}"));
        assert!(!given.unread().is_empty(), "{strategy} reads everything");
        let told: Vec<&str> = given.unread().iter().map(|e| e.path).collect();
        eprintln!("{strategy} does not read: {}", told.join(", "));
        let same = with(given, &format!("{strategy} given {told:?}"));
        assert!(
            same_moves(&same, &base),
            "{strategy} moved by one of {told:?}"
        );
        if let Some(held) = holding {
            let same = with(held, &format!("{strategy} held clear"));
            let cuts = |p: &Programs| -> Vec<Vec<String>> {
                p.iter()
                    .map(|p| {
                        let moves = p.moves.split("Move {");
                        moves
                            .filter(|m| m.contains("role: Cut"))
                            .map(Into::into)
                            .collect()
                    })
                    .collect()
            };
            assert!(cuts(&same) == cuts(&base), "{strategy}'s cuts held clear");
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
