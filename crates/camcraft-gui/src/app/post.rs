//! Posting from the app, by NC program ([decision 0075]): rendering an NC
//! program's files into its folder, writing them, or asking first where a
//! setup did not pass its checks; and recording what was written, so the
//! tree can say it is current. Rendering and writing are the worker's, off the
//! UI thread. An NC program that says so is written by itself as soon as
//! every setup it writes has been generated and passed, never with a
//! question.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md

use camcraft_core::job::NcProgram;
use camcraft_session::{Posted, Posting, SessionError, Written, output_folder};
use eframe::egui;

use super::App;
use super::prompts::Prompt;
use crate::document::Level;
use crate::worker::{DocId, Request, Task};

impl App {
    /// Render job `id`'s NC programs `names` into their folders, to write them
    /// once rendered, or ask first when a setup did not pass its checks
    /// ([`App::planned`]); `auto` where they post by themselves, which never
    /// asks. One that cannot be written now is said so on the job and left.
    pub(super) fn post_outputs(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        names: &[String],
        auto: bool,
    ) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let mut outputs: Vec<NcProgram> = Vec::new();
        let mut runs = Vec::new();
        for name in names {
            if let Some(why) = doc.output_blocker(name) {
                doc.note(
                    Level::Warn,
                    format!("NC program '{name}' not posted: {why}"),
                );
                continue;
            }
            let Some(o) = doc.output(name) else {
                continue;
            };
            outputs.push(o.clone());
            for run in doc.runs_for_output(name) {
                if !runs
                    .iter()
                    .any(|(i, m, _): &(usize, Option<String>, _)| *i == run.0 && *m == run.1)
                {
                    runs.push(run);
                }
            }
        }
        if outputs.is_empty() {
            return;
        }
        let names: Vec<String> = outputs.iter().map(|o| o.name.clone()).collect();
        for name in &names {
            doc.writing_output(name, true);
        }
        let request = Request::Post {
            job: Box::new(doc.job.clone()),
            outputs,
            runs,
            job_dir: doc.dir(),
            models: doc.model_contents(),
        };
        let task = Task::Post {
            outputs: names,
            auto,
        };
        self.worker.start(ctx, id, task, request);
    }

    /// Job `id`'s NC programs `names` have been rendered, or could not be:
    /// write them, or ask first when a setup did not pass its checks. Posted
    /// by themselves, `auto`, they are never asked about: one that would need
    /// it is left, and said so.
    pub(super) fn planned(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        (names, auto): (Vec<String>, bool),
        planned: Result<Posting, SessionError>,
    ) {
        // The machine profile files it was rendered with, as read for it.
        if let (Ok(plan), Some(doc)) = (&planned, self.find(id)) {
            doc.profiles_posted_with(&plan.profiles);
        }
        match planned {
            Err(e) => {
                if let Some(doc) = self.find(id) {
                    for name in &names {
                        doc.writing_output(name, false);
                        if auto {
                            doc.output_failed(name);
                        }
                    }
                    doc.note(Level::Error, format!("not posted: {e}"));
                }
            }
            Ok(plan) if plan.needs_confirming() && auto => {
                if let Some(doc) = self.find(id) {
                    for name in &names {
                        doc.writing_output(name, false);
                        doc.output_failed(name);
                    }
                    doc.note(
                        Level::Warn,
                        "not posted by itself: a setup did NOT pass its checks".to_string(),
                    );
                }
            }
            Ok(plan) if plan.needs_confirming() => {
                self.post_plan = Some((id, names, plan));
                self.post_anyway = false;
                // Asked now, or once the question already waiting is answered.
                if self.prompt.is_none() {
                    self.prompt = Some(Prompt::Post);
                }
            }
            Ok(plan) => self.write_post(ctx, id, (names, auto), plan),
        }
    }

    /// Job `id`'s NC programs `names` were not written after all, as asked:
    /// no longer being written.
    pub(super) fn post_dropped(&mut self, id: DocId, names: &[String]) {
        if let Some(doc) = self.find(id) {
            for name in names {
                doc.writing_output(name, false);
            }
        }
    }

    /// Write job `id`'s NC programs `names`, rendered: the worker writes
    /// them, and [`App::written`] says how that went and records them.
    pub(super) fn write_post(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        (names, auto): (Vec<String>, bool),
        plan: Posting,
    ) {
        if self.find(id).is_none() {
            return;
        }
        let task = Task::Write {
            outputs: names,
            auto,
            refused: plan.refused.iter().map(|(s, _)| s.clone()).collect(),
            posted: plan.posted.clone(),
        };
        let request = Request::Write {
            posting: Box::new(plan),
        };
        self.worker.start(ctx, id, task, request);
    }

    /// Job `id`'s NC programs `names` have been written, or not: what was
    /// written is recorded in the job, `posted`, and said on it; `refused` are
    /// the setups among them that did not pass their checks.
    pub(super) fn written(
        &mut self,
        id: DocId,
        (names, auto): (&[String], bool),
        (refused, posted): (&[String], &[Posted]),
        written: Result<Written, SessionError>,
    ) {
        let Some(doc) = self.find(id) else {
            return;
        };
        for name in names {
            doc.writing_output(name, false);
        }
        match written {
            Ok(written) => {
                doc.record_posted(posted);
                for setup in refused {
                    doc.note(
                        Level::Warn,
                        format!("posted '{setup}' although it did NOT pass its checks"),
                    );
                }
                let dir = doc.dir();
                let into: Vec<String> = names
                    .iter()
                    .filter_map(|n| doc.output(n))
                    .map(|o| {
                        format!(
                            "'{}' into {}",
                            o.name,
                            output_folder(o, &dir, None).display()
                        )
                    })
                    .collect();
                let how = if auto { " by itself" } else { "" };
                doc.note(
                    Level::Info,
                    format!(
                        "posted {} program(s){how}: NC program {}",
                        written.programs,
                        into.join(", ")
                    ),
                );
                for (output, path) in &written.removed {
                    doc.note(
                        Level::Info,
                        format!(
                            "removed {}, which NC program '{output}' no longer writes",
                            path.display()
                        ),
                    );
                }
                for warning in written.warnings {
                    doc.note(Level::Warn, warning);
                }
            }
            Err(e) => {
                if auto {
                    for name in names {
                        doc.output_failed(name);
                    }
                }
                doc.note(Level::Error, format!("posting failed: {e}"));
            }
        }
    }

    /// Show NC program `name` of job `id`'s folder in the system's file
    /// manager, and say so on the job if that could not be done.
    pub(super) fn show_output_folder(&mut self, id: DocId, name: &str) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let Some(o) = doc.output(name) else {
            return;
        };
        let folder = output_folder(o, &doc.dir(), None);
        if let Err(e) = crate::ui::file_manager::open(&folder) {
            doc.note(
                Level::Error,
                format!(
                    "NC program '{name}''s folder, {}, could not be shown: {e}",
                    folder.display()
                ),
            );
        }
    }

    /// Write, by themselves, the NC programs of every open job that say so
    /// and want it ([`crate::document::Document::outputs_to_post`]), each
    /// job's NC programs' standing worked out again first where the job or
    /// what is loaded has changed, from what is in memory.
    pub(super) fn post_wanted(&mut self, ctx: &egui::Context) {
        let mut wanted = Vec::new();
        for doc in &mut self.docs {
            doc.refresh_standings();
            let names = doc.outputs_to_post();
            if !names.is_empty() {
                wanted.push((doc.id, names));
            }
        }
        for (id, names) in wanted {
            self.post_outputs(ctx, id, &names, true);
        }
    }
}
