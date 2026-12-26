//! The number a machine knows each of a job's tools by ([decision 0132]).
//!
//! A tool is a cutter and has no number of its own: the machine says what
//! number it is loaded as, in its tool table ([`Machine::tool_table`]), and a
//! job may type another for itself ([`Machine::tool_numbers`]). A tool that
//! neither numbers is given one neither uses, kept in the job so that it does
//! not change ([`Machine::given_numbers`]). [`Job::tool_numbers_on`] is the one
//! place that puts these together, and says where each number came from.
//!
//! No number decides a move: it is written into programs and their files'
//! names, and nothing is generated again for it.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Job, Machine, ToolKind, ToolSpec, is_default};

/// A cutter's shape: what makes two tools of one name the same cutter.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CutterShape {
    /// Its kind.
    pub kind: ToolKind,
    /// Its diameter, in millimetres.
    pub diameter: f64,
    /// Its corner radius.
    #[serde(default, skip_serializing_if = "is_default")]
    pub corner: f64,
    /// Its angle, where it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    /// The diameter of its flat tip.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tip_diameter: f64,
    /// The pitch of a thread mill's tooth, where it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
}

impl CutterShape {
    /// Whether it and `other` are one shape, each figure to a millionth of a
    /// millimetre, as an inch tool's are written out.
    pub fn is_as(&self, other: &Self) -> bool {
        let near = |x: f64, y: f64| (x - y).abs() < 1e-6;
        let alike = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(x), Some(y)) => near(x, y),
            (x, y) => x.is_none() && y.is_none(),
        };
        self.kind == other.kind
            && near(self.diameter, other.diameter)
            && near(self.corner, other.corner)
            && alike(self.angle, other.angle)
            && near(self.tip_diameter, other.tip_diameter)
            && alike(self.pitch, other.pitch)
    }
}

impl ToolSpec {
    /// Its cutter's shape.
    pub fn shape(&self) -> CutterShape {
        CutterShape {
            kind: self.kind,
            diameter: self.diameter,
            corner: self.corner,
            angle: self.angle,
            tip_diameter: self.tip_diameter,
            pitch: self.pitch,
        }
    }
}

/// What a machine's tool table holds under one number: enough to tell the
/// tool in a job that has no library beside it, and to name it to a person.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableTool {
    /// Which tool of the tool library it is, where that is known
    /// ([`ToolSpec::id`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its name in the library.
    pub name: String,
    /// Its cutter's shape.
    pub shape: CutterShape,
}

impl TableTool {
    /// The entry for library tool `tool`, called `name` there.
    pub fn of(name: impl Into<String>, tool: &ToolSpec) -> Self {
        Self {
            id: tool.id.clone(),
            name: name.into(),
            shape: tool.shape(),
        }
    }

    /// Whether it is the library tool whose id a job's `tool` has.
    fn is_by_id(&self, tool: &ToolSpec) -> bool {
        self.id.is_some() && self.id == tool.id
    }

    /// Whether a job's tool `tool`, called `name` in it, is the cutter this
    /// entry is of: the same library tool, or one of the same name and shape,
    /// as copies of a cutter kept for other materials are.
    pub fn holds(&self, name: &str, tool: &ToolSpec) -> bool {
        self.is_by_id(tool)
            || (self.name == tool.name_in_library(name) && self.shape.is_as(&tool.shape()))
    }
}

/// Where a tool's number on a machine came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NumberFrom {
    /// Typed for this job ([`Machine::tool_numbers`]).
    Typed,
    /// The machine's tool table ([`Machine::tool_table`]).
    Table,
    /// Given to the tool before, and kept in the job
    /// ([`Machine::given_numbers`]).
    Given,
    /// Worked out now: one above the highest in use.
    WorkedOut,
}

/// The number a tool of a job has on a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolNumber {
    /// The number.
    pub number: u32,
    /// Where it came from.
    pub from: NumberFrom,
}

/// How a machine's tool table disagrees with the number a job uses a tool
/// under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAsLoaded {
    /// The table holds another cutter under that number: its name.
    AnotherCutter(String),
    /// The table holds the tool under this number instead, and nothing under
    /// the job's.
    LoadedAs(u32),
    /// The table has neither the tool nor the number.
    NotInTable,
}

impl Machine {
    /// The number its tool table has a job's tool `tool`, called `name` in
    /// the job, under: the library tool itself first, then one of its name
    /// and shape; the lowest number where several are it.
    pub fn loaded_as(&self, name: &str, tool: &ToolSpec) -> Option<u32> {
        let find = |is: &dyn Fn(&TableTool) -> bool| {
            self.tool_table
                .iter()
                .find(|(_, held)| is(held))
                .map(|(n, _)| *n)
        };
        find(&|held| held.is_by_id(tool)).or_else(|| find(&|held| held.holds(name, tool)))
    }

    /// How its tool table disagrees with tool `tool`, called `name` in the
    /// job, being used as `number`: none where it agrees, or where it is
    /// empty and so not in use.
    pub fn not_as_loaded(&self, name: &str, tool: &ToolSpec, number: u32) -> Option<NotAsLoaded> {
        if self.tool_table.is_empty() {
            return None;
        }
        match self.tool_table.get(&number) {
            Some(held) if held.holds(name, tool) => None,
            Some(held) => Some(NotAsLoaded::AnotherCutter(held.name.clone())),
            None => Some(
                self.loaded_as(name, tool)
                    .map_or(NotAsLoaded::NotInTable, NotAsLoaded::LoadedAs),
            ),
        }
    }
}

impl Job {
    /// The number of each tool of the job on machine `machine`, by the tool's
    /// name in the job. In this order: the one typed for this job; the
    /// machine's tool table's; the one the job was given before, unless
    /// another cutter of the job has it now; else one above the highest in
    /// the table and the job, worked out for the tools in the order the job
    /// first uses them, then for the rest by name. Copies of one cutter share
    /// a worked-out number, as they share the table's.
    ///
    /// Without a machine, or one the job does not have, every number is
    /// worked out.
    pub fn tool_numbers_on(&self, machine: Option<&str>) -> BTreeMap<&str, ToolNumber> {
        let machine = self.machine(machine);
        let mut out: BTreeMap<&str, ToolNumber> = BTreeMap::new();
        let mut rest = Vec::new();
        for (name, tool) in self.tools_as_used() {
            let typed = machine.and_then(|m| m.tool_numbers.get(name).copied());
            let known = typed.map(|n| (n, NumberFrom::Typed)).or_else(|| {
                let n = machine?.loaded_as(name, tool)?;
                Some((n, NumberFrom::Table))
            });
            match known {
                Some((number, from)) => {
                    out.insert(name, ToolNumber { number, from });
                }
                None => rest.push((name, tool)),
            }
        }
        rest.retain(|&(name, _)| {
            let Some(number) = machine.and_then(|m| m.given_numbers.get(name).copied()) else {
                return true;
            };
            if out
                .iter()
                .any(|(other, n)| n.number == number && !self.one_cutter(other, name))
            {
                return true;
            }
            let from = NumberFrom::Given;
            out.insert(name, ToolNumber { number, from });
            false
        });
        let in_table = machine.and_then(|m| m.tool_table.keys().next_back().copied());
        let mut highest = out
            .values()
            .map(|n| n.number)
            .chain(in_table)
            .max()
            .unwrap_or(0);
        for (name, _) in rest {
            let shared = out
                .iter()
                .find(|(other, _)| self.one_cutter(other, name))
                .map(|(_, n)| n.number);
            let number = shared.unwrap_or_else(|| {
                highest = highest.saturating_add(1);
                highest
            });
            let from = NumberFrom::WorkedOut;
            out.insert(name, ToolNumber { number, from });
        }
        out
    }

    /// The number tool `tool` has on machine `machine`, and where it came
    /// from ([`Job::tool_numbers_on`]). None where the job has no such tool.
    pub fn tool_number_on(&self, machine: Option<&str>, tool: &str) -> Option<ToolNumber> {
        self.tool_numbers_on(machine).get(tool).copied()
    }

    /// Keep in the job the numbers its tools are given on each of its
    /// machines, so that they stay as they are when tools are added, taken
    /// out or used in another order: exactly those neither typed nor in the
    /// machine's tool table. Whether that changed the job.
    pub fn keep_tool_numbers(&mut self) -> bool {
        let given: Vec<(String, BTreeMap<String, u32>)> = self
            .machines
            .keys()
            .map(|machine| {
                let given = self
                    .tool_numbers_on(Some(machine))
                    .into_iter()
                    .filter(|(_, n)| matches!(n.from, NumberFrom::Given | NumberFrom::WorkedOut))
                    .map(|(tool, n)| (tool.to_string(), n.number))
                    .collect();
                (machine.clone(), given)
            })
            .collect();
        let mut changed = false;
        for (name, given) in given {
            if let Some(m) = self.machines.get_mut(&name)
                && m.given_numbers != given
            {
                m.given_numbers = given;
                changed = true;
            }
        }
        changed
    }

    /// Whether the job's tools `a` and `b` are one cutter: one tool, the same
    /// library tool, or two of one name in the library and one shape.
    pub fn one_cutter(&self, a: &str, b: &str) -> bool {
        a == b
            || match (self.tools.get(a), self.tools.get(b)) {
                (Some(first), Some(second)) => {
                    TableTool::of(first.name_in_library(a), first).holds(b, second)
                }
                _ => false,
            }
    }

    /// The job's tools, by name, in the order its operations first use them,
    /// turned on or not, then those none uses, by name.
    fn tools_as_used(&self) -> Vec<(&str, &ToolSpec)> {
        let used = self
            .setups
            .iter()
            .flat_map(|s| &s.operations)
            .filter_map(|op| self.tools.get_key_value(op.tool.as_deref()?));
        let mut out: Vec<(&str, &ToolSpec)> = Vec::new();
        for (name, tool) in used.chain(&self.tools) {
            if !out.iter().any(|(n, _)| n == name) {
                out.push((name, tool));
            }
        }
        out
    }
}

/// How a tool table is written: a table of its own for each number,
/// `[machines.router.tool_table.3]`. TOML's keys are text, so each is read as
/// the number it writes.
pub(super) mod by_number {
    use std::collections::BTreeMap;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use super::TableTool;

    pub fn serialize<S: Serializer>(
        table: &BTreeMap<u32, TableTool>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        // In the order of the numbers, as the map of their texts is not.
        to.collect_map(table.iter().map(|(n, tool)| (n.to_string(), tool)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<BTreeMap<u32, TableTool>, D::Error> {
        let read = BTreeMap::<String, TableTool>::deserialize(from)?;
        let mut out = BTreeMap::new();
        for (key, tool) in read {
            // Only as it is written, so "3" and "03" are not two tools of one
            // number.
            let number = key
                .parse::<u32>()
                .ok()
                .filter(|n| n.to_string() == key)
                .ok_or_else(|| D::Error::custom(format!("`{key}` is not a tool number")))?;
            out.insert(number, tool);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
