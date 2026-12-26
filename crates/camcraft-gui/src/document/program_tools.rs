//! The tools an NC program writes, as its panel lists them: the number each
//! has on the program's machine, what uses it, and whether the machine has it
//! loaded under that number ([decision 0132]); and the number typed for one,
//! which is the job's and never the machine's.
//!
//! [decision 0132]: ../../../../docs/decisions/0132-tool-numbers-are-the-machines.md

use camcraft_core::job::{NotAsLoaded, ToolNumber};

use super::Document;

/// How a tool an NC program writes stands in its machine's tool table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded {
    /// Nothing to say: the table is empty, or the controller uses no numbers.
    Unsaid,
    /// The machine has it loaded under the number the program uses.
    AsUsed,
    /// It does not.
    Not(NotAsLoaded),
}

/// A tool an NC program writes.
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
    /// The tools NC program `output` writes, in the order of their numbers,
    /// as the program lists them at its top. None where its machine is not
    /// the job's.
    pub fn program_tools(&self, output: &str) -> Option<Vec<ProgramTool>> {
        let o = self.output(output)?;
        let machine = self.job.machines.get(&o.machine)?;
        let numbers = self.job.tool_numbers_on(Some(&o.machine));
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
                    .setups
                    .iter()
                    .filter_map(|entry| {
                        let setup = self.setup(&entry.name)?;
                        let ops: Vec<String> = entry
                            .taken(setup)
                            .into_iter()
                            .filter_map(|i| setup.operations.get(i))
                            .filter(|op| op.tool.as_deref() == Some(tool))
                            .map(|op| op.name.clone())
                            .collect();
                        (!ops.is_empty()).then(|| (entry.name.clone(), ops))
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
                    clash: self.number_clash(&o.machine, tool).map(|(other, _)| other),
                })
            })
            .collect();
        out.sort_by(|a, b| (a.number.number, &a.tool).cmp(&(b.number.number, &b.tool)));
        Some(out)
    }

    /// Type `number` for tool `tool` on the machine NC program `output` is
    /// for, for this job only, or, for none, take back what was typed: the
    /// machine's tool table, or else the job, numbers it again.
    pub fn type_tool_number(&mut self, output: &str, tool: &str, number: Option<u32>) {
        let Some(machine) = self.output(output).map(|o| o.machine.clone()) else {
            return;
        };
        if let Some(m) = self.job.machines.get_mut(&machine) {
            match number {
                Some(n) => m.tool_numbers.insert(tool.to_string(), n),
                None => m.tool_numbers.remove(tool),
            };
        }
    }
}
