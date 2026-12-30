//! A job's tools and machines following their libraries ([decision 0077]).
//!
//! Each tool and machine of the job that is of a library item, by its id, is
//! made equal to that item, a machine's name too, whenever the job or the library changes, as each
//! frame asks ([`Document::follow_libraries`]). That is no edit to undo: it
//! is made in the jobs kept to undo and redo to as well, so no undo brings an
//! old copy back, and it leaves the job wanting saving. A job made before
//! ids has its items linked by name as it is opened ([`Document::link`]), as
//! no edit to undo either.
//!
//! [decision 0077]: ../../../../docs/decisions/0077-jobs-follow-their-libraries.md

use camcraft_job::Job;
use camcraft_session::library::follow::{self, Libraries};

use super::{Document, Level};

/// Whether each library's not being read has been said for a job: once,
/// until it is read again.
#[derive(Debug, Default)]
pub struct Unread {
    tools: bool,
    machines: bool,
}

impl Document {
    /// Make every tool and machine of the job that is of an item of `libs`
    /// equal to it, in the job and in every job kept to undo and redo to, and
    /// say in the log what changed, item by item. A library not read: nothing
    /// follows it, said once.
    pub fn follow_libraries(&mut self, libs: &Libraries<'_>) {
        let followed = follow::follow(&mut self.job, libs);
        if !followed.is_empty() {
            // A tool now in a machine's tool table has no number given it.
            self.job.keep_tool_numbers();
            let checkpoint = std::iter::once(&mut self.checkpoint);
            let steps = self.history.steps_mut().map(|step| &mut step.job);
            for job in checkpoint.chain(steps) {
                follow::follow(job, libs);
                job.keep_tool_numbers();
            }
            for f in &followed {
                // What the job keeps of a machine renamed goes with it.
                if let Some(was) = &f.was {
                    self.machine_renamed(was, &f.name);
                }
                self.note(Level::Info, f.line());
            }
        }
        let linked = |job: &Job| {
            (
                job.tools.values().any(|t| t.id.is_some()),
                job.specs().any(|m| m.id.is_some()),
            )
        };
        let (tools, machines) = linked(&self.job);
        let unread = [
            (libs.tools.is_none(), tools, "tool"),
            (libs.machines.is_none(), machines, "machine"),
        ];
        for (not_read, has, what) in unread {
            let said = match what {
                "tool" => &mut self.unread.tools,
                _ => &mut self.unread.machines,
            };
            if !not_read {
                *said = false;
            } else if has && !*said {
                *said = true;
                self.note(
                    Level::Warn,
                    format!(
                        "the {what} library could not be read, so no {what} of this job \
                         follows it until it is"
                    ),
                );
            }
        }
    }

    /// Link the job's `what` (`tool` or `machine`) `name` to the library item
    /// whose id is `id`: in the job, and in every job kept to undo and redo
    /// to that has it with the id it has now or none, as no edit to undo. It
    /// follows the item from then on.
    pub fn link(&mut self, what: &str, name: &str, id: &str) {
        fn slot<'a>(job: &'a mut Job, what: &str, name: &str) -> Option<&'a mut Option<String>> {
            match what {
                "tool" => job.tools.get_mut(name).map(|t| &mut t.id),
                _ => job.spec_mut(name).map(|m| &mut m.id),
            }
        }
        let was = slot(&mut self.job, what, name).and_then(|s| s.clone());
        let link = |job: &mut Job| {
            if let Some(s) = slot(job, what, name)
                && (s.is_none() || *s == was)
            {
                *s = Some(id.to_string());
            }
        };
        link(&mut self.job);
        link(&mut self.checkpoint);
        for step in self.history.steps_mut() {
            link(&mut step.job);
        }
    }
}
