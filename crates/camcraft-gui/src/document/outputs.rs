//! A job's NC programs as the app keeps them: added, copied, renamed,
//! removed and moved; whether each has been output and is still what the job
//! makes; what is recorded when one is written; and which want writing by
//! themselves ([decision 0075]).
//!
//! Whether an NC program is as the job makes it is the fingerprint's
//! ([`camcraft_session::posting::fingerprint`]): about the job as it is loaded. It is
//! worked out again when the job changes or what is loaded does, from what
//! is in memory: each model's content as its file was read when it was
//! loaded, and a machine profile file's as the worker read it when it was
//! first named, or when it was last posted with. No model or profile is read
//! from disk to work it out, and none is polled: a model file replaced on
//! disk while the job is open changes no dot until the job is opened again,
//! when the model is loaded again and its toolpaths follow it. Until a model
//! the NC program's setups are made from is loaded, or where it failed to
//! load, where it stands is not known.
//!
//! Whether the files in its folder are the ones the job wrote is the
//! record's ([`camcraft_session::posting::on_disk`], [decision 0112]): an NC program
//! is shown up to date only where each file the job recorded writing is
//! there and holds what was written. The worker looks at them, never the
//! window's thread: when the job is opened, when what is recorded changes,
//! and when the window comes back to the front, reading a file again only
//! where its size or date has changed. Until they have been looked at,
//! where it stands is not known.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
//! [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use camcraft_job::{Files, Job, NcProgram, OutputSetup, file_safe};
use camcraft_session::files::fs::resolve;
use camcraft_session::posting::fingerprint::{Standing, known, operations_changed, standing_with};
use camcraft_session::posting::on_disk::{FileNow, Recorded, Seen, recorded_files};
use camcraft_session::runs::stage::cut_alike;
use camcraft_session::{Posted, ProfileRead, Ran, SessionError, output_folder};

use super::{Document, ModelKey, ModelSlot, Selection, Status, checked_name, free, shift};

/// Where an NC program stands, as its dot in the tree shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputState {
    /// Its files are being written now.
    Writing,
    /// It has not been output yet.
    NotOutput,
    /// It has been output, and the job still makes what was written.
    Current,
    /// It has been output, and the job has changed since: why, in words.
    OutOfDate(String),
    /// It has been output, but whether the job still makes what was written
    /// is not known yet: why, in words, as a model still loading.
    NotKnown(String),
    /// It has been output and the job still makes what was written, but
    /// files it wrote are no longer in its folder: which, in words.
    NotOnDisk(String),
    /// It has been output and the job still makes what was written, but
    /// files in its folder are not the ones it wrote: which, in words.
    ChangedOnDisk(String),
}

/// A file the job records writing, as the worker is asked to look at it:
/// where it is, what was written, and how it was when last looked at.
pub type FileToLook = (PathBuf, String, Option<Seen>);

/// A machine profile file an NC program posts with, as far as reading it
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

/// What the app keeps of its NC programs that is not in the job.
#[derive(Debug, Default)]
pub struct Outputs {
    /// Where each stands, by name, and the job and the files' contents it
    /// was worked out from.
    standings: Vec<(String, Standing)>,
    worked_out: Option<(Job, HashMap<PathBuf, String>)>,
    /// Each machine profile file named by an NC program, by where it is.
    profiles: HashMap<PathBuf, ProfileFile>,
    /// Those being written now.
    writing: Vec<String>,
    /// The job as each was last written from, by name: to say what changed.
    written_from: HashMap<String, Job>,
    /// The job as each was last written by itself and failed, by name: not
    /// tried again by itself until the job changes.
    failed_from: HashMap<String, Job>,
    /// Each that was not written by itself because a file was in the way,
    /// by name: the NC program as it then was, but for what it records as
    /// posted, and why. It is not tried again by itself until it is posted
    /// by hand or says otherwise where its files go.
    held: HashMap<String, (NcProgram, String)>,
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
    /// The NC programs with a file recorded that has not been looked at
    /// yet, by name.
    unseen: Vec<String>,
}

/// NC program `o` as it decides where its files go and what they are: but
/// for what it records as posted.
fn unposted(o: &NcProgram) -> NcProgram {
    let mut o = o.clone();
    for s in &mut o.setups {
        s.forget_posted();
    }
    o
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

/// The files an NC program whose machine posts with `post` is given
/// ([`Document::files_for`]), a profile file's `content` where it is read.
pub(super) fn files_with(post: &str, content: Option<&str>) -> Files {
    match camcraft_session::changes_tools(post, content) {
        Some(false) => Files::PerTool,
        _ => Files::PerSetup,
    }
}

/// Have NC program `output` of `job` write setup `setup` too, in the job's
/// order of setups: at `G54`, every operation of it, its files named after it,
/// and after the NC program too where another writes files of that name into
/// the same folder, as two machines cutting one setup do.
pub(super) fn write_in(job: &mut Job, output: &str, setup: &str) {
    let order: Vec<String> = job.setups.iter().map(|s| s.name.clone()).collect();
    let Some(k) = job.outputs.iter().position(|o| o.name == output) else {
        return;
    };
    let Some(o) = job.outputs.get(k).filter(|o| !o.includes(setup)) else {
        return;
    };
    let mut entry = OutputSetup::new(setup);
    let taken: Vec<String> = job
        .outputs
        .iter()
        .filter(|x| x.folder.as_deref().unwrap_or("") == o.folder.as_deref().unwrap_or(""))
        .flat_map(|x| x.setups.iter().map(|s| s.file_name().to_lowercase()))
        .collect();
    let is_taken = |name: &str| taken.contains(&name.to_lowercase());
    if is_taken(&entry.file_name()) {
        let own = file_safe(&format!("{setup}-{output}"));
        entry.file = std::iter::once(own.clone())
            .chain((2..).map(|n| format!("{own}-{n}")))
            .find(|name| !is_taken(name));
    }
    if let Some(o) = job.outputs.get_mut(k) {
        o.setups.push(entry);
        o.setups
            .sort_by_key(|s| order.iter().position(|n| *n == s.name));
    }
}

impl Document {
    /// NC program `name`.
    pub fn output(&self, name: &str) -> Option<&NcProgram> {
        self.job.output(name)
    }

    /// NC program `name`, to change.
    pub fn output_mut(&mut self, name: &str) -> Option<&mut NcProgram> {
        self.job.outputs.iter_mut().find(|o| o.name == name)
    }

    /// The files an NC program on machine `machine` is given as the app makes
    /// one ([decision 0111]): one for each tool where the machine's post
    /// cannot change tools inside a program, so each tool is fitted and
    /// zeroed before its own file is started; one for each setup otherwise,
    /// or where that is not known yet, as of a profile file not yet read.
    ///
    /// [decision 0111]: ../../../../docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md
    pub fn files_for(&self, machine: &str) -> Files {
        let Some(post) = self.job.machines.get(machine).map(|m| m.post.as_str()) else {
            return Files::PerSetup;
        };
        let content = self
            .post_path(post)
            .and_then(|p| match self.outputs.profiles.get(&p) {
                Some(ProfileFile::Read(content)) => Some(content.as_str()),
                _ => None,
            });
        files_with(post, content)
    }

    /// Put NC program `output` on machine `machine`; its files follow the
    /// machine's ([`Self::files_for`]) where they were the last machine's,
    /// and are kept where they were chosen otherwise. One named after the
    /// machine it was on is named after the new one.
    pub fn set_output_machine(&mut self, output: &str, machine: &str) {
        let Some(o) = self.output(output) else {
            return;
        };
        let follow = (o.files == self.files_for(&o.machine)).then(|| self.files_for(machine));
        let Some(o) = self.output_mut(output) else {
            return;
        };
        let was = std::mem::replace(&mut o.machine, machine.to_string());
        if let Some(files) = follow {
            o.files = files;
        }
        if output == was && machine != was {
            let name = free(machine, self.job.outputs.iter().map(|o| o.name.as_str()));
            // A free name is always taken.
            let _ = self.rename_output(output, &name);
        }
    }

    /// Add an NC program for the job's machine `machine`, named after it,
    /// writing into the job's folder, its files as the machine's are by default
    /// ([`Self::files_for`]), and select it. It writes the setups no other NC
    /// program writes yet: all of them for the job's first, and for another
    /// those left, the rest being for the person to put on it.
    pub fn add_output(&mut self, machine: &str) -> String {
        let name = free(machine, self.job.outputs.iter().map(|o| o.name.as_str()));
        let files = self.files_for(machine);
        self.job.outputs.push(NcProgram {
            files,
            setups: self
                .job
                .setups
                .iter()
                .filter(|s| self.job.outputs.iter().all(|o| !o.includes(&s.name)))
                .map(|s| OutputSetup::new(s.name.clone()))
                .collect(),
            ..NcProgram::new(name.clone(), machine)
        });
        self.select(Selection::Output(name.clone()));
        name
    }

    /// A copy of NC program `name`, after it, and selected: not output yet.
    pub fn duplicate_output(&mut self, name: &str) -> Option<String> {
        let i = self.job.outputs.iter().position(|o| o.name == name)?;
        let mut copy = self.job.outputs.get(i)?.clone();
        copy.name = free(
            &format!("{name} copy"),
            self.job.outputs.iter().map(|o| o.name.as_str()),
        );
        let copy = unposted(&copy);
        let new = copy.name.clone();
        self.job.outputs.insert(i + 1, copy);
        self.select(Selection::Output(new.clone()));
        Some(new)
    }

    /// Rename NC program `from`: no two of a job's share a name.
    pub fn rename_output(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = checked_name(
            to,
            "NC program",
            self.job.outputs.iter().map(|o| &*o.name),
            from,
        )?;
        if to == from {
            return Ok(());
        }
        let Some(o) = self.output_mut(from) else {
            return Err(format!("there is no NC program '{from}'"));
        };
        o.name.clone_from(&to);
        // What is kept of it by name goes with it, but whether it is being
        // written: that ends under the name it was started with.
        for kept in [
            &mut self.outputs.written_from,
            &mut self.outputs.failed_from,
        ] {
            if let Some(then) = kept.remove(from) {
                kept.insert(to.clone(), then);
            }
        }
        if let Some((mut then, why)) = self.outputs.held.remove(from) {
            then.name.clone_from(&to);
            self.outputs.held.insert(to.clone(), (then, why));
        }
        match &self.selection {
            Selection::Output(o) if o == from => self.select(Selection::Output(to)),
            Selection::OutputSetup(o, s) if o == from => {
                self.select(Selection::OutputSetup(to, s.clone()));
            }
            _ => {}
        }
        Ok(())
    }

    /// Remove NC program `name`, and what is kept of it by name.
    pub fn remove_output(&mut self, name: &str) {
        self.job.outputs.retain(|o| o.name != name);
        self.outputs.written_from.remove(name);
        self.outputs.failed_from.remove(name);
        self.outputs.held.remove(name);
        self.outputs.writing.retain(|n| n != name);
        self.select(Selection::Outputs);
    }

    /// Move NC program `name` up (`-1`) or down (`1`).
    pub fn move_output(&mut self, name: &str, by: isize) {
        if let Some(i) = self.job.outputs.iter().position(|o| o.name == name) {
            shift(&mut self.job.outputs, i, by);
        }
    }

    /// Have NC program `output` write setup `setup` ([`write_in`]), or not:
    /// its row then gone from the tree, its NC program is selected where it
    /// was.
    pub fn write_setup(&mut self, output: &str, setup: &str, on: bool) {
        if on {
            return write_in(&mut self.job, output, setup);
        }
        if let Some(o) = self.output_mut(output) {
            o.setups.retain(|s| s.name != setup);
        }
        if self.selection == Selection::OutputSetup(output.to_string(), setup.to_string()) {
            self.select(Selection::Output(output.to_string()));
        }
    }

    /// Add a setup to the job, written by NC program `output`.
    pub fn add_setup_to(&mut self, output: &str) {
        let name = self.add_setup();
        self.write_setup(output, &name, true);
    }

    /// Record that the setups `posted` names were written by their NC
    /// programs, each at the fingerprint given, with the files written: in
    /// the job, which then wants saving, and in every job kept to undo and
    /// redo to, so that undoing an edit made after it comes back to it. It
    /// is no edit of its own, to undo, and no result goes out of date. The
    /// files are as written, having just been.
    pub fn record_posted(&mut self, posted: &[Posted]) {
        let record = |job: &mut Job| {
            for p in posted {
                if let Some(entry) = job
                    .outputs
                    .iter_mut()
                    .find(|o| o.name == p.output)
                    .and_then(|o| o.setup_mut(&p.setup))
                {
                    p.record_in(entry);
                }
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
        for p in posted {
            let name = p.output.as_str();
            self.outputs
                .written_from
                .insert(name.to_string(), self.job.clone());
            self.outputs.failed_from.remove(name);
            self.outputs.held.remove(name);
            let Some(folder) = self.job.output(name).map(|o| output_folder(o, &dir, None)) else {
                continue;
            };
            for f in &p.files {
                self.outputs
                    .disk
                    .insert(folder.join(&f.name), Seen::written(f.content.clone()));
            }
        }
        self.outputs.worked_out = None;
    }

    /// Forget that any NC program of the job was ever posted: in the job,
    /// in every job kept to undo and redo to, and in what the app keeps of
    /// them. What a job saved as another file starts as.
    pub fn forget_posted(&mut self) {
        let forget = |job: &mut Job| {
            for s in job.outputs.iter_mut().flat_map(|o| &mut o.setups) {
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
        self.outputs.written_from.clear();
        self.outputs.failed_from.clear();
        self.outputs.held.clear();
        self.outputs.worked_out = None;
    }

    /// Whether the job has posted since it was last saved: an NC program
    /// records files, for a setup, that the job as saved does not. Closed
    /// without saving, the job as saved would not know the files in its
    /// folder as its own.
    pub fn posted_since_saved(&self) -> bool {
        self.job.outputs.iter().any(|o| {
            o.setups.iter().any(|s| {
                let saved = self
                    .saved
                    .output(&o.name)
                    .and_then(|was| was.setup(&s.name))
                    .and_then(|was| was.posted_files.as_ref());
                s.posted_files.is_some() && s.posted_files.as_ref() != saved
            })
        })
    }

    /// Note that NC program `name` was not written by itself because files
    /// were in the way, `why`: it is not tried again by itself until it is
    /// posted by hand, or says otherwise where its files go.
    pub fn hold_output(&mut self, name: &str, why: String) {
        if let Some(o) = self.output(name) {
            let as_held = unposted(o);
            self.outputs.held.insert(name.to_string(), (as_held, why));
        }
    }

    /// Why NC program `name` is not written by itself, where a file was in
    /// the way when it last was to be ([`Document::hold_output`]) and it
    /// still says the same of where its files go.
    pub fn output_held(&self, name: &str) -> Option<&str> {
        let (then, why) = self.outputs.held.get(name)?;
        let now = self.output(name)?;
        (unposted(now) == *then).then_some(why.as_str())
    }

    /// The files the job records writing that want looking at, for the
    /// worker to look at, noted as being looked at now: all of them where
    /// one has not been looked at since it was recorded, or the window has
    /// come back to the front; none while they are being looked at.
    pub fn wanted_file_looks(&mut self) -> Vec<FileToLook> {
        let outputs = &mut self.outputs;
        if outputs.looking {
            return Vec::new();
        }
        let seen = |r: &Recorded| outputs.disk.get(&r.path).filter(|s| s.is_of(&r.content));
        let wanted = outputs.look_again || outputs.recorded.iter().any(|r| seen(r).is_none());
        outputs.look_again = false;
        if !wanted || outputs.recorded.is_empty() {
            return Vec::new();
        }
        outputs.looking = true;
        outputs
            .recorded
            .iter()
            .map(|r| (r.path.clone(), r.content.clone(), seen(r).cloned()))
            .collect()
    }

    /// The files asked to be looked at ([`Document::wanted_file_looks`])
    /// have been: each as it is now. None where the worker gave no answer.
    pub fn files_looked_at(&mut self, files: Vec<(PathBuf, Seen)>) {
        self.outputs.looking = false;
        self.outputs.disk.extend(files);
        let recorded = &self.outputs.recorded;
        self.outputs
            .disk
            .retain(|path, _| recorded.iter().any(|r| r.path == *path));
        self.outputs.worked_out = None;
    }

    /// Look at every file the job records writing again: the window has
    /// come back to the front, and another program may have changed them.
    pub fn look_at_files_again(&mut self) {
        self.outputs.look_again = true;
    }

    /// Note that NC program `name` is being written, or no longer is.
    pub fn writing_output(&mut self, name: &str, on: bool) {
        self.outputs.writing.retain(|n| n != name);
        if on {
            self.outputs.writing.push(name.to_string());
        }
    }

    /// Note that writing NC program `name` by itself failed: it is not tried
    /// again by itself until the job changes.
    pub fn output_failed(&mut self, name: &str) {
        self.outputs
            .failed_from
            .insert(name.to_string(), self.job.clone());
    }

    /// Work out again where each NC program stands, where the job, or what
    /// is loaded, or how a file it wrote is, has changed since it last was:
    /// from what is in memory, reading nothing. A file not looked at since
    /// it was recorded is not known yet ([`Document::wanted_file_looks`]).
    pub fn refresh_standings(&mut self) {
        let contents = self.known_contents();
        let fresh = self
            .outputs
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
            .outputs
            .iter()
            .map(|o| {
                let mut not_as_written = Vec::new();
                for r in recorded.iter().filter(|r| r.output == o.name) {
                    match self.outputs.disk.get(&r.path) {
                        Some(seen) if seen.is_of(&r.content) => {
                            if seen.now != FileNow::AsWritten {
                                not_as_written.push((r.path.clone(), seen.now.clone()));
                            }
                        }
                        _ if !unseen.contains(&o.name) => unseen.push(o.name.clone()),
                        _ => {}
                    }
                }
                let standing = standing_with(&self.job, o, &dir, &mut known(&contents))
                    .on_disk(not_as_written);
                (o.name.clone(), standing)
            })
            .collect();
        self.outputs.standings = standings;
        self.outputs.recorded = recorded;
        self.outputs.unseen = unseen;
        self.outputs.worked_out = Some((self.job.clone(), contents));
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
        for (path, file) in &self.outputs.profiles {
            if let ProfileFile::Read(content) = file {
                contents.insert(path.clone(), content.clone());
            }
        }
        contents
    }

    /// Where NC program `output`'s machine's post is a file, the file, found
    /// from the job's folder.
    fn profile_path(&self, output: &NcProgram) -> Option<PathBuf> {
        self.post_path(self.job.post_of(output).ok()?)
    }

    /// Where post `post` is a file, the file, found from the job's folder.
    fn post_path(&self, post: &str) -> Option<PathBuf> {
        (!camcraft_session::is_builtin_post(post)).then(|| resolve(&self.dir(), post))
    }

    /// The machine profile files the NC programs post with that have not
    /// been read, each noted as being read now: for the worker to read, once.
    pub fn wanted_profile_reads(&mut self) -> Vec<PathBuf> {
        let named: Vec<PathBuf> = self
            .job
            .outputs
            .iter()
            .filter_map(|o| self.profile_path(o))
            .collect();
        let mut wanted = Vec::new();
        for path in named {
            if !self.outputs.profiles.contains_key(&path) {
                self.outputs
                    .profiles
                    .insert(path.clone(), ProfileFile::Reading);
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
                let why = crate::app::explain(&e);
                self.note(
                    super::Level::Error,
                    format!("machine profile {}: {why}", path.display()),
                );
                ProfileFile::Failed(why)
            }
        };
        self.outputs.profiles.insert(path.to_path_buf(), file);
        self.programs_checked = None;
    }

    /// The machine profile files a posting was rendered with, as it read
    /// them: what they are known as from now on.
    pub fn profiles_posted_with(&mut self, read: &[ProfileRead]) {
        for (path, content) in read {
            self.outputs
                .profiles
                .insert(path.clone(), ProfileFile::Read(content.clone()));
        }
        self.programs_checked = None;
    }

    /// Read machine profile file `path` again, as it is now, where an NC
    /// program posts with it: a machine of the library given it, which the
    /// job's copy follows, reads it anew.
    pub fn read_profile_again(&mut self, path: &Path) {
        self.outputs.profiles.remove(path);
        self.programs_checked = None;
    }

    /// Where NC program `name` stands, as last worked out
    /// ([`Document::refresh_standings`]).
    pub fn output_state(&self, name: &str) -> OutputState {
        if self.outputs.writing.iter().any(|n| n == name) {
            return OutputState::Writing;
        }
        match self.outputs.standings.iter().find(|(n, _)| n == name) {
            None | Some((_, Standing::NotOutput)) => OutputState::NotOutput,
            Some((_, Standing::Current)) if self.outputs.unseen.iter().any(|n| n == name) => {
                OutputState::NotKnown("its files are being checked".into())
            }
            Some((_, Standing::Current)) => OutputState::Current,
            Some((_, Standing::OutOfDate(setups))) => {
                OutputState::OutOfDate(self.what_changed(name, setups))
            }
            Some((_, Standing::NotKnown(setups))) => {
                OutputState::NotKnown(self.why_not_known(name, setups))
            }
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
                    OutputState::NotOnDisk(gone(missing.len()))
                } else {
                    let also = match missing.len() {
                        0 => String::new(),
                        n => format!(", and {}", gone(n)),
                    };
                    OutputState::ChangedOnDisk(format!(
                        "{} {} {} this job wrote{also}",
                        is(other.len(), "the program", "the programs"),
                        listed(&other),
                        is(other.len(), "is not the one", "are not the ones")
                    ))
                }
            }
        }
    }

    /// Why where NC program `output` stands is not known, its `setups` not
    /// fingerprinted: its machine profile file not read, or a model one of
    /// them is made from not loaded.
    fn why_not_known(&self, output: &str, setups: &[String]) -> String {
        let post = self
            .output(output)
            .and_then(|o| self.profile_path(o))
            .map(|p| (self.outputs.profiles.get(&p), p));
        match post {
            Some((None | Some(ProfileFile::Reading), p)) => {
                return format!("its machine profile, {}, is still being read", p.display());
            }
            Some((Some(ProfileFile::Failed(why)), _)) => {
                return format!("its machine profile could not be read: {why}");
            }
            _ => {}
        }
        let known = self.model_contents();
        let dir = self.dir();
        let index = setups.iter().find_map(|s| self.setup_index(s));
        let model = index.and_then(|i| {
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

    /// Why NC program `output` is out of date, its `setups` changed since it
    /// was written, naming what changed where that can be told: by the job it
    /// was written from in this session.
    fn what_changed(&self, output: &str, setups: &[String]) -> String {
        let Some(setup) = setups.first() else {
            return "changed since it was output".into();
        };
        let never = self
            .output(output)
            .and_then(|o| o.setup(setup))
            .is_some_and(|s| s.posted.is_none());
        if never {
            let told = format!("setup '{setup}' has not been output by it yet");
            return match setups.len() {
                1 => told,
                n => format!("{told}, and {} other setup(s) have changed", n - 1),
            };
        }
        let then = self.outputs.written_from.get(output);
        let was = then.and_then(|j| j.setups.iter().find(|s| s.name == *setup));
        let now = self.setup(setup);
        let told = match (then, was, now) {
            (Some(then), Some(was), Some(now)) => {
                let ops = was.operations.len().max(now.operations.len());
                let op = (0..ops).find(|&i| match (was.operations.get(i), now.operations.get(i)) {
                    (Some(a), Some(b)) => !cut_alike((then, a), (&self.job, b)),
                    _ => true,
                });
                let program = |j: &Job| {
                    j.output(output).map(|o| {
                        let mut o = o.clone();
                        for s in &mut o.setups {
                            s.forget_posted();
                        }
                        o
                    })
                };
                match op {
                    Some(i) => {
                        let named = now
                            .operations
                            .get(i)
                            .or_else(|| was.operations.get(i))
                            .map_or_else(String::new, |o| format!(" '{}'", o.name));
                        format!("operation{named} of '{setup}' has changed since it was output")
                    }
                    None if program(then) != program(&self.job) => {
                        "the NC program's settings have changed since it was output".into()
                    }
                    None if then.tolerance.to_bits() != self.job.tolerance.to_bits() => {
                        "the job's tolerance has changed since it was output".into()
                    }
                    None if was != now => {
                        format!("setup '{setup}' has changed since it was output")
                    }
                    None => format!(
                        "what setup '{setup}' is made from, a model, a stock or a file, has \
                         changed since it was output"
                    ),
                }
            }
            // Not written from in this session, as after the job is opened
            // again: by what was recorded of each operation when it was.
            _ => self
                .output(output)
                .and_then(|o| o.setup(setup))
                .map_or_else(
                    || format!("setup '{setup}' has changed since it was output"),
                    |entry| operations_changed(&self.job, entry).said(setup),
                ),
        };
        match setups.len() {
            1 => told,
            n => format!("{told}, and {} other setup(s)", n - 1),
        }
    }

    /// Why NC program `name` cannot be written now, if it cannot: it writes
    /// a setup, the job is saved where its folder is found from the job's,
    /// and each setup it writes has a result for its machine, finished and up
    /// to date. A result that did not pass can be written, but only once that
    /// is confirmed.
    pub fn output_blocker(&self, name: &str) -> Option<String> {
        let Some(o) = self.output(name) else {
            return Some(format!("there is no NC program '{name}'"));
        };
        if o.setups.is_empty() {
            return Some("it has no setup yet, so add one".into());
        }
        let beside = o
            .folder
            .as_deref()
            .is_none_or(|f| !Path::new(f).is_absolute());
        if self.path.is_none() && beside {
            return Some("save the job first: its programs are written beside it".into());
        }
        if let Some((setup, tools)) = self.tools_it_cannot_change(o) {
            return Some(format!(
                "'{setup}' cuts with {tools}, and machine '{}' cannot change tools \
                 inside a program: write one file for each tool",
                o.machine
            ));
        }
        let machine = Some(o.machine.as_str());
        let on = format!(" for machine '{}'", o.machine);
        o.setups.iter().find_map(|s| {
            let n = &s.name;
            match self.status_for(n, machine) {
                Status::NotRun => Some(format!("'{n}' has not been generated{on}")),
                Status::Running => Some(format!("'{n}' is still generating{on}")),
                Status::Stale => Some(format!(
                    "'{n}' is out of date{on}: it is generated again first"
                )),
                Status::Stopped => {
                    Some(format!("'{n}' was stopped{on} before it was all generated"))
                }
                Status::Failed => Some(format!("generating '{n}'{on} failed")),
                Status::Verified | Status::Warnings | Status::Refused => None,
            }
        })
    }

    /// The files NC program `name` writes, named as posting names them
    /// ([`camcraft_session::program_names`]), in the order it writes them:
    /// of each setup it writes, the operations it takes that are turned on.
    /// One that cuts nothing writes no file when it is posted, which only its
    /// run can tell. Each with its post's extension where that is known.
    pub fn output_files(&self, name: &str) -> Vec<String> {
        let Some(o) = self.output(name) else {
            return Vec::new();
        };
        let extension =
            self.job.post_of(o).ok().and_then(|post| {
                camcraft_session::program_extension(post, self.profile_content(o))
            });
        o.setups
            .iter()
            .filter_map(|entry| {
                let made = self.written_operations(&o.machine, entry)?;
                Some(camcraft_session::program_names(o.files, entry, &made))
            })
            .flatten()
            .map(|(file, _)| match &extension {
                Some(e) => format!("{file}.{e}"),
                None => file,
            })
            .collect()
    }

    /// The content of the machine profile file NC program `o` posts with, as
    /// the worker read it: none where its post is built in, or the file has
    /// not been read.
    pub(super) fn profile_content(&self, o: &NcProgram) -> Option<&str> {
        self.profile_path(o)
            .and_then(|p| match self.outputs.profiles.get(&p) {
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
            .outputs
            .iter()
            .filter_map(|o| {
                let post = self.job.post_of(o).ok()?;
                let uses = camcraft_session::uses_tool_numbers(post, self.profile_content(o))?;
                Some((o.machine.as_str(), uses))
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

    /// Where NC program `o` writes one file for each setup and its post's
    /// control cannot change tools inside a program
    /// ([`camcraft_session::changes_tools`]): the first setup it writes whose operations
    /// cut with more than one tool, and those tools, `T1, T3`. Posting would
    /// refuse it.
    fn tools_it_cannot_change(&self, o: &NcProgram) -> Option<(String, String)> {
        if o.files != Files::PerSetup {
            return None;
        }
        let post = self.job.post_of(o).ok()?;
        if camcraft_session::changes_tools(post, self.profile_content(o))? {
            return None;
        }
        o.setups.iter().find_map(|entry| {
            let mut tools: Vec<u32> = Vec::new();
            for m in self.written_operations(&o.machine, entry)? {
                if !tools.contains(&m.tool) {
                    tools.push(m.tool);
                }
            }
            (tools.len() > 1).then(|| {
                let tools: Vec<String> = tools.iter().map(|t| format!("T{t}")).collect();
                (entry.name.clone(), tools.join(", "))
            })
        })
    }

    /// The operations of the setup NC program entry `entry` writes that it
    /// takes and are turned on, in the setup's order, each with the number of
    /// its tool as machine `machine` numbers it, as posting numbers it
    /// ([`camcraft_job::Job::tool_number_on`]): none where the setup is
    /// not the job's.
    fn written_operations(
        &self,
        machine: &str,
        entry: &OutputSetup,
    ) -> Option<Vec<camcraft_session::Made<'_>>> {
        let setup = self.setup(&entry.name)?;
        Some(
            setup
                .operations
                .iter()
                .enumerate()
                .filter(|(_, op)| op.enabled && entry.takes(&op.name))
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

    /// The runs NC program `name` writes its setups from, each by the setup's
    /// place and the machine it ran for: each setup's last run for the NC
    /// program's machine.
    pub fn runs_for_output(&self, name: &str) -> Vec<(usize, Option<String>, Ran)> {
        let Some(o) = self.output(name) else {
            return Vec::new();
        };
        let machine = Some(o.machine.as_str());
        o.setups
            .iter()
            .filter_map(|s| {
                let index = self.setup_index(&s.name)?;
                let ran = self.setups.get(&s.name)?.run_for(machine).ran?;
                Some((index, machine.map(str::to_string), ran.ran.clone()))
            })
            .collect()
    }

    /// The NC programs that want writing by themselves now: each that says
    /// so, is not being written, has been changed since it was output or has
    /// not been, and whose every setup has been generated for its machine and
    /// passed its checks; not one whose writing by itself failed while the
    /// job is as it was then, nor one where it stands is not known, nor one
    /// held because a file was in the way ([`Document::output_held`]). One
    /// whose job is as it was posted and whose files are not as written is
    /// not written by itself either: its dot says so, and posting it is the
    /// person's to choose.
    pub fn outputs_to_post(&self) -> Vec<String> {
        self.job
            .outputs
            .iter()
            .filter(|o| o.auto && !o.setups.is_empty())
            .filter(|o| !self.outputs.writing.contains(&o.name))
            .filter(|o| {
                matches!(
                    self.outputs.standings.iter().find(|(n, _)| *n == o.name),
                    Some((_, Standing::NotOutput | Standing::OutOfDate(_)))
                )
            })
            .filter(|o| self.outputs.failed_from.get(&o.name) != Some(&self.job))
            .filter(|o| self.output_held(&o.name).is_none())
            .filter(|o| {
                o.setups.iter().all(|s| {
                    matches!(
                        self.status_for(&s.name, Some(&o.machine)),
                        Status::Verified | Status::Warnings
                    )
                })
            })
            .filter(|o| self.output_blocker(&o.name).is_none())
            .map(|o| o.name.clone())
            .collect()
    }
}
