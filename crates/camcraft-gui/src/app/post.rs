//! Posting from the app, each program by itself ([decision 0136]), so one that
//! cannot be posted keeps no other from it: rendering its files into its folder, writing them, or asking first where a
//! setup did not pass its checks or a file where a program goes is not the
//! job's own ([decision 0112]); and recording what was written, so the tree
//! can say it is current. Rendering and writing are the worker's, off the
//! UI thread, and so is looking at the files a job recorded writing. One on a
//! machine that says so is written by itself as soon as its setup
//! has been generated and passed, never with a question: where a
//! question would be needed it is left, and says why.
//!
//! [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md
//! [decision 0136]: ../../../../docs/decisions/0136-machines-and-their-programs.md

use camcraft_session::{Posted, Posting, SessionError, Written};
use eframe::egui;

use super::App;
use crate::document::{Level, ProgramId, Ticket};
use crate::worker::{DocId, Request, Task};

/// A program's files rendered and waiting on [`super::prompts::Prompt::Post`].
pub(super) struct Planned {
    /// The job it is of.
    pub doc: DocId,
    /// Which posting it is.
    ticket: Ticket,
    /// What would be written.
    pub plan: Posting,
}

impl App {
    /// Post every program of job `id`. The Log opens where one cannot be
    /// posted, and says which and why: the others are posted all the same.
    pub(super) fn post_all(&mut self, ctx: &egui::Context, id: DocId) {
        let programs = self.find(id).map(|d| d.programs()).unwrap_or_default();
        self.post_programs(ctx, id, programs, false);
    }

    /// Post job `id`'s `programs`, each by itself: render its files, to write
    /// them once rendered, or ask first when its setup did not pass its checks
    /// ([`App::planned`]); `auto` where they post by themselves, which never
    /// asks. One that cannot be posted now is said so on the job and left.
    pub(super) fn post_programs(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        programs: Vec<ProgramId>,
        auto: bool,
    ) {
        for program in programs {
            self.post_one(ctx, id, &program, auto);
        }
    }

    /// Post program `program` of job `id` ([`App::post_programs`]).
    fn post_one(&mut self, ctx: &egui::Context, id: DocId, program: &ProgramId, auto: bool) {
        let Some(doc) = self.find(id) else {
            return;
        };
        if doc.is_writing(program) {
            return;
        }
        if let Some(why) = doc.program_blocker(program) {
            let said = format!("'{}' was not posted: {why}", doc.program_label(program));
            doc.note(Level::Warn, said);
            self.log_open |= !auto;
            return;
        }
        let Some((.., ran)) = doc.run_for_program(program) else {
            return;
        };
        let request = Request::Post {
            job: Box::new(doc.job.clone()),
            program: program.clone(),
            ran: Box::new(ran),
            job_dir: doc.dir(),
            models: doc.model_contents(),
        };
        let ticket = doc.begin_writing(program);
        self.worker
            .start(ctx, id, Task::Post { ticket, auto }, request);
    }

    /// Posting `ticket` of job `id` came to nothing, for `why`: said on the
    /// job, of its program, and in the Log, which opens where it was asked for.
    /// By itself, it is not tried again until the job changes.
    fn not_posted(&mut self, id: DocId, (ticket, auto): (Ticket, bool), level: Level, why: &str) {
        let Some(doc) = self.find(id) else {
            return;
        };
        if let Some(writing) = doc.writing(ticket) {
            doc.end_writing(ticket);
            if auto {
                doc.program_failed(&writing.now);
            }
            let said = format!(
                "'{}' was not posted: {why}",
                doc.program_label(&writing.now)
            );
            doc.note(level, said);
        }
        self.log_open |= !auto;
    }

    /// The files of posting `ticket` of job `id` have been rendered, or could
    /// not be: write them, or ask first when its setup did not pass its checks
    /// or a file is in the way. Posted by itself, `auto`, it is never asked
    /// about: one that would need it is left, and said so.
    pub(super) fn planned(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        (ticket, auto): (Ticket, bool),
        planned: Result<Posting, SessionError>,
    ) {
        let plan = match planned {
            Ok(plan) => plan,
            Err(e) => {
                return self.not_posted(id, (ticket, auto), Level::Error, &e.to_string());
            }
        };
        let Some(doc) = self.find(id) else {
            return;
        };
        // The machine profile file it was rendered with, as read for it.
        doc.profiles_posted_with(&plan.profiles);
        if !plan.needs_confirming() {
            return self.write_post(ctx, id, (ticket, auto), plan, false);
        }
        if !auto {
            // Asked now, or once the questions already waiting are answered.
            self.post_plans.push_back(Planned {
                doc: id,
                ticket,
                plan,
            });
            return;
        }
        if !plan.refused.is_empty() {
            let why = "it posts by itself only where its setup passes its checks, and it did NOT";
            return self.not_posted(id, (ticket, auto), Level::Warn, why);
        }
        // A file in the way of one posted by itself: never replaced and never
        // asked about. The program is held, saying why, until it is posted by
        // hand or its folder or file name changes.
        let Some(writing) = doc.writing(ticket) else {
            return;
        };
        doc.end_writing(ticket);
        let in_the_way: Vec<String> = plan
            .in_the_way
            .iter()
            .map(|w| format!("{}.", w.said()))
            .collect();
        let why = in_the_way.join(" ");
        doc.note(
            Level::Warn,
            format!(
                "'{}' was not posted by itself, because a file is in the way. {why} Press Post \
                 to replace it, or give it another folder or file name.",
                doc.program_label(&writing.now)
            ),
        );
        doc.hold_program(&writing.now, why);
    }

    /// The program asked about first among those waiting on an answer
    /// ([`super::prompts::Prompt::Post`]), one whose job has since been closed let go of.
    pub(super) fn post_asked(&mut self) -> Option<&Planned> {
        let docs = &self.docs;
        self.post_plans
            .retain(|p| docs.iter().any(|d| d.id == p.doc));
        self.post_plans.front()
    }

    /// The program asked about is to be written, `write`, over whatever is in
    /// its way, or not: the next waiting is asked about after it.
    pub(super) fn post_answered(&mut self, ctx: &egui::Context, write: bool) {
        self.post_anyway = false;
        let Some(Planned { doc, ticket, plan }) = self.post_plans.pop_front() else {
            return;
        };
        if write {
            self.write_post(ctx, doc, (ticket, false), plan, true);
        } else if let Some(doc) = self.find(doc) {
            doc.end_writing(ticket);
        }
    }

    /// Post setup `setup` of job `id` from the job its Program tab asked it
    /// posted from, to show in the dock: off this thread, as every posting
    /// is ([`crate::playback::program`]).
    pub(super) fn post_program(&mut self, ctx: &egui::Context, id: DocId, setup: &str) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let job_dir = doc.dir();
        let Some(state) = doc.setups.get(setup) else {
            return;
        };
        let (Some(ran), Some(job)) = (&state.ran, state.program.asked()) else {
            return;
        };
        let Some(index) = job.setups.iter().position(|s| s.name == setup) else {
            return;
        };
        let request = Request::List {
            job: Box::new(job.clone()),
            setup: index,
            ran: Box::new(ran.ran.clone()),
            job_dir,
        };
        let task = Task::List {
            setup: setup.to_string(),
            key: ran.scene_key,
        };
        self.worker.start(ctx, id, task, request);
    }

    /// Write the files of posting `ticket` of job `id`, rendered: the worker
    /// writes them, and [`App::written`] says how that went and records them.
    /// `replace` where the person was shown the files in the way and said to
    /// write over them.
    fn write_post(
        &mut self,
        ctx: &egui::Context,
        id: DocId,
        (ticket, auto): (Ticket, bool),
        plan: Posting,
        replace: bool,
    ) {
        if self.find(id).is_none() {
            return;
        }
        let task = Task::Write {
            ticket,
            auto,
            refused: !plan.refused.is_empty(),
            posted: plan.posted.first().cloned(),
        };
        let request = Request::Write {
            posting: Box::new(plan),
            replace,
        };
        self.worker.start(ctx, id, task, request);
    }

    /// The files of posting `ticket` of job `id` have been written, or not:
    /// what was written is recorded in the job, `posted`, and said on it;
    /// `refused` where its setup did not pass its checks.
    pub(super) fn written(
        &mut self,
        id: DocId,
        (ticket, auto): (Ticket, bool),
        (refused, posted): (bool, Option<&Posted>),
        written: Result<Written, SessionError>,
    ) {
        let written = match written {
            Ok(written) => written,
            Err(e) => {
                return self.not_posted(id, (ticket, auto), Level::Error, &e.to_string());
            }
        };
        let Some(doc) = self.find(id) else {
            return;
        };
        let Some(writing) = doc.writing(ticket) else {
            return;
        };
        doc.end_writing(ticket);
        if let Some(posted) = posted {
            doc.record_posted(&writing, posted);
        }
        let label = doc.program_label(&writing.now);
        if refused {
            let said = format!("posted '{label}' although its setup did NOT pass its checks");
            doc.note(Level::Warn, said);
        }
        let how = if auto { " by itself" } else { "" };
        let into = doc
            .program_folder(&writing.now)
            .map_or_else(String::new, |f| format!(" into {}", f.display()));
        let files = match written.programs {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        };
        doc.note(Level::Info, format!("posted '{label}'{how}: {files}{into}"));
        for gone in &written.removed {
            doc.note(
                Level::Info,
                format!(
                    "deleted {}, which '{label}' no longer writes",
                    gone.path.display()
                ),
            );
        }
        for warning in written.warnings {
            doc.note(Level::Warn, warning);
        }
    }

    /// Show the folder `program` of job `id` is written into in the system's
    /// file manager, and say so on the job if that could not be done.
    pub(super) fn show_program_folder(&mut self, id: DocId, program: &ProgramId) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let Some(folder) = doc.program_folder(program) else {
            return;
        };
        if let Err(e) = camcraft_ui::file_manager::open(&folder) {
            doc.note(
                Level::Error,
                format!("the folder {} could not be shown: {e}", folder.display()),
            );
        }
    }

    /// Write, by themselves, the programs of every open job that want it
    /// ([`crate::document::Document::programs_to_post`]), each
    /// job's programs' standing worked out again first where the job or
    /// what is loaded has changed, from what is in memory; and have the
    /// worker look at the files each job recorded writing where they have
    /// not been looked at, or the window has just come back to the front,
    /// when another program may have changed them.
    pub(super) fn post_wanted(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        let back = focused && !self.focused;
        self.focused = focused;
        let mut wanted = Vec::new();
        for doc in &mut self.docs {
            if back {
                doc.look_at_files_again();
            }
            doc.refresh_standings();
            let files = doc.wanted_file_looks();
            if !files.is_empty() {
                let request = Request::LookAtFiles { files };
                self.worker.start(ctx, doc.id, Task::LookAtFiles, request);
            }
            let programs = doc.programs_to_post();
            if !programs.is_empty() {
                wanted.push((doc.id, programs));
            }
        }
        for (id, programs) in wanted {
            self.post_programs(ctx, id, programs, true);
        }
    }
}
