//! The tools a machine's programs cut with, as its panel lists them: the number
//! each has on the machine, what uses it, and whether the machine has it
//! loaded under that number ([decision 0132]); and the number typed for one,
//! which is the job's and never the machine's.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use camcraft_job::{NotAsLoaded, ToolNumber};

use super::Document;

/// How a tool stands in its machine's tool table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded {
    /// Nothing to say: the table is empty, or the controller uses no numbers.
    Unsaid,
    /// The machine has it loaded under the number the program uses.
    AsUsed,
    /// It does not.
    Not(NotAsLoaded),
}

/// A tool a machine's programs cut with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramTool {
    /// Its name in the job.
    pub tool: String,
    /// The number the program calls it by, and where that came from.
    pub number: ToolNumber,
    /// The operations the program takes that cut with it, by setup.
    pub used_by: Vec<(String, Vec<String>)>,
    /// How it stands in the machine's tool table.
    pub loaded: Loaded,
    /// The tool library's id of the tool the machine has loaded under that
    /// number, where its table says one.
    pub held_id: Option<String>,
    /// Another cutter the programs on that machine write under its number,
    /// which refuses the job.
    pub clash: Option<String>,
}

impl Document {
    /// The tools the programs of machine `name` cut with, in the order of their
    /// numbers. None where the job has no such machine.
    pub fn program_tools(&self, name: &str) -> Option<Vec<ProgramTool>> {
        let o = self.machine(name)?;
        let machine = &o.spec;
        let numbers = self.job.tool_numbers_on(Some(&o.name));
        // A controller not known yet, its file still to be read, is taken to
        // use them.
        let uses = camcraft_session::uses_tool_numbers(&machine.post, self.profile_content(o));
        let said = uses != Some(false) && !machine.tool_table.is_empty();
        let mut out: Vec<ProgramTool> = self
            .job
            .tools_written_by(o)
            .into_iter()
            .filter_map(|tool| {
                let number = *numbers.get(tool)?;
                let spec = self.job.tools.get(tool)?;
                let loaded = match machine.not_as_loaded(tool, spec, number.number) {
                    _ if !said => Loaded::Unsaid,
                    None => Loaded::AsUsed,
                    Some(why) => Loaded::Not(why),
                };
                let used_by = o
                    .programs
                    .iter()
                    .filter_map(|entry| {
                        let setup = self.setup(&entry.setup)?;
                        let ops: Vec<String> = entry
                            .taken(setup)
                            .into_iter()
                            .filter_map(|i| setup.operations.get(i))
                            .filter(|op| op.tool.as_deref() == Some(tool))
                            .map(|op| op.name.clone())
                            .collect();
                        (!ops.is_empty()).then(|| (entry.setup.clone(), ops))
                    })
                    .collect();
                Some(ProgramTool {
                    tool: tool.to_string(),
                    number,
                    used_by,
                    loaded,
                    held_id: machine
                        .tool_table
                        .get(&number.number)
                        .and_then(|held| held.id.clone()),
                    clash: self.number_clash(&o.name, tool).map(|(other, _)| other),
                })
            })
            .collect();
        out.sort_by(|a, b| (a.number.number, &a.tool).cmp(&(b.number.number, &b.tool)));
        Some(out)
    }

    /// Type `number` for tool `tool` on machine `machine`, for this job only, or, for none, take back what was typed: the
    /// machine's tool table, or else the job, numbers it again.
    pub fn type_tool_number(&mut self, machine: &str, tool: &str, number: Option<u32>) {
        if let Some(m) = self.job.spec_mut(machine) {
            match number {
                Some(n) => m.tool_numbers.insert(tool.to_string(), n),
                None => m.tool_numbers.remove(tool),
            };
        }
    }
}
