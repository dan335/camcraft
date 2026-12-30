//! The open jobs and the libraries their tools and machines follow
//! ([decision 0077]): what takes the tool library and the machine library as
//! the app holds them, gives a library item an id where a job is to follow it
//! and it has none, and hands each job what it follows.
//!
//! Nothing here reads a file; giving ids saves the library they are given
//! in, once, as an edit there is saved.
//!
//! [decision 0077]: ../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_job::{Machine, TableTool, ToolSpec};
use camcraft_session::library::follow::{Libraries, Place, links_by_name};

use crate::document::{At, Document, Level, NewTool};
use crate::machines::{MachineManager, Which};
use crate::tools::manager::ToolManager;

/// The libraries as they stand, for jobs to follow.
pub fn libraries<'a>(tools: &'a ToolManager, machines: &'a MachineManager) -> Libraries<'a> {
    Libraries {
        tools: tools.followed(),
        machines: machines.followed(),
        system_machines: machines.system(),
    }
}

/// Link each tool and machine of `doc`, just opened, that has no id, as a
/// job made before ids has none, to the library item of its name where one
/// can be told ([`links_by_name`]), giving the item an id where it has none;
/// and say in the job's log what was linked, and what was not and why.
pub fn link_opened(doc: &mut Document, tools: &mut ToolManager, machines: &mut MachineManager) {
    let links = links_by_name(&doc.job, &libraries(tools, machines));
    for link in links {
        let (what, name) = (link.what, link.name);
        let (place, id) = match link.to {
            Ok(found) => found,
            Err(why) => {
                doc.note(
                    Level::Info,
                    format!("{what} '{name}' does not follow the {what} library: {why}"),
                );
                continue;
            }
        };
        let id = id.or_else(|| match &place {
            Place::Tool(folder, n) => tools.give_id(folder, n),
            Place::Machine(n) => machines.give_id(n),
            Place::SystemMachine(_) => None,
        });
        match id {
            Some(id) => {
                doc.link(what, &name, &id);
                doc.note(
                    Level::Info,
                    format!(
                        "{what} '{name}' is linked to the {what} library's '{}' by its name, \
                         and follows it from now on",
                        place.label()
                    ),
                );
            }
            None => doc.note(
                Level::Warn,
                format!(
                    "{what} '{name}' could not be linked to the {what} library's '{}'",
                    place.label()
                ),
            ),
        }
    }
    // The ids given, written once.
    tools.save_library();
    machines.save_library();
}

/// Use the tool library's tool `name` of the folder at `folder`, `spec`, for
/// an operation of `doc`: given an id where it has none, so the job's copy
/// follows it. Its name in the job.
pub fn adopt_tool(
    doc: &mut Document,
    tools: &mut ToolManager,
    (folder, name): (&[String], &str),
    spec: &ToolSpec,
) -> String {
    let spec = match tools.give_id(folder, name) {
        Some(id) => ToolSpec {
            id: Some(id),
            ..spec.clone()
        },
        None => spec.clone(),
    };
    tools.save_library();
    doc.adopt_tool(name, &spec)
}

/// Replace tool `old` of `doc` with `new`, of the folder at `folder` where it
/// is the tool library's, in the operations `chosen`
/// ([`Document::replace_tool`]): given an id where it has none, so the job's
/// copy follows it. Its name in the job; none where nothing was replaced.
pub fn replace_tool(
    doc: &mut Document,
    tools: &mut ToolManager,
    (old, new, folder): (&str, NewTool, &[String]),
    chosen: &[At],
) -> Option<String> {
    let new = match new {
        NewTool::OfLibrary(name, mut spec) => {
            spec.id = tools.give_id(folder, &name).or(spec.id);
            tools.save_library();
            NewTool::OfLibrary(name, spec)
        }
        of_job @ NewTool::OfJob(_) => of_job,
    };
    doc.replace_tool(old, &new, chosen)
}

/// Load the tool library's tool `name` of the folder at `folder`, `spec`, in
/// the person's machine `machine`, under `under` in its tool table, or the
/// next number: given an id where it has none, for the table to find it by.
/// Only the machine library asks: a job never changes a machine.
pub fn load_tool(
    machines: &mut MachineManager,
    tools: &mut ToolManager,
    (machine, under): (&str, Option<u32>),
    ((folder, name), spec): ((&[String], &str), &ToolSpec),
) {
    let mut held = TableTool::of(name, spec);
    held.id = tools.give_id(folder, name).or(held.id);
    tools.save_library();
    machines.load_tool(machine, under, held);
}

/// The person's machines, each with the tools its table holds named and
/// shaped as the tool library has them now, for the tool library to say
/// where a tool is loaded.
pub fn machines_with_tools(
    tools: &ToolManager,
    machines: &MachineManager,
) -> Vec<(String, Machine)> {
    let libs = libraries(tools, machines);
    let all = libs.machines.into_iter().flatten();
    all.filter(|(_, m)| !m.tool_table.is_empty())
        .map(|(name, m)| {
            let machine = Machine {
                tool_table: libs.tool_table(m),
                ..m.clone()
            };
            (name.clone(), machine)
        })
        .collect()
}

/// Use machine `which` of the machine library or the System ones for `doc`:
/// given an id where it has none, so the job's copy follows it. Its name in
/// the job; none where there is no such machine.
pub fn adopt_machine(
    doc: &mut Document,
    machines: &mut MachineManager,
    which: &Which,
) -> Option<String> {
    let (name, machine) = to_follow(machines, which)?;
    Some(doc.adopt_machine(&name, &machine))
}

/// The machine a new job starts on, and its name: the person's, where they
/// have one and no more. With none or several, it is for them to choose.
pub fn only_machine(machines: &mut MachineManager) -> Option<(String, Machine)> {
    let mut names = machines.followed()?.keys();
    let (Some(name), None) = (names.next().cloned(), names.next()) else {
        return None;
    };
    to_follow(machines, &Which::Mine(name))
}

/// Machine `which` of the machine library or the System ones, and its name,
/// as a job takes it: with an id to follow it by, given it where it has none.
fn to_follow(machines: &mut MachineManager, which: &Which) -> Option<(String, Machine)> {
    let (name, mut machine) = match which {
        Which::Mine(n) => (n, machines.followed()?.get(n)?.clone()),
        Which::System(n) => (
            n,
            machines
                .system()
                .iter()
                .find_map(|(s, m)| (s == n).then(|| m.clone()))?,
        ),
    };
    if let Which::Mine(n) = which {
        machine.id = machines.give_id(n).or(machine.id);
        machines.save_library();
    }
    Some((name.clone(), machine))
}

/// Open the tool library on `doc`'s tool `tool`, where it follows one there.
pub fn show_tool(doc: &Document, tools: &mut ToolManager, tool: &str) {
    if let Some(id) = doc.job.tools.get(tool).and_then(|t| t.id.as_deref()) {
        tools.show_id(id);
    }
}

/// Open the machine library on `doc`'s machine `name`, where it follows one
/// there.
pub fn show_machine(doc: &Document, machines: &mut MachineManager, name: &str) {
    if let Some(id) = doc.job.machines.get(name).and_then(|m| m.id.as_deref()) {
        machines.show_id(id);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
