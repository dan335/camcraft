//! CC120: a tool that says it does not cut at its centre
//! ([`ToolSpec::centre_cutting`]) taken straight down into material, which
//! breaks it ([decision 0083]). It fails, as the program cannot be run as
//! written.
//!
//! It reads the path as the run made it, against the material as the run
//! cut it ([`camcraft_toolpath::load::plunges`]): a move straight down into the
//! air, or into what an earlier operation cleared, is no plunge into
//! material. Where the run did not read it, every move straight down is
//! taken to be into material, and the finding says so. A tool that cuts at
//! its centre, or does not say, is not checked.
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use camcraft_engine::run::OperationResult;
use camcraft_job::{Entry, Resolved, ToolSpec};
use camcraft_toolpath::path::toolpath::{MoveRole, PLUNGE_RATIO, starting_at};
use glam::DVec3;

use crate::checks::{Finding, Level};
use camcraft_job::say::Lengths;

/// CC120 of an operation as the run made it, `made`, cut with `tool`;
/// `tolerance` the job's, the least material counted. None where the tool
/// does not say it cannot cut at its center.
pub(crate) fn finding(
    tool: &ToolSpec,
    made: &OperationResult,
    tolerance: f64,
    u: Lengths,
) -> Option<Finding> {
    if tool.centre_cutting != Some(false) {
        return None;
    }
    let (straight_down, into, assumed) = match made.plunges.as_deref() {
        Some(read) => {
            let into: Vec<(usize, DVec3, f64)> = read
                .into
                .iter()
                .filter(|p| p.depth > tolerance)
                .map(|p| (p.at, p.to, p.depth))
                .collect();
            (read.straight_down, into, false)
        }
        None => {
            let all = straight_down(made);
            (all.len() as u64, all, true)
        }
    };
    let Some(&(at, to, _)) = into.first() else {
        let message = if straight_down == 0 {
            "The tool does not cut at its center, and never goes straight down.".to_string()
        } else {
            let s = if straight_down == 1 { "" } else { "s" };
            format!(
                "The tool does not cut at its center, and goes straight down {straight_down} \
                 time{s}, each into air or what was cut before."
            )
        };
        return Some(Finding {
            level: Level::Pass,
            code: "CC120",
            message,
            detail: String::new(),
            at_move: None,
        });
    };
    let n = into.len();
    let times = if n == 1 {
        "once".to_string()
    } else {
        format!("{n} times")
    };
    let how_far = if assumed {
        "The run did not read the stock, so each move straight down is taken to be into it."
            .to_string()
    } else {
        let deepest = into.iter().map(|p| p.2).fold(0.0, f64::max);
        format!("It goes up to {} into the stock.", u.len(deepest, 2))
    };
    Some(Finding {
        level: Level::Fail,
        code: "CC120",
        message: format!(
            "This operation goes straight down into the stock {times}, first at {}, with a tool \
             that does not cut at its center. That breaks the tool. {how_far} Do not run this \
             program.",
            u.xyz(to)
        ),
        detail: made
            .resolved
            .as_ref()
            .map_or_else(String::new, what_to_change),
        at_move: Some(at),
    })
}

/// What to change, for an operation its run resolved as `r`: its entry,
/// where its strategy offers a helix or a ramp and it asks for neither; room
/// for one, where it does and found none; and where it offers neither, the
/// material cleared first.
fn what_to_change(r: &Resolved) -> String {
    let offered = r.uses.entries;
    let ramps = offered
        .iter()
        .any(|e| matches!(e, Entry::Helix | Entry::Ramp));
    let center = "or cut with a tool that cuts at its center";
    match r.linking.entry {
        Some(Entry::Plunge) if ramps => {
            format!("Enter by helix or ramp (Entry & travel, Entry), {center}.")
        }
        Some(_) if ramps => format!(
            "Where it went straight down, no helix or ramp had room. Clear room there first \
             with a smaller tool, {center}."
        ),
        _ => format!(
            "This operation has no helix or ramp entry. Clear the stock there first with one \
             that enters by helix or ramp, {center}."
        ),
    }
}

/// Every move of `made`'s path but a rapid that goes down more steeply than
/// a plunge: each by its index, where it ends, and how far down it goes.
fn straight_down(made: &OperationResult) -> Vec<(usize, DVec3, f64)> {
    let moves = made.path.moves();
    let Some(first) = moves.first() else {
        return Vec::new();
    };
    starting_at(first.to, moves)
        .enumerate()
        .filter(|(_, (from, m))| {
            let drop = from.z - m.to.z;
            m.role != MoveRole::Rapid && drop > 0.0 && drop > m.flat_length(*from) * PLUNGE_RATIO
        })
        .map(|(i, (from, m))| (i, m.to, from.z - m.to.z))
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::test_support::{run_reading_chips_less_finely, run_small, small_job};
    use crate::{Models, load_job_model};
    use camcraft_job::{Job, Operation, StrategySpec};
    use camcraft_toolpath::load::plunges::{Plunged, Plunges};
    use camcraft_toolpath::path::toolpath::Toolpath;
    use glam::dvec3;
    use std::path::Path;
    use std::sync::Arc;

    /// The small job, its tool saying `centre_cutting`.
    fn small(centre_cutting: Option<bool>) -> Job {
        let mut job = small_job();
        for t in job.tools.values_mut() {
            t.centre_cutting = centre_cutting;
        }
        job
    }

    /// CC120 of the small job's run's operation, as `read` says it went
    /// straight down, its tool saying `centre_cutting`.
    fn of(centre_cutting: Option<bool>, read: Option<Plunges>) -> Option<Finding> {
        let job = small(centre_cutting);
        let op = &job.setups[0].operations[0];
        let mut made = run_small().result.operations[0].clone();
        made.plunges = read.map(Arc::new);
        finding(job.tool_for(op).unwrap(), &made, job.tolerance, Lengths::MM)
    }

    /// A tool that cuts at its centre, or does not say, is not checked; one
    /// that does not, whose run read no plunge into material, passes; one
    /// read going into material fails, at the move, saying where; and
    /// material thinner than the tolerance is not counted.
    #[test]
    fn a_plunge_into_material_fails_with_a_tool_that_cannot_plunge() {
        let none = Plunges::default();
        assert!(of(None, Some(none.clone())).is_none());
        assert!(of(Some(true), Some(none.clone())).is_none());
        let passed = of(Some(false), Some(none)).unwrap();
        assert_eq!((passed.code, passed.level), ("CC120", Level::Pass));
        let into = |depth: f64| Plunges {
            straight_down: 4,
            into: vec![Plunged {
                at: 7,
                to: dvec3(10.0, -5.0, -3.0),
                depth,
            }],
        };
        let failed = of(Some(false), Some(into(2.0))).unwrap();
        assert_eq!(failed.level, Level::Fail);
        assert_eq!(failed.at_move, Some(7));
        assert_eq!(
            failed.message,
            "This operation goes straight down into the stock once, first at X10.000 Y-5.000 \
             Z-3.000, with a tool that does not cut at its center. That breaks the tool. It goes \
             up to 2.00 mm into the stock. Do not run this program."
        );
        // Parallel finishing has no entry to change.
        assert!(
            failed
                .detail
                .starts_with("This operation has no helix or ramp entry")
        );
        let thin = of(Some(false), Some(into(0.02))).unwrap();
        assert_eq!(thin.level, Level::Pass);
        assert!(
            thin.message
                .ends_with("each into air or what was cut before.")
        );
    }

    /// Where the run did not read the material, every move straight down
    /// is taken to be into it, and the failure says so; a path with none
    /// passes.
    #[test]
    fn where_the_run_did_not_read_every_plunge_is_taken_into_material() {
        let job = small(Some(false));
        let op = &job.setups[0].operations[0];
        let spec = job.tool_for(op).unwrap();
        let mut made = run_small().result.operations[0].clone();
        made.plunges = None;
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
        path.feed_to(dvec3(0.0, 0.0, -1.0), MoveRole::Plunge, 300.0)
            .unwrap();
        path.feed_to(dvec3(20.0, 0.0, -1.0), MoveRole::Cut, 1000.0)
            .unwrap();
        made.path = Arc::new(path);
        let failed = finding(spec, &made, job.tolerance, Lengths::MM).unwrap();
        assert_eq!((failed.level, failed.at_move), (Level::Fail, Some(1)));
        assert!(failed.message.contains("The run did not read the stock"));
        let mut level = Toolpath::new();
        level.rapid_to(dvec3(0.0, 0.0, 5.0)).unwrap();
        level
            .feed_to(dvec3(20.0, 0.0, 4.0), MoveRole::Ramp, 300.0)
            .unwrap();
        made.path = Arc::new(level);
        let passed = finding(spec, &made, job.tolerance, Lengths::MM).unwrap();
        assert_eq!(passed.level, Level::Pass);
        assert!(passed.message.ends_with("never goes straight down."));
    }

    /// What to change follows what the operation offers: an entry asked to
    /// plunge is told to helix or ramp; one that helixes already, that no
    /// helix had room; one with no entry, to clear the material first.
    #[test]
    fn what_to_change_follows_the_entries_offered() {
        let said = |op: &Operation| {
            what_to_change(&op.resolve(&ToolSpec::default(), &Job::default(), None))
        };
        let mut op = Operation::new("a", StrategySpec::named("adaptive").unwrap());
        op.linking.entry = Some(Entry::Plunge);
        assert!(said(&op).starts_with("Enter by helix or ramp"));
        op.linking.entry = None;
        assert!(said(&op).starts_with("Where it went straight down, no helix"));
        let contour = Operation::new("c", StrategySpec::named("contour").unwrap());
        assert!(said(&contour).starts_with("This operation has no helix"));
    }

    /// A run reads the plunges of an operation whose tool says it does not
    /// cut at its centre, and the checks fail it only where they went into
    /// material; its tool not saying, nothing is read.
    #[test]
    fn a_run_reads_where_a_tool_that_cannot_plunge_went_down() {
        let job = small(Some(false));
        let model = load_job_model(Path::new("."), &job.models[0], job.tolerance).unwrap();
        let models: Models<'_> = [(job.models[0].name.as_str(), &model)]
            .into_iter()
            .collect();
        let ran = run_reading_chips_less_finely(&job, &models);
        let made = &ran.result.operations[0];
        let read = made.plunges.as_deref().unwrap();
        assert!(read.straight_down > 0, "{read:?}");
        let op = &job.setups[0].operations[0];
        let found = finding(job.tool_for(op).unwrap(), made, job.tolerance, Lengths::MM).unwrap();
        let into = read.into.iter().any(|p| p.depth > job.tolerance);
        assert_eq!(found.level == Level::Fail, into, "{found:?} {read:?}");
        assert!(run_small().result.operations[0].plunges.is_none());
    }
}
