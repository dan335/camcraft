//! What each stage of an operation's work sees of it, held for every
//! strategy (decision 0127).

use super::*;
use crate::job::{
    Entry, FeedOptimization, Finishing, GRAIN_FINISH, HolderMode, Job, Leads, Machine, Retraction,
    StrategySpec, ToolSpec, Uses,
};
use crate::testing::JOB;

/// Every strategy, by the name a job file gives it.
const STRATEGIES: [&str; 27] = [
    "parallel",
    "scallop",
    "3d-spiral",
    GRAIN_FINISH,
    "contour",
    "ramp",
    "pencil",
    "project",
    "morph",
    "flat",
    "spiral",
    "radial",
    "morphed-spiral",
    "pocket-clearing",
    "adaptive",
    "profile",
    "pocket",
    "face",
    "drill",
    "bore",
    "circular",
    "thread",
    "slot",
    "trace",
    "chamfer-2d",
    "engrave",
    "adaptive-2d",
];

/// A setting by name, the stage it first reaches for a strategy of its
/// row, and a change to it.
type Setting = (&'static str, fn(Uses) -> WorkStage, fn(&mut Operation));

/// The paths where `read`, else the links.
fn paths_if(read: bool) -> WorkStage {
    paths_or(read, WorkStage::Linked)
}

/// The paths where `read`, else `later`.
fn paths_or(read: bool, later: WorkStage) -> WorkStage {
    if read { WorkStage::Paths } else { later }
}

/// Every setting that first reaches a stage after the paths, and a few
/// that reach the paths.
fn settings() -> Vec<Setting> {
    vec![
        (
            "stepover",
            |_| WorkStage::Paths,
            |op| op.passes.stepover *= 1.5,
        ),
        ("feed", |_| WorkStage::Passes, |op| op.passes.feed += 100.0),
        (
            "spindle speed",
            |_| WorkStage::Passes,
            |op| op.passes.rpm = Some(op.passes.rpm.unwrap_or(1000) + 7),
        ),
        (
            "finishing feed",
            |_| WorkStage::Passes,
            |op| {
                op.passes.finishing = op.passes.finishing.map(|f| Finishing {
                    feed: Some(f.feed.unwrap_or(500.0) + 50.0),
                    ..f
                });
            },
        ),
        (
            "finishing passes",
            |_| WorkStage::Paths,
            |op| {
                op.passes.finishing = op.passes.finishing.map(|f| Finishing {
                    passes: Some(f.passes.unwrap_or(1) + 1),
                    ..f
                });
            },
        ),
        (
            "plunge feed",
            |_| WorkStage::Passes,
            |op| op.linking.plunge_feed += 10.0,
        ),
        (
            "retract feed",
            |_| WorkStage::Passes,
            |op| op.linking.retract_feed += 10.0,
        ),
        (
            "ramp feed",
            |_| WorkStage::Passes,
            |op| op.linking.ramp_feed = Some(op.linking.ramp_feed.unwrap_or(400.0) + 10.0),
        ),
        (
            "against-grain feed",
            |_| WorkStage::Passes,
            |op| op.passes.against_grain_feed -= 5.0,
        ),
        (
            "use grain direction",
            |_| WorkStage::Paths,
            |op| op.passes.use_grain = !op.passes.use_grain,
        ),
        // How a setting is worked out, not what it comes to.
        (
            "a feed's expression",
            |_| WorkStage::Passes,
            |op| {
                op.expressions
                    .insert("passes.feed".into(), "tool_feed * 2".into());
            },
        ),
        (
            "preset",
            |_| WorkStage::Passes,
            |op| op.preset = Some("Oak".into()),
        ),
        (
            "safe distance",
            |_| WorkStage::Paths,
            |op| {
                op.linking.safe_distance += 1.0;
            },
        ),
        (
            "holder",
            |u| paths_if(u.paths_read.holder),
            |op| {
                op.passes.holder.mode = HolderMode::Trim;
            },
        ),
        (
            "holder clearance",
            |u| paths_if(u.paths_read.holder),
            |op| {
                op.passes.holder.shank_clearance += 0.5;
                op.passes.holder.holder_clearance += 0.5;
            },
        ),
        (
            "lead radius",
            |u| paths_if(u.paths_read.leads),
            |op| {
                op.linking.lead_radius = Some(op.linking.lead_radius.unwrap_or(1.0) + 1.0);
            },
        ),
        (
            "leads",
            |u| paths_if(u.paths_read.leads),
            |op| {
                op.linking.leads = match op.linking.leads {
                    Some(_) => None,
                    None => Some(Leads::default()),
                };
            },
        ),
        (
            "entry",
            |u| paths_if(u.paths_read.entry),
            |op| {
                op.linking.entry = Some(match op.linking.entry {
                    Some(Entry::Ramp) => Entry::Helix,
                    _ => Entry::Ramp,
                });
            },
        ),
        (
            "helix diameter",
            |u| paths_if(u.paths_read.entry),
            |op| {
                op.linking.helix_diameter = Some(op.linking.helix_diameter.unwrap_or(3.0) + 1.0);
            },
        ),
        (
            "ramp angle",
            |u| paths_if(u.paths_read.entry),
            |op| {
                op.linking.ramp_angle += 1.0;
            },
        ),
        (
            "ramp stepdown",
            |u| paths_if(u.paths_read.entry),
            |op| {
                op.linking.ramp_stepdown = Some(op.linking.ramp_stepdown.unwrap_or(1.0) + 0.5);
            },
        ),
        (
            "order",
            |_| WorkStage::Passes,
            |op| {
                op.linking.reorder = !op.linking.reorder;
            },
        ),
        (
            "reverse",
            |_| WorkStage::Passes,
            |op| {
                op.linking.allow_reverse = !op.linking.allow_reverse;
            },
        ),
        (
            "smoothing",
            |u| paths_or(u.paths_read.smoothing, WorkStage::Passes),
            |op| {
                op.passes.smoothing = !op.passes.smoothing;
            },
        ),
        (
            "smoothing tolerance",
            |u| paths_or(u.paths_read.smoothing, WorkStage::Passes),
            |op| {
                op.passes.smoothing_tolerance = Some(0.123);
            },
        ),
        (
            "feed optimization",
            |_| WorkStage::Passes,
            |op| {
                op.passes.feed_optimization = match op.passes.feed_optimization {
                    Some(_) => None,
                    None => Some(FeedOptimization::default()),
                };
            },
        ),
        (
            "clearance height",
            |_| WorkStage::Linked,
            |op| {
                op.heights.clearance.offset += 3.0;
            },
        ),
        (
            "retract height",
            |_| WorkStage::Linked,
            |op| {
                op.heights.retract.offset += 3.0;
            },
        ),
        (
            "retraction",
            |_| WorkStage::Linked,
            |op| {
                op.linking.retraction = match op.linking.retraction {
                    Retraction::Minimum => Retraction::Full,
                    Retraction::Full => Retraction::Minimum,
                };
            },
        ),
    ]
}

/// The adaptive clearings' own paths read the smoothing, as they keep clear of
/// the stock by as far as it may move a pass; no other strategy's do.
#[test]
fn only_the_adaptive_clearings_paths_read_the_smoothing() {
    for name in STRATEGIES {
        let uses = StrategySpec::named(name).unwrap().uses();
        assert_eq!(
            uses.paths_read.smoothing,
            name.starts_with("adaptive"),
            "{name}"
        );
    }
}

/// A setting changed is seen by the stage it first reaches and every one
/// after, and by none before: neither the operation as an earlier stage
/// sees it, which that stage's key is written from, nor what its settings
/// come to as that stage sees them, which is all its work is given. So what
/// is kept of an earlier stage stands, and cannot have read the setting.
/// For every strategy, with smoothing and feed optimization off and on.
#[test]
fn a_setting_is_seen_from_the_stage_it_first_reaches_and_by_none_before() {
    let job: Job = toml::from_str(JOB).unwrap();
    let base = {
        let mut op = job.setups[0].operations[0].clone();
        op.passes.finishing = Some(Finishing::default());
        op
    };
    let tool = job.tool_for(&base).unwrap();
    for name in STRATEGIES {
        for finer in [false, true] {
            let mut op = base.clone();
            op.strategy = StrategySpec::named(name).unwrap();
            if finer {
                op.passes.smoothing = true;
                op.passes.feed_optimization = Some(FeedOptimization::default());
                op.linking.reorder = true;
                op.linking.allow_reverse = true;
            }
            let resolved = op.resolve(tool, &job, None);
            assert_eq!(
                op.seen_by(WorkStage::Linked),
                op,
                "{name}: linked sees it all"
            );
            assert_eq!(resolved.seen_by(WorkStage::Linked), resolved, "{name}");
            for (setting, first, change) in settings() {
                let first = first(op.strategy.uses());
                let mut changed = op.clone();
                change(&mut changed);
                assert_ne!(op, changed, "{setting} was changed");
                let resolved_changed = changed.resolve(tool, &job, None);
                for stage in WorkStage::ALL {
                    let sees = stage >= first;
                    assert_eq!(
                        op.seen_by(stage) != changed.seen_by(stage),
                        sees,
                        "{name}: {setting}, as {stage:?} sees the operation"
                    );
                    if !sees {
                        assert_eq!(
                            resolved.seen_by(stage),
                            resolved_changed.seen_by(stage),
                            "{name}: {setting} reaches what {stage:?} is given"
                        );
                    }
                }
            }
        }
    }
}

/// A strategy's own paths are given nothing of how fast the tool turns, how
/// many flutes it has or what its presets say, nor of how fast the machine
/// goes: only whether it says how it moves, and what holds a tool on it.
#[test]
fn the_paths_see_no_speed_of_the_tool_or_the_machine() {
    let tool: ToolSpec = toml::from_str(
        "kind = \"bullnose\"\ndiameter = 6.0\ncorner = 1.0\nnumber = 1\nrpm = 18000\nflutes = 2\n\
         flute_length = 20.0\nstickout = 30.0\n\
         presets = [{ name = \"Oak\", feed = 1000.0, rpm = 16000 }]\n",
    )
    .unwrap();
    let shaping = tool.as_shaping();
    let edits: [fn(&mut ToolSpec); 4] = [
        |t| t.rpm += 1,
        |t| t.flutes = Some(3),
        |t| t.presets[0].feed = Some(1.0),
        |t| t.presets[0].name.push('x'),
    ];
    for edit in edits {
        let mut other = tool.clone();
        edit(&mut other);
        assert_ne!(tool.as_cut(), other.as_cut());
        assert_eq!(shaping, other.as_shaping());
    }
    let mut wider = tool.clone();
    wider.diameter = 8.0;
    assert_ne!(shaping, wider.as_shaping());

    let machine: Machine = toml::from_str(
        "post = \"grbl\"\nfastest_feed = 3000.0\nnose = [{ diameter = 32.0, length = 20.0 }]\n\
         max_rpm = 24000\n[motion]\ntop_speed = [5000.0, 5000.0, 2000.0]\n\
         acceleration = [700.0, 700.0, 300.0]\njunction_deviation = 0.006\n",
    )
    .unwrap();
    let shaping = machine.as_shaping();
    let edits: [fn(&mut Machine); 4] = [
        |m| m.fastest_feed = None,
        |m| m.motion.as_mut().unwrap().top_speed[0] = 1.0,
        |m| m.motion.as_mut().unwrap().acceleration[2] = 1.0,
        |m| m.max_rpm = None,
    ];
    for edit in edits {
        let mut other = machine.clone();
        edit(&mut other);
        assert_eq!(shaping, other.as_shaping());
    }
    let edits: [fn(&mut Machine); 3] = [
        |m| m.motion = None,
        |m| m.nose[0].length += 1.0,
        |m| m.holders = true,
    ];
    for edit in edits {
        let mut other = machine.clone();
        edit(&mut other);
        assert_ne!(shaping, other.as_shaping());
    }
}
