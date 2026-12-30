//! What a setup's programs ask of the tools loaded in their machine
//! ([decision 0132]): CC264, a tool a program uses under a number that is not
//! its number in the machine's tool table.
//!
//! It is read from the job as it stands and from which operations a run made,
//! never worked out in the run: a table or a number changed makes nothing
//! again, so the run keeps its checks and [`check_programs`] writes over what
//! they say of the programs.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use camcraft_job::{Job, NotAsLoaded};

use crate::Ran;
use crate::checks::{Finding, Level, finding};
use camcraft_job::say::capitalised;

/// The checks that read how a setup's programs number their tools: CC264, and
/// CC257, which names the programs, whose names may hold a number.
const OF_PROGRAMS: [&str; 2] = ["CC257", "CC264"];

/// Make what the checks of `ran`, the run of setup `index` of `job`, say of
/// its programs true of `job` as it now is: CC257 and CC264, in place of any
/// there. `uses_numbers` says whether its machine's post uses tools by their
/// numbers ([`crate::uses_tool_numbers`]); where not, CC264 is not given. The
/// run's other checks are left as they are.
pub fn check_programs(ran: &mut Ran, job: &Job, index: usize, uses_numbers: bool) {
    let machine = ran.machine.clone();
    let mut now: Vec<Finding> =
        crate::posting::post::cut_zero(job, index, machine.as_deref(), &ran.result)
            .into_iter()
            .collect();
    if uses_numbers {
        now.extend(findings(ran, job, index));
    }
    for group in &mut ran.checks.groups {
        group.findings.retain(|f| !OF_PROGRAMS.contains(&f.code));
    }
    for found in now {
        ran.checks.add_to_setup(found);
    }
}

/// CC264: each tool the programs of setup `index` of `job` on the machine
/// `ran` was made for use, where that machine's tool table is in use and does
/// not have the tool under its number. Each once, in the order cut.
fn findings(ran: &Ran, job: &Job, index: usize) -> Vec<Finding> {
    let Some((name, machine)) = ran
        .machine
        .as_deref()
        .and_then(|name| job.machine(name))
        .map(|m| (&m.name, &m.spec))
    else {
        return Vec::new();
    };
    let Some(setup) = job.setups.get(index) else {
        return Vec::new();
    };
    if machine.tool_table.is_empty() {
        return Vec::new();
    }
    let written = |op: &str| {
        job.machines_cutting(&setup.name)
            .filter(|o| o.name == *name)
            .filter_map(|o| o.program(&setup.name))
            .any(|entry| entry.takes(op))
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    let numbers = job.tool_numbers_on(Some(name));
    for op in &ran.result.operations {
        let tool = setup
            .operations
            .iter()
            .find(|o| o.name == op.name)
            .and_then(|o| job.tools.get_key_value(o.tool.as_deref()?));
        let Some((tool, spec)) = tool else {
            continue;
        };
        if !op.made.has_paths() || !written(&op.name) || seen.contains(&tool.as_str()) {
            continue;
        }
        seen.push(tool);
        let Some(number) = numbers.get(tool.as_str()).map(|n| n.number) else {
            continue;
        };
        if let Some(why) = machine.not_as_loaded(tool, spec, number) {
            let called = spec.name_in_library(tool);
            out.push(finding(
                Level::Warn,
                "CC264",
                said(&why, name, (called, number)),
                String::new(),
            ));
        }
    }
    out
}

/// What is wrong, and what to do before running: `why` tool `tool`, used as
/// `number`, is not as machine `machine` has it.
fn said(why: &NotAsLoaded, machine: &str, (tool, number): (&str, u32)) -> String {
    match why {
        NotAsLoaded::AnotherCutter(held) => format!(
            "T{number} is the {held} on {machine}. This job uses T{number} for the {tool}: load \
             it before running."
        ),
        NotAsLoaded::LoadedAs(there) => format!(
            "The {tool} is T{there} on {machine}. This job uses T{number} for it: load it as \
             T{number} before running."
        ),
        NotAsLoaded::NotInTable => format!(
            "{} does not have the {tool} in its tool table. This job uses T{number} for it: load \
             it as T{number} before running.",
            capitalised(machine)
        ),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
