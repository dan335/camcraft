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

use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;

use super::tests::{
    FLOOR, FLOOR_EDGES, HOLE_WALL, OUTLINE, RIM, flush_stock, picks_at, slotted_block, vbit, vee,
};
use super::tests_bowl::bowl;
use super::tests_grain_finish::job as grain_job;
use super::tests_surfaces::{on_ridges, ridges};
use super::*;
use crate::job::{
    Entry, FeedOptimization, FixtureDef, Height, HeightRef, Holder, HolderClearance, HolderMode,
    HolderSegment, Leads, Linking, Retraction, StockSpec, Tabs, ToolKind,
};
use crate::path::toolpath::MoveRole;
use crate::testing::JOB;

/// What a case is cut out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    /// A plate with two ridges on it, a clamp between them at its far end.
    Ridges,
    /// A block with a slot in its top.
    Slotted,
    /// A plate with a hole through it.
    Plate,
    /// That plate in a sheet, cut out of it, the layout's tabs holding it.
    Sheet,
    /// A bowl, its floor 10 mm below its rim.
    Bowl,
}

impl On {
    fn body(self) -> Body {
        match self {
            On::Ridges => ridges(),
            On::Slotted => slotted_block(),
            On::Plate | On::Sheet => Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 48)),
            On::Bowl => bowl(),
        }
    }

    /// The name its job gives the model.
    fn model(self) -> &'static str {
        match self {
            On::Bowl => "bowl",
            On::Ridges | On::Slotted | On::Plate | On::Sheet => "dome",
        }
    }
}

/// `JOB`'s tool `name` made `diameter` across, with a shank 4 mm wider than
/// it from `flutes` up and a holder 30 mm across 20 mm above its tip: so
/// that, with flutes shorter than the ridges are high, how the rest of the
/// tool is kept clear changes where it can go.
fn held(job: &Job, name: &str, flutes: f64) -> ToolSpec {
    let tool = &job.tools[name];
    ToolSpec {
        flute_length: Some(flutes),
        shoulder_length: Some(flutes),
        shank_diameter: Some(tool.diameter + 4.0),
        stickout: Some(20.0),
        holder: Some(Holder {
            name: "test holder".into(),
            segments: vec![HolderSegment::cylinder(30.0, 20.0)],
        }),
        ..tool.clone()
    }
}

/// The job a case of `strategy` runs, and what it is cut out of: one
/// operation of the strategy, set up as that strategy's own tests set it up.
fn case(strategy: &str) -> (On, Job) {
    let on = match strategy {
        "slot" | "engrave" | "trace" | "chamfer-2d" | "pocket" | "adaptive-2d" => On::Slotted,
        "drill" | "bore" | "circular" | "thread" => On::Plate,
        "profile" => On::Sheet,
        crate::job::GRAIN_FINISH => On::Bowl,
        _ => On::Ridges,
    };
    let body = on.body();
    if on == On::Bowl {
        // The grain finish lays its lines along the stock's grain over a
        // part ringed round its middle, and refuses any other: its own
        // tests' bowl, the ball's flutes shorter than the bowl is deep.
        let mut job = grain_job(r#"material = { kind = "hardwood", grain = "y" }"#);
        let tool = held(&job, "ball", 3.0);
        job.tools.insert("ball".into(), tool);
        return (on, job);
    }
    if on == On::Ridges {
        // The ridges all machined, with the 4 mm ball; those that clear,
        // and a flat finish, with the 6 mm flat. Each tool's flutes are
        // shorter than the ridges are high, and a clamp stands between them.
        let mut job = on_ridges(strategy, false);
        for name in ["rough", "finish"] {
            let tool = held(&job, name, 0.8);
            job.tools.insert(name.into(), tool);
        }
        job.setups[0].fixtures.push(
            toml::from_str::<FixtureDef>(
                "name = \"clamp\"\nshape = \"box\"\nsize = [3.0, 3.0]\n\
                 x = { from = \"at\", coordinate = 0.0 }\ny = { from = \"max\", offset = -2.0 }\n\
                 top = { ref = \"stock-top\", offset = 3.0 }\nclearance = 1.0\n",
            )
            .unwrap(),
        );
        let op = &mut job.setups[0].operations[0];
        if matches!(strategy, "flat" | "pocket-clearing" | "adaptive" | "face") {
            op.tool = Some("rough".into());
            op.passes.stepdown = Some(1.0);
            op.passes.stepover = 2.5;
        }
        // Those that go down by levels, a stepdown apart.
        if matches!(strategy, "contour" | "ramp") {
            op.passes.stepdown = Some(1.0);
        }
        return (on, job);
    }
    let mut job: Job = if strategy == "chamfer-2d" {
        flush_stock()
    } else {
        toml::from_str(JOB).unwrap()
    };
    job.setups[0].operations.clear();
    let small = ToolSpec {
        diameter: 4.0,
        ..job.tools["rough"].clone()
    };
    job.tools.insert("small".into(), small);
    job.tools.insert("vee".into(), vee());
    job.tools.insert("vbit".into(), vbit());
    job.tools.insert(
        "drill".into(),
        toml::from_str::<ToolSpec>("kind = \"drill\"\ndiameter = 8.0\nnumber = 3\n").unwrap(),
    );
    job.tools.insert(
        "mill".into(),
        ToolSpec {
            kind: ToolKind::ThreadMill,
            diameter: 5.0,
            pitch: Some(1.0),
            number: 4,
            flute_length: Some(1.0),
            shoulder_length: Some(8.0),
            shank_diameter: Some(6.0),
            ..ToolSpec::default()
        },
    );
    let mut op = Operation::new("op", StrategySpec::named(strategy).unwrap());
    op.passes.feed = 1200.0;
    let (tool, faces, edges): (&str, &[[f64; 3]], &[[f64; 3]]) = match strategy {
        "slot" => ("rough", &[], &FLOOR_EDGES),
        "engrave" => ("vee", &[], &RIM),
        "trace" | "chamfer-2d" => ("vbit", &[], &OUTLINE),
        "pocket" | "adaptive-2d" => ("small", &[FLOOR], &[]),
        "drill" => ("drill", &[], &[[4.0, 0.0, 5.0]]),
        "bore" | "circular" => ("rough", &[HOLE_WALL], &[]),
        "thread" => ("mill", &[HOLE_WALL], &[]),
        _ => ("rough", &[], &[]),
    };
    op.tool = Some(tool.into());
    op.selection = picks_at(&body, faces, edges);
    match &mut op.strategy {
        StrategySpec::Trace { axial_offset, .. } => *axial_offset = -0.5,
        StrategySpec::Chamfer2d {
            width, clearance, ..
        } => (*width, *clearance) = (1.0, 0.6),
        StrategySpec::Thread {
            pitch,
            pitch_diameter_offset,
            ..
        } => (*pitch, *pitch_diameter_offset) = (1.0, 0.4),
        _ => {}
    }
    match strategy {
        "bore" | "circular" => op.passes.stepover = 5.7,
        "pocket" | "adaptive-2d" => op.passes.stepdown = Some(2.0),
        "profile" => {
            op.passes.stepdown = Some(2.0);
            job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
                models: vec![],
                margin: [10.0, 10.0, 0.0],
                below: 0.0,
            };
            job.layouts[0].tabs = Some(
                toml::from_str::<Tabs>("width = 4.0\nheight = 2.0\nspacing = 30.0\n").unwrap(),
            );
        }
        _ => {}
    }
    job.setups[0].operations.push(op);
    (on, job)
}

/// A setting that first reaches a stage after the strategy's own paths, set
/// well away from its default ([`Operation::seen_by`]).
type Later = (&'static str, fn(&mut Operation));

/// The first of `choices` that is not `now`.
fn other<T: PartialEq + Copy>(now: T, choices: &[T]) -> T {
    *choices.iter().find(|c| **c != now).unwrap()
}

/// The entries an operation can be asked to go into material by, the one it
/// has first where it has one.
const ENTRIES: [Option<Entry>; 3] = [Some(Entry::Ramp), Some(Entry::Plunge), Some(Entry::Helix)];

/// Every setting the views leave out of a stage before the last, each set
/// otherwise than the new operation of its strategy has it.
const LATER: [Later; 16] = [
    ("smoothing", |op| {
        op.passes.smoothing = true;
        op.passes.smoothing_tolerance = Some(0.03);
    }),
    ("feed optimization", |op| {
        op.passes.feed_optimization = Some(FeedOptimization {
            max_directional_change: 25.0,
            reduced_feed_radius: Some(2.5),
            reduced_feed_distance: Some(1.5),
            reduced_feed: Some(400.0),
            only_inner_corners: false,
        });
    }),
    ("order", |op| {
        op.linking.reorder = !Linking::default().reorder
    }),
    ("reverse", |op| {
        op.linking.allow_reverse = !Linking::default().allow_reverse;
    }),
    ("clearance height", |op| {
        op.heights.clearance = Height {
            reference: HeightRef::StockTop,
            offset: 17.0,
        };
    }),
    ("retract height", |op| {
        op.heights.retract = Height {
            reference: HeightRef::StockTop,
            offset: 4.5,
        };
    }),
    ("retraction", |op| {
        op.linking.retraction = other(
            op.linking.retraction,
            &[Retraction::Full, Retraction::Minimum],
        );
    }),
    ("lead radius", |op| op.linking.lead_radius = Some(1.7)),
    ("leads", |op| {
        op.linking.leads = Some(Leads {
            radius: Some(1.3),
            sweep: 60.0,
            straight: Some(0.6),
            vertical: Some(0.9),
        });
    }),
    ("entry, the first other", |op| {
        op.linking.entry = other(op.linking.entry, &ENTRIES);
    }),
    ("entry, the second other", |op| {
        let first = other(op.linking.entry, &ENTRIES);
        let rest: Vec<_> = ENTRIES.into_iter().filter(|e| *e != first).collect();
        op.linking.entry = other(op.linking.entry, &rest);
    }),
    ("ramp angle", |op| op.linking.ramp_angle = 7.0),
    ("helix diameter", |op| op.linking.helix_diameter = Some(2.6)),
    ("ramp stepdown", |op| op.linking.ramp_stepdown = Some(0.4)),
    ("holder trimmed", |op| {
        op.passes.holder = HolderClearance {
            mode: HolderMode::Trim,
            shank_clearance: 0.8,
            holder_clearance: 2.5,
        };
    }),
    ("holder pulled away", |op| {
        op.passes.holder = HolderClearance {
            mode: HolderMode::PullAway,
            shank_clearance: 1.2,
            holder_clearance: 3.0,
        };
    }),
];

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
    if whole {
        control.see_whole();
    }
    let result = run_prepared_planned(
        &World::alone(job, &prepared, &bodies),
        0,
        job.machine(job.first_machine(0)),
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
fn alike(job: &Job, body: (&str, &Body), what: &str) {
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
}

/// The test of strategy `strategy`: its program as it is, with each later
/// setting alone, and with every one of them, is the program made without
/// views. As it is, it must cut, or the test would hold nothing.
fn holds(strategy: &str) {
    let (on, job) = case(strategy);
    let made = on.body();
    let body = (on.model(), &made);
    let base = programs(&job, body, false).unwrap_or_else(|e| panic!("{strategy}: {e}"));
    assert!(
        base.iter().all(|(_, feeds)| *feeds > 0),
        "{strategy} feeds nowhere as it is"
    );
    alike(&job, body, &format!("{strategy} as it is"));
    let mut all = job.clone();
    for (name, set) in LATER {
        let mut one = job.clone();
        let before = format!("{:?}", one.setups[0].operations[0]);
        set(&mut one.setups[0].operations[0]);
        assert_ne!(
            format!("{:?}", one.setups[0].operations[0]),
            before,
            "{strategy}: {name} is a new operation's"
        );
        alike(&one, body, &format!("{strategy} with {name}"));
        set(&mut all.setups[0].operations[0]);
    }
    alike(&all, body, &format!("{strategy} with every one"));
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
