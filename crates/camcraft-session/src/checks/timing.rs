//! How long a setup's operations take on its machine, where the job says how
//! the machine moves ([decision 0053]): each beside how long it would take at
//! the feeds asked for, and where its cuts go well under the feed they ask.
//!
//! A job whose machine does not say how it moves is reported as before, with
//! nothing of this.
//!
//! [decision 0053]: ../../../../docs/decisions/0053-how-a-machine-moves.md

use camcraft_core::job::{Job, Motion};
use camcraft_core::path::motion::Planned;

use crate::checks::{Finding, Level};

/// Cuts that reach on average less than this share of the feed they ask for
/// go well under it, and the checks note it (CC236).
pub const WELL_UNDER: f64 = 0.8;

/// Machine `machine` of `job`, by name, and how it moves, where there is one
/// and the job says how it moves.
pub fn motion_of<'a>(job: &'a Job, machine: Option<&'a str>) -> Option<(&'a str, &'a Motion)> {
    let name = machine?;
    let motion = job.machines.get(name)?.motion.as_ref()?;
    Some((name, motion))
}

/// Seconds, in minutes as a run says them: `4.2 min`.
pub fn minutes(seconds: f64) -> String {
    format!("{:.1} min", seconds / 60.0)
}

/// What an operation's line in the run's report says of its time on
/// `machine`, `planned`: `, 4.2 min at the feeds asked, 5.0 min on machine
/// 'router' from where its path starts`. The time is from the end of the
/// path's first move, at rest, to its end: not the tool change before it,
/// nor the first approach from wherever the change leaves the machine.
pub(crate) fn operation_time(machine: &str, planned: &Planned) -> String {
    format!(
        ", {} at the feeds asked, {} on machine '{machine}' from where its path starts",
        minutes(planned.asked_seconds()),
        minutes(planned.seconds())
    )
}

/// The run's line for the whole of a setup's operations on `machine`, each
/// planned.
pub(crate) fn setup_time<'a>(
    machine: &str,
    planned: impl IntoIterator<Item = &'a Planned>,
) -> String {
    let (real, asked) = planned.into_iter().fold((0.0, 0.0), |(r, a), p| {
        (r + p.seconds(), a + p.asked_seconds())
    });
    format!(
        "on machine '{machine}': {} in all, {} at the feeds asked, each operation from \
         where its path starts: not the tool changes, nor each tool's first approach \
         from wherever the change leaves the machine, so a controller's clock reads a \
         little longer",
        minutes(real),
        minutes(asked)
    )
}

/// What the checks note of an operation's path as `machine` makes it,
/// `planned`: cuts well under the feed they ask for (CC236), and feeds
/// faster than the axes go, timed at their top speed (CC237).
pub(crate) fn findings(machine: &str, planned: &Planned) -> Vec<Finding> {
    let mut out = Vec::new();
    let cutting = planned.cutting();
    if cutting.length > 0.0 && cutting.asked_seconds < WELL_UNDER * cutting.seconds {
        out.push(Finding {
            level: Level::Note,
            code: "CC236",
            message: format!(
                "On machine '{machine}', the cuts go at {:.0}% of the feed asked, on average, \
                 and {:.0}% of their length at under half of it.",
                100.0 * cutting.asked_seconds / cutting.seconds,
                100.0 * cutting.under_half / cutting.length
            ),
            detail: format!(
                "Cutting takes {} on the machine, against {} at the feeds asked. The machine \
                 cannot reach the feed asked on short moves and round corners.",
                minutes(cutting.seconds),
                minutes(cutting.asked_seconds)
            ),
            at_move: None,
        });
    }
    let (clamped, first) = planned.clamped();
    if clamped > 0 {
        out.push(Finding {
            level: Level::Note,
            code: "CC237",
            message: format!(
                "{} for a feed faster than machine '{machine}' can go along them, so they are \
                 timed at its top speed.",
                camcraft_core::say::many(clamped, "move asks", "moves ask")
            ),
            detail: "The program still asks for the feed as written.".into(),
            at_move: first,
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::test_support::{recheck_job, run_small, small_job};
    use camcraft_core::job::Machine;
    use camcraft_core::path::motion::plan;

    /// The small job cut on a machine that moves as `motion` says.
    fn on(motion: Motion) -> Job {
        let mut job = small_job();
        job.machines.insert(
            "router".into(),
            Machine {
                motion: Some(motion),
                ..Machine::default()
            },
        );
        crate::test_support::cut_on(&mut job, "router");
        job
    }

    fn codes(job: &Job) -> Vec<&'static str> {
        let checks = recheck_job(job, &run_small(), |_| {});
        let mut found: Vec<_> = checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .map(|f| f.code)
            .filter(|c| ["CC236", "CC237"].contains(c))
            .collect();
        found.sort_unstable();
        found
    }

    /// A machine slower to get going than the cuts are long, and slower
    /// than their feed, is noted twice; one that keeps up is not noted;
    /// and a job whose machine does not say how it moves, as before, is
    /// noted nothing.
    #[test]
    fn the_checks_note_what_the_machine_does_to_the_feeds() {
        let slow = Motion {
            top_speed: [600.0; 3],
            acceleration: [5.0; 3],
            junction_deviation: 0.01,
        };
        assert_eq!(codes(&on(slow)), ["CC236", "CC237"]);
        let quick = Motion {
            top_speed: [1e5; 3],
            acceleration: [1e5; 3],
            junction_deviation: 1.0,
        };
        assert!(codes(&on(quick)).is_empty());
        assert!(codes(&small_job()).is_empty());
        let mut unsaid = on(quick);
        unsaid.machines.get_mut("router").unwrap().motion = None;
        assert!(codes(&unsaid).is_empty());
        assert_eq!(motion_of(&unsaid, Some("router")), None);
        // What CC236 says: the share of the feed reached, and of the length
        // under half of it.
        let checks = recheck_job(&on(slow), &run_small(), |_| {});
        let line = checks
            .groups
            .iter()
            .find_map(|g| {
                g.findings
                    .iter()
                    .find(|f| f.code == "CC236")
                    .map(|f| f.line(g))
            })
            .unwrap();
        assert!(
            line.contains("On machine 'router', the cuts go at")
                && line.contains("of their length at under half of it"),
            "{line}"
        );
    }

    /// Without motion the run's report is as it was; with it, each
    /// operation's line says its two times and a line says the setup's.
    #[test]
    fn the_report_says_both_times_where_the_machine_moves() {
        let ran = run_small();
        assert!(!ran.notes.iter().any(|n| n.contains("at the feeds asked")));
        let motion = Motion {
            top_speed: [15000.0, 15000.0, 7500.0],
            acceleration: [500.0; 3],
            junction_deviation: 0.01,
        };
        let planned = plan(&ran.result.operations[0].path, &motion);
        assert!(planned.seconds() > planned.asked_seconds());
        let op = operation_time("router", &planned);
        assert_eq!(
            op,
            format!(
                ", {} at the feeds asked, {} on machine 'router' from where its path starts",
                minutes(planned.asked_seconds()),
                minutes(planned.seconds())
            )
        );
        let all = setup_time("router", &[planned.clone(), planned.clone()]);
        assert!(
            all.starts_with(&format!(
                "on machine 'router': {} in all, {} at the feeds asked",
                minutes(2.0 * planned.seconds()),
                minutes(2.0 * planned.asked_seconds())
            )),
            "{all}"
        );
        assert_eq!(minutes(90.0), "1.5 min");
    }
}
