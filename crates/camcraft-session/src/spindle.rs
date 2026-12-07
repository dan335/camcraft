//! What a machine's spindle cannot do that a program asks of it: a speed
//! outside the speeds it turns at (CC118) and a tool turning
//! counter-clockwise on a spindle that cannot reverse (CC119), which fail, as
//! the program cannot run as written; and coolant the machine does not have
//! (CC250), a note, as the program still runs, dry.
//!
//! Each is checked only where the machine says: a machine that says nothing
//! of its spindle is checked for none of them, as before.

use camcraft_core::job::{Coolant, Machine, SpindleDirection};
use camcraft_core::run::OperationResult;

use crate::checks::{Finding, Level};

/// What `machine`, by name, `def`, cannot do that operation `op` asks of its
/// spindle, and what it was checked for and can.
pub(crate) fn findings(machine: &str, def: &Machine, op: &OperationResult) -> Vec<Finding> {
    let mut out = Vec::new();
    out.extend(speed(machine, def, op.rpm));
    out.extend(direction(machine, def, op.spindle));
    out.extend(coolant(machine, def, op.coolant));
    out
}

/// A finding of `level` and `code` saying `message`, with `detail`, at no
/// move.
fn finding(level: Level, code: &'static str, message: String, detail: String) -> Finding {
    Finding {
        level,
        code,
        message,
        detail,
        at_move: None,
    }
}

/// The speeds `def`'s spindle turns at, as a check says them: `80 to 5000
/// rev/min`, `5000 rev/min at most`, `80 rev/min at least`.
fn range(def: &Machine) -> String {
    match (def.min_rpm, def.max_rpm) {
        (Some(least), Some(most)) => format!("{least} to {most} rev/min"),
        (None, Some(most)) => format!("{most} rev/min at most"),
        (Some(least), None) => format!("{least} rev/min at least"),
        (None, None) => String::new(),
    }
}

/// CC118: the operation's spindle speed, `rpm`, against the speeds `def`'s
/// spindle turns at, where it says any.
fn speed(machine: &str, def: &Machine, rpm: u32) -> Option<Finding> {
    if def.min_rpm.is_none() && def.max_rpm.is_none() {
        return None;
    }
    let range = range(def);
    let fix = format!(
        "give the operation, or its tool, a spindle speed machine '{machine}' turns at: {range}"
    );
    if let Some(most) = def.max_rpm.filter(|most| rpm > *most) {
        return Some(finding(
            Level::Fail,
            "CC118",
            format!(
                "turns its spindle at {rpm} rev/min, faster than machine '{machine}' turns, \
                 {most} at most: do not run this program"
            ),
            fix,
        ));
    }
    if let Some(least) = def.min_rpm.filter(|least| rpm < *least) {
        return Some(finding(
            Level::Fail,
            "CC118",
            format!(
                "turns its spindle at {rpm} rev/min, slower than machine '{machine}' turns, \
                 {least} at least: do not run this program"
            ),
            fix,
        ));
    }
    Some(finding(
        Level::Pass,
        "CC118",
        format!("turns its spindle at {rpm} rev/min, which machine '{machine}' does: {range}"),
        String::new(),
    ))
}

/// CC119: which way the operation's tool turns, `way`, on `def`'s spindle,
/// where it says it cannot reverse.
fn direction(machine: &str, def: &Machine, way: SpindleDirection) -> Option<Finding> {
    if def.reverses != Some(false) {
        return None;
    }
    Some(match way {
        SpindleDirection::CounterClockwise => finding(
            Level::Fail,
            "CC119",
            format!(
                "its tool turns counter-clockwise, which machine '{machine}''s spindle cannot: \
                 do not run this program"
            ),
            "cut with a right-hand tool turning clockwise, or on a machine whose spindle \
             reverses"
                .into(),
        ),
        SpindleDirection::Clockwise => finding(
            Level::Pass,
            "CC119",
            format!(
                "its tool turns clockwise, as machine '{machine}''s spindle, which cannot \
                 reverse, does"
            ),
            String::new(),
        ),
    })
}

/// CC250: the coolant the operation's tool asks for, `asked`, where `def`
/// says what it has and has not that.
fn coolant(machine: &str, def: &Machine, asked: Coolant) -> Option<Finding> {
    if def.has_coolant(asked) != Some(false) {
        return None;
    }
    let had = def.coolant.as_deref().unwrap_or_default();
    let has = if had.is_empty() {
        "it has none".to_string()
    } else {
        format!(
            "it has {}",
            had.iter()
                .map(|c| name(*c))
                .collect::<Vec<_>>()
                .join(" and ")
        )
    };
    Some(finding(
        Level::Note,
        "CC250",
        format!(
            "its tool asks for {} coolant, which machine '{machine}' does not have: {has}",
            name(asked)
        ),
        "the program asks for it as written; give the tool coolant the machine has, or none".into(),
    ))
}

/// A kind of coolant, as a check says it.
fn name(coolant: Coolant) -> &'static str {
    match coolant {
        Coolant::Off => "no",
        Coolant::Flood => "flood",
        Coolant::Mist => "mist",
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::test_support::{recheck_job, run_small, small_job};
    use camcraft_core::job::Job;

    /// The small job's run's first operation, as it was made.
    fn made() -> OperationResult {
        run_small().result.operations[0].clone()
    }

    /// What `def` finds of `op`, by code and level.
    fn found(def: &Machine, op: &OperationResult) -> Vec<(&'static str, Level)> {
        findings("mill", def, op)
            .iter()
            .map(|f| (f.code, f.level))
            .collect()
    }

    /// A spindle speed faster than the machine turns fails, and one slower;
    /// one within passes; and a machine that says nothing of its speeds is
    /// not checked. The failure says what to change.
    #[test]
    fn a_speed_the_spindle_cannot_turn_fails() {
        let mut op = made();
        op.rpm = 18000;
        let mill = Machine {
            min_rpm: Some(0),
            max_rpm: Some(8000),
            ..Machine::default()
        };
        assert_eq!(found(&mill, &op), [("CC118", Level::Fail)]);
        let said = &findings("mill", &mill, &op)[0];
        assert_eq!(
            said.message,
            "turns its spindle at 18000 rev/min, faster than machine 'mill' turns, 8000 at \
             most: do not run this program"
        );
        assert_eq!(
            said.detail,
            "give the operation, or its tool, a spindle speed machine 'mill' turns at: 0 to \
             8000 rev/min"
        );
        op.rpm = 6000;
        assert_eq!(found(&mill, &op), [("CC118", Level::Pass)]);
        let slow = Machine {
            min_rpm: Some(8000),
            ..Machine::default()
        };
        assert_eq!(found(&slow, &op), [("CC118", Level::Fail)]);
        assert!(
            findings("mill", &slow, &op)[0]
                .message
                .contains("8000 at least")
        );
        assert!(found(&Machine::default(), &op).is_empty());
    }

    /// A tool turning counter-clockwise on a spindle that cannot reverse
    /// fails; one turning clockwise passes; on a spindle that reverses, or
    /// one that does not say, neither is checked.
    #[test]
    fn a_left_hand_tool_on_a_spindle_that_cannot_reverse_fails() {
        let mut op = made();
        op.spindle = SpindleDirection::CounterClockwise;
        let one_way = Machine {
            reverses: Some(false),
            ..Machine::default()
        };
        assert_eq!(found(&one_way, &op), [("CC119", Level::Fail)]);
        let both = Machine {
            reverses: Some(true),
            ..Machine::default()
        };
        assert!(found(&both, &op).is_empty());
        assert!(found(&Machine::default(), &op).is_empty());
        op.spindle = SpindleDirection::Clockwise;
        assert_eq!(found(&one_way, &op), [("CC119", Level::Pass)]);
    }

    /// Coolant the machine does not have is noted, saying what it has; dry
    /// is always had; and a machine that says nothing of its coolant is not
    /// checked.
    #[test]
    fn coolant_the_machine_lacks_is_noted() {
        let mut op = made();
        op.coolant = Coolant::Mist;
        let flood = Machine {
            coolant: Some(vec![Coolant::Flood]),
            ..Machine::default()
        };
        assert_eq!(found(&flood, &op), [("CC250", Level::Note)]);
        assert_eq!(
            findings("mill", &flood, &op)[0].message,
            "its tool asks for mist coolant, which machine 'mill' does not have: it has flood"
        );
        let none = Machine {
            coolant: Some(Vec::new()),
            ..Machine::default()
        };
        assert!(
            findings("mill", &none, &op)[0]
                .message
                .ends_with("it has none")
        );
        op.coolant = Coolant::Flood;
        assert!(found(&flood, &op).is_empty());
        op.coolant = Coolant::Off;
        assert!(found(&none, &op).is_empty());
        op.coolant = Coolant::Mist;
        assert!(found(&Machine::default(), &op).is_empty());
    }

    /// The small job cut on machine 'mill', `def`.
    fn on(def: Machine) -> Job {
        let mut job = small_job();
        job.machines.insert("mill".into(), def);
        crate::test_support::cut_on(&mut job, "mill");
        job
    }

    /// The codes `job`'s checks find among CC118, CC119 and CC250, with
    /// their levels.
    fn checked(job: &Job) -> Vec<(&'static str, Level)> {
        let checks = recheck_job(job, &run_small(), |_| {});
        let mut found: Vec<_> = checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .filter(|f| ["CC118", "CC119", "CC250"].contains(&f.code))
            .map(|f| (f.code, f.level))
            .collect();
        found.sort_unstable();
        found
    }

    /// The checks of a run read its machine's spindle, whether or not the
    /// machine says how it moves: the small job, turning at 18 000 rev/min,
    /// fails on a mill that turns 8 000 at most, and refuses to be posted;
    /// on a machine that says nothing of its spindle it is checked for none
    /// of this.
    #[test]
    fn the_checks_read_the_machines_spindle() {
        let mill = Machine {
            max_rpm: Some(8000),
            reverses: Some(false),
            coolant: Some(Vec::new()),
            ..Machine::default()
        };
        let job = on(mill.clone());
        assert_eq!(
            checked(&job),
            [("CC118", Level::Fail), ("CC119", Level::Pass)]
        );
        assert!(!recheck_job(&job, &run_small(), |_| {}).passed());
        let fast = on(Machine {
            max_rpm: Some(24000),
            ..mill
        });
        assert_eq!(
            checked(&fast),
            [("CC118", Level::Pass), ("CC119", Level::Pass)]
        );
        assert!(checked(&on(Machine::default())).is_empty());
        assert!(checked(&small_job()).is_empty());
    }
}
