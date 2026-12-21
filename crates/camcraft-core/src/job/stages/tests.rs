//! What each stage of an operation's work sees of it, held for every
//! strategy (decision 0127).

use super::*;
use crate::job::{FeedOptimization, GRAIN_FINISH, HolderMode, Job, Retraction, StrategySpec};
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

/// A setting by name, the stage it first reaches, and a change to it.
type Setting = (&'static str, WorkStage, fn(&mut Operation));

/// Every setting that first reaches a stage after the paths, and a few
/// that reach the paths.
fn settings() -> Vec<Setting> {
    vec![
        ("stepover", WorkStage::Paths, |op| op.passes.stepover *= 1.5),
        ("feed", WorkStage::Paths, |op| op.passes.feed += 100.0),
        ("safe distance", WorkStage::Paths, |op| {
            op.linking.safe_distance += 1.0;
        }),
        ("holder", WorkStage::Paths, |op| {
            op.passes.holder.mode = HolderMode::Trim;
        }),
        ("order", WorkStage::Passes, |op| {
            op.linking.reorder = !op.linking.reorder;
        }),
        ("reverse", WorkStage::Passes, |op| {
            op.linking.allow_reverse = !op.linking.allow_reverse;
        }),
        ("smoothing", WorkStage::Passes, |op| {
            op.passes.smoothing = !op.passes.smoothing;
        }),
        ("smoothing tolerance", WorkStage::Passes, |op| {
            op.passes.smoothing_tolerance = Some(0.123);
        }),
        ("feed optimization", WorkStage::Passes, |op| {
            op.passes.feed_optimization = match op.passes.feed_optimization {
                Some(_) => None,
                None => Some(FeedOptimization::default()),
            };
        }),
        ("clearance height", WorkStage::Linked, |op| {
            op.heights.clearance.offset += 3.0;
        }),
        ("retract height", WorkStage::Linked, |op| {
            op.heights.retract.offset += 3.0;
        }),
        ("retraction", WorkStage::Linked, |op| {
            op.linking.retraction = match op.linking.retraction {
                Retraction::Minimum => Retraction::Full,
                Retraction::Full => Retraction::Minimum,
            };
        }),
    ]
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
