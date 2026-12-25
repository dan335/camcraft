//! What each stage of an operation's work sees of it, held for every
//! strategy (decision 0127).

use super::*;
use crate::job::{
    Entry, FeedOptimization, GRAIN_FINISH, HolderMode, Job, Leads, Retraction, StrategySpec, Uses,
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
        ("feed", |_| WorkStage::Paths, |op| op.passes.feed += 100.0),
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
    let base = &job.setups[0].operations[0];
    let tool = job.tool_for(base).unwrap();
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
