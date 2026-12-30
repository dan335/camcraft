//! A job's tools and machines follow the libraries they came from
//! ([decision 0077]).
//!
//! A job keeps its own copy of each tool and machine, so its file is complete
//! in itself and `camcraft job` runs it with no library. In the app, a copy
//! that knows which library item it is of, by its `id`, is made equal to that
//! item, every field, whenever the job or the library changes: what the
//! library says is what the job cuts with; but for a machine's `tool_numbers`
//! and `given_numbers`, which number the job's own tools and stay the job's,
//! and what the library calls the tool, which the copy says where the job
//! calls it something else. The tools in a machine's tool table are said as
//! the tool library has them now ([`Libraries::tool_table`]). A copy whose
//! item is no longer in the library stays as it is. A copy with no id, from a job made before ids,
//! is linked to the library item of its name once, as the job is opened
//! ([`links_by_name`]).
//!
//! What is here reads and changes jobs and libraries in memory only: it
//! reads no file. The app holds the libraries and gives a library item its id
//! where it has none.
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use std::collections::BTreeMap;

use camcraft_job::{Job, JobMachine, Machine, TableTool, ToolSpec};
use serde::Serialize;
use toml::Value;

use super::system::{SYSTEM, is_system};
use super::{Folder, FolderPath};

/// The libraries a job's tools and machines follow, as the app holds them.
#[derive(Clone, Copy)]
pub struct Libraries<'a> {
    /// The tool library, the System library's folder in it; `None` where the
    /// person's could not be read, when no tool follows.
    pub tools: Option<&'a Folder>,
    /// The person's machines; `None` where they could not be read, when no
    /// machine follows.
    pub machines: Option<&'a BTreeMap<String, Machine>>,
}

/// Where a library item is: a tool's folders and name, or a machine's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A tool of the tool library, its folders and name; the System library's
    /// are under its folder.
    Tool(FolderPath, String),
    /// One of the person's machines, by name.
    Machine(String),
}

impl Place {
    /// How a person reads where it is: `machine_01/flat-6`, `my router`.
    pub fn label(&self) -> String {
        match self {
            Self::Tool(folder, name) => {
                let mut at = folder.clone();
                at.push(name.clone());
                at.join("/")
            }
            Self::Machine(name) => name.clone(),
        }
    }

    /// The name it has there.
    pub fn name(&self) -> &str {
        match self {
            Self::Tool(_, name) | Self::Machine(name) => name,
        }
    }

    /// Whether it is built in, and so cannot be changed.
    pub fn is_system(&self) -> bool {
        match self {
            Self::Tool(folder, _) => is_system(folder),
            Self::Machine(_) => false,
        }
    }
}

/// Where a job's tool or machine stands against its library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// It is of a library item, which is there, and follows it.
    Follows(Place),
    /// It is of a library item that is not in the library now: it stays as
    /// it is.
    NotInLibrary,
    /// It is of no library item: made before ids, and no item of its name
    /// could be told for it.
    NotLinked,
    /// The library could not be read, so nothing follows it.
    NotRead,
}

impl Libraries<'_> {
    /// The tool whose id is `id`, and where it is.
    pub fn tool(&self, id: &str) -> Option<(Place, &ToolSpec)> {
        let (folder, name, tool) = self.tools?.find_id(id)?;
        Some((Place::Tool(folder, name.to_string()), tool))
    }

    /// The machine whose id is `id`, and where it is.
    pub fn machine(&self, id: &str) -> Option<(Place, &Machine)> {
        let mut machines = self.machines?.iter();
        let (name, m) = machines.find(|(_, m)| m.id.as_deref() == Some(id))?;
        Some((Place::Machine(name.clone()), m))
    }

    /// The tool table of `machine` with each tool named and shaped as the
    /// tool library has it now, by its id: as it is where the library has no
    /// such tool, which is still in the machine, or was not read.
    pub fn tool_table(&self, machine: &Machine) -> BTreeMap<u32, TableTool> {
        let now = |held: &TableTool| {
            let (at, tool) = self.tool(held.id.as_deref()?)?;
            Some(TableTool::of(at.name(), tool))
        };
        machine
            .tool_table
            .iter()
            .map(|(n, held)| (*n, now(held).unwrap_or_else(|| held.clone())))
            .collect()
    }

    /// Where a job's tool `tool` stands.
    pub fn tool_standing(&self, tool: &ToolSpec) -> Standing {
        match (&tool.id, self.tools) {
            (_, None) => Standing::NotRead,
            (None, _) => Standing::NotLinked,
            (Some(id), _) => self
                .tool(id)
                .map_or(Standing::NotInLibrary, |(at, _)| Standing::Follows(at)),
        }
    }

    /// Where a job's machine `machine` stands.
    pub fn machine_standing(&self, machine: &Machine) -> Standing {
        match (&machine.id, self.machines) {
            (_, None) => Standing::NotRead,
            (None, _) => Standing::NotLinked,
            (Some(id), _) => self
                .machine(id)
                .map_or(Standing::NotInLibrary, |(at, _)| Standing::Follows(at)),
        }
    }
}

/// A tool or machine of a job made equal to its library's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    /// `tool` or `machine`.
    pub what: &'static str,
    /// Its name in the job, now.
    pub name: String,
    /// What the job called it, where the library calls it something else now:
    /// a machine only.
    pub was: Option<String>,
    /// What changed, setting by setting: `stickout 30 → 40`.
    pub changes: Vec<String>,
}

impl Followed {
    /// The log's line for it: `tool 'flat-6' follows the tool library:
    /// stickout 30 → 40`.
    pub fn line(&self) -> String {
        let named = self
            .was
            .as_ref()
            .map(|was| format!("name '{was}' → '{}'", self.name));
        let changes: Vec<String> = named.into_iter().chain(self.changes.clone()).collect();
        format!(
            "{} '{}' follows the {} library: {}",
            self.what,
            self.name,
            self.what,
            changes.join(", ")
        )
    }
}

/// What the job is to call its machine `i`, which the library calls `there`:
/// that, or, where another machine of the job has that name, that with a
/// number after it, the one it has where it has one.
fn called(job: &Job, i: usize, there: &str) -> Option<String> {
    let now = job.machines.get(i)?.name.as_str();
    let free = job.free_machine_name(there, Some(now));
    let numbered = now
        .strip_prefix(there)
        .and_then(|rest| rest.strip_prefix(" (")?.strip_suffix(')'))
        .is_some_and(|k| k.parse::<u32>().is_ok());
    let keeps = now == free || (free != there && numbered);
    (!keeps).then_some(free)
}

/// Make every tool and machine of `job` that is of a library item there
/// equal to it, every field but a machine's `tool_numbers` and
/// `given_numbers`, which are the job's, and a tool's `library_name`, which
/// says what the library calls it; and call each such machine what the library
/// calls it, as it can be renamed there alone. Those of an item not there, or of a library not read, are left.
/// What was changed, item by item.
pub fn follow(job: &mut Job, libs: &Libraries<'_>) -> Vec<Followed> {
    let mut out = Vec::new();
    for (name, tool) in &mut job.tools {
        let Some((at, there)) = tool.id.as_deref().and_then(|id| libs.tool(id)) else {
            continue;
        };
        // Asked every frame: compared as they stand before anything is copied.
        let called = (at.name() != name).then(|| at.name().to_string());
        let was = std::mem::replace(&mut tool.library_name, there.library_name.clone());
        let same = there == tool && was == called;
        tool.library_name = was;
        if !same {
            let there = ToolSpec {
                library_name: called,
                ..there.clone()
            };
            out.push(Followed {
                what: "tool",
                name: name.clone(),
                was: None,
                changes: differences(tool, &there),
            });
            *tool = there;
        }
    }
    for i in 0..job.machines.len() {
        let Some((at, there)) = job
            .machines
            .get(i)
            .and_then(|m| libs.machine(m.spec.id.as_deref()?))
        else {
            continue;
        };
        let to = called(job, i, at.name());
        let Some(JobMachine {
            name,
            spec: machine,
            ..
        }) = job.machines.get_mut(i)
        else {
            continue;
        };
        // The numbers it gives the job's tools are the job's own: kept.
        let there = Machine {
            tool_table: libs.tool_table(there),
            tool_numbers: machine.tool_numbers.clone(),
            given_numbers: machine.given_numbers.clone(),
            ..there.clone()
        };
        if to.is_none() && there == *machine {
            continue;
        }
        let was = to.map(|to| std::mem::replace(name, to));
        out.push(Followed {
            what: "machine",
            name: name.clone(),
            was,
            changes: differences(machine, &there),
        });
        *machine = there;
    }
    out
}

/// What differs from `from` to `to`, setting by setting as a job file has
/// them: `stickout 30 → 40`, `presets.0.feed 1500 → 1800`, `flutes none → 2`.
fn differences<T: Serialize>(from: &T, to: &T) -> Vec<String> {
    let (a, b) = (leaves(from), leaves(to));
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    let shown = |v: Option<&Value>| v.map_or_else(|| "none".to_string(), Value::to_string);
    keys.into_iter()
        .filter(|k| a.get(*k) != b.get(*k))
        .map(|k| format!("{k} {} → {}", shown(a.get(k)), shown(b.get(k))))
        .collect()
}

/// Every setting of `value` as a job file writes it, by its place.
fn leaves<T: Serialize>(value: &T) -> BTreeMap<String, Value> {
    fn walk(path: &str, value: &Value, out: &mut BTreeMap<String, Value>) {
        let at = |key: &str| {
            if path.is_empty() {
                key.to_string()
            } else {
                format!("{path}.{key}")
            }
        };
        match value {
            Value::Table(t) => {
                for (k, v) in t {
                    walk(&at(k), v, out);
                }
            }
            Value::Array(list) if list.iter().all(Value::is_table) => {
                for (i, v) in list.iter().enumerate() {
                    walk(&at(&i.to_string()), v, out);
                }
            }
            v => {
                out.insert(path.to_string(), v.clone());
            }
        }
    }
    let mut out = BTreeMap::new();
    if let Ok(v) = Value::try_from(value) {
        walk("", &v, &mut out);
    }
    out
}

/// A job's tool or machine made before ids, and the library item of its name
/// it is to be linked to, where one can be told for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// `tool` or `machine`.
    pub what: &'static str,
    /// Its name in the job.
    pub name: String,
    /// The item it is of, and the id that item has, if it has one yet; or
    /// why none could be told.
    pub to: Result<(Place, Option<String>), String>,
}

/// The library item each tool and machine of `job` that has no id is to be
/// linked to, by its name: a tool to the person's library first, then the System
/// one; where several tools there share the name, the one with the same cutting
/// geometry ([`ToolSpec::shape`]) if exactly one has
/// it; otherwise none, and why. A machine is linked only to one that posts
/// as it does: followed, the job's would take the library's post, and a
/// program posted for one controller is not to be written for another by
/// opening the job ([decision 0081]). Nothing of a library not read is
/// looked at.
///
/// [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md
pub fn links_by_name(job: &Job, libs: &Libraries<'_>) -> Vec<Link> {
    let mut out = Vec::new();
    if let Some(root) = libs.tools {
        for (name, tool) in job.tools.iter().filter(|(_, t)| t.id.is_none()) {
            out.push(Link {
                what: "tool",
                name: name.clone(),
                to: tool_of_name(root, name, tool),
            });
        }
    }
    if let Some(machines) = libs.machines {
        for m in job.machines.iter().filter(|m| m.spec.id.is_none()) {
            let (name, ours) = (&m.name, &m.spec);
            let found = machines
                .get(name)
                .map(|m| (Place::Machine(name.clone()), m));
            let to = match found {
                None => Err(format!(
                    "no machine in the machine library is called '{name}'"
                )),
                Some((place, m)) if m.post != ours.post => Err(format!(
                    "the machine library's '{}' posts with '{}', and the job's with '{}'",
                    place.name(),
                    m.post,
                    ours.post
                )),
                Some((place, m)) => Ok((place, m.id.clone())),
            };
            out.push(Link {
                what: "machine",
                name: name.clone(),
                to,
            });
        }
    }
    out
}

/// The tool of `root` that a job's tool `name`, `tool`, is to be linked to
/// ([`links_by_name`]).
fn tool_of_name(
    root: &Folder,
    name: &str,
    tool: &ToolSpec,
) -> Result<(Place, Option<String>), String> {
    let all = root.walk();
    let named = |system: bool| -> Vec<&(FolderPath, &str, &ToolSpec)> {
        all.iter()
            .filter(|(f, n, _)| *n == name && is_system(f) == system)
            .collect()
    };
    let mine = named(false);
    let (found, whose) = if mine.is_empty() {
        (named(true), SYSTEM)
    } else {
        (mine, "tool library")
    };
    let chosen: Vec<_> = match found.as_slice() {
        [] => return Err(format!("no tool in the tool library is called '{name}'")),
        [one] => vec![*one],
        several => {
            let alike: Vec<_> = several
                .iter()
                .copied()
                .filter(|(_, _, t)| t.shape().is_as(&tool.shape()))
                .collect();
            if alike.len() != 1 {
                return Err(format!(
                    "{} tools in the {whose} are called '{name}', and {} of them \
                     {} its shape",
                    several.len(),
                    alike.len(),
                    if alike.len() == 1 { "has" } else { "have" }
                ));
            }
            alike
        }
    };
    let [(folder, n, t)] = chosen.as_slice() else {
        return Err(format!("no tool in the tool library is called '{name}'"));
    };
    Ok((Place::Tool(folder.clone(), (*n).to_string()), t.id.clone()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
