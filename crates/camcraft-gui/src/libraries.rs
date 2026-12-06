//! The open jobs and the libraries their tools and machines follow
//! ([decision 0077]): what takes the tool library and the machine library as
//! the app holds them, gives a library item an id where a job is to follow it
//! and it has none, and hands each job what it follows.
//!
//! Nothing here reads a file; giving ids saves the library they are given
//! in, once, as an edit there is saved.
//!
//! [decision 0077]: ../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_core::job::ToolSpec;
use camcraft_session::library::follow::{Libraries, Place, Standing, links_by_name};

use crate::document::{Document, Level};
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

/// Use machine `which` of the machine library or the System ones for `doc`:
/// given an id where it has none, so the job's copy follows it. Its name in
/// the job; none where there is no such machine.
pub fn adopt_machine(
    doc: &mut Document,
    machines: &mut MachineManager,
    which: &Which,
) -> Option<String> {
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
    Some(doc.adopt_machine(name, &machine))
}

/// Give `doc`'s tool `tool` a number no other tool of the job has: in the
/// tool library, where it follows a tool of the person's there, so it stays
/// so, and every job that follows it follows; else the job's copy alone.
pub fn renumber(doc: &mut Document, tools: &mut ToolManager, tool: &str) {
    let free = doc.free_number();
    let Some(spec) = doc.job.tools.get(tool) else {
        return;
    };
    let libs = Libraries {
        tools: tools.followed(),
        machines: None,
        system_machines: &[],
    };
    if let (Standing::Follows(place), Some(id)) = (libs.tool_standing(spec), spec.id.clone()) {
        let said = if tools.renumber(&id, free) {
            (
                Level::Info,
                format!("tool '{tool}' is T{free} now, in the tool library"),
            )
        } else {
            (
                Level::Warn,
                format!(
                    "tool '{tool}' is the System library's '{}', which can't be changed: copy it \
                     to your library to give it another number",
                    place.name()
                ),
            )
        };
        doc.note(said.0, said.1);
        return;
    }
    if let Some(spec) = doc.job.tools.get_mut(tool) {
        spec.number = free;
    }
}

/// Add `doc`'s machine `name`, which is not in the machine library, to it,
/// so the job's copy follows it from then on. A profile file its post names
/// from the job's folder is named by where it is on the computer, in the
/// library and in the job's copy: the two are the same, and the library is
/// not the job's folder.
pub fn add_machine(doc: &mut Document, machines: &mut MachineManager, name: &str) {
    let Some(mut machine) = doc.job.machines.get(name).cloned() else {
        return;
    };
    if !camcraft_session::builtin_posts().any(|b| b.eq_ignore_ascii_case(&machine.post)) {
        machine.post = camcraft_session::fs::resolve(&doc.dir(), &machine.post)
            .display()
            .to_string();
        if let Some(m) = doc.job.machines.get_mut(name) {
            m.post.clone_from(&machine.post);
        }
    }
    let Some((there, id)) = machines.add(name, &machine) else {
        doc.note(
            Level::Warn,
            format!("machine '{name}' could not be added: the machine library could not be read"),
        );
        return;
    };
    doc.link("machine", name, &id);
    doc.note(
        Level::Info,
        format!("machine '{name}' is in the machine library as '{there}' now, and follows it"),
    );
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
