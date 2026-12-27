//! Replacing a tool of the job with another ([decision 0132]): in every
//! operation that uses it, or some of them, as one edit to undo.
//!
//! What replacing does is worked out by one function on a copy of the job
//! ([`Document::replacing`]), which is what the dialog shows, and by the same
//! function on the job when it is asked for ([`Document::replace_tool`]).
//!
//! **Speeds and feeds.** Each operation takes the new tool's preset for its
//! stock's material, chosen as a new operation's is
//! ([`camcraft_session::library::presets::choose`]), where there is one for that
//! material; otherwise it keeps what it has. What the person set in the
//! operation, told as its panel tells a changed setting
//! ([`Document::operation_defaults`]), is kept either way.
//!
//! **The number.** On a machine that has the new tool loaded it is the
//! machine's. Otherwise the new tool takes the old one's number, typed for
//! this job, where no program there uses the old tool any more, and else gets
//! a number of its own. The machine is never changed.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use camcraft_core::job::settings::{at, put};
use camcraft_core::job::{
    Job, NumberFrom, Operation, Preset, StockToLeave, StrategySpec, ToolNumber, ToolSpec,
    cannot_bore,
};
use camcraft_session::library::presets::{self, Why};
use toml::{Table, Value};

use super::Document;
use super::edit::{adopt_tool, defaults_of, made_in, number_clash_of};

/// The tool to use instead.
#[derive(Debug, Clone, PartialEq)]
pub enum NewTool {
    /// One the job has, by name.
    OfJob(String),
    /// One of the tool library's: its name there, and itself.
    OfLibrary(String, Box<ToolSpec>),
}

impl NewTool {
    /// The tool itself, where `job` has it.
    pub fn spec<'a>(&'a self, job: &'a Job) -> Option<&'a ToolSpec> {
        match self {
            Self::OfJob(name) => job.tools.get(name),
            Self::OfLibrary(_, spec) => Some(spec),
        }
    }

    /// What it is called.
    pub fn name(&self) -> &str {
        match self {
            Self::OfJob(name) | Self::OfLibrary(name, _) => name,
        }
    }

    /// Whether it is tool `old` of `job` itself: nothing to replace.
    pub fn is(&self, job: &Job, old: &str) -> bool {
        match self {
            Self::OfJob(name) => name == old,
            Self::OfLibrary(_, spec) => {
                spec.id.is_some() && job.tools.get(old).is_some_and(|t| t.id == spec.id)
            }
        }
    }
}

/// An operation, by its setup and its place there.
pub type At = (String, usize);

/// Where an operation's speeds and feeds are from once its tool is another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Speeds {
    /// This preset of the new tool, for the stock's material.
    Preset(String),
    /// The operation's own, as they were: the new tool has no preset for it.
    Kept,
}

/// What replacing its tool does to one operation.
#[derive(Debug, Clone, PartialEq)]
pub struct Replaced {
    /// Where it is.
    pub at: At,
    /// Its name.
    pub name: String,
    /// Why it cannot cut with the new tool, if it cannot, as the job's check
    /// would refuse it.
    pub cannot: Option<String>,
    /// Whether it cannot be given the new tool at all: it bores the holes of
    /// pins, and camcraft gives it a tool that can.
    pub fixed: bool,
    /// Where its speeds and feeds are then from.
    pub speeds: Speeds,
    /// The settings the person set that a preset would have, kept as they
    /// are: each by its place in the operation.
    pub kept: Vec<String>,
    /// The operation as it then is.
    pub operation: Operation,
}

/// The number the new tool has on a machine whose programs write it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNumber {
    /// The machine.
    pub machine: String,
    /// Its number there, and where that is from.
    pub number: ToolNumber,
    /// Whether it is the number the old tool had.
    pub taken: bool,
    /// Another cutter its programs write under that number, if there is one.
    pub clash: Option<String>,
    /// The number the old tool has there then, where its programs still
    /// write it and that is another than it had.
    pub old_moves_to: Option<u32>,
}

/// What replacing a tool would do.
#[derive(Debug, Clone, PartialEq)]
pub struct Replacing {
    /// Every operation that uses the old tool, as each would be.
    pub operations: Vec<Replaced>,
    /// The new tool's numbers, with only the operations chosen replaced.
    pub numbers: Vec<NewNumber>,
}

impl Document {
    /// What replacing tool `old` with `new` would do: to each operation that
    /// uses it, and, with the operations `chosen` replaced, to the numbers.
    /// The job is left as it is. None where the job has no such tool.
    pub fn replacing(&self, old: &str, new: &NewTool, chosen: &[At]) -> Option<Replacing> {
        let mut every = self.job.clone();
        let users = users_of(&self.job, old);
        let (_, operations) = replace(&mut every, old, new, &users)?;
        let mut job = self.job.clone();
        let (name, _) = replace(&mut job, old, new, chosen)?;
        // As finishing the edit leaves it.
        job.keep_pin_holes();
        job.keep_tool_numbers();
        let mut machines: Vec<&str> = Vec::new();
        for o in &job.outputs {
            let machine = o.machine.as_str();
            if !machines.contains(&machine) && writes(&job, machine, &name) {
                machines.push(machine);
            }
        }
        let numbers = machines
            .into_iter()
            .filter_map(|m| {
                let number = job.tool_number_on(Some(m), &name)?;
                let was = self.job.tool_number_on(Some(m), old);
                Some(NewNumber {
                    machine: m.to_string(),
                    number,
                    taken: number.from == NumberFrom::Typed
                        && was.is_some_and(|w| w.number == number.number),
                    clash: number_clash_of(&job, m, &name).map(|(other, _)| other),
                    old_moves_to: job
                        .tool_number_on(Some(m), old)
                        .map(|n| n.number)
                        .filter(|n| writes(&job, m, old) && was.is_some_and(|w| w.number != *n)),
                })
            })
            .collect();
        Some(Replacing {
            operations,
            numbers,
        })
    }

    /// Use `new` instead of tool `old` in the operations `chosen`: one edit,
    /// which one undo takes back whole. The old tool stays in the job as any
    /// tool does, until it is saved with nothing using it. The new tool's name
    /// in the job; none, and nothing done, where there is nothing to replace.
    pub fn replace_tool(&mut self, old: &str, new: &NewTool, chosen: &[At]) -> Option<String> {
        if chosen.is_empty() || new.is(&self.job, old) {
            return None;
        }
        // What was edited before is a step of its own.
        self.checkpoint();
        let mut job = self.job.clone();
        let (name, _) = replace(&mut job, old, new, chosen)?;
        self.job = job;
        self.work_out_expressions();
        self.job.keep_tool_numbers();
        self.step_called(
            format!("replace tool {old} with {name}"),
            Some(self.selection.clone()),
        );
        Some(name)
    }
}

/// The operations of `job` that use tool `tool`, in order.
fn users_of(job: &Job, tool: &str) -> Vec<At> {
    job.setups
        .iter()
        .flat_map(|s| {
            s.operations
                .iter()
                .enumerate()
                .filter(|(_, op)| op.tool.as_deref() == Some(tool))
                .map(|(i, _)| (s.name.clone(), i))
        })
        .collect()
}

/// Use `new` instead of tool `old` of `job` in the operations at `chosen`: the
/// new tool's name in the job, and what became of each. None where the job
/// does not have the tools.
fn replace(
    job: &mut Job,
    old: &str,
    new: &NewTool,
    chosen: &[At],
) -> Option<(String, Vec<Replaced>)> {
    let before = job.clone();
    let was = before.tools.get(old)?;
    let name = match new {
        NewTool::OfJob(name) => name.clone(),
        NewTool::OfLibrary(hint, spec) => adopt_tool(&mut job.tools, hint, spec),
    };
    let spec = job.tools.get(&name)?.clone();
    let mut out = Vec::new();
    for (setup, index) in chosen {
        let Some(mut op) = operation(&before, setup, *index)
            .filter(|op| op.tool.as_deref() == Some(old))
            .cloned()
        else {
            continue;
        };
        let defaults = defaults_of(&before, setup, *index);
        let kept = defaults.map_or_else(Vec::new, |d| set_by_hand(&op, &d));
        let (material, machine) = made_in(&before, setup);
        // Only a preset for the stock's own material: a tool's first is for
        // another, or for none.
        let preset = presets::choose(&spec, material, machine)
            .filter(|t| !matches!(t.why, Why::First))
            .map(|t| t.preset.into_owned());
        op.tool = Some(name.clone());
        let speeds = match &preset {
            Some(p) => {
                op = with_preset(&op, p, &kept);
                Speeds::Preset(p.name.clone())
            }
            None => {
                op.preset = None;
                // A speed left out is the tool's own, so the old tool's is
                // written in: what it turned at is kept too.
                if op.passes.rpm.is_none() && was.rpm != spec.rpm {
                    op.passes.rpm = Some(was.rpm);
                }
                Speeds::Kept
            }
        };
        job.work_out_operation(&mut op);
        let bores = pin_hole(&before, &op).and_then(|hole| cannot_bore(&spec, hole));
        out.push(Replaced {
            at: (setup.clone(), *index),
            name: op.name.clone(),
            fixed: bores.is_some(),
            cannot: bores.or_else(|| op.cannot_use(&spec).map(str::to_string)),
            speeds,
            kept,
            operation: op.clone(),
        });
        if let Some(slot) = job
            .setups
            .iter_mut()
            .find(|s| s.name == *setup)
            .and_then(|s| s.operations.get_mut(*index))
        {
            *slot = op;
        }
    }
    if !out.is_empty() {
        take_numbers(job, &before, old, &name);
    }
    Some((name, out))
}

/// Whether an NC program of `job` for machine `machine` writes tool `tool`.
fn writes(job: &Job, machine: &str, tool: &str) -> bool {
    let mut there = job.outputs.iter().filter(|o| o.machine == machine);
    there.any(|o| job.tools_written_by(o).contains(&tool))
}

/// Operation `index` of setup `setup` of `job`.
fn operation<'a>(job: &'a Job, setup: &str, index: usize) -> Option<&'a Operation> {
    let setup = job.setups.iter().find(|s| s.name == setup)?;
    setup.operations.get(index)
}

/// How wide the pin holes operation `op` of `job` bores are, where it bores
/// those another setup is located on.
fn pin_hole(job: &Job, op: &Operation) -> Option<f64> {
    let located = op.locates.as_deref()?;
    let index = job.setups.iter().position(|s| s.name == located)?;
    Some(job.pins_of(index)?.hole())
}

/// Give tool `new` of `job` the number tool `old` had in `before`, typed for
/// the job, on each machine where that is right: the machine does not have
/// the new tool loaded, the job did not number it already, no program there
/// writes the old tool now, and no other cutter would then share the number.
fn take_numbers(job: &mut Job, before: &Job, old: &str, new: &str) {
    let numbered = !users_of(before, new).is_empty();
    let machines: Vec<String> = job.machines.keys().cloned().collect();
    for name in machines {
        let (Some(m), Some(spec)) = (job.machines.get(&name), job.tools.get(new)) else {
            continue;
        };
        if let Some(loaded) = m.loaded_as(new, spec) {
            // The machine's own. The old tool, still used, cannot be typed the
            // same: what was typed for it is taken back.
            let typed = m.tool_numbers.get(old) == Some(&loaded);
            if typed
                && !m.tool_numbers.contains_key(new)
                && !job.one_cutter(old, new)
                && let Some(m) = job.machines.get_mut(&name)
            {
                m.tool_numbers.remove(old);
            }
            continue;
        }
        if numbered || m.tool_numbers.contains_key(new) {
            continue;
        }
        let Some(number) = before.tool_number_on(Some(&name), old).map(|n| n.number) else {
            continue;
        };
        if writes(job, &name, old) {
            continue;
        }
        // A copy of the old cutter still used has its number too, and keeps it.
        let numbers = job.tool_numbers_on(Some(&name));
        let shared = numbers.iter().any(|(&other, n)| {
            n.number == number
                && other != old
                && !job.one_cutter(other, new)
                && !users_of(job, other).is_empty()
        });
        if !shared && let Some(m) = job.machines.get_mut(&name) {
            m.tool_numbers.remove(old);
            m.tool_numbers.insert(new.to_string(), number);
        }
    }
}

/// The settings of `op` a preset can set, by their places, and what each is:
/// none where it is left out.
pub fn cut_settings(op: &Operation) -> Vec<(&'static str, Option<f64>)> {
    let (passes, linking) = (&op.passes, &op.linking);
    let mut out = vec![
        ("passes.rpm", passes.rpm.map(f64::from)),
        ("passes.feed", Some(passes.feed)),
        ("linking.plunge_feed", Some(linking.plunge_feed)),
        ("linking.ramp_feed", linking.ramp_feed),
        ("linking.ramp_angle", Some(linking.ramp_angle)),
        ("linking.ramp_stepdown", linking.ramp_stepdown),
        ("passes.stepdown", passes.stepdown),
        ("passes.fine_stepdown", passes.fine_stepdown),
        ("passes.stepover", Some(passes.stepover)),
        (
            "passes.stock_to_leave.radial",
            Some(passes.stock_to_leave.radial),
        ),
        (
            "passes.stock_to_leave.axial",
            Some(passes.stock_to_leave.axial),
        ),
    ];
    if let StrategySpec::Drill { peck, .. } = op.strategy {
        out.push(("peck", peck));
    }
    out
}

/// The settings a preset sets in `op` that differ from what `defaults`, the
/// operation new with its tool and preset, has: those the person set.
fn set_by_hand(op: &Operation, defaults: &Operation) -> Vec<String> {
    let [one, other] = [1.0, 2.0].map(|v| given_every(op, v));
    let (now, then) = (cut_settings(op), cut_settings(defaults));
    let (one_has, other_has) = (cut_settings(&one), cut_settings(&other));
    now.iter()
        .zip(&then)
        .zip(one_has.iter().zip(&other_has))
        // Those two presets that differ in everything differ in.
        .filter(|((now, _), (a, b))| {
            a.1 != b.1 || one.expressions.get(now.0) != other.expressions.get(now.0)
        })
        .filter(|((now, then), _)| {
            match op.expressions.get(now.0) {
                // One formula worked out from settings that differ is no
                // change to the setting itself.
                Some(own) => defaults.expressions.get(now.0) != Some(own),
                // One left out is not a value anyone typed.
                None => now.1.is_some() && now.1 != then.1,
            }
        })
        .map(|((now, _), _)| now.0.to_string())
        .collect()
}

/// `op` with a preset that gives every setting a preset can, each `value`.
pub(super) fn given_every(op: &Operation, value: f64) -> Operation {
    let mut op = op.clone();
    op.apply_preset(&Preset {
        // Small and whole.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        rpm: Some(value as u32),
        feed: Some(value),
        plunge_feed: Some(value),
        ramp_feed: Some(value),
        ramp_angle: Some(value),
        stepdown: Some(value),
        stepover: Some(value),
        stock_to_leave: Some(StockToLeave {
            radial: value,
            axial: value,
        }),
        ..Preset::default()
    });
    op
}

/// `op` with `preset`'s values, but for the settings at `kept`, which stay as
/// they are, formulas and all.
fn with_preset(op: &Operation, preset: &Preset, kept: &[String]) -> Operation {
    let mut set = op.clone();
    set.apply_preset(preset);
    let own = table(op);
    let mut back = table(&set);
    for path in kept {
        put(&mut back, path, at(&own, path).cloned());
    }
    let mut out: Operation = match Value::Table(back).try_into() {
        Ok(back) => back,
        // Not read back: nothing the person set may be lost.
        Err(_) => op.clone(),
    };
    for path in kept {
        match op.expressions.get(path) {
            Some(formula) => out.expressions.insert(path.clone(), formula.clone()),
            None => out.expressions.remove(path),
        };
    }
    out
}

/// `op` as a job file has it.
fn table(op: &Operation) -> Table {
    Table::try_from(op).unwrap_or_default()
}
