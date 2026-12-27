//! Engine work off the UI thread.
//!
//! A STEP file takes seconds to tessellate and a setup tens of seconds to run. The
//! window must stay responsive through both, so each piece of work runs on its own
//! thread and reports back over a channel, waking the UI when it is done.
//!
//! Several can run at once: each open job loads its own models and runs its own
//! setups. Every piece is tagged with the job and what it is for, so a reply lands
//! where it belongs, and one for a job since closed, or for a run since superseded,
//! is dropped.
//!
//! A run takes the job as the app holds it, not as it is on disk, so what runs is
//! what is on screen, saved or not. Its toolpaths are laid out for drawing here
//! too, and a program is rendered and written here, so a long one never holds
//! the window up.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};

use camcraft_engine::arrange::{Arrangement, Outlines, arrange};
use camcraft_engine::run::{Plan, RunError, Stage};
use camcraft_engine::setup::Prepared;
use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::shadow::Shadow;
use camcraft_job::{Job, ModelDef, NcProgram, Transform};
use camcraft_session::posting::fingerprint::{file_content, known};
use camcraft_session::{
    JobFile, LaidOut, Model, Posting, Ran, ResumeAt, ResumedProgram, SessionError, StepBody,
    Underway, Written, file_bodies, load_job_model, open_job, plan_posting_with, read_again,
    resume, run_setup_from, write_posting, write_resumed,
};
use camcraft_toolpath::control::{Control, Stopped};
use camcraft_toolpath::threads::Threads;
use eframe::egui;

use crate::document::{ArrangeKey, Given};
use camcraft_view::scene::Scene;

/// Which open job a piece of work is for.
pub type DocId = u64;

/// What a piece of work is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// Opening a job file into a new tab.
    Open,
    /// Loading one of the job's models, or placing a part of one of its
    /// layouts, as it was asked for then.
    Load {
        /// The model, or the part.
        what: crate::document::SlotOf,
        /// What was asked for, to tell a reply from one since superseded.
        key: crate::document::ModelKey,
    },
    /// Running a setup, by name.
    Run {
        /// The setup's name.
        setup: String,
        /// Which run of it, to tell a reply from one since superseded.
        seq: u64,
    },
    /// Measuring a model for its panel, as it was loaded then.
    Measure {
        /// The model, by name.
        model: String,
        /// What it was loaded as, to tell a reply from one since superseded.
        key: crate::document::ModelKey,
    },
    /// Casting the shadow of a setup's part, for the setup made ready with this key.
    Shadow {
        /// The made-ready setup's key.
        ready: u64,
    },
    /// Arranging a job's sheets.
    Arrange {
        /// Which arrangement, to tell it from one since asked for.
        seq: u64,
    },
    /// Listing the bodies of a model file being added, to ask whether it is
    /// one model or a model for each part.
    Bodies {
        /// The file.
        path: PathBuf,
        /// What it is added for: the job, a setup's models or its fixtures.
        into: crate::document::ModelsFor,
    },
    /// Reading a machine profile file an NC program posts with, by where it
    /// is: for what it says, to tell whether the NC program is current.
    ReadProfile {
        /// The file.
        path: PathBuf,
    },
    /// Looking at the files the job records writing, for whether each is
    /// still as written.
    LookAtFiles,
    /// Rendering NC programs' files, to write them or ask first.
    Post {
        /// The NC programs, by name.
        outputs: Vec<String>,
        /// Whether they post by themselves, never asking.
        auto: bool,
    },
    /// Posting a setup's run, to show its program in the dock, writing
    /// nothing.
    List {
        /// The setup, by name.
        setup: String,
        /// The run's scene's key, to tell a reply from one since superseded.
        key: u64,
    },
    /// Posting a program that resumes a setup partway, to ask before
    /// writing it.
    Resume,
    /// Writing a program that resumes a setup partway.
    WriteResumed,
    /// Writing NC programs' files rendered.
    Write {
        /// The NC programs, by name.
        outputs: Vec<String>,
        /// Whether they post by themselves.
        auto: bool,
        /// The setups among them that did not pass their checks.
        refused: Vec<String>,
        /// What to record as posted, once written.
        posted: Vec<camcraft_session::Posted>,
    },
}

/// Work for the worker.
#[derive(Debug, Clone)]
pub enum Request {
    /// Read a job file.
    Open {
        /// The job file.
        path: PathBuf,
    },
    /// Load one of a job's models, found from the job's folder.
    Load {
        /// The job's folder, for a relative path.
        dir: PathBuf,
        /// The model.
        model: ModelDef,
        /// Tessellation follows from the job's machining tolerance.
        tolerance: f64,
    },
    /// Turn and scale a loaded model again as its model now says, without
    /// reading its file.
    ReadAgain {
        /// The model, as loaded.
        model: Arc<Model>,
        /// What it now says.
        def: ModelDef,
    },
    /// Place a loaded model again, without reading its file.
    Place {
        /// The model, as loaded.
        model: Arc<Model>,
        /// Where it goes.
        transform: Transform,
    },
    /// Work out a loaded model's measures, into the model, where the window
    /// finds them once they are ([`Model::measured_rows`]).
    Measure {
        /// The model, as loaded, shared with the window.
        model: Arc<Model>,
    },
    /// Arrange a job's sheets with its parts' bodies, as loaded.
    Arrange {
        /// What it is made from, to keep it by.
        key: ArrangeKey,
        /// The job, as it is in the app, saved or not.
        job: Box<Job>,
        /// The bodies of its sheets' parts, by layout and model.
        models: Given,
        /// The outlines kept so far, for it to cast none again.
        outlines: Outlines,
        /// What stops it: the window holds the same.
        control: Control,
    },
    /// Run one setup of a job as it stands, the way `camcraft job` runs it.
    Run {
        /// The job, as it is in the app, saved or not.
        job: Box<Job>,
        /// Which setup.
        setup: usize,
        /// The machine it is generated for, by name, or none.
        machine: Option<String>,
        /// Its models, loaded, by name, and its layout's parts, placed.
        models: Given,
        /// Where its sheets stand their models.
        arrangement: Arc<Arrangement>,
        /// What to do with each operation; none, to work them all out.
        plans: Vec<Plan>,
        /// The setup's last run for the machine, where only what is read off
        /// it has changed since ([`camcraft_session::reads_alone`]): read
        /// again alone ([`read_again`]) rather than run, every operation
        /// kept as `plans` keeps it.
        again: Option<Box<Ran>>,
        /// What of the setup is laid out already, for the run to take rather
        /// than work out again.
        laid_out: LaidOut,
        /// The runs of the setups it starts from, in the order they ran
        /// ([`crate::document::Document::start_runs`]): none for a setup
        /// that starts from fresh blocks.
        from: Vec<Ran>,
        /// What stops it, and is told how far each operation has got: the
        /// window holds the same.
        control: Control,
    },
    /// Cast a setup's part's shadow from above, into the setup as laid out,
    /// where the window finds it once it is cast ([`Prepared::shadow`]).
    Shadow {
        /// The setup, as laid out, shared with the window.
        prepared: Arc<Prepared>,
    },
    /// Render the programs NC programs write, each into its own folder,
    /// writing nothing, as [`plan_posting`] does.
    Post {
        /// The job.
        job: Box<Job>,
        /// The NC programs.
        outputs: Vec<NcProgram>,
        /// Each setup's run, by its place and the machine it ran for.
        runs: Vec<(usize, Option<String>, Ran)>,
        /// The job's folder: where a machine profile that is a file, and a
        /// folder that is not absolute, are found from.
        job_dir: PathBuf,
        /// Each model file's content as it was loaded, by where the job finds
        /// it: what is recorded as posted is of the models the runs were made
        /// from, and no model file is read again.
        models: HashMap<PathBuf, String>,
    },
    /// List the bodies of a model file, without meshing it.
    Bodies {
        /// The file.
        path: PathBuf,
    },
    /// Read a machine profile file, for what it says as the fingerprint
    /// takes it ([`file_content`]).
    ReadProfile {
        /// The file.
        path: PathBuf,
    },
    /// Look at files a job records writing: whether each is there and
    /// holds what was written ([`camcraft_session::posting::on_disk::look`]).
    LookAtFiles {
        /// Each file, what was written, and how it was when last looked at.
        files: Vec<crate::document::FileToLook>,
    },
    /// Post a setup's run as its programs, each line with the move it does,
    /// as [`camcraft_session::listing`] does, writing nothing: what the
    /// dock's Program tab shows, in rows.
    List {
        /// The job, as it is posted from.
        job: Box<Job>,
        /// Which setup.
        setup: usize,
        /// Its run.
        ran: Box<Ran>,
        /// The job's folder: where a machine profile that is a file is
        /// found from.
        job_dir: PathBuf,
    },
    /// Post a program that resumes a setup partway, as
    /// [`camcraft_session::resume`] does, for the machine its run is for,
    /// writing nothing.
    Resume {
        /// The job, as it is posted from.
        job: Box<Job>,
        /// Which setup.
        setup: usize,
        /// Its run.
        ran: Box<Ran>,
        /// The job's folder: where a machine profile that is a file, and a
        /// folder that is not absolute, are found from.
        job_dir: PathBuf,
        /// Where it resumes.
        at: ResumeAt,
    },
    /// Write a program that resumes a setup partway, as posted.
    WriteResumed {
        /// The program.
        resumed: Box<ResumedProgram>,
    },
    /// Write programs rendered, all or none.
    Write {
        /// What to write, and where.
        posting: Box<Posting>,
        /// Whether to write over the files in the way that the posting
        /// found when it was rendered, as the person said to.
        replace: bool,
    },
}

/// What came back.
#[derive(Debug)]
pub enum Reply {
    /// The job file asked for, and it read, with which format it was read
    /// from, or why it could not be: either way the path, so what is said
    /// of a failure is said of the file asked for.
    Opened(PathBuf, Box<Result<JobFile, SessionError>>),
    /// A model, loaded, with the index picking in the view casts rays against:
    /// built here, off the UI thread, because a large model takes a while.
    Loaded(Result<(Arc<Model>, Arc<MeshBvh>), SessionError>),
    /// A model's measures, worked out into the model.
    Measured,
    /// A setup, run, with its toolpaths laid out for drawing: built here, off
    /// the UI thread, because a long program takes a while.
    Ran(Box<Result<(Ran, Scene), SessionError>>),
    /// A part's shadow, cast into its setup made ready, and as it is in the setup's
    /// turned frame, to keep; or why it could not be.
    Shadowed(Result<Arc<Shadow>, String>),
    /// A job's sheets arranged, or stopped, by what they were arranged from,
    /// with the outlines kept for it.
    Arranged(Box<(ArrangeKey, Result<Arrangement, Stopped>, Outlines)>),
    /// Programs rendered, and not written yet.
    Planned(Box<Result<Posting, SessionError>>),
    /// A setup's run posted, in rows for the dock's Program tab, or why it
    /// could not be.
    Listed(Box<Result<crate::playback::program::Rows, String>>),
    /// A program that resumes a setup partway, posted and checked, or why
    /// it could not be.
    Resumed(Box<Result<ResumedProgram, SessionError>>),
    /// A program that resumes a setup partway, written, or why it could not
    /// be: the program either way.
    ResumeWritten(Box<(ResumedProgram, Result<(), SessionError>)>),
    /// Programs written: how many.
    Written(Result<Written, SessionError>),
    /// A model file's bodies, listed, or why they could not be.
    Bodies(Result<Vec<StepBody>, SessionError>),
    /// A machine profile file read: what it says, as the fingerprint takes
    /// it.
    ProfileRead(Result<String, SessionError>),
    /// The files a job records writing, looked at: each as it is now.
    FilesLooked(Vec<(PathBuf, camcraft_session::posting::on_disk::Seen)>),
    /// What a run has started on: sent as it goes, before [`Reply::Ran`].
    Progress(Stage),
    /// What a run has made so far, with its toolpaths laid out for drawing:
    /// sent each time it makes an operation, before [`Reply::Ran`].
    SoFar(Box<(Ran, Scene)>),
    /// The thread stopped without replying: it panicked, most likely inside the
    /// geometry kernel. What it was doing.
    Died(&'static str),
}

struct Pending {
    rx: Receiver<Reply>,
    doc: DocId,
    task: Task,
    what: &'static str,
}

/// Every piece of work in flight.
#[derive(Default)]
pub struct Worker {
    pending: Vec<Pending>,
    /// How many words have come in, progress and replies, for a picture to
    /// tell work still under way from work that has stopped.
    #[cfg(all(test, feature = "ui-snapshots"))]
    heard: u64,
}

impl Worker {
    /// Whether nothing at all is running.
    pub fn idle(&self) -> bool {
        self.pending.is_empty()
    }

    /// How many words have come in: more since last asked, and the work is
    /// still under way.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn heard(&self) -> u64 {
        self.heard
    }

    /// Start `request` for `doc`, tagged `task`.
    pub fn start(&mut self, ctx: &egui::Context, doc: DocId, task: Task, request: Request) {
        let what = match request {
            Request::Open { .. } => "opening job",
            Request::Load { .. } => "loading model",
            Request::ReadAgain { .. } | Request::Place { .. } => "placing model",
            Request::Measure { .. } => "measuring a model",
            Request::Arrange { .. } => "arranging sheets",
            Request::Run { .. } => "running setup",
            Request::Shadow { .. } => "working out the part's silhouette",
            Request::Post { .. } => "rendering programs",
            Request::List { .. } => "posting a program to show",
            Request::Bodies { .. } => "reading a model file's parts",
            Request::ReadProfile { .. } => "reading a machine profile",
            Request::LookAtFiles { .. } => "checking posted programs",
            Request::Resume { .. } => "posting a program that resumes the setup",
            Request::WriteResumed { .. } => "writing a program that resumes the setup",
            Request::Write { .. } => "writing programs",
        };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let reply = execute(request, &mut |word| {
                // The receiver is gone only if the app is closing; nothing to tell.
                let _ = tx.send(word);
                ctx.request_repaint();
            });
            let _ = tx.send(reply);
            ctx.request_repaint();
        });
        self.pending.push(Pending {
            rx,
            doc,
            task,
            what,
        });
    }

    /// Every reply that has come in, with its job and task: any progress, then
    /// the answer, which ends the piece of work.
    pub fn poll(&mut self) -> Vec<(DocId, Task, Reply)> {
        let mut out = Vec::new();
        self.pending.retain(|p| {
            loop {
                let reply = match p.rx.try_recv() {
                    Ok(reply) => reply,
                    Err(TryRecvError::Empty) => return true,
                    // Say so rather than wait forever for a reply that cannot come.
                    Err(TryRecvError::Disconnected) => Reply::Died(p.what),
                };
                let done = !matches!(reply, Reply::Progress(_) | Reply::SoFar(_));
                out.push((p.doc, p.task.clone(), reply));
                if done {
                    return false;
                }
            }
        });
        #[cfg(all(test, feature = "ui-snapshots"))]
        {
            self.heard += out.len() as u64;
        }
        out
    }
}

/// What every run works on: a thread for every core but one, which is the
/// window's, as the app's own work has ([`crate::leave_a_core_for_the_window`]).
/// Started for the first run, and kept for every one after.
fn run_threads() -> Result<Threads, SessionError> {
    static RUNS: OnceLock<Threads> = OnceLock::new();
    if let Some(runs) = RUNS.get() {
        return Ok(runs.clone());
    }
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let made = Threads::new(cores.saturating_sub(1).max(1)).map_err(RunError::from)?;
    Ok(RUNS.get_or_init(|| made).clone())
}

/// Do `request`, telling `word` what it has got to as it goes, where it says.
pub(crate) fn execute(request: Request, word: &mut dyn FnMut(Reply)) -> Reply {
    match request {
        Request::Open { path } => {
            let opened = open_job(&path);
            Reply::Opened(path, Box::new(opened))
        }
        Request::Load {
            dir,
            model,
            tolerance,
        } => Reply::Loaded(load_job_model(&dir, &model, tolerance).map(|m| {
            let bvh = Arc::new(MeshBvh::new(m.mesh()));
            (Arc::new(m), bvh)
        })),
        Request::ReadAgain { model, def } => Reply::Loaded(
            model
                .read_again_as(&def)
                .map_err(|e| SessionError::InModel {
                    name: def.name.clone(),
                    source: Box::new(e),
                })
                .map(|m| {
                    let bvh = Arc::new(MeshBvh::new(m.mesh()));
                    (Arc::new(m), bvh)
                }),
        ),
        Request::Place { model, transform } => Reply::Loaded(model.placed(&transform).map(|m| {
            let bvh = Arc::new(MeshBvh::new(m.mesh()));
            (Arc::new(m), bvh)
        })),
        Request::Measure { model } => {
            model.measures();
            Reply::Measured
        }
        Request::Arrange {
            key,
            job,
            models,
            mut outlines,
            control,
        } => {
            let arranged = arrange(&job, &models.bodies(&job), &mut outlines, &control.watch(0));
            Reply::Arranged(Box::new((key, arranged, outlines)))
        }
        Request::Run {
            job,
            setup,
            machine,
            models,
            arrangement,
            plans,
            again,
            laid_out,
            from,
            control,
        } => {
            let refs = models.models(&arrangement);
            let scene_of = |ran: &Ran| {
                job.setups
                    .get(setup)
                    .map(|s| {
                        crate::from_run::scene_of(
                            &job,
                            s,
                            ran.machine.as_deref(),
                            (&ran.result, &ran.prepared.fixtures),
                        )
                    })
                    .unwrap_or_default()
            };
            let from: Vec<&Ran> = from.iter().collect();
            let ran = run_threads().and_then(|threads| {
                let mut underway = |u: Underway| match u {
                    Underway::Stage(stage) => word(Reply::Progress(stage)),
                    Underway::SoFar(ran) => {
                        let scene = scene_of(&ran);
                        word(Reply::SoFar(Box::new((*ran, scene))));
                    }
                };
                // Read again alone where only what is read off it has
                // changed; else run, keeping what stands.
                let read = again.and_then(|kept| {
                    read_again(
                        &job,
                        (setup, machine.as_deref()),
                        &refs,
                        (&kept, &from),
                        &threads,
                        &mut underway,
                    )
                });
                read.unwrap_or_else(|| {
                    run_setup_from(
                        &job,
                        (setup, machine.as_deref()),
                        &refs,
                        &plans,
                        (laid_out, &from),
                        &control,
                        &threads,
                        &mut underway,
                    )
                })
            });
            Reply::Ran(Box::new(ran.map(|ran| {
                let scene = scene_of(&ran);
                (ran, scene)
            })))
        }
        Request::Shadow { prepared } => {
            Reply::Shadowed(prepared.shadow().map_err(|e| e.to_string()).and_then(|_| {
                prepared
                    .turned_shadow()
                    .map(Arc::new)
                    .ok_or_else(|| "the shadow was not kept".to_string())
            }))
        }
        Request::Post {
            job,
            outputs,
            runs,
            job_dir,
            models,
        } => {
            let outputs: Vec<&NcProgram> = outputs.iter().collect();
            let run_of = |i: usize, m: Option<&str>| {
                runs.iter()
                    .find(|(j, n, _)| *j == i && n.as_deref() == m)
                    .map(|(.., ran)| ran)
            };
            Reply::Planned(Box::new(plan_posting_with(
                &job,
                &outputs,
                &run_of,
                &job_dir,
                (None, None),
                &mut known(&models),
            )))
        }
        Request::List {
            job,
            setup,
            ran,
            job_dir,
        } => Reply::Listed(Box::new(
            job.setups
                .get(setup)
                .ok_or_else(|| "the setup is no longer in the job".to_string())
                .and_then(|s| {
                    camcraft_session::listing(&job, s, &ran, &job_dir).map_err(|e| e.to_string())
                })
                .map(crate::playback::program::Rows::of),
        )),
        Request::Bodies { path } => Reply::Bodies(file_bodies(&path)),
        Request::ReadProfile { path } => Reply::ProfileRead(file_content(&path)),
        Request::LookAtFiles { files } => Reply::FilesLooked(
            files
                .into_iter()
                .map(|(path, content, seen)| {
                    let now =
                        camcraft_session::posting::on_disk::look(&path, &content, seen.as_ref());
                    (path, now)
                })
                .collect(),
        ),
        Request::Resume {
            job,
            setup,
            ran,
            job_dir,
            at,
        } => Reply::Resumed(Box::new(match job.setups.get(setup) {
            Some(s) => resume((&job, s, &ran), &job_dir, (None, None), at),
            None => Err(SessionError::CannotResume {
                what: "the setup".into(),
                why: "it is no longer in the job".into(),
            }),
        })),
        Request::WriteResumed { resumed } => {
            // Written over only a program camcraft wrote under its name:
            // another file there is said, and left.
            let written = write_resumed(&resumed, false);
            Reply::ResumeWritten(Box::new((*resumed, written)))
        }
        Request::Write { posting, replace } => Reply::Written(write_posting(&posting, replace)),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
