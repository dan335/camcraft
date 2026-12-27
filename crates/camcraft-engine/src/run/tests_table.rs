//! The table of strategies, held whole (decision 0127): every strategy has
//! its row, in [`Uses`](camcraft_job::Uses) and in the run's recipe, each row
//! is its own, and the rows say what the lists the run kept by hand said.

use std::collections::BTreeSet;
use std::fmt::Debug;

use camcraft_job::{GRAIN_FINISH, HeldClear, Links};

use super::*;
use camcraft_job::testing::JOB;

/// Every strategy, by the name a job file gives it.
pub(super) const STRATEGIES: [&str; 27] = [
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

/// Which kind `shown` is of its type: its name, without what it holds.
fn kind(shown: &impl Debug) -> String {
    format!("{shown:?}")
        .chars()
        .take_while(|c| c.is_alphanumeric())
        .collect()
}

/// Every strategy has a row of the recipe, the row reports as that strategy,
/// and the settings an operation of it resolves to are that strategy's own:
/// so every kind of [`Own`](camcraft_job::Own) has a row, and the function a
/// row names is handed its own kind.
#[test]
fn every_strategy_has_a_row_that_is_its_own() {
    let job: Job = toml::from_str(JOB).unwrap();
    let base = &job.setups[0].operations[0];
    let tool = job.tool_for(base).unwrap();
    let mut owns = BTreeSet::new();
    for name in STRATEGIES {
        let mut op = base.clone();
        op.strategy = StrategySpec::named(name).unwrap();
        assert_eq!(op.strategy.name(), name);
        let resolved = op.resolve(tool, &job, None);
        let row = operation::recipe(&op.strategy);
        let own = kind(&resolved.own);
        assert_eq!(kind(&op.strategy), own, "{name} resolves to its own");
        assert_eq!(
            kind(&(row.nothing)(Some(&resolved))),
            own,
            "{name}'s row reports as it"
        );
        assert_eq!(kind(&(row.nothing)(None)), own, "{name}, without a tool");
        assert!(owns.insert(own), "{name} shares its own with another");
    }
    assert_eq!(owns.len(), STRATEGIES.len());
}

/// The rows say what the run's lists said before they were rows: which
/// strategies are over an area, which read the material a setup starts
/// from, which lay along the grain, which turn by it, and how each keeps the
/// rest of its tool clear.
#[test]
fn the_rows_say_what_the_lists_said() {
    let area = [
        "adaptive",
        "adaptive-2d",
        "pocket-clearing",
        "pocket",
        "profile",
        "contour",
        "parallel",
        "scallop",
        "3d-spiral",
        GRAIN_FINISH,
        "ramp",
        "pencil",
        "flat",
        "spiral",
        "radial",
        "morphed-spiral",
        "project",
        "morph",
    ];
    let turns = [
        "parallel",
        "radial",
        "project",
        "morph",
        "scallop",
        "contour",
        "ramp",
        "pencil",
        "spiral",
        "morphed-spiral",
    ];
    let never = ["slot", "trace", "adaptive-2d", "engrave", "thread"];
    for name in STRATEGIES {
        let spec = StrategySpec::named(name).unwrap();
        let uses = spec.uses();
        assert_eq!(uses.area, area.contains(&name), "{name}: over an area");
        assert_eq!(
            uses.from_start,
            ["adaptive", "adaptive-2d"].contains(&name),
            "{name}: from the start"
        );
        assert_eq!(uses.along_grain, name == GRAIN_FINISH, "{name}");
        assert_eq!(
            uses.turns_by_grain,
            turns.contains(&name) && spec.cuts_both_ways(),
            "{name}: turns by the grain"
        );
        assert!(!uses.feed_from_cut, "{name}: not unless asked");
        let held = if never.contains(&name) {
            HeldClear::Never
        } else if uses.links == Links::OverPart {
            HeldClear::AsAsked
        } else if ["contour", "ramp", "flat"].contains(&name) {
            HeldClear::Trimmed
        } else if ["adaptive", "pocket-clearing"].contains(&name) {
            HeldClear::Planned
        } else if name == "drill" {
            HeldClear::Skipped
        } else {
            HeldClear::Failing
        };
        assert_eq!(uses.held, held, "{name}: the rest of the tool");
        // What its own paths read of what most strategies first read when
        // linked (decision 0127): the leads of those whose leads are part
        // of their passes, the entry of those that go down their own
        // helixes or ramps, and the holder of those that plan each level
        // within the region the whole tool reaches.
        let read = uses.paths_read;
        assert_eq!(
            read.leads,
            ["profile", "pocket", "bore", "circular", "thread"].contains(&name),
            "{name}: leads"
        );
        assert_eq!(
            read.entry,
            [
                "adaptive",
                "adaptive-2d",
                "profile",
                "contour",
                "ramp",
                "slot"
            ]
            .contains(&name),
            "{name}: entry"
        );
        assert_eq!(read.holder, held == HeldClear::Planned, "{name}: holder");
    }
    assert!(
        StrategySpec::named("parallel")
            .unwrap()
            .uses()
            .turns_by_grain
    );
}
