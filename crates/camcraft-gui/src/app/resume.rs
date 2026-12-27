//! Resuming a setup's program partway from the app ([decision 0124]): from
//! an operation's menu in the tree, at its start, or from the Program tab,
//! at the move under the playhead. The program is the one the Program tab
//! shows, for the machine the dock shows the run of. It is posted and
//! checked off this thread, then the app says what it will write, where,
//! and where it starts, and writes it once told to.
//!
//! [decision 0124]: ../../../../docs/decisions/0124-resuming-a-program.md

use camcraft_session::{ResumeAt, ResumedProgram, SessionError};
use eframe::egui;

use super::App;
use super::prompts::{Answer, Prompt, answer};
use crate::document::{Level, Status};
use camcraft_ui::widgets::{self, Variant};
use crate::worker::{DocId, Request, Task};

impl App {
    /// Post a program that resumes setup `setup` of job `id` at `at`, from
    /// its run shown, posted from the job as the Program tab posts it: the
    /// job as it is, or, where the run shown is out of date, as it ran.
    /// Refused, and said on the job, where the setup has no run or did not
    /// pass its checks.
    pub(super) fn resume_from(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        setup: &str,
        at: ResumeAt,
    ) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let job_dir = doc.dir();
        let stale = doc.status(setup) == Status::Stale;
        let asked = doc.setups.get(setup).and_then(|s| s.ran.as_ref()).map(|r| {
            let job = if stale {
                r.job.clone()
            } else {
                doc.job.clone()
            };
            (job, r.ran.clone())
        });
        let Some((job, ran)) = asked else {
            doc.note(
                Level::Warn,
                format!("not resumed: setup '{setup}' has not been generated"),
            );
            return;
        };
        if !ran.passed() {
            doc.note(
                Level::Warn,
                format!(
                    "not resumed: setup '{setup}' did NOT pass its checks, so no program of it \
                     is written from the app"
                ),
            );
            return;
        }
        let Some(index) = job.setups.iter().position(|s| s.name == setup) else {
            return;
        };
        let request = Request::Resume {
            job: Box::new(job),
            setup: index,
            ran: Box::new(ran),
            job_dir,
            at,
        };
        self.worker.start(ctx, id, Task::Resume, request);
    }

    /// A program that resumes a setup of job `id` posted, or why it could
    /// not be: asked about before it is written.
    pub(super) fn resumed(&mut self, id: DocId, resumed: Result<ResumedProgram, SessionError>) {
        match resumed {
            Ok(r) => {
                self.resume_plan = Some((id, r));
                if self.prompt.is_none() {
                    self.prompt = Some(Prompt::Resume);
                }
            }
            Err(e) => {
                if let Some(doc) = self.find(id) {
                    doc.note(Level::Error, format!("not resumed: {e}"));
                }
            }
        }
    }

    /// Write the program waiting on [`Prompt::Resume`].
    fn write_resumed(&mut self, ctx: &egui::Context) {
        if let Some((id, r)) = self.resume_plan.take() {
            let request = Request::WriteResumed {
                resumed: Box::new(r),
            };
            self.worker.start(ctx, id, Task::WriteResumed, request);
        }
    }

    /// A program that resumes a setup of job `id` written, or not: said on
    /// the job.
    pub(super) fn resume_written(
        &mut self,
        id: DocId,
        (r, written): (ResumedProgram, Result<(), SessionError>),
    ) {
        let Some(doc) = self.find(id) else {
            return;
        };
        match written {
            Ok(()) => {
                let then = if r.then.is_empty() {
                    String::new()
                } else {
                    format!(
                        " After it, run {}, as posting writes them.",
                        r.then.join(", ")
                    )
                };
                doc.note(
                    Level::Info,
                    format!(
                        "wrote {}: it resumes setup '{}' at operation {} '{}', move {}.{then}",
                        r.path.display(),
                        r.setup,
                        r.from.op + 1,
                        r.op_name,
                        r.from.at
                    ),
                );
            }
            Err(e) => doc.note(Level::Error, format!("not written: {e}")),
        }
    }

    /// Write a program that resumes a setup partway: what it is, where it
    /// goes, and where it starts, said first.
    pub(super) fn resume_prompt(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        then: &mut Option<Answer>,
        done: &mut bool,
    ) {
        let Some((_, r)) = self.resume_plan.as_ref() else {
            *done = true;
            return;
        };
        widgets::dialog(
            ui,
            &format!("Write {}?", r.file()),
            |ui| {
                ui.label(format!(
                    "This program starts setup '{}' at operation {}, '{}', move {}, and does \
                     the rest of {}.",
                    r.setup,
                    r.from.op + 1,
                    r.op_name,
                    r.from.at,
                    r.of
                ));
                if r.moved_back() {
                    ui.label(format!(
                        "Move {} is partway into a hole, a plunge, a ramp or a helix, so the \
                         program starts at move {}, where that began.",
                        r.asked.at, r.from.at
                    ));
                }
                ui.label(
                    "It sets up the machine as every program does, raises the tool to the top \
                     of its travel, goes across above where it starts, and feeds down to the \
                     cut there at the plunge feed. Nothing it does before then cuts the stock \
                     as the setup leaves it at that point.",
                );
                if !r.then.is_empty() {
                    ui.label(format!(
                        "After it, run {}, as posting writes them.",
                        r.then.join(", ")
                    ));
                }
                let folder = r
                    .path
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                ui.label(widgets::hint_text(format!(
                    "It is written into {folder}, for {}.",
                    r.profile.name
                )));
            },
            |ui| {
                if answer(ui, Variant::Primary, "Write the program").clicked() {
                    let ctx = ctx.clone();
                    *then = Some(Box::new(move |app: &mut Self| app.write_resumed(&ctx)));
                }
                if answer(ui, Variant::Ghost, "Cancel").clicked() {
                    *done = true;
                }
            },
        );
    }
}
