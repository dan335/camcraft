//! A job's machines and the programs under them, as the app keeps them
//! ([decision 0136]): added, removed and moved; whether each program has been
//! posted and is still what the job makes; what is recorded when one is
//! written; and which want writing by themselves.
//!
//! Whether a program is as the job makes it is the fingerprint's
//! ([`camcraft_session::posting::fingerprint`]): about the job as it is loaded. It is
//! worked out again when the job changes or what is loaded does, from what
//! is in memory: each model's content as its file was read when it was
//! loaded, and a machine profile file's as the worker read it when it was
//! first named, or when it was last posted with. No model or profile is read
//! from disk to work it out, and none is polled: a model file replaced on
//! disk while the job is open changes no dot until the job is opened again,
//! when the model is loaded again and its toolpaths follow it. Until a model
//! the program's setup is made from is loaded, or where it failed to
//! load, where it stands is not known.
//!
//! Whether the files in its folder are the ones the job wrote is the
//! record's ([`camcraft_session::posting::on_disk`], [decision 0112]): a program
//! is shown up to date only where each file the job recorded writing is
//! there and holds what was written. The worker looks at them, never the
//! window's thread: when the job is opened, when what is recorded changes,
//! and when the window comes back to the front, reading a file again only
//! where its size or date has changed. Until they have been looked at,
//! where it stands is not known.
//!
//! [decision 0136]: ../../../../docs/decisions/0136-machines-and-their-programs.md
//! [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use camcraft_job::{Files, Job, JobMachine, Machine, Program, ProgramOf, file_safe};
use camcraft_session::files::fs::resolve;
use camcraft_session::posting::fingerprint::{Standing, known, operations_changed, standing_with};
use camcraft_session::posting::on_disk::{FileNow, Recorded, Seen, recorded_by, recorded_files};
use camcraft_session::runs::stage::cut_alike;
use camcraft_session::{Posted, ProfileRead, Ran, SessionError, program_folder};

use super::setup_state::run_fits;
use super::{Document, ModelKey, ModelSlot, Selection, Status, shift};

/// Where a program stands, as its dot in the tree shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramState {
    /// Its files are being written now.
    Writing,
    /// It has not been posted yet.
    NotPosted,
    /// It has been posted, and the job still makes what was written.
    Current,
    /// It has been posted, and the job has changed since: why, in words.
    OutOfDate(String),
    /// It has been posted, but whether the job still makes what was written
    /// is not known yet: why, in words, as a model still loading.
    NotKnown(String),
    /// It has been posted and the job still makes what was written, but
    /// files it wrote are no longer in its folder: which, in words.
    NotOnDisk(String),
    /// It has been posted and the job still makes what was written, but
    /// files in its folder are not the ones it wrote: which, in words.
    ChangedOnDisk(String),
}

/// A file the job records writing, as the worker is asked to look at it:
/// where it is, what was written, and how it was when last looked at.
pub type FileToLook = (PathBuf, String, Option<Seen>);

/// A machine profile file a machine posts with, as far as reading it
/// has got: read off the window's thread, once, when it is first named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileFile {
    /// On its way.
    Reading,
    /// Read: its content, as the fingerprint takes it.
    Read(String),
    /// Not read, and why.
    Failed(String),
}

/// One program of the job, a row under a machine: the machine, and the setup
/// the program cuts, by name. Each is posted by itself, and stands by itself.
pub type ProgramId = (String, String);

/// Which posting under way one is: what tells its end from another's,
/// whatever its program is called by then.
pub type Ticket = u64;

/// A program being posted now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writing {
    ticket: Ticket,
    /// What it is called now: its setup or its machine may have been renamed
    /// since it was sent to be posted.
    pub now: ProgramId,
    /// What it was called before, the last first: in a job kept to undo to it
    /// may still be, or have been given one name's machine and another's setup,
    /// as a machine renamed in the library is renamed there too.
    before: Vec<ProgramId>,
}

impl Writing {
    /// Every name it has had, what it is called now first.
    fn names(&self) -> impl Iterator<Item = &ProgramId> {
        std::iter::once(&self.now).chain(&self.before)
    }

    /// What `called` calls its program is what it is called now, where that is
    /// another name, and its names before may have become others the same way.
    fn renamed(&mut self, called: impl Fn(&ProgramId) -> Option<ProgramId>) {
        let Some(now) = called(&self.now) else {
            return;
        };
        let also: Vec<ProgramId> = self.before.iter().filter_map(&called).collect();
        let was = std::mem::replace(&mut self.now, now);
        self.before.insert(0, was);
        self.before.splice(0..0, also);
    }
}

/// What the app keeps of its programs that is not in the job.
#[derive(Debug, Default)]
pub struct Kept {
    /// Where each stands, and the job and the files' contents it
    /// was worked out from.
    standings: Vec<(ProgramId, Standing)>,
    worked_out: Option<(Job, HashMap<PathBuf, String>)>,
    /// Each machine profile file a machine names, by where it is.
    profiles: HashMap<PathBuf, ProfileFile>,
    /// Whether those that could not be read are to be read again: the window
    /// has come back to the front, and one may have been put right.
    profiles_again: bool,
    /// Those being posted now.
    writing: Vec<Writing>,
    last_ticket: Ticket,
    /// The job as each was last written from: to say what changed.
    written_from: HashMap<ProgramId, Job>,
    /// The job as each was last written by itself and failed, but for what it
    /// records as posted: not tried again by itself until the job changes.
    failed_from: HashMap<ProgramId, Job>,
    /// Each that was not written by itself because a file was in the way:
    /// its machine as it then was, with that program alone, but for what it
    /// records as posted, and why. It is not tried again by itself until it is
    /// posted by hand or says otherwise where its files go.
    held: HashMap<ProgramId, (JobMachine, String)>,
    /// The files the job records writing, as listed when the standings were
    /// last worked out.
    recorded: Vec<Recorded>,
    /// Each file looked at, by where it is: how it was, and held to what.
    disk: HashMap<PathBuf, Seen>,
    /// Whether the worker is looking at the files now.
    looking: bool,
    /// Whether every file is to be looked at again: the window has come
    /// back to the front.
    look_again: bool,
    /// Those with a file recorded that has not been looked at yet.
    unseen: Vec<ProgramId>,
}

/// Machine `m` with its program for setup `setup` alone.
fn with_program(m: &JobMachine, setup: &str) -> JobMachine {
    JobMachine {
        programs: m.program(setup).cloned().into_iter().collect(),
        ..m.clone()
    }
}

/// Machine `m` as it decides where its files go and what they are: but for
/// what its programs record as posted.
fn unposted(mut m: JobMachine) -> JobMachine {
    m.programs.iter_mut().for_each(Program::forget_posted);
    m
}

/// `job` but for what its programs record as posted.
fn job_unposted(job: &Job) -> Job {
    let mut job = job.clone();
    let programs = job.machines.iter_mut().flat_map(|m| &mut m.programs);
    programs.for_each(Program::forget_posted);
    job
}

/// The program of `job` that `writing` is of, by what it is called now, or
/// what it was called before, as in a job from before a rename.
fn written_in<'a>(job: &'a mut Job, writing: &Writing) -> Option<&'a mut Program> {
    let (machine, setup) = writing.names().find(|(m, s)| job.program(m, s).is_some())?;
    job.machine_mut(machine)?.program_mut(setup)
}

/// The files `names`, by name alone, as "top.nc" or "top-01-T1.nc,
/// top-02-T2.nc and 3 more".
fn listed(paths: &[&Path]) -> String {
    let name = |p: &&Path| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    let shown: Vec<String> = paths.iter().take(2).map(name).collect();
    match paths.len() - shown.len() {
        0 => shown.join(" and "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// The files a machine that posts with `post` is given
/// ([`Document::files_for`]), a profile file's `content` where it is read.
pub(super) fn files_with(post: &str, content: Option<&str>) -> Files {
    match camcraft_session::changes_tools(post, content) {
        Some(false) => Files::PerTool,
        _ => Files::PerSetup,
    }
}

/// What a new setup's files are named after on a machine: the setup of job
/// `job_name`, so two jobs in one folder do not both want `Setup-1`; the
/// setup alone where the job has no name yet, being unsaved.
pub fn default_file(job_name: Option<&str>, setup: &str) -> String {
    match job_name {
        Some(job) => file_safe(&format!("{job}-{setup}")),
        None => file_safe(setup),
    }
}

/// The file name of a program new to machine `machine` of `job`, for setup
/// `setup`, its files
/// going into `folder`: [`default_file`]'s, with the machine's name too
/// where another writes files of that name there, as two machines cutting one
/// setup do. None where it is the setup's own, which need not be said.
pub(super) fn free_file(
    job: &Job,
    job_name: Option<&str>,
    (machine, setup): (&str, &str),
    folder: Option<&str>,
) -> Option<String> {
    let taken: Vec<String> = job
        .programs()
        .filter(|of| of.program.folder.as_deref() == folder)
        .map(|of| of.program.file_name().to_lowercase())
        .collect();
    let is_free = |name: &String| !taken.contains(&name.to_lowercase());
    let plain = default_file(job_name, setup);
    let own = file_safe(&format!("{plain}-{machine}"));
    let numbered = (2..).map(|n| format!("{own}-{n}"));
    [plain, own.clone()]
        .into_iter()
        .chain(numbered)
        .find(is_free)
        .filter(|name| *name != file_safe(setup))
}

/// Name the files of each program `which` picks, where they are named as a new
/// one's of job `from.0` and setup `from.1` are ([`free_file`]), as one's of
/// `to` are: the job was saved under its name, or the setup renamed. For no
/// setup given, each is its own. A name typed is left alone.
pub(super) fn follow_names(
    job: &mut Job,
    from: (Option<&str>, Option<&str>),
    to: (Option<&str>, Option<&str>),
    which: impl Fn(&Program) -> bool,
) {
    for m in &mut job.machines {
        let machine = m.name.clone();
        for s in m.programs.iter_mut().filter(|s| which(s)) {
            let was = default_file(from.0, from.1.unwrap_or(&s.setup));
            let now = default_file(to.0, to.1.unwrap_or(&s.setup));
            let name = s.file_name();
            if name == was {
                s.file = (now != file_safe(&s.setup)).then_some(now);
            } else if name == file_safe(&format!("{was}-{machine}")) {
                s.file = Some(file_safe(&format!("{now}-{machine}")));
            }
        }
    }
}

/// Have machine `machine` of `job`, saved as `job_name`, cut setup `setup` too,
/// its programs in the job's order of setups: into the folder its others go
/// into where that is one, at `G54`, every operation of it, its files named as
/// [`free_file`] has it.
pub(super) fn cut_on(job: &mut Job, job_name: Option<&str>, machine: &str, setup: &str) {
    let order: Vec<String> = job.setups.iter().map(|s| s.name.clone()).collect();
    let Some(m) = job.machine(machine).filter(|m| !m.cuts(setup)) else {
        return;
    };
    let mut program = Program::new(setup);
    // Beside the machine's others, where they are all in one folder.
    let mut folders = m.programs.iter().map(|p| &p.folder);
    if let Some(folder) = folders.next()
        && folders.all(|f| f == folder)
    {
        program.folder.clone_from(folder);
    }
    program.file = free_file(job, job_name, (machine, setup), program.folder.as_deref());
    if let Some(m) = job.machine_mut(machine) {
        m.programs.push(program);
        m.programs
            .sort_by_key(|p| order.iter().position(|n| *n == p.setup));
    }
}

impl Document {
    /// The job's machine `name`.
    pub fn machine(&self, name: &str) -> Option<&JobMachine> {
        self.job.machine(name)
    }

    /// The job's machine `name`, to change.
    pub fn machine_mut(&mut self, name: &str) -> Option<&mut JobMachine> {
        self.job.machine_mut(name)
    }

    /// Program `program` of the job, with the machine it is on.
    fn program_of(&self, (machine, setup): &ProgramId) -> Option<ProgramOf<'_>> {
        self.job.program(machine, setup)
    }

    /// The files a machine posting with `post` is given as the app puts one in
    /// a job ([decision 0111]): one for each tool where the post cannot change
    /// tools inside a program, so each tool is fitted and zeroed before its own
    /// file is started; one for each setup otherwise, or where that is not
    /// known yet, as of a profile file not yet read.
    ///
    /// [decision 0111]: ../../../../docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md
    pub fn files_for(&self, post: &str) -> Files {
        let content = self
            .post_path(post)
            .and_then(|p| match self.posting.profiles.get(&p) {
                Some(ProfileFile::Read(content)) => Some(content.as_str()),
                _ => None,
            });
        files_with(post, content)
    }

    /// The folder `program` is written into.
    pub fn program_folder(&self, program: &ProgramId) -> Option<PathBuf> {
        let of = self.program_of(program)?;
        Some(program_folder(of.program, &self.dir(), None))
    }

    /// The machine of the job that is machine `spec`, by its id where it has
    /// one: a job has each machine of the library once.
    pub fn machine_like(&self, spec: &Machine) -> Option<&str> {
        let is = |m: &&JobMachine| match &spec.id {
            Some(id) => m.spec.id.as_ref() == Some(id),
            None => m.spec == *spec,
        };
        self.job.machines.iter().find(is).map(|m| m.name.as_str())
    }

    /// Put machine `spec`, called `name`, into the job, or find it there, and
    /// select it. Its files are as its post has them by default
    /// ([`Self::files_for`]), and it cuts the setups no other machine cuts
    /// yet: all of them for the job's first, and for another those left, the
    /// rest being for the person to put on it. Its name in the job.
    pub fn add_machine(&mut self, name: &str, spec: &Machine) -> String {
        if let Some(there) = self.machine_like(spec).map(str::to_string) {
            self.select(Selection::Machine(there.clone()));
            return there;
        }
        let name = self.job.free_machine_name(name, None);
        let left: Vec<String> = self
            .job
            .setups
            .iter()
            .filter(|s| self.job.machines_cutting(&s.name).next().is_none())
            .map(|s| s.name.clone())
            .collect();
        self.job.machines.push(JobMachine {
            files: self.files_for(&spec.post),
            ..JobMachine::new(name.clone(), spec.clone())
        });
        for setup in left {
            self.cut_setup(&name, &setup, true);
        }
        self.select(Selection::Machine(name.clone()));
        name
    }

    /// Cut what the job's machine `from` cuts on machine `spec`, called
    /// `name`, in its place, its programs as they are. Its files follow the new
    /// machine's post ([`Self::files_for`]) where they were as the last one's
    /// has them, and are kept where they were chosen otherwise; the numbers
    /// the job gave its tools go with the machine they were for. Its name in
    /// the job; or why not, where the job has that machine already.
    pub fn change_machine(
        &mut self,
        from: &str,
        (name, spec): (&str, &Machine),
    ) -> Result<String, String> {
        match self.machine_like(spec) {
            Some(same) if same == from => return Ok(from.to_string()),
            Some(there) => return Err(format!("This job already has machine '{there}'.")),
            None => {}
        }
        let to = self.job.free_machine_name(name, Some(from));
        let files = self.files_for(&spec.post);
        let Some(was) = self.machine(from).map(|m| self.files_for(&m.spec.post)) else {
            return Err(format!("There is no machine '{from}' in this job."));
        };
        if let Some(m) = self.machine_mut(from) {
            m.name.clone_from(&to);
            m.spec = spec.clone();
            if m.files == was {
                m.files = files;
            }
        }
        self.machine_called(from, &to);
        Ok(to)
    }

    /// What is kept of machine `from` and its programs by name kept as
    /// `to`'s: the job calls it that now.
    fn machine_called(&mut self, from: &str, to: &str) {
        self.programs_called(|(m, s)| (m == from).then(|| (to.to_string(), s.clone())));
        for (then, _) in self.posting.held.values_mut() {
            if then.name == from {
                then.name = to.to_string();
            }
        }
        match &self.selection {
            Selection::Machine(m) if m == from => self.select(Selection::Machine(to.into())),
            Selection::Program(m, s) if m == from => {
                self.select(Selection::Program(to.into(), s.clone()));
            }
            _ => {}
        }
    }

    /// The machine library calls the job's machine `from` `to` now, and so
    /// does the job: what is kept by name goes with it, its runs among them.
    pub(super) fn machine_renamed(&mut self, from: &str, to: &str) {
        self.machine_called(from, to);
        for (_, machine) in &mut self.waiting {
            if machine.as_deref() == Some(from) {
                *machine = Some(to.to_string());
            }
        }
        for state in self.setups.values_mut() {
            state.rename_machine(from, to);
        }
        self.programs_checked = None;
    }

    /// Setup `from` is called `to` now: what is kept of its programs by name
    /// goes with it.
    pub(super) fn setup_called(&mut self, from: &str, to: &str) {
        self.programs_called(|(m, s)| (s == from).then(|| (m.clone(), to.to_string())));
        for (then, _) in self.posting.held.values_mut() {
            for p in then.programs.iter_mut().filter(|p| p.setup == from) {
                p.setup = to.to_string();
            }
        }
    }

    /// What is kept of each program by name kept under the name `called` has
    /// for it now, where that is another.
    fn programs_called(&mut self, called: impl Fn(&ProgramId) -> Option<ProgramId>) {
        fn again<T>(
            kept: &mut HashMap<ProgramId, T>,
            called: impl Fn(&ProgramId) -> Option<ProgramId>,
        ) {
            *kept = std::mem::take(kept)
                .into_iter()
                .map(|(id, v)| (called(&id).unwrap_or(id), v))
                .collect();
        }
        again(&mut self.posting.written_from, &called);
        again(&mut self.posting.failed_from, &called);
        again(&mut self.posting.held, &called);
        for w in &mut self.posting.writing {
            w.renamed(&called);
        }
        self.posting.worked_out = None;
    }

    /// Take machine `name` out of the job, its programs with it. One being
    /// posted is still told from another, for the jobs kept to undo to.
    pub fn remove_machine(&mut self, name: &str) {
        self.job.machines.retain(|m| m.name != name);
        self.posting.written_from.retain(|(m, _), _| m != name);
        self.posting.failed_from.retain(|(m, _), _| m != name);
        self.posting.held.retain(|(m, _), _| m != name);
        self.select(Selection::Programs);
    }

    /// Move machine `name` up (`-1`) or down (`1`).
    pub fn move_machine(&mut self, name: &str, by: isize) {
        if let Some(i) = self.job.machines.iter().position(|m| m.name == name) {
            shift(&mut self.job.machines, i, by);
        }
    }

    /// Have machine `machine` cut setup `setup` ([`cut_on`]), or not: its
    /// program then gone from the tree, the machine is selected where it was.
    pub fn cut_setup(&mut self, machine: &str, setup: &str, on: bool) {
        if on {
            let job_name = self.job_name();
            return cut_on(&mut self.job, job_name.as_deref(), machine, setup);
        }
        if let Some(m) = self.machine_mut(machine) {
            m.programs.retain(|p| p.setup != setup);
        }
        if self.selection == Selection::Program(machine.to_string(), setup.to_string()) {
            self.select(Selection::Machine(machine.to_string()));
        }
    }

    /// Add a setup to the job, cut on machine `machine`.
    pub fn add_setup_to(&mut self, machine: &str) {
        let name = self.add_setup();
        self.cut_setup(machine, &name, true);
    }

    /// Record that the program posted as `writing` was written, at the
    /// fingerprint `posted` gives, with the files written: in the job, which
    /// then wants saving, and in every job kept to undo and redo to, so that
    /// undoing an edit made after it comes back to it. It is no edit of its
    /// own, to undo, and no result goes out of date. The files are as written,
    /// having just been. Each job's program is found by what it is called now,
    /// or was when it was sent: renamed while it was posted, or a rename since
    /// undone, it still knows its files.
    pub fn record_posted(&mut self, writing: &Writing, posted: &Posted) {
        let record = |job: &mut Job| {
            if let Some(program) = written_in(job, writing) {
                posted.record_in(program);
            }
        };
        let settled = self.seen == self.job;
        record(&mut self.job);
        record(&mut self.checkpoint);
        for step in self.history.steps_mut() {
            record(&mut step.job);
        }
        if settled {
            self.seen = self.job.clone();
        }
        let dir = self.dir();
        let id = &writing.now;
        self.posting.failed_from.remove(id);
        self.posting.held.remove(id);
        self.posting
            .written_from
            .insert(id.clone(), self.job.clone());
        if let Some(program) = written_in(&mut self.job, writing) {
            let folder = program_folder(program, &dir, None);
            for f in &posted.files {
                self.posting
                    .disk
                    .insert(folder.join(&f.name), Seen::written(f.content.clone()));
            }
        }
        self.posting.worked_out = None;
    }

    /// Forget that any program of the job was ever posted: in the job,
    /// in every job kept to undo and redo to, and in what the app keeps of
    /// them. What a job saved as another file starts as.
    pub fn forget_posted(&mut self) {
        let forget = |job: &mut Job| {
            for s in job.machines.iter_mut().flat_map(|o| &mut o.programs) {
                s.forget_posted();
            }
        };
        let settled = self.seen == self.job;
        forget(&mut self.job);
        forget(&mut self.checkpoint);
        for step in self.history.steps_mut() {
            forget(&mut step.job);
        }
        if settled {
            self.seen = self.job.clone();
        }
        self.posting.written_from.clear();
        self.posting.failed_from.clear();
        self.posting.held.clear();
        self.posting.worked_out = None;
    }

    /// Whether the job has posted since it was last saved: a program records
    /// files that the job as saved does not. Closed without saving, the job as
    /// saved would not know the files in its folder as its own.
    pub fn posted_since_saved(&self) -> bool {
        self.job.programs().any(|of| {
            let saved = self
                .saved
                .program(&of.machine.name, &of.program.setup)
                .and_then(|was| was.program.posted_files.as_ref());
            of.program.posted_files.is_some() && of.program.posted_files.as_ref() != saved
        })
    }

    /// Note that `program` was not written by itself because files
    /// were in the way, `why`: it is not tried again by itself until it is
    /// posted by hand, or says otherwise where its files go.
    pub fn hold_program(&mut self, program: &ProgramId, why: String) {
        if let Some(m) = self.machine(&program.0) {
            let as_held = unposted(with_program(m, &program.1));
            self.posting.held.insert(program.clone(), (as_held, why));
        }
    }

    /// Why `program` is not written by itself, where a file was in
    /// the way when it last was to be ([`Document::hold_program`]) and it
    /// still says the same of where its files go.
    pub fn program_held(&self, program: &ProgramId) -> Option<&str> {
        let (then, why) = self.posting.held.get(program)?;
        let now = with_program(self.machine(&program.0)?, &program.1);
        (unposted(now) == *then).then_some(why.as_str())
    }

    /// The files the job records writing that want looking at, for the
    /// worker to look at, noted as being looked at now: all of them where
    /// one has not been looked at since it was recorded, or the window has
    /// come back to the front; none while they are being looked at.
    pub fn wanted_file_looks(&mut self) -> Vec<FileToLook> {
        let kept = &mut self.posting;
        if kept.looking {
            return Vec::new();
        }
        let seen = |r: &Recorded| kept.disk.get(&r.path).filter(|s| s.is_of(&r.content));
        let wanted = kept.look_again || kept.recorded.iter().any(|r| seen(r).is_none());
        kept.look_again = false;
        if !wanted || kept.recorded.is_empty() {
            return Vec::new();
        }
        kept.looking = true;
        kept.recorded
            .iter()
            .map(|r| (r.path.clone(), r.content.clone(), seen(r).cloned()))
            .collect()
    }

    /// The files asked to be looked at ([`Document::wanted_file_looks`])
    /// have been: each as it is now. None where the worker gave no answer.
    pub fn files_looked_at(&mut self, files: Vec<(PathBuf, Seen)>) {
        self.posting.looking = false;
        self.posting.disk.extend(files);
        let recorded = &self.posting.recorded;
        self.posting
            .disk
            .retain(|path, _| recorded.iter().any(|r| r.path == *path));
        self.posting.worked_out = None;
    }

    /// Look at every file the job records writing again: the window has
    /// come back to the front, and another program may have changed them. A
    /// machine profile file that could not be read is tried again too.
    pub fn look_at_files_again(&mut self) {
        self.posting.look_again = true;
        self.posting.profiles_again = true;
    }

    /// Note that `program` is being posted: the ticket its end is told by.
    pub fn begin_writing(&mut self, program: &ProgramId) -> Ticket {
        self.posting.last_ticket += 1;
        let ticket = self.posting.last_ticket;
        self.posting.writing.push(Writing {
            ticket,
            now: program.clone(),
            before: Vec::new(),
        });
        ticket
    }

    /// The posting `ticket` tells, and what its program is called now.
    pub fn writing(&self, ticket: Ticket) -> Option<Writing> {
        let mut writing = self.posting.writing.iter();
        writing.find(|w| w.ticket == ticket).cloned()
    }

    /// Note that posting `ticket` has ended, however it did.
    pub fn end_writing(&mut self, ticket: Ticket) {
        self.posting.writing.retain(|w| w.ticket != ticket);
    }

    /// Whether `program` is being posted now.
    pub fn is_writing(&self, program: &ProgramId) -> bool {
        let mut writing = self.posting.writing.iter();
        writing.any(|w| w.names().any(|n| n == program))
    }

    /// Note that writing `program` by itself failed: it is not tried
    /// again by itself until the job changes.
    pub fn program_failed(&mut self, program: &ProgramId) {
        let job = job_unposted(&self.job);
        self.posting.failed_from.insert(program.clone(), job);
    }

    /// Work out again where each program stands, where the job, or what
    /// is loaded, or how a file it wrote is, has changed since it last was:
    /// from what is in memory, reading nothing. A file not looked at since
    /// it was recorded is not known yet ([`Document::wanted_file_looks`]).
    pub fn refresh_standings(&mut self) {
        let contents = self.known_contents();
        let fresh = self
            .posting
            .worked_out
            .as_ref()
            .is_some_and(|(job, then)| *job == self.job && *then == contents);
        if fresh {
            return;
        }
        let dir = self.dir();
        let recorded = recorded_files(&self.job, &dir);
        let mut unseen = Vec::new();
        let standings = self
            .job
            .programs()
            .map(|of| {
                let program = (of.machine.name.clone(), of.program.setup.clone());
                let mut not_as_written = Vec::new();
                for r in recorded_by(of, &dir) {
                    match self.posting.disk.get(&r.path) {
                        Some(seen) if seen.is_of(&r.content) => {
                            if seen.now != FileNow::AsWritten {
                                not_as_written.push((r.path.clone(), seen.now.clone()));
                            }
                        }
                        _ if !unseen.contains(&program) => unseen.push(program.clone()),
                        _ => {}
                    }
                }
                let standing = standing_with(&self.job, of, &dir, &mut known(&contents))
                    .on_disk(not_as_written);
                (program, standing)
            })
            .collect();
        self.posting.standings = standings;
        self.posting.recorded = recorded;
        self.posting.unseen = unseen;
        self.posting.worked_out = Some((self.job.clone(), contents));
    }

    /// Each model file's content as it was loaded, by where the job finds
    /// it: of each model loaded from the file the job names now, none still
    /// loading, failed or loaded from another. What is recorded as posted is
    /// taken from these ([`camcraft_session::plan_posting_with`]).
    pub fn model_contents(&self) -> HashMap<PathBuf, String> {
        let dir = self.dir();
        self.job
            .models
            .iter()
            .filter_map(|def| {
                let Some(ModelSlot::Ready(key, model, _)) = self.models.get(&def.name) else {
                    return None;
                };
                let content = model.content.clone()?;
                // Loaded from the file the job names now, wherever it stands.
                let now = ModelKey::of(&dir, def, self.job.tolerance);
                (key.path == now.path).then(|| (resolve(&dir, &def.path), content))
            })
            .collect()
    }

    /// Every file's content known now, by where it is: each model's as it
    /// was loaded, and each machine profile file's as it was read.
    fn known_contents(&self) -> HashMap<PathBuf, String> {
        let mut contents = self.model_contents();
        for (path, file) in &self.posting.profiles {
            if let ProfileFile::Read(content) = file {
                contents.insert(path.clone(), content.clone());
            }
        }
        contents
    }

    /// Where post `post` is a file, the file, found from the job's folder.
    fn post_path(&self, post: &str) -> Option<PathBuf> {
        (!camcraft_session::is_builtin_post(post)).then(|| resolve(&self.dir(), post))
    }

    /// The machine profile files the job's machines post with that have not
    /// been read, each noted as being read now, for the worker to read, once;
    /// and, once the window has come back to the front, those that could not
    /// be, which stay as they are until they have been.
    pub fn wanted_profile_reads(&mut self) -> Vec<PathBuf> {
        let named: Vec<PathBuf> = self
            .job
            .specs()
            .filter_map(|m| self.post_path(&m.post))
            .collect();
        let again = std::mem::take(&mut self.posting.profiles_again);
        let mut wanted = Vec::new();
        for path in named {
            let want = match self.posting.profiles.get(&path) {
                None => {
                    self.posting
                        .profiles
                        .insert(path.clone(), ProfileFile::Reading);
                    true
                }
                Some(ProfileFile::Failed(_)) => again,
                Some(_) => false,
            };
            if want && !wanted.contains(&path) {
                wanted.push(path);
            }
        }
        wanted
    }

    /// Machine profile file `path` has been read, or could not be: its
    /// content, or why not, said in the log.
    pub fn profile_read(&mut self, path: &Path, read: Result<String, SessionError>) {
        let file = match read {
            Ok(content) => ProfileFile::Read(content),
            Err(e) => {
                let failed = ProfileFile::Failed(crate::app::explain(&e));
                // Tried again and as it was: said already.
                if let ProfileFile::Failed(why) = &failed
                    && self.posting.profiles.get(path) != Some(&failed)
                {
                    let said = format!("machine profile {}: {why}", path.display());
                    self.note(super::Level::Error, said);
                }
                failed
            }
        };
        self.posting.profiles.insert(path.to_path_buf(), file);
        self.programs_checked = None;
    }

    /// The machine profile files a posting was rendered with, as it read
    /// them: what they are known as from now on.
    pub fn profiles_posted_with(&mut self, read: &[ProfileRead]) {
        for (path, content) in read {
            self.posting
                .profiles
                .insert(path.clone(), ProfileFile::Read(content.clone()));
        }
        self.programs_checked = None;
    }

    /// Read machine profile file `path` again, as it is now, where a
    /// machine posts with it: a machine of the library given it, which the
    /// job's copy follows, reads it anew.
    pub fn read_profile_again(&mut self, path: &Path) {
        self.posting.profiles.remove(path);
        self.programs_checked = None;
    }

    /// Where `program` stands, as last worked out
    /// ([`Document::refresh_standings`]).
    pub fn program_state(&self, program: &ProgramId) -> ProgramState {
        if self.is_writing(program) {
            return ProgramState::Writing;
        }
        match self.posting.standings.iter().find(|(p, _)| p == program) {
            None | Some((_, Standing::NotPosted)) => ProgramState::NotPosted,
            Some((_, Standing::Current)) if self.posting.unseen.contains(program) => {
                ProgramState::NotKnown("its files are being checked".into())
            }
            Some((_, Standing::Current)) => ProgramState::Current,
            Some((_, Standing::OutOfDate)) => ProgramState::OutOfDate(self.what_changed(program)),
            Some((_, Standing::NotKnown)) => ProgramState::NotKnown(self.why_not_known(program)),
            Some((_, Standing::NotAsPosted(files))) => {
                let of = |want: fn(&FileNow) -> bool| -> Vec<&Path> {
                    files
                        .iter()
                        .filter(|(_, now)| want(now))
                        .map(|(path, _)| path.as_path())
                        .collect()
                };
                let missing = of(|now| *now == FileNow::Missing);
                let other = of(|now| *now != FileNow::Missing);
                let is = |n: usize, one: &str, more: &str| {
                    if n == 1 {
                        one.to_string()
                    } else {
                        more.to_string()
                    }
                };
                // Each begins with a word of its own, not a file's name: a
                // sentence made of it is not to capitalise a name.
                let gone = |n: usize| {
                    format!(
                        "{} {} {}",
                        is(n, "the program", "the programs"),
                        listed(&missing),
                        is(n, "is not in its folder", "are not in their folder")
                    )
                };
                if other.is_empty() {
                    ProgramState::NotOnDisk(gone(missing.len()))
                } else {
                    let also = match missing.len() {
                        0 => String::new(),
                        n => format!(", and {}", gone(n)),
                    };
                    ProgramState::ChangedOnDisk(format!(
                        "{} {} {} this job wrote{also}",
                        is(other.len(), "the program", "the programs"),
                        listed(&other),
                        is(other.len(), "is not the one", "are not the ones")
                    ))
                }
            }
        }
    }

    /// Why where a program stands is not known, it not being fingerprinted:
    /// its machine profile file not read, or a model its setup is made from not
    /// loaded.
    fn why_not_known(&self, (machine, setup): &ProgramId) -> String {
        let post = self
            .machine(machine)
            .and_then(|m| self.post_path(&m.spec.post))
            .map(|p| (self.posting.profiles.get(&p), p));
        match post {
            Some((None | Some(ProfileFile::Reading), p)) => {
                return format!("its post processor, {}, is still being read", p.display());
            }
            Some((Some(ProfileFile::Failed(why)), _)) => {
                return format!("its post processor could not be read: {why}");
            }
            _ => {}
        }
        let known = self.model_contents();
        let dir = self.dir();
        let model = self.setup_index(setup).and_then(|i| {
            self.job
                .models_for(i)
                .into_iter()
                .find(|m| !m.is_made() && !known.contains_key(&resolve(&dir, &m.path)))
        });
        match model {
            Some(m) => match self.models.get(&m.name) {
                Some(ModelSlot::Failed { .. }) => {
                    format!("model '{}' could not be loaded", m.name)
                }
                None if super::edit::is_stl(&m.path) && m.units.is_none() => {
                    format!("model '{}' waits for its units", m.name)
                }
                _ => format!("model '{}' is still loading", m.name),
            },
            None => "what it is made from is not known yet".into(),
        }
    }

    /// Why `program` is out of date, changed since it was written, naming what
    /// changed where that can be told: by the job it was written from in this
    /// session.
    fn what_changed(&self, program: &ProgramId) -> String {
        let (machine, setup) = program;
        let then = self.posting.written_from.get(program);
        let was = then.and_then(|j| j.setups.iter().find(|s| s.name == *setup));
        let now = self.setup(setup);
        match (then, was, now) {
            (Some(then), Some(was), Some(now)) => {
                let ops = was.operations.len().max(now.operations.len());
                let op = (0..ops).find(|&i| match (was.operations.get(i), now.operations.get(i)) {
                    (Some(a), Some(b)) => !cut_alike((then, a), (&self.job, b)),
                    _ => true,
                });
                let program = |j: &Job| Some(unposted(with_program(j.machine(machine)?, setup)));
                match op {
                    Some(i) => {
                        let named = now
                            .operations
                            .get(i)
                            .or_else(|| was.operations.get(i))
                            .map_or_else(String::new, |o| format!(" '{}'", o.name));
                        format!("operation{named} of '{setup}' has changed since it was posted")
                    }
                    None if program(then) != program(&self.job) => {
                        "the settings of the machine or the program have changed since it was posted".into()
                    }
                    None if then.tolerance.to_bits() != self.job.tolerance.to_bits() => {
                        "the job's tolerance has changed since it was posted".into()
                    }
                    None if was != now => {
                        format!("setup '{setup}' has changed since it was posted")
                    }
                    None => format!(
                        "what setup '{setup}' is made from, a model, a stock or a file, has \
                         changed since it was posted"
                    ),
                }
            }
            // Not written from in this session, as after the job is opened
            // again: by what was recorded of each operation when it was.
            _ => self.program_of(program).map_or_else(
                || format!("setup '{setup}' has changed since it was posted"),
                |of| operations_changed(&self.job, of.program).said(setup),
            ),
        }
    }

    /// Why `program` cannot be written now, if it cannot: the job is to be
    /// saved where its folder is found from the job's, its machine's post
    /// processor to be one that can be read, and its setup to have a result
    /// for its machine, finished and up to date. A result that did not pass can
    /// be written, but only once that is confirmed.
    pub fn program_blocker(&self, program: &ProgramId) -> Option<String> {
        let of = self.program_of(program)?;
        let (machine, setup) = (of.machine, &of.program.setup);
        let beside = of
            .program
            .folder
            .as_deref()
            .is_none_or(|f| !Path::new(f).is_absolute());
        if self.path.is_none() && beside {
            return Some("save the job first: its programs are written beside it".into());
        }
        if let Some(path) = self.post_path(&machine.spec.post)
            && let Some(ProfileFile::Failed(why)) = self.posting.profiles.get(&path)
        {
            return Some(format!(
                "the post processor of machine '{}', {}, could not be read: {why}",
                machine.name,
                path.display()
            ));
        }
        if let Some(tools) = self.tools_it_cannot_change(of) {
            return Some(format!(
                "'{setup}' cuts with {tools}, and machine '{}' cannot change tools \
                 inside a program. Click the machine and set Programs to one for each tool",
                machine.name
            ));
        }
        let n = setup;
        let on = format!(" for machine '{}'", machine.name);
        match self.status_for(n, Some(&machine.name)) {
            Status::NotRun => Some(format!("'{n}' has not been generated{on}")),
            Status::Running => Some(format!("'{n}' is still generating{on}")),
            Status::Stale => Some(format!(
                "'{n}' is out of date{on}: it is generated again first"
            )),
            Status::Stopped => Some(format!("'{n}' was stopped{on} before it was all generated")),
            Status::Failed => Some(format!("generating '{n}'{on} failed")),
            Status::Verified | Status::Warnings | Status::Refused => None,
        }
    }

    /// Why `program`'s G-code cannot be shown now, if it cannot: its setup has
    /// no run for its machine, or one laid out as the setup no longer is. A
    /// run that failed its checks can be read, though not posted.
    pub fn gcode_blocker(&self, program: &ProgramId) -> Option<String> {
        let (machine, setup) = program;
        let state = self.setups.get(setup);
        let ran = state.and_then(|s| s.run_for(Some(machine)).ran);
        if state.is_some_and(|s| run_fits(s, ran)) {
            return None;
        }
        Some(
            if self.status_for(setup, Some(machine)) == Status::Running {
                format!("'{setup}' is still generating for machine '{machine}'.")
            } else if ran.is_some() {
                format!(
                    "'{setup}' is out of date for machine '{machine}'. Generate it again first."
                )
            } else {
                format!("'{setup}' has not been generated for machine '{machine}' yet.")
            },
        )
    }

    /// What `program` is called: by its file, as the tree calls it
    /// ([`Self::label_of`]).
    pub fn program_label(&self, program: &ProgramId) -> String {
        self.program_of(program)
            .map_or_else(|| program.1.clone(), |of| self.label_of(of).0)
    }

    /// Every program of the job, machine by machine.
    pub fn programs(&self) -> Vec<ProgramId> {
        self.job
            .programs()
            .map(|of| (of.machine.name.clone(), of.program.setup.clone()))
            .collect()
    }

    /// The files program `of` writes, named as posting names them
    /// ([`camcraft_session::program_names`]), in the order it writes them: of
    /// the operations it takes that are turned on. One that cuts nothing
    /// writes no file when it is posted, which only its run can tell. Each
    /// with its post's extension where that is known.
    fn files_of(&self, of: ProgramOf<'_>) -> Vec<String> {
        let Some(made) = self.written_operations(of) else {
            return Vec::new();
        };
        camcraft_session::program_names(of.machine.files, of.program, &made)
            .into_iter()
            .map(|(file, _)| self.with_extension(of.machine, file))
            .collect()
    }

    /// `file` with the extension of machine `m`'s post, where it is known.
    fn with_extension(&self, m: &JobMachine, file: String) -> String {
        match camcraft_session::program_extension(&m.spec.post, self.profile_content(m)) {
            Some(e) => format!("{file}.{e}"),
            None => file,
        }
    }

    /// What the tree calls program `of`, and the files it writes: its one
    /// file's name, or, where it writes several or none yet of one for each
    /// operation or tool, what they all start with.
    pub fn label_of(&self, of: ProgramOf<'_>) -> (String, Vec<String>) {
        let files = self.files_of(of);
        let label = match files.as_slice() {
            [one] => one.clone(),
            _ if of.machine.files == Files::PerSetup => {
                self.with_extension(of.machine, of.program.file_name())
            }
            _ => of.program.file_name(),
        };
        (label, files)
    }

    /// The content of the machine profile file machine `m` posts with, as
    /// the worker read it: none where its post is built in, or the file has
    /// not been read.
    pub(super) fn profile_content(&self, m: &JobMachine) -> Option<&str> {
        self.post_path(&m.spec.post)
            .and_then(|p| match self.posting.profiles.get(&p) {
                Some(ProfileFile::Read(content)) => Some(content.as_str()),
                _ => None,
            })
    }

    /// Make what each run's checks say of its programs true of the job as it
    /// is ([`camcraft_session::check_programs`]): a tool's number or a
    /// machine's tool table changed makes nothing again, so no run comes to
    /// say it. Asked every frame, and does nothing until the job changes.
    pub fn check_programs(&mut self) {
        if self.programs_checked.as_ref() == Some(&self.job) {
            return;
        }
        // Whether each machine's post uses tools by number: not where its
        // profile file has not been read yet.
        let uses: HashMap<&str, bool> = self
            .job
            .machines
            .iter()
            .filter_map(|o| {
                let content = self.profile_content(o);
                let uses = camcraft_session::uses_tool_numbers(&o.spec.post, content)?;
                Some((o.name.as_str(), uses))
            })
            .collect();
        for (index, setup) in self.job.setups.iter().enumerate() {
            let Some(state) = self.setups.get_mut(&setup.name) else {
                continue;
            };
            for run in state.runs_mut() {
                let on = run.ran.machine.as_deref();
                let uses = on.and_then(|m| uses.get(m)) == Some(&true);
                camcraft_session::check_programs(&mut run.ran, &self.job, index, uses);
            }
        }
        self.programs_checked = Some(self.job.clone());
    }

    /// Where program `of` is one file and its machine's post cannot change
    /// tools inside a program ([`camcraft_session::changes_tools`]), and its
    /// operations cut with more than one tool: those tools, `T1, T3`. Posting
    /// would refuse it.
    fn tools_it_cannot_change(&self, of: ProgramOf<'_>) -> Option<String> {
        let m = of.machine;
        if m.files != Files::PerSetup
            || camcraft_session::changes_tools(&m.spec.post, self.profile_content(m))?
        {
            return None;
        }
        let mut tools: Vec<u32> = Vec::new();
        for made in self.written_operations(of)? {
            if !tools.contains(&made.tool) {
                tools.push(made.tool);
            }
        }
        (tools.len() > 1).then(|| {
            let tools: Vec<String> = tools.iter().map(|t| format!("T{t}")).collect();
            tools.join(", ")
        })
    }

    /// The operations program `of` takes that are turned on, in the setup's
    /// order, each with the number of its tool as its machine numbers it, as
    /// posting numbers it ([`camcraft_job::Job::tool_number_on`]): none where
    /// the setup is not the job's.
    fn written_operations<'a>(
        &'a self,
        of: ProgramOf<'a>,
    ) -> Option<Vec<camcraft_session::Made<'a>>> {
        let machine = of.machine.name.as_str();
        let setup = self.setup(&of.program.setup)?;
        Some(
            setup
                .operations
                .iter()
                .enumerate()
                .filter(|(_, op)| op.enabled && of.program.takes(&op.name))
                .map(|(k, op)| camcraft_session::Made {
                    place: k,
                    name: op.name.as_str(),
                    tool: op
                        .tool
                        .as_deref()
                        .and_then(|t| self.job.tool_number_on(Some(machine), t))
                        .map_or(0, |n| n.number),
                })
                .collect(),
        )
    }

    /// The run `program` is written from, by its setup's place and the machine
    /// it ran for: the setup's last run for the program's machine.
    pub fn run_for_program(
        &self,
        (machine, setup): &ProgramId,
    ) -> Option<(usize, Option<String>, Ran)> {
        self.job.program(machine, setup)?;
        let index = self.setup_index(setup)?;
        let ran = self.setups.get(setup)?.run_for(Some(machine)).ran?;
        Some((index, Some(machine.clone()), ran.ran.clone()))
    }

    /// The programs that want writing by themselves now: each on a machine
    /// that says so, that is not being written, has been changed since it was
    /// posted or has not been, and whose setup has been generated for the machine
    /// and passed its checks; not one whose writing by itself failed while the
    /// job is as it was then, nor one where it stands is not known, nor one
    /// held because a file was in the way ([`Document::program_held`]). One
    /// whose job is as it was posted and whose files are not as written is
    /// not written by itself either: its dot says so, and posting it is the
    /// person's to choose.
    pub fn programs_to_post(&self) -> Vec<ProgramId> {
        let wants = |p: &ProgramId| {
            let Some(o) = self.machine(&p.0).filter(|o| o.auto) else {
                return false;
            };
            let standing = self.posting.standings.iter().find(|(q, _)| q == p);
            !self.is_writing(p)
                && matches!(
                    standing,
                    Some((_, Standing::NotPosted | Standing::OutOfDate))
                )
                && self.program_held(p).is_none()
                && matches!(
                    self.status_for(&p.1, Some(&o.name)),
                    Status::Verified | Status::Warnings
                )
                && self.program_blocker(p).is_none()
                // Last, as it copies the job.
                && self
                    .posting
                    .failed_from
                    .get(p)
                    .is_none_or(|then| *then != job_unposted(&self.job))
        };
        let mut programs = self.programs();
        programs.retain(wants);
        programs
    }
}
