//! The window: open jobs in tabs, each with its tree on the left, the properties of
//! what is selected on the right and the part in the middle; the log, the checks,
//! the tool library and the settings in windows of their own.
//!
//! A job is a document, as in any program: New, Open, Save, Save As and Close,
//! with a prompt before unsaved work is lost. Each tab keeps its own models,
//! results and view, and switching between them is immediate.
//!
//! What runs is exactly what `camcraft job` runs. Generate takes the setup as the
//! app holds it and goes through `camcraft-session`, so the app never holds a
//! second opinion about the engine.
//!
//! The menu bar and the job tabs are in [`menu`], the start screen in
//! [`start`], what is said when a job cannot be opened in [`opening`], the
//! questions the app stops to ask in [`prompts`], and posting in [`post`].

mod finishing;
mod menu;
mod opening;
mod parts;
mod post;
mod prompts;
mod resume;
mod saving;
mod shown;
#[cfg(all(test, feature = "ui-snapshots"))]
mod snapshot;
mod start;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_job;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_machines;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_posting;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests_saving;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_tools;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests_top;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests_tree;

use std::path::{Path, PathBuf};

use camcraft_session::SessionError;
use eframe::egui;

use crate::browser::{self, BrowserAction};
use crate::document::{
    Document, Level, Load, ModelSlot, NewTool, Selection, Showing, Status, Wanted, next_key,
};
use crate::file_dialog::{self, AppFileDialog, FileRequest, Finished, SaveTo};
use crate::libraries;
use crate::machines::MachineManager;
use crate::machines::MadeFor;
use crate::machines::choice::MachineChoice;
use crate::picking::Picking;
use crate::playback;
use crate::playback::transport;
use crate::properties::{self, HeightPlanes, PropAction, ViewPicks};
use crate::settings::{FolderAsked, Settings};
use crate::shared::{Said, Shared};
use crate::tools::manager::ToolManager;
use crate::tools::picker::{For, Numbers, Outcome, Over, Picked, ToolPicker};
use crate::tools::replace::{self, ReplaceTool};
use crate::worker::{DocId, Reply, Request, Task, Worker};
use camcraft_ui::field::pending;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::themes::Follower;
use camcraft_ui::widgets;
use camcraft_view::viewport::{Content, Viewport};

use prompts::Prompt;

/// Where each kind of file was last picked from ([`file_dialog::Folders`]).
const STORAGE_FOLDERS: &str = "file_folders";
const STORAGE_SETTINGS: &str = "settings";
const STORAGE_RECENT: &str = "recent_jobs";
/// Jobs remembered under Open Recent.
const RECENT: usize = 10;

/// A session error, worded for this app rather than for the command line.
pub fn explain(e: &SessionError) -> String {
    match e {
        SessionError::InModel { name, source }
            if matches!(**source, SessionError::StlNeedsUnits) =>
        {
            format!(
                "model '{name}' is an STL, which carries no units. Choose millimetres or \
                 inches for it; guessing would make an inch part 25.4 times too small."
            )
        }
        other => other.to_string(),
    }
}

/// The colour a log line of `level` is written in: body text, or the status
/// colour for a warning or an error.
fn log_color(level: Level) -> egui::Color32 {
    match level {
        Level::Info => theme::egui_color(theme::text_2()),
        Level::Warn => widgets::Level::Warn.color(),
        Level::Error => widgets::Level::Err.color(),
    }
}

/// The file a dialog for `request` is about, if there is one, for it to start
/// beside: the job's own file for Save As, or a bare `{title}.camcraft` for a
/// job never saved; where a missing model was, for finding it.
fn dialog_about(docs: &[Document], request: &FileRequest) -> Option<PathBuf> {
    let doc = docs.iter().find(|d| Some(d.id) == request.doc())?;
    match request {
        FileRequest::SaveJob(_) => Some(
            doc.path
                .clone()
                .unwrap_or_else(|| PathBuf::from(format!("{}.camcraft", doc.title()))),
        ),
        FileRequest::Locate(_, name) => {
            let model = doc.job.models.iter().find(|m| &m.name == name)?;
            Some(camcraft_session::files::fs::resolve(
                &doc.dir(),
                &model.path,
            ))
        }
        _ => None,
    }
}

/// The app's state.
pub struct App {
    docs: Vec<Document>,
    /// The tab showing.
    active: usize,
    /// Whose camera the viewport holds: a job and what it shows, a setup, or
    /// a layout or a model alone.
    shown: Option<(DocId, Showing)>,
    /// Where a "go there" brings the view in, once the setup it went to is
    /// what the view shows ([`shown::Focus`]).
    focus: Option<shown::Focus>,
    worker: Worker,
    viewport: Viewport,
    /// Picking in the view: what is armed, under the pointer, and looked at.
    picking: Picking,
    /// The tab of the selected operation the properties panel shows, as of the
    /// panel's last drawing.
    operation_tab: Option<properties::OperationTab>,
    /// What the panel last showed.
    panel_of: Option<(DocId, Selection)>,
    /// The selected operation's heights, drawn while its Heights tab shows.
    planes: HeightPlanes,
    dialog: AppFileDialog,
    /// The tool library, in a window inside the app when open.
    tools: ToolManager,
    /// The machine library, in a window inside the app when open.
    machines: MachineManager,
    picker: Option<ToolPicker>,
    /// Replacing a tool of a job with the one picked, while it is asked about.
    replacing: Option<ReplaceTool>,
    settings: Settings,
    /// Where everything the shared folder holds is kept now.
    shared: Shared,
    /// Keeps the window drawn in the theme the settings choose.
    themes: Follower,
    settings_open: bool,
    /// Where the dock's top was last drawn, or infinity with no job open:
    /// the windows are kept above it ([`App::dock`]).
    dock_top: f32,
    /// What generates, as the dock had it this frame, laid over the foot of
    /// the view ([`crate::progress::overlay`]).
    generating: Option<crate::progress::Strip>,
    /// Whether the log window is open.
    log_open: bool,
    /// The lines of the app's own log taken off the start screen, by their
    /// places in it, which only grows.
    dismissed: std::collections::BTreeSet<usize>,
    /// Whether the person has been told that the shared folder is not there,
    /// since it last was.
    folder_told: bool,
    /// Whether the checks window is open.
    checks_open: bool,
    recent: Vec<PathBuf>,
    prompt: Option<Prompt>,
    /// Close this job once it has been saved.
    close_after_save: Option<DocId>,
    /// The saves that failed, each said in turn ([`Prompt::NotSaved`]).
    not_saved: std::collections::VecDeque<saving::NotSaved>,
    /// The app is closing, what was unsaved saved or let go of: nothing is
    /// asked any more.
    quitting: bool,
    /// What happened outside any job.
    log: Vec<(Level, String)>,
    /// The job that could not be opened last, and why: one at a time, until
    /// the next attempt to open one ([`opening`]).
    opening: Option<opening::OpenFailed>,
    /// Programs rendered and waiting on [`Prompt::Post`], each asked about in
    /// turn.
    post_plans: std::collections::VecDeque<post::Planned>,
    /// A program that resumes a setup of job `doc` partway, posted and
    /// waiting on [`Prompt::Resume`] to be written ([`resume`]).
    resume_plan: Option<(DocId, camcraft_session::ResumedProgram)>,
    /// Job `doc`, to be saved at a path the file dialog never asked about,
    /// waiting on [`Prompt::Replace`]: see [`file_dialog::SaveTo::AskFirst`].
    replace: Option<(DocId, PathBuf)>,
    /// Whether posting a setup that did not pass its checks has been confirmed.
    post_anyway: bool,
    /// Whether the window was at the front when last asked: coming back to
    /// it, the files each job recorded writing are looked at again.
    focused: bool,
    /// What waits on what is typed into a field being taken, done once the
    /// panels are drawn, in the same frame ([`finishing`]).
    after: Vec<finishing::After>,
    /// STEP files of several bodies chosen to add, each waiting on its
    /// question, in turn ([`Prompt::Parts`]).
    asked: std::collections::VecDeque<parts::Asked>,
}

impl App {
    /// The app, restoring what it remembers.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let folders = cc
            .storage
            .and_then(|s| eframe::get_value(s, STORAGE_FOLDERS))
            .unwrap_or_default();
        let mut settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, STORAGE_SETTINGS))
            .unwrap_or_default();
        // Everything the shared folder holds, from it where one is chosen.
        let mut said = Vec::new();
        let shared = Shared::start(&mut settings, &mut said);
        camcraft_ui::themes::keep_in(shared.themes());
        let mut themes = Follower::default();
        themes.show(&cc.egui_ctx, &settings.theme);
        let recent: Vec<PathBuf> = cc
            .storage
            .and_then(|s| eframe::get_value(s, STORAGE_RECENT))
            .unwrap_or_default();
        let recent = start::tidied(&recent);
        Self {
            docs: Vec::new(),
            active: 0,
            shown: None,
            focus: None,
            worker: Worker::default(),
            viewport: Viewport::default(),
            picking: Picking::default(),
            operation_tab: None,
            panel_of: None,
            planes: HeightPlanes::default(),
            dialog: AppFileDialog::new(folders),
            tools: ToolManager::at(shared.places().tools.clone()),
            machines: MachineManager::at(shared.places().machines.clone()),
            picker: None,
            replacing: None,
            settings,
            shared,
            themes,
            settings_open: false,
            dock_top: f32::INFINITY,
            generating: None,
            // What went wrong is on the start screen.
            log_open: false,
            dismissed: std::collections::BTreeSet::new(),
            folder_told: false,
            checks_open: false,
            recent,
            prompt: None,
            close_after_save: None,
            not_saved: std::collections::VecDeque::new(),
            quitting: false,
            log: said,
            opening: None,
            post_plans: std::collections::VecDeque::new(),
            resume_plan: None,
            replace: None,
            post_anyway: false,
            focused: true,
            after: Vec::new(),
            asked: std::collections::VecDeque::new(),
        }
    }

    /// The app, with jobs already open, as from the command line.
    pub fn with_jobs(cc: &eframe::CreationContext<'_>, jobs: Vec<PathBuf>) -> Self {
        let mut app = Self::new(cc);
        for job in jobs {
            app.open_job(&cc.egui_ctx, job);
        }
        app
    }

    /// How the job showing shows lengths: in its own unit. With none open,
    /// the unit new jobs start in.
    fn measure(&self) -> Measure {
        self.doc()
            .map_or(self.settings.measure, |d| Measure::of(d.job.unit))
    }

    fn doc(&self) -> Option<&Document> {
        self.docs.get(self.active)
    }

    fn doc_mut(&mut self) -> Option<&mut Document> {
        self.docs.get_mut(self.active)
    }

    fn find(&mut self, id: DocId) -> Option<&mut Document> {
        self.docs.iter_mut().find(|d| d.id == id)
    }

    // ---- files ----------------------------------------------------------------

    /// A new, empty job in its own tab, on the person's machine where they
    /// have only one ([`libraries::only_machine`]).
    pub fn new_job(&mut self) {
        let machine = libraries::only_machine(&mut self.machines);
        self.docs.push(Document::untitled(
            next_key(),
            self.settings.measure.length_unit(),
            machine.as_ref().map(|(name, m)| (name.as_str(), m)),
        ));
        self.active = self.docs.len() - 1;
    }

    /// Put the machine `choice` into job `id`, or in the place of the job's
    /// machine `instead`. A new one is made first, by the dialog that asks what
    /// it is, and used once it is there ([`Self::use_made_machine`]).
    fn use_machine(&mut self, id: DocId, instead: Option<String>, choice: MachineChoice) {
        let name = match choice {
            MachineChoice::Library(name) => name,
            MachineChoice::New => {
                return self
                    .machines
                    .ask_for_new(Some(MadeFor { doc: id, instead }));
            }
        };
        let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) else {
            return;
        };
        let refused = libraries::use_machine(doc, &mut self.machines, &name, instead.as_deref());
        if let Err(why) = refused {
            doc.note(Level::Warn, why);
            self.log_open = true;
        }
    }

    /// Use a machine just made, in the job it was made for.
    fn use_made_machine(&mut self) {
        if let Some((name, MadeFor { doc, instead })) = self.machines.made.take() {
            self.use_machine(doc, instead, MachineChoice::Library(name));
        }
    }

    /// Open a job file in its own tab, or show its tab if it is open already:
    /// one open under another name of the same file is found by its name
    /// alone ([`camcraft_session::files::fs::named`]), since the file system may be
    /// a network share that is asleep, and is not asked on the window's
    /// thread. A failure said of the last attempt goes: this one replaces it.
    pub fn open_job(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.opening = None;
        if let Some(i) = self.tab_of(&path) {
            self.active = i;
            return;
        }
        self.worker
            .start(ctx, next_key(), Task::Open, Request::Open { path });
    }

    /// Which tab has the job file `path` open, by its name alone.
    fn tab_of(&self, path: &Path) -> Option<usize> {
        use camcraft_session::files::fs::named;
        let wanted = named(path);
        self.docs
            .iter()
            .position(|d| d.path.as_deref().is_some_and(|p| named(p) == wanted))
    }

    /// Put job `path` first among the jobs opened lately, once
    /// ([`start::remember`]).
    fn remember(&mut self, path: &Path) {
        start::remember(&mut self.recent, path);
    }

    /// Close job `id`, asking first if it has unsaved changes.
    fn close(&mut self, id: DocId) {
        if self.find(id).is_some_and(|d| d.dirty()) {
            self.prompt = Some(Prompt::Close(id));
        } else {
            self.remove(id);
        }
    }

    fn remove(&mut self, id: DocId) {
        remove_doc(&mut self.docs, &mut self.active, id);
        if self.shown.as_ref().is_some_and(|(d, _)| *d == id) {
            self.shown = None;
        }
    }

    // ---- work -----------------------------------------------------------------

    /// Generate setup `setup` of job `at`, by its place among the open jobs,
    /// for machine `machine`: every operation not still standing from before,
    /// keeping those that are. Asked for, it says why it cannot be where it
    /// cannot.
    fn generate_in(
        &mut self,
        ctx: &egui::Context,
        at: usize,
        (setup, machine): (&str, Option<&str>),
        asked: bool,
    ) {
        let Some(doc) = self.docs.get_mut(at) else {
            return;
        };
        if let Some(why) = doc.cannot_generate_for(setup, machine, None) {
            if asked {
                doc.note(Level::Warn, format!("'{setup}' cannot run: {why}"));
            }
            return;
        }
        let Some((seq, request)) = doc.start_run(setup, machine) else {
            // Asked for while a setup it starts from is not generated as it
            // stands: once that one is.
            if asked && doc.waits_for_start(setup, machine).is_some() {
                doc.generate_after(setup, machine);
            }
            return;
        };
        let task = Task::Run {
            setup: setup.to_string(),
            seq,
        };
        self.worker.start(ctx, doc.id, task, request);
    }

    /// Generate setup `setup` of the showing job again, as asked, for every
    /// machine it is generated for: let go of whatever stopped it, and start
    /// each run that is not running, now, or, where it takes from a run for
    /// another machine in flight, or starts from a setup not generated as it
    /// stands, once that has finished ([`Document::waits`]). Each setup it
    /// starts from that is not generated as it stands is generated first.
    fn generate(&mut self, ctx: &egui::Context, setup: &str) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let earlier: Vec<String> = doc
            .setup_index(setup)
            .and_then(|i| doc.job.starts(i).ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|i| {
                let name = &doc.job.setups.get(i)?.name;
                let wants = doc.job.machines_of(i).into_iter().any(|m| {
                    matches!(
                        doc.status_for(name, m),
                        Status::NotRun | Status::Stale | Status::Stopped | Status::Failed
                    )
                });
                wants.then(|| name.clone())
            })
            .collect();
        for name in earlier {
            self.generate_one(ctx, &name);
        }
        self.generate_one(ctx, setup);
    }

    /// Generate setup `setup` of the showing job again, as
    /// [`App::generate`] does, without the setups it starts from.
    fn generate_one(&mut self, ctx: &egui::Context, setup: &str) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        doc.resume_generating(setup);
        let Some(index) = doc.setup_index(setup) else {
            return;
        };
        let idle: Vec<Option<String>> = doc
            .machines_in_turn(index)
            .into_iter()
            .filter(|m| doc.status_for(setup, *m) != Status::Running)
            .map(|m| m.map(str::to_string))
            .collect();
        for machine in idle {
            let at = self.active;
            match self.docs.get_mut(at) {
                Some(doc) if doc.waits(setup, machine.as_deref()) => {
                    doc.generate_after(setup, machine.as_deref());
                }
                Some(_) => self.generate_in(ctx, at, (setup, machine.as_deref()), true),
                None => {}
            }
        }
    }

    /// Generate every setup of the showing job again, as asked.
    fn generate_all(&mut self, ctx: &egui::Context) {
        let names: Vec<String> = self
            .doc()
            .map(|d| d.job.setups.iter().map(|s| s.name.clone()).collect())
            .unwrap_or_default();
        for name in names {
            self.generate(ctx, &name);
        }
    }

    /// Stop generating setup `setup` of the showing job: what it has made
    /// stands, and it is left as it is until it changes or is asked for.
    fn stop_generating(&mut self, setup: &str) {
        if let Some(doc) = self.docs.get_mut(self.active) {
            doc.stop_generating(setup);
        }
    }

    /// Stop generating every setup of the showing job that generates, or
    /// waits its turn to, as the dock shows them ([`Document::bars`]).
    fn stop_all(&mut self) {
        let auto = self.settings.generate;
        if let Some(doc) = self.docs.get_mut(self.active) {
            let mut names: Vec<String> = doc.bars(auto).into_iter().map(|b| b.setup).collect();
            names.dedup();
            for name in names {
                doc.stop_generating(&name);
            }
        }
    }

    /// Generate, by themselves, the setups of every open job that want it
    /// ([`Document::wanting_runs`]), once editing each has settled; stop each
    /// run in flight from whatever has changed since it was sent; and take
    /// what each has shown of the passes it is working out, to draw.
    fn generate_wanted(&mut self, ctx: &egui::Context, editing: bool) {
        let now = std::time::Instant::now();
        for at in 0..self.docs.len() {
            let Some(doc) = self.docs.get_mut(at) else {
                continue;
            };
            doc.stop_changed_runs();
            // Each setup shows its runs for the machine it is shown for.
            doc.follow_shown_machines();
            // What is being worked out, drawn as it is found.
            doc.take_previews(now);
            // Runs asked for that waited for another machine's run of their
            // setup, to take from it, or for a setup they start from, once
            // it has finished.
            for (name, machine) in doc.waited_runs() {
                self.generate_in(ctx, at, (&name, machine.as_deref()), true);
            }
            let Some(doc) = self.docs.get_mut(at) else {
                continue;
            };
            if !self.settings.generate {
                continue;
            }
            let wait = doc.until_settled(now, editing);
            if !wait.is_zero() {
                // A frame when it settles, to start it: nothing else may draw
                // one, as after a value typed and entered, the mouse still.
                ctx.request_repaint_after(wait);
                continue;
            }
            for (name, machine) in doc.wanting_runs() {
                self.generate_in(ctx, at, (&name, machine.as_deref()), false);
            }
        }
    }

    fn accept(&mut self, ctx: &egui::Context, id: DocId, task: Task, reply: Reply) {
        match (task, reply) {
            (Task::Open, Reply::Opened(path, opened)) => match *opened {
                Ok(file) => {
                    if self.opening.as_ref().is_some_and(|f| f.is_of(&path)) {
                        self.opening = None;
                    }
                    // Asked for again before it was read, or saved there
                    // meanwhile: one job is open in one tab.
                    if let Some(i) = self.tab_of(&path) {
                        self.active = i;
                        return;
                    }
                    let name = path.display().to_string();
                    let (saved_by, read_from_older) =
                        (file.saved_by(&name), file.read_from_older(&name));
                    let mut doc = Document::opened(id, Some(path.clone()), file.job);
                    let text = format!(
                        "opened {name}: {} model(s), {} setup(s)",
                        doc.job.models.len(),
                        doc.job.setups.len()
                    );
                    doc.note(Level::Info, text);
                    if let Some(note) = saved_by {
                        doc.note(Level::Info, note);
                    }
                    // Not changed until it is saved, which writes it in this
                    // build's format.
                    if let Some(note) = read_from_older {
                        doc.note(Level::Warn, note);
                    }
                    if let Err(e) = doc.job.check_common() {
                        doc.note(Level::Warn, e.to_string());
                    }
                    // A job made before ids: its tools and machines linked to
                    // the library items of their names, to follow them.
                    libraries::link_opened(&mut doc, &mut self.tools, &mut self.machines);
                    self.remember(&path);
                    self.docs.push(doc);
                    self.active = self.docs.len() - 1;
                }
                // Said on the start screen, or over the jobs open
                // ([`prompts`]), in place of what was said last.
                Err(e) => self.opening = Some(opening::OpenFailed::new(path, &e)),
            },
            (Task::Bodies { path, into }, Reply::Bodies(listed)) => {
                // One body, or a file that could not be listed, is added
                // whole: loading it says what is wrong with it, as ever.
                let asked = parts::Asked {
                    doc: id,
                    path,
                    into,
                    bodies: listed.unwrap_or_default(),
                };
                if asked.bodies.len() > 1 {
                    self.asked.push_back(asked);
                } else {
                    self.add_asked(&asked, parts::Choice::Whole);
                }
            }
            (Task::Load { what, key }, Reply::Loaded(result)) => {
                if let Some(doc) = self.find(id) {
                    doc.loaded(&what, &key, result);
                }
            }
            (Task::Run { seq, .. }, Reply::Progress(stage)) => {
                if let Some(doc) = self.find(id) {
                    doc.progressed(seq, stage);
                }
            }
            (Task::Run { seq, .. }, Reply::SoFar(so_far)) => {
                if let Some(doc) = self.find(id) {
                    let (ran, scene) = *so_far;
                    doc.so_far(seq, ran, scene);
                }
            }
            (Task::Run { seq, .. }, Reply::Ran(ran)) => {
                if let Some(doc) = self.find(id) {
                    doc.finished(seq, *ran);
                }
            }
            (Task::Shadow { ready }, Reply::Shadowed(result)) => {
                if let Some(doc) = self.find(id) {
                    doc.cast(ready, result);
                }
            }
            (Task::Measure { model, key }, Reply::Measured) => {
                if let Some(doc) = self.find(id) {
                    doc.measured(&model, &key, false);
                }
            }
            (Task::Arrange { seq }, Reply::Arranged(arranged)) => {
                if let Some(doc) = self.find(id) {
                    let (key, result, outlines) = *arranged;
                    doc.arranged(seq, key, result, outlines);
                }
            }
            (Task::Post { ticket, auto }, Reply::Planned(planned)) => {
                self.planned(ctx, id, (ticket, auto), *planned);
            }
            (Task::Resume, Reply::Resumed(resumed)) => self.resumed(id, *resumed),
            (Task::WriteResumed, Reply::ResumeWritten(written)) => {
                self.resume_written(id, *written);
            }
            (Task::List { setup, asking }, Reply::Listed(rows)) => {
                if let Some(state) = self.find(id).and_then(|d| d.setups.get_mut(&setup)) {
                    crate::playback::program::Program::posted(state, asking, *rows);
                }
            }
            (Task::ReadProfile { path }, Reply::ProfileRead(read)) => {
                if let Some(doc) = self.find(id) {
                    doc.profile_read(&path, read);
                }
            }
            (Task::LookAtFiles, Reply::FilesLooked(files)) => {
                if let Some(doc) = self.find(id) {
                    doc.files_looked_at(files);
                }
            }
            (
                Task::Write {
                    ticket,
                    auto,
                    refused,
                    posted,
                },
                Reply::Written(written),
            ) => {
                self.written(id, (ticket, auto), (refused, posted.as_ref()), written);
            }
            (task, Reply::Died(what)) => {
                let text = format!(
                    "the engine stopped while {what} and gave no answer. This is a bug; the \
                     command line may say more."
                );
                match self.find(id) {
                    Some(doc) => {
                        if let Task::Run { seq, .. } = &task {
                            doc.lost(*seq, text.clone());
                        }
                        // Not waited for again, nor asked for again.
                        if let Task::Shadow { ready } = &task {
                            doc.cast(*ready, Err("the engine stopped".into()));
                        }
                        if let Task::Measure { model, key } = &task {
                            doc.measured(model, key, true);
                        }
                        if let Task::Arrange { seq } = &task {
                            doc.arrangement_lost(*seq, "the engine stopped".into());
                        }
                        if let Task::List { setup, asking } = &task
                            && let Some(state) = doc.setups.get_mut(setup)
                        {
                            crate::playback::program::Program::posted(
                                state,
                                *asking,
                                Err("the engine stopped".into()),
                            );
                        }
                        if let Task::Post { ticket, .. } | Task::Write { ticket, .. } = &task {
                            doc.end_writing(*ticket);
                        }
                        // A look at the posted files that gave no answer is
                        // not asked for again: they stay not known.
                        if let Task::ReadProfile { path } = &task {
                            doc.profile_read(
                                path,
                                Err(SessionError::NotRead {
                                    path: path.display().to_string(),
                                }),
                            );
                        }
                        doc.note(Level::Error, text);
                    }
                    None => self.log.push((Level::Error, text)),
                }
            }
            _ => {}
        }
    }

    /// Start loading every model a job needs and does not have, and arranging
    /// its sheets where they want it.
    fn load_models(&mut self, ctx: &egui::Context) {
        for doc in &mut self.docs {
            let dir = doc.dir();
            for Load {
                what,
                def,
                key,
                how,
            } in doc.wanted_loads()
            {
                doc.loading(&what, key.clone());
                let request = match how {
                    Wanted::Read => Request::Load {
                        dir: dir.clone(),
                        model: def,
                        tolerance: doc.job.tolerance,
                    },
                    Wanted::Again(model) => Request::ReadAgain { model, def },
                    Wanted::Place(model, transform) => Request::Place { model, transform },
                };
                let task = Task::Load { what, key };
                self.worker.start(ctx, doc.id, task, request);
            }
            // The measures of the model whose panel shows, worked out off the
            // window's thread: a large model's take up to half a second.
            if let Some((model, key, loaded)) = doc.measures_wanted() {
                doc.measuring(&model, key.clone());
                let task = Task::Measure { model, key };
                self.worker
                    .start(ctx, doc.id, task, Request::Measure { model: loaded });
            }
            // Each machine profile file its machines post with, read once,
            // off the window's thread: what it says decides whether they are
            // current.
            for path in doc.wanted_profile_reads() {
                let task = Task::ReadProfile { path: path.clone() };
                self.worker
                    .start(ctx, doc.id, task, Request::ReadProfile { path });
            }
            // Its sheets, arranged again as soon as what they are laid from
            // has changed.
            if let Some(a) = doc.arrange_wanted() {
                let request = Request::Arrange {
                    key: a.key,
                    job: Box::new(a.job),
                    models: a.models,
                    outlines: a.outlines,
                    control: a.control,
                };
                let task = Task::Arrange { seq: a.seq };
                self.worker.start(ctx, doc.id, task, request);
            }
            // Once loading settles, say once which models were not found.
            let settled = !doc
                .models
                .values()
                .chain(doc.parts.values())
                .any(|s| matches!(s, ModelSlot::Loading(_)));
            // Asked once no other question is.
            if settled
                && self.prompt.is_none()
                && !doc.asked_missing
                && !doc.missing_models().is_empty()
            {
                doc.asked_missing = true;
                self.prompt = Some(Prompt::Missing(doc.id));
            }
        }
    }

    /// Undo the showing job's last edit, and show where it was.
    pub(super) fn undo(&mut self, ctx: &egui::Context) {
        if let Some(setting) = self.doc_mut().and_then(Document::undo) {
            properties::show_tab_of(ctx, &setting);
        }
    }

    /// Redo the showing job's last undone edit, and show where it was.
    pub(super) fn redo(&mut self, ctx: &egui::Context) {
        if let Some(setting) = self.doc_mut().and_then(Document::redo) {
            properties::show_tab_of(ctx, &setting);
        }
    }

    // ---- the frame ------------------------------------------------------------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let pressed =
            |mods, key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(mods, key)));
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let id = self.doc().map(|d| d.id);
        // Each once what is typed into a field is taken; those that take
        // the field away let it go.
        if pressed(shift, Key::S) {
            if let Some(id) = id {
                self.once_taken(ctx, false, move |app, _| app.save_as(id));
            }
        } else if pressed(Modifiers::COMMAND, Key::S)
            && let Some(id) = id
        {
            self.once_taken(ctx, false, move |app, _| app.save_job(id, None));
        }
        if pressed(Modifiers::COMMAND, Key::N) {
            self.once_taken(ctx, true, |app, _| app.new_job());
        }
        if pressed(Modifiers::COMMAND, Key::O) {
            self.dialog.open(FileRequest::OpenJobs);
        }
        if pressed(Modifiers::COMMAND, Key::W)
            && let Some(id) = id
        {
            self.once_taken(ctx, true, move |app, _| app.close(id));
        }
        // Esc stops picking, and leaves the tree's row last clicked selected
        // alone where several are, unless a window over everything wants it,
        // or a field: Escape there is the field's.
        let modal = self.prompt.is_some() || self.picker.is_some() || self.replacing.is_some();
        if !pending::text_has_keyboard(ctx) && !modal && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.picking.escape();
            if let Some(doc) = self.doc_mut() {
                doc.select_lead_alone();
            }
        }
        // While a library's window is open, its edits are what undo: the
        // machine library's when it is the only one open or the one on top,
        // else the tool library's. A field typed into undoes its typing.
        let typing = pending::edited(ctx) || pending::writes_as_typed(ctx);
        if !typing {
            let redo = pressed(shift, Key::Z) || pressed(Modifiers::COMMAND, Key::Y);
            let undo = !redo && pressed(Modifiers::COMMAND, Key::Z);
            let on_top = ctx.top_layer_id().map(|l| l.id) == Some(MachineManager::window_id());
            let machines = self.machines.open && (on_top || !self.tools.open);
            match (machines, self.tools.open, undo, redo) {
                (true, _, true, _) => self.machines.undo(),
                (true, _, _, true) => self.machines.redo(),
                (false, true, true, _) => self.tools.undo(),
                (false, true, _, true) => self.tools.redo(),
                (false, false, true, _) => self.undo(ctx),
                (false, false, _, true) => self.redo(ctx),
                _ => {}
            }
        }
        let n = self.docs.len();
        if n > 1 {
            let by = if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
                n - 1
            } else if pressed(Modifiers::CTRL, Key::Tab) {
                1
            } else {
                0
            };
            if by > 0 {
                self.once_taken(ctx, true, move |app, _| {
                    let n = app.docs.len().max(1);
                    app.active = (app.active + by) % n;
                });
            }
        }
    }

    fn left(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let m = self.measure();
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let id = doc.id;
        let was = doc.chosen();
        let libs = libraries::libraries(&self.tools, &self.machines);
        let actions = egui::ScrollArea::vertical()
            .id_salt("browser")
            .auto_shrink([false, false])
            .show(ui, |ui| browser::show(ui, doc, m, &libs))
            .inner;
        // Something else chosen while a field is typed into: the panel, and
        // the view, are drawn once more as they were, for the field to take
        // what is typed and let the keyboard go, and the choice is made after
        // it, this frame.
        let chosen = (doc.selection != *was.selection() && pending::under_way(&ctx)).then(|| {
            let to = doc.selection.clone();
            doc.put_back(was);
            to
        });
        if let Some(to) = chosen {
            self.once_taken(&ctx, true, move |app, _| {
                if let Some(doc) = app.find(id) {
                    doc.select(to);
                }
            });
        }
        // Each reads the job as it is once what is typed is taken.
        for a in actions {
            self.once_taken(&ctx, false, move |app, ctx| app.browser_action(ctx, id, a));
        }
    }

    /// Do what the tree asked of job `id`.
    fn browser_action(&mut self, ctx: &egui::Context, id: DocId, a: BrowserAction) {
        match a {
            BrowserAction::Save => self.save_job(id, None),
            BrowserAction::ShowJob => self.show_job_file(id),
            BrowserAction::ShowLog => self.log_open = true,
            BrowserAction::ShowChecks(selection, machine) => {
                // Selected, as its row selects it, so the checks are its
                // setup's.
                if let Some(doc) = self.find(id) {
                    if let (Selection::Setup(name), Some(machine)) = (&selection, machine) {
                        doc.run_on(name, &machine);
                    }
                    doc.select(selection);
                }
                self.checks_open = true;
            }
            BrowserAction::AddModels(into) => self.dialog.open(FileRequest::AddModels(id, into)),
            BrowserAction::Locate(name) => self.dialog.open(FileRequest::Locate(id, name)),
            BrowserAction::Show(name) => self.show_model(id, &name),
            BrowserAction::Generate(name) => self.generate(ctx, &name),
            BrowserAction::GenerateAll => self.generate_all(ctx),
            BrowserAction::Stop(name) => self.stop_generating(&name),
            BrowserAction::AddMachine(choice) => self.use_machine(id, None, choice),
            BrowserAction::ChangeMachine(from, choice) => {
                self.use_machine(id, Some(from), choice);
            }
            BrowserAction::Post(program) => self.post_programs(ctx, id, vec![program], false),
            BrowserAction::PostAll => self.post_all(ctx, id),
            BrowserAction::ShowGcode(program) => self.show_gcode(ctx, id, program),
            BrowserAction::ShowFolder(program) => self.show_program_folder(id, &program),
            BrowserAction::Resume(setup, op) => {
                self.resume_from(ctx, id, &setup, camcraft_session::ResumeAt { op, at: 0 });
            }
        }
    }

    fn right(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let m = self.measure();
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let id = doc.id;
        if self.panel_of.as_ref() != Some(&(id, doc.selection.clone())) {
            self.panel_of = Some((id, doc.selection.clone()));
            pending::shows_another(&ctx);
        }
        // Always the selected thing's panel: nothing of the simulation is
        // drawn here ([`crate::dock`]).
        let picks = ViewPicks {
            armed: self.picking.armed(id),
            shown: self.picking.shown(id),
        };
        let libs = libraries::libraries(&self.tools, &self.machines);
        let open = properties::Open {
            log: self.log_open,
            checks: self.checks_open,
        };
        let panel = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Clear of the top's hairline, and of the scroll bar, which
                // lies over what it scrolls.
                let margin = egui::Margin {
                    left: 4,
                    right: 12,
                    top: 8,
                    bottom: 16,
                };
                egui::Frame::new()
                    .inner_margin(margin)
                    .show(ui, |ui| properties::show(ui, doc, m, picks, &libs, open))
                    .inner
            })
            .inner;
        self.operation_tab = panel.operation_tab;
        if self.picking.light_model(id, panel.lit) | self.picking.light_fixture(id, panel.fixture) {
            ctx.request_repaint();
        }
        for a in panel.actions {
            match a {
                PropAction::Arm(slot) => self.picking.arm(id, slot),
                PropAction::Disarm => self.picking.disarm(),
                PropAction::HoverRow(list, i) => {
                    if self.picking.hover_row(list, i) {
                        ctx.request_repaint();
                    }
                }
                PropAction::AddModels(into) => self.dialog.open(FileRequest::AddModels(id, into)),
                PropAction::Locate(name) => self.dialog.open(FileRequest::Locate(id, name)),
                PropAction::ProgramFolder(machine, setup) => {
                    self.dialog
                        .open(FileRequest::ProgramFolder(id, machine, setup));
                }
                PropAction::Post(program) => self.post_programs(&ctx, id, vec![program], false),
                PropAction::PostAll => self.post_all(&ctx, id),
                PropAction::ShowGcode(program) => self.show_gcode(&ctx, id, program),
                PropAction::ShowFolder(program) => self.show_program_folder(id, &program),
                PropAction::PickTool(setup, op) => {
                    if let Some(doc) = self.find(id) {
                        let picker = ToolPicker::new(id, setup, op, &doc.job);
                        self.picker = Some(picker);
                        // Picked from the library as it is now, another
                        // computer's changes to a shared one included.
                        self.tools.refresh();
                    }
                }
                PropAction::ReplaceTool {
                    tool,
                    machine,
                    with,
                } => self.ask_to_replace(id, tool, machine, with.as_deref()),
                PropAction::UseMachine(instead, choice) => self.use_machine(id, instead, choice),
                PropAction::OpenMachines => self.machines.open = true,
                PropAction::ShowMachine(name) => {
                    if let Some(doc) = self.docs.iter().find(|d| d.id == id) {
                        libraries::show_machine(doc, &mut self.machines, &name);
                    }
                }
                PropAction::ShowTool(name) => {
                    if let Some(doc) = self.docs.iter().find(|d| d.id == id) {
                        libraries::show_tool(doc, &mut self.tools, &name);
                    }
                }
                PropAction::ToggleLog => self.log_open = !self.log_open,
                PropAction::ToggleChecks => self.checks_open = !self.checks_open,
            }
        }
    }

    /// What the checks found for the setup in hand, in its own window, opened
    /// from the setup's menu in the tree, its Checks button or its dot where
    /// they warned or were refused. A finding at a move, clicked, selects its
    /// operation and brings the view to it. Kept inside `area`, under the line
    /// of job tabs. It opens wide enough to read a finding on a line or two,
    /// and as tall as what it lists, up to most of `area`'s height, scrolling
    /// past that; the size a person drags it to is kept.
    fn checks_window(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let mut open = self.checks_open;
        let mut focus = None;
        let mut of = None;
        egui::Window::new("Checks")
            .constrain_to(area)
            .open(&mut open)
            // The window is as tall as what is in it, up to its height: it
            // grows to what it lists, and a person dragging it sets the
            // height past which it scrolls.
            .default_size([560.0, 0.8 * area.height()])
            .resizable(true)
            .show(ctx, |ui| {
                let Some(doc) = self.docs.get_mut(self.active) else {
                    ui.label(widgets::hint_text("No job is open."));
                    return;
                };
                let Some(name) = doc.active.clone() else {
                    ui.label(widgets::hint_text("No setup is showing."));
                    return;
                };
                of = Some((doc.id, name.clone()));
                let status = doc.status(&name);
                let state = doc.setup_state_mut(&name);
                if state.ran.is_none() {
                    ui.label(widgets::hint_text(format!(
                        "'{name}' has not been generated yet."
                    )));
                    return;
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        focus = playback::checks(ui, state, status);
                    });
            });
        self.checks_open = open;
        if let (Some(gone), Some((id, setup))) = (focus, of) {
            self.gone_to(ctx, id, setup, gone);
        }
    }

    /// What happened, in its own window, opened from the Job row's menu or
    /// the Job panel's Log button, or with no job open the Log button beside
    /// Settings: the tree, the panels and the view already say what matters
    /// as it happens. Kept inside `area`, under the line of job tabs.
    fn log_window(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let mut open = self.log_open;
        egui::Window::new("Log")
            .constrain_to(area)
            .open(&mut open)
            .default_size([640.0, 280.0])
            .resizable(true)
            .show(ctx, |ui| self.log_panel(ui));
        self.log_open = open;
    }

    fn log_panel(&self, ui: &mut egui::Ui) {
        let lines = self.doc().map_or(&self.log, |d| &d.log);
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (level, text) in lines {
                    ui.label(
                        egui::RichText::new(text)
                            .monospace()
                            .color(log_color(*level)),
                    );
                }
            });
    }

    /// Hand the viewport the camera of what is now showing, a setup, or a
    /// layout or a model alone, keeping the last one's.
    fn swap_camera(&mut self) {
        let now = self.doc().and_then(|d| Some((d.id, d.showing()?)));
        if now == self.shown {
            return;
        }
        let camera = self.viewport.camera();
        if let Some((id, showing)) = self.shown.take()
            && let Some(doc) = self.docs.iter_mut().find(|d| d.id == id)
        {
            // What it showed as it was left, to fit it again if that has
            // changed when it is shown again.
            let bounds = state_of(doc, &showing).and_then(|s| playback::bounds(s));
            if let Some(view) = doc.view_of_mut(&showing) {
                view.camera = Some(camera);
                view.left_bounds = bounds;
            }
        }
        if let Some((id, showing)) = &now
            && let Some(doc) = self.docs.iter_mut().find(|d| d.id == *id)
        {
            let state = match showing {
                Showing::Setup(name) => Some(doc.setup_state_mut(name)),
                alone => state_of(doc, alone),
            };
            if let Some(state) = state {
                // Changed while something else was shown: fitted again.
                let changed = state.view.left_bounds.is_some()
                    && playback::bounds(state) != state.view.left_bounds;
                self.viewport
                    .use_camera(state.view.camera, state.view.framing, changed);
            }
        }
        self.shown = now;
    }

    /// Show the file dialog asked for, parented on `window`, and do what one
    /// that has just finished was for.
    fn file_dialog_results(&mut self, ctx: &egui::Context, window: &eframe::Frame) {
        let docs = &self.docs;
        let finished = self
            .dialog
            .update(ctx, window, |request| dialog_about(docs, request));
        let (request, paths) = match finished {
            None => return,
            Some(Finished::Chosen(request, paths)) => (request, paths),
            Some(Finished::Failed(request, why)) => {
                self.file_dialog_failed(&request, why);
                return;
            }
        };
        match request {
            FileRequest::OpenJobs => {
                for p in paths {
                    self.open_job(ctx, p);
                }
            }
            FileRequest::SaveJob(id) => {
                if let Some(chosen) = paths.first() {
                    match file_dialog::save_target(chosen, Path::exists) {
                        SaveTo::Write(path) => self.save_job(id, Some(path)),
                        SaveTo::AskFirst(path) => self.replace = Some((id, path)),
                    }
                }
            }
            FileRequest::AddModels(id, into) => self.add_model_files(ctx, id, paths, into),
            FileRequest::Locate(id, name) => {
                if let (Some(doc), Some(path)) = (self.find(id), paths.first()) {
                    doc.locate_model(&name, path);
                }
            }
            FileRequest::ProgramFolder(id, machine, setup) => {
                if let (Some(doc), Some(path)) = (self.find(id), paths.first()) {
                    // Found from the job's folder where it is saved, so they
                    // move together.
                    let folder = match &doc.path {
                        Some(_) => camcraft_session::files::fs::relative_path(&doc.dir(), path),
                        None => path.display().to_string(),
                    };
                    if let Some(s) = doc
                        .job
                        .machine_mut(&machine)
                        .and_then(|m| m.program_mut(&setup))
                    {
                        s.folder = Some(folder);
                    }
                }
            }
            FileRequest::ImportTools => {
                for path in &paths {
                    self.tools.import_csv(path);
                }
            }
            // The setting only: everything follows it ([`Self::keep_shared`]).
            FileRequest::SharedFolder => {
                if let Some(folder) = paths.into_iter().next() {
                    self.settings.shared_folder = Some(folder);
                }
            }
            // Kept in the library by where it is: the library writes it from
            // its own folder where it is in it.
            FileRequest::Profile(machine) => {
                if let Some(path) = paths.first() {
                    self.machines.post_with_file(machine.as_deref(), path);
                    for doc in &mut self.docs {
                        doc.read_profile_again(path);
                    }
                }
            }
        }
    }

    /// Keep everything the shared folder holds where Settings says
    /// ([`Shared::follow`]), and the preferences written to it once editing
    /// settles; what happened in the Log, which opens for a failure over a job.
    /// The start screen shows the folder missing for as long as it is; with a
    /// job open, it is said once.
    fn keep_shared(&mut self, ctx: &egui::Context, editing: bool) {
        let focused = ctx.input(|i| i.focused);
        let mut said = self.shared.follow(
            &mut self.settings,
            &mut self.tools,
            &mut self.machines,
            (focused, self.settings_open),
        );
        if !editing {
            said.extend(self.shared.write_preferences(&mut self.settings));
        }
        camcraft_ui::themes::keep_in(self.shared.themes());
        self.say(said);
        match self.shared.missing() {
            None => self.folder_told = false,
            Some(folder) if !self.folder_told && !self.docs.is_empty() => {
                let text = format!(
                    "{}: {}. {}",
                    opening::FOLDER_MISSING,
                    folder.display(),
                    opening::folder_advice(false)
                );
                if let Some(doc) = self.doc_mut() {
                    doc.note(Level::Error, text);
                }
                self.log_open = true;
                self.folder_told = true;
            }
            Some(_) => {}
        }
    }

    /// Put `said` in the app's log, which the start screen shows, and in that
    /// of the job open, if one is, as that is the Log seen then, opening it for
    /// a failure.
    fn say(&mut self, said: Vec<Said>) {
        if let Some(doc) = self.doc_mut() {
            let failed = said.iter().any(|(level, _)| *level == Level::Error);
            for (level, text) in &said {
                doc.note(*level, text.clone());
            }
            self.log_open |= failed;
        }
        self.log.extend(said);
    }

    /// Something asked for of job `id` could not be done, `text`: put in its
    /// log, or the app's where it is of no job, and the Log opened to show it.
    fn failed(&mut self, id: Option<DocId>, text: String) {
        match id.and_then(|id| self.find(id)) {
            Some(doc) => doc.note(Level::Error, text),
            None => self.log.push((Level::Error, text)),
        }
        self.log_open = true;
    }

    /// Show job `id`'s file in its folder, in the system's file manager.
    fn show_job_file(&mut self, id: DocId) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let Some(path) = doc.path.clone() else {
            return;
        };
        if let Err(e) = camcraft_ui::file_manager::show(&path) {
            let text = format!("the job's file could not be shown in its folder: {e}");
            self.failed(Some(id), text);
        }
    }

    /// Show model `name` of job `id` in its folder, in the system's file
    /// manager.
    fn show_model(&mut self, id: DocId, name: &str) {
        let Some(doc) = self.find(id) else {
            return;
        };
        let Some(model) = doc.job.models.iter().find(|m| m.name == name) else {
            return;
        };
        let file = camcraft_session::files::fs::resolve(&doc.dir(), &model.path);
        if let Err(e) = camcraft_ui::file_manager::show(&file) {
            let text = format!("'{name}' could not be shown in its folder: {e}");
            self.failed(Some(id), text);
        }
    }

    /// Say that the file dialog for `request` failed, and `why`: on its job,
    /// in the tool library for an import, or the app's own log for opening.
    fn file_dialog_failed(&mut self, request: &FileRequest, why: String) {
        if *request == FileRequest::ImportTools {
            self.tools.report_error(why);
            return;
        }
        self.failed(request.doc(), why);
    }

    fn tool_picker(&mut self, ctx: &egui::Context) {
        let Some(picker) = self.picker.as_mut() else {
            return;
        };
        let target = picker.target.clone();
        // Over a job, its tools in the job's unit; a machine is of no job.
        let doc = match &target {
            For::Operation(id, ..) | For::Replace(id, ..) => {
                let Some(doc) = self.docs.iter_mut().find(|d| d.id == *id) else {
                    self.picker = None;
                    return;
                };
                Some(doc)
            }
            For::Machine(..) => None,
        };
        let m = doc
            .as_ref()
            .map_or(self.settings.measure, |d| Measure::of(d.job.unit));
        let over = match (&target, &doc) {
            (For::Operation(_, setup, _), Some(doc)) => {
                let on = doc.shown_machine_of(setup);
                Over {
                    job: Some(&doc.job),
                    numbers: Numbers::Job(on),
                }
            }
            (For::Replace(_, _, machine), Some(doc)) => Over {
                job: Some(&doc.job),
                numbers: Numbers::Job(machine.clone()),
            },
            (For::Machine(name, _), _) => Over {
                job: None,
                numbers: Numbers::Machine(self.machines.followed().and_then(|m| m.get(name))),
            },
            _ => return,
        };
        let (picked, preset) = match picker.show(ctx, &over, self.tools.library(), m) {
            Outcome::Open => return,
            Outcome::Cancelled => {
                self.picker = None;
                return;
            }
            Outcome::Chosen { tool, preset } => {
                self.picker = None;
                (tool, preset)
            }
        };
        match (target, doc) {
            (For::Operation(_, setup, op), Some(doc)) => {
                let name = match picked {
                    Picked::Job(name) => name,
                    Picked::Library(folder, name, spec) => {
                        libraries::adopt_tool(doc, &mut self.tools, (&folder, &name), &spec)
                    }
                };
                doc.use_tool(&setup, op, name, preset.as_deref());
            }
            (For::Replace(id, old, _), _) => {
                let (new, folder) = match picked {
                    Picked::Job(name) => (NewTool::OfJob(name), Vec::new()),
                    Picked::Library(folder, name, spec) => (NewTool::OfLibrary(name, spec), folder),
                };
                self.replacing = Some(ReplaceTool::new(id, old, new, folder));
            }
            (For::Machine(machine, under), _) => {
                if let Picked::Library(folder, name, spec) = picked {
                    libraries::load_tool(
                        &mut self.machines,
                        &mut self.tools,
                        (&machine, under),
                        ((&folder, &name), &spec),
                    );
                }
            }
            _ => {}
        }
    }

    /// Ask to replace tool `tool` of job `id`: with the tool library's of id
    /// `with`, or, for none, one to be picked, the tools under their numbers
    /// on the job's machine `machine`.
    fn ask_to_replace(
        &mut self,
        id: DocId,
        tool: String,
        machine: Option<String>,
        with: Option<&str>,
    ) {
        // As it is now, another computer's changes to a shared one included.
        self.tools.refresh();
        if !self.docs.iter().any(|d| d.id == id) {
            return;
        }
        let Some(with) = with else {
            self.picker = Some(ToolPicker::to_replace(id, tool, machine));
            return;
        };
        let found = self.tools.followed().and_then(|lib| lib.find_id(with));
        if let Some((folder, name, spec)) = found {
            let new = NewTool::OfLibrary(name.to_string(), Box::new(spec.clone()));
            self.replacing = Some(ReplaceTool::new(id, tool, new, folder));
        }
    }

    /// The dialog that replaces a tool, while it is open.
    fn replace_tool(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.replacing.as_mut() else {
            return;
        };
        let Some(doc) = self.docs.iter_mut().find(|d| d.id == dialog.doc) else {
            self.replacing = None;
            return;
        };
        let outcome = dialog.show(ctx, doc, Measure::of(doc.job.unit));
        if outcome == replace::Outcome::Open {
            return;
        }
        let Some(dialog) = self.replacing.take() else {
            return;
        };
        if let replace::Outcome::Replace(chosen) = outcome {
            libraries::replace_tool(
                doc,
                &mut self.tools,
                (&dialog.old, dialog.new, &dialog.folder),
                &chosen,
            );
        }
    }

    /// The showing setup's state, while the view shows it: not while a
    /// layout or a model is shown alone.
    fn shown_setup_mut(&mut self) -> Option<&mut crate::document::SetupState> {
        let d = self.docs.get_mut(self.active)?;
        match d.showing()? {
            Showing::Setup(name) => d.setups.get_mut(&name),
            _ => None,
        }
    }

    /// What the viewport should draw this frame: the setup showing, or the
    /// layout or model shown alone, its stock not drawn for a model.
    fn content(&self) -> Content<'_> {
        let shown = self.doc().and_then(|d| {
            let showing = d.showing()?;
            let only = match &showing {
                // Its place in the run, where it was cut tool by tool.
                Showing::Setup(name) => d
                    .shown_operation(name)
                    .map(|i| d.setups.get(name).map_or(i, |s| s.place_of(i))),
                _ => None,
            };
            Some((d.shown_state()?, showing, only, d.simulating()))
        });
        let mut content = match shown {
            Some((state, Showing::Setup(_), only, on)) => playback::content(state, only, on),
            Some((state, showing, ..)) => {
                // A layout or a model has no program: as designed.
                let mut c = playback::content(state, None, false);
                if matches!(showing, Showing::Model(_)) {
                    c.stock_box = None;
                }
                c
            }
            None => Content::empty(),
        };
        if let Some(doc) = self.doc() {
            let geometry = self.operation_tab == Some(properties::OperationTab::Geometry);
            self.picking.decorate(doc.id, geometry, &mut content);
            // The move the G-code tab's lit line does, lit in the view
            // where nothing else is.
            let lit = doc
                .shown_setup()
                .and_then(|name| doc.setups.get(name))
                .filter(|s| crate::document::playing_back(s, doc.simulating()))
                .and_then(crate::playback::program::Program::lit_move);
            if let Some(lit) = lit {
                if content.selection.is_none() {
                    content.selection = Some(lit);
                } else if content.hover.is_none() {
                    content.hover = Some(lit);
                }
            }
        }
        content.planes = self.planes.planes();
        content
    }

    /// What the showing job shows laid out as the job has it now: each model
    /// and part drawn where the job puts it, moved there while it is placed
    /// again ([`Document::keep_stand_ins`]), a layout or a model chosen laid
    /// out to be shown alone, and the setup in hand made ready. Asked before
    /// the panels and again after them, before the view is drawn, so the view
    /// follows a number in the frame it changes in. Cheap where nothing has
    /// changed: each is compared in place.
    fn lay_out_shown(&mut self) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        doc.keep_stand_ins();
        // A layout or a model chosen is laid out to be shown alone.
        doc.refresh_alone();
        let Some(name) = doc.active.clone() else {
            return;
        };
        // The work zero moved: keep the view on the part, which moved with
        // it. The camera is the viewport's if this setup is showing, else
        // the one kept for it.
        if let Some(by) = doc.refresh_ready(&name) {
            if self.shown.as_ref() == Some(&(doc.id, Showing::Setup(name.clone()))) {
                self.viewport.shift(by);
            } else if let Some(c) = doc
                .setups
                .get_mut(&name)
                .and_then(|s| s.view.camera.as_mut())
            {
                c.shift(by.as_vec3());
            }
        }
    }

    /// The showing job's setup kept up with, each frame before anything is
    /// drawn: its setup made ready, its part's shadow, and its playback.
    fn keep_active_setup(&mut self, ctx: &egui::Context) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        doc.tidy_selection();
        // M and Space, whatever is shown; the rest while a setup plays.
        transport::keys(ctx, doc);
        self.lay_out_shown();
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let Some(name) = doc.active.clone() else {
            return;
        };
        // Its part's shadow, cast off this thread: a large part's takes
        // a while, and what is drawn from it waits for it.
        for (key, prepared) in doc.shadows_wanted() {
            doc.casting(key);
            self.worker.start(
                ctx,
                doc.id,
                Task::Shadow { ready: key },
                Request::Shadow { prepared },
            );
        }
        // It plays only while it is what the view shows: its clock and its
        // material. A layout or a model shown alone, it waits paused where
        // it was left ([`Document::select`]).
        let shown = doc.shown_setup() == Some(name.as_str());
        let on = doc.simulating();
        let state = doc.setup_state_mut(&name);
        if shown {
            transport::tick(ctx, state, on);
            playback::follow_stock(ctx, state, on);
        }
    }

    /// The dock across the foot of the window ([`crate::dock`]), and what it
    /// asks done.
    fn dock(&mut self, ui: &mut egui::Ui, m: Measure) {
        let ctx = ui.ctx().clone();
        let run_on = self.run_on_choice();
        let auto = self.settings.generate;
        let (asked, generating) = match self.docs.get_mut(self.active) {
            Some(doc) => crate::dock::show(ui, doc, run_on.as_ref(), m, auto),
            None => (Vec::new(), None),
        };
        self.generating = generating;
        // What is left above it is the rest of the window: its foot is the
        // dock's top, which the windows keep above next frame.
        self.dock_top = ui.available_rect_before_wrap().bottom();
        // Drawn before the panel beside the view, the dock is asked before
        // a field there has given up what is typed in it: each is done once
        // it has, as the tree's are.
        let Some(id) = self.docs.get(self.active).map(|d| d.id) else {
            return;
        };
        for a in asked {
            self.once_taken(&ctx, false, move |app, ctx| match a {
                crate::dock::Asked::Generate(setup) => app.generate(ctx, &setup),
                crate::dock::Asked::RunOn(machine) => app.choose_run_on(&machine),
                crate::dock::Asked::GoneTo(setup, gone) => app.gone_to(ctx, id, setup, gone),
                crate::dock::Asked::Stop(setup) => app.stop_generating(&setup),
                crate::dock::Asked::StopAll => app.stop_all(),
                crate::dock::Asked::Checks => app.checks_open = true,
                crate::dock::Asked::Program(setup) => app.post_program(ctx, id, &setup),
                crate::dock::Asked::Resume(setup, at) => app.resume_from(ctx, id, &setup, at),
            });
        }
    }

    /// The Display panel's button under the caption, at `caption`'s foot,
    /// or the corner of the view `view` where there is none, and the panel
    /// or the legend under it, for what the view shows ([`crate::display`]).
    /// Whether the pointer is over any of it.
    fn display(&mut self, ui: &egui::Ui, view: egui::Rect, caption: Option<egui::Rect>) -> bool {
        use crate::display::What;
        let at = caption.map_or(view.min + egui::vec2(theme::SPACE_3, theme::SPACE_3), |r| {
            r.left_bottom() + egui::vec2(0.0, theme::SPACE_2)
        });
        let Some(doc) = self.docs.get_mut(self.active) else {
            return false;
        };
        let on = doc.simulating();
        let Some(showing) = doc.showing() else {
            return false;
        };
        let what = match &showing {
            Showing::Setup(_) => What::Setup { on },
            Showing::Layout(_) => What::Layout,
            Showing::Model(_) => What::Model,
        };
        let Some(state) = state_of(doc, &showing) else {
            return false;
        };
        crate::display::show(ui, (view, at), state, what)
    }

    /// The middle of the window, with a job open: the view.
    fn centre(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame, m: Measure) {
        let ctx = ui.ctx().clone();
        let view_rect = ui.available_rect_before_wrap();
        // After the panel, so the heights drawn are the ones just edited.
        let tab = self.operation_tab;
        match self.docs.get(self.active) {
            Some(d) => {
                self.planes.update(d, m, tab);
            }
            None => self.planes = HeightPlanes::default(),
        }
        // What the panel has just changed, laid out before it is drawn.
        self.lay_out_shown();
        // The viewport is taken out for the call, because the content it
        // draws borrows the rest of the app.
        let mut viewport = std::mem::take(&mut self.viewport);
        let content = self.content();
        let drew_live = content.stock.is_some();
        let event = viewport.show(ui, frame.wgpu_render_state(), &content);
        drop(content);
        self.viewport = viewport;
        // Simulated, a mark on the path clicked goes there.
        let mut clicked = None;
        let on = self.doc().is_some_and(Document::simulating);
        if let Some(state) = self.shown_setup_mut() {
            clicked = playback::click_pin(state, event.as_ref(), on);
        }
        if let Some(gone) = clicked
            && let Some(doc) = self.docs.get(self.active)
            && let Some(setup) = doc.shown_setup().map(str::to_string)
        {
            let id = doc.id;
            self.gone_to(&ctx, id, setup, gone);
        }
        // What is shown, named in the view's corner; a click selects it.
        // Under it, the Display panel's button, and the panel or the legend.
        let (captioned, caption) = self.caption(ui, view_rect);
        let displayed = self.display(ui, view_rect, caption);
        // Generating, over the foot of the view, on top of what it draws.
        if let Some(id) = self.docs.get(self.active).map(|d| d.id) {
            let stops = crate::progress::overlay(ui, view_rect, self.generating.as_ref(), id);
            for setup in stops {
                self.once_taken(&ctx, false, move |app, _| app.stop_generating(&setup));
            }
        }
        // A frame with a GPU that drew the material uploads whatever of
        // it changed; one that did not leaves it for one that does.
        if drew_live
            && frame.wgpu_render_state().is_some()
            && let Some(live) = self.shown_setup_mut().and_then(|s| s.drawn_stock_mut())
        {
            live.uploaded();
            // What one frame did not take, the next does.
            if live.uploading() {
                ctx.request_repaint();
            }
        }
        // A click that went to a mark, the caption or the Display panel
        // picks nothing.
        let event = event.filter(|_| clicked.is_none() && !captioned && !displayed);
        if let Some(doc) = self.docs.get_mut(self.active)
            && self.picking.pointer(doc, event)
        {
            ctx.request_repaint();
        }
    }

    /// The end of each frame: an edit finished becomes a step to undo, closing
    /// with unsaved jobs asks first, and work running keeps the spinners turning.
    fn end_frame(&mut self, ctx: &egui::Context) {
        // A field writes what is taken from it, on Enter or on leaving it,
        // and as it is dragged: each frame's edits, once nothing is dragged,
        // are one step to undo, so a whole drag is one.
        if pending::settled(ctx) {
            for d in &mut self.docs {
                d.checkpoint();
            }
            // The libraries' too: what the jobs follow.
            self.tools.settle();
            self.machines.settle();
        }
        // A file dialog asked for by a panel, drawn after the dialogs' step,
        // is shown by the next frame: asked for here, or it would wait for
        // the pointer to move.
        if self.dialog.wanted() {
            ctx.request_repaint();
        }
        // Whatever the keyboard has, ringed alike: a field, a button, a box.
        camcraft_ui::field::paint_focus_ring(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            self.save_libraries();
            if self.unsaved() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.prompt = Some(Prompt::Quit);
            }
        }

        // Keep the spinners turning while work runs; its reply wakes us anyway.
        if !self.worker.idle() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

/// The state of what `doc` shows as `showing`, where it has one: a setup's,
/// or the layout's or model's laid out alone while it is shown.
fn state_of<'a>(
    doc: &'a mut Document,
    showing: &Showing,
) -> Option<&'a mut crate::document::SetupState> {
    match showing {
        Showing::Setup(name) => doc.setups.get_mut(name),
        alone => doc
            .alone
            .as_mut()
            .filter(|a| a.showing == *alone)
            .map(|a| &mut a.state),
    }
}

/// Take job `id` out of `docs`, and everything it holds with it (a reading
/// kept to compare among them), keeping `active` on the job it was on. What
/// it had under way is stopped ([`Document::stop_all_work`]): nobody is left
/// to take what a run of a closed job makes.
pub(crate) fn remove_doc(docs: &mut Vec<Document>, active: &mut usize, id: DocId) {
    if let Some(i) = docs.iter().position(|d| d.id == id) {
        docs.remove(i).stop_all_work();
        if *active >= i && *active > 0 {
            *active -= 1;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        for (id, task, reply) in self.worker.poll() {
            self.accept(&ctx, id, task, reply);
        }
        // Not while something is dragged, nor typed into that writes as it
        // is typed: a field writes only what is taken from it.
        let editing = !pending::settled(&ctx);
        Self::finish_before_closing(&ctx);
        if !editing {
            self.load_models(&ctx);
        }
        // Each job's tools and machines made what their libraries say, before
        // anything reads them: an edit in a library window, a library read
        // again, or a job's undo, followed at once.
        let libs = libraries::libraries(&self.tools, &self.machines);
        for doc in &mut self.docs {
            doc.follow_libraries(&libs);
            doc.work_out_expressions();
            doc.invalidate_changed_operations();
            doc.check_programs();
        }
        self.generate_wanted(&ctx, editing);
        // Where each program stands, and those that post by themselves.
        self.post_wanted(&ctx);
        self.shortcuts(&ctx);
        if self.active >= self.docs.len() {
            self.active = self.docs.len().saturating_sub(1);
        }
        self.keep_active_setup(&ctx);
        self.swap_camera();
        self.bring_focus(&ctx);
        let m = self.measure();
        self.picking.refresh(self.docs.get(self.active), m);
        camcraft_ui::field::show::set_input(&ctx, self.settings.input());
        // The libraries belong to no job: they show the unit new jobs start in.
        self.tools.measure = self.settings.measure;
        // What the library works presets out for: read only while it is open,
        // the only time it is used.
        if self.tools.open {
            self.tools.work_for = self
                .docs
                .get(self.active)
                .map(crate::document::Document::work_for)
                .unwrap_or_default();
        }
        self.machines.measure = self.settings.measure;

        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        let tabs = egui::Panel::top("tabs").show(ui, |ui| self.tabs(ui));
        // The windows stay under the tabs' line, so the menus, the tabs and
        // the buttons that open and close them are never covered, and above
        // the dock, as it was last drawn, so its line is not either.
        let screen = ctx.content_rect();
        let under = egui::Rect::from_min_max(
            egui::pos2(screen.left(), tabs.response.rect.bottom()),
            egui::pos2(screen.right(), self.dock_top.min(screen.bottom())),
        );
        if self.tools.open {
            self.tools.loaded_in = libraries::machines_with_tools(&self.tools, &self.machines);
        }
        self.tools.show(&ctx, under);
        self.machines.show(&ctx, under, self.tools.followed());
        self.use_made_machine();
        if std::mem::take(&mut self.tools.import_requested) {
            self.dialog.open(FileRequest::ImportTools);
        }
        if let Some(machine) = self.machines.profile_requested.take() {
            self.dialog.open(FileRequest::Profile(machine));
        }
        if let Some((machine, under)) = self.machines.tool_requested.take() {
            self.picker = Some(ToolPicker::for_machine(machine, under));
            self.tools.refresh();
        }
        self.settings
            .show(&ctx, &mut self.settings_open, &self.shared, under);
        match self.settings.folder_asked.take() {
            Some(FolderAsked::Choose) => self.dialog.open(FileRequest::SharedFolder),
            Some(FolderAsked::Stop) => self.prompt = Some(Prompt::StopSharing),
            Some(FolderAsked::Separate) => self.prompt = Some(Prompt::SeparateShared),
            None => {}
        }
        self.keep_shared(&ctx, editing);
        self.themes.show(&ctx, &self.settings.theme);
        self.log_window(&ctx, under);
        self.checks_window(&ctx, under);
        self.file_dialog_results(&ctx, frame);
        // A tab set to close once saved closes on that save or not at all: the
        // save it waits for was cancelled, or failed, once nothing is asking
        // where to save it, nor whether to replace a file to save it.
        if let Some(id) = self.close_after_save
            && !self.dialog.saving(id)
            && self.replace.as_ref().is_none_or(|(d, _)| *d != id)
        {
            self.close_after_save = None;
        }
        self.tool_picker(&ctx);
        self.replace_tool(&ctx);
        self.prompts(&ctx);

        if self.docs.is_empty() {
            self.dock_top = f32::INFINITY;
            egui::CentralPanel::default().show(ui, |ui| self.start_screen(ui));
        } else {
            // The dock first, so it runs the window's width under the panels.
            self.dock(ui, m);
            egui::Panel::left("side")
                .resizable(true)
                .default_size(320.0)
                .show(ui, |ui| self.left(ui));
            // Room for a row's label, three fields side by side and the ↺ after
            // them, where the window has it: in a small one the view keeps its
            // share.
            let wide = (ctx.content_rect().width() * 0.35).clamp(380.0, 496.0);
            egui::Panel::right("properties")
                .resizable(true)
                .default_size(wide)
                .show(ui, |ui| self.right(ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.centre(ui, frame, m));
        }
        self.after_fields(&ctx);
        self.end_frame(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // eframe saves on the way out, so a library edit still in a field is kept.
        self.tools.save_library();
        self.machines.save_library();
        eframe::set_value(storage, STORAGE_FOLDERS, self.dialog.folders());
        eframe::set_value(storage, STORAGE_SETTINGS, &self.settings);
        eframe::set_value(storage, STORAGE_RECENT, &self.recent);
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::remove_doc;

    /// A reading kept to compare with goes when its job closes: it is the
    /// job's own, and closing takes the job out with all it holds; the other
    /// jobs' are left as they are.
    #[test]
    fn a_kept_reading_goes_with_its_job() {
        use crate::analyze::Kept;
        use crate::analyze::series::Axis;
        use crate::analyze::summary::Summary;
        use camcraft_view::scene::Scene;
        let kept = || {
            Kept::new(
                "1. rough".into(),
                Summary::default(),
                &Axis::default(),
                &Scene::default(),
            )
        };
        let mm = camcraft_job::LengthUnit::Mm;
        let mut docs = vec![
            crate::test_jobs::untitled(1, mm),
            crate::test_jobs::untitled(2, mm),
        ];
        for d in &mut docs {
            d.kept = Some(kept());
        }
        let mut active = 1;
        remove_doc(&mut docs, &mut active, 2);
        assert_eq!(docs.iter().map(|d| d.id).collect::<Vec<_>>(), [1]);
        assert_eq!(active, 0);
        assert!(docs[0].kept.is_some(), "another job's is left");
        remove_doc(&mut docs, &mut active, 1);
        assert!(docs.iter().all(|d| d.kept.is_none()));
        assert!(docs.is_empty());
    }
}
