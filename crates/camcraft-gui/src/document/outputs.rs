//! A job's NC programs as the app keeps them: added, copied, renamed,
//! removed and moved; whether each has been output and is still what the job
//! makes; what is recorded when one is written; and which want writing by
//! themselves ([decision 0075]).
//!
//! Whether an NC program is current is the fingerprint's
//! ([`camcraft_session::fingerprint`]): about the job, not the files on disk.
//! It is worked out again when the job changes, and now and then besides, so
//! a model file changed on disk is seen; each file's content is read again
//! only when its size or date has changed.
//!
//! [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use camcraft_core::job::{DEFAULT_POST, Files, Job, NcProgram, OutputSetup};
use camcraft_session::fingerprint::{Standing, file_content, standing_with};
use camcraft_session::{Posted, Ran, SessionError};

use super::{Document, Selection, Status, checked_name, free, shift};

/// How often whether each NC program is current is worked out again when the
/// job has not changed: to see a model file changed on disk.
const STANDINGS_EVERY: Duration = Duration::from_secs(2);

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
}

/// Each file's content as the fingerprint takes it, kept while its size and
/// date are the same.
#[derive(Debug, Default)]
pub struct Contents(HashMap<PathBuf, (u64, Option<SystemTime>, String)>);

impl Contents {
    /// The content of the file at `path`, read again only where it has
    /// changed since it was last read.
    fn of(&mut self, path: &Path) -> Result<String, SessionError> {
        let meta = std::fs::metadata(path).map_err(|source| SessionError::JobIo {
            path: path.display().to_string(),
            source,
        })?;
        let (len, date) = (meta.len(), meta.modified().ok());
        if let Some((l, d, content)) = self.0.get(path)
            && *l == len
            && *d == date
        {
            return Ok(content.clone());
        }
        let content = file_content(path)?;
        self.0
            .insert(path.to_path_buf(), (len, date, content.clone()));
        Ok(content)
    }
}

/// What the app keeps of its NC programs that is not in the job.
#[derive(Debug, Default)]
pub struct Outputs {
    /// Where each stands, by name, and the job and time it was worked out
    /// for.
    standings: Vec<(String, Standing)>,
    worked_out: Option<(Job, Instant)>,
    contents: Contents,
    /// Those being written now.
    writing: Vec<String>,
    /// The job as each was last written from, by name: to say what changed.
    written_from: HashMap<String, Job>,
    /// The job as each was last written by itself and failed, by name: not
    /// tried again by itself until the job changes.
    failed_from: HashMap<String, Job>,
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

    /// Add an NC program writing every setup, posted for Masso as one program
    /// for each setup into the job's folder, and select it.
    pub fn add_output(&mut self) -> String {
        let name = free(
            DEFAULT_POST,
            self.job.outputs.iter().map(|o| o.name.as_str()),
        );
        self.job.outputs.push(NcProgram {
            files: Files::PerSetup,
            setups: self
                .job
                .setups
                .iter()
                .map(|s| OutputSetup::new(s.name.clone()))
                .collect(),
            ..NcProgram::new(name.clone(), DEFAULT_POST)
        });
        self.selection = Selection::Output(name.clone());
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
        for s in &mut copy.setups {
            s.posted = None;
        }
        let new = copy.name.clone();
        self.job.outputs.insert(i + 1, copy);
        self.selection = Selection::Output(new.clone());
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
        if let Some(then) = self.outputs.written_from.remove(from) {
            self.outputs.written_from.insert(to.clone(), then);
        }
        if self.selection == Selection::Output(from.to_string()) {
            self.selection = Selection::Output(to);
        }
        Ok(())
    }

    /// Remove NC program `name`.
    pub fn remove_output(&mut self, name: &str) {
        self.job.outputs.retain(|o| o.name != name);
        self.selection = Selection::Outputs;
    }

    /// Move NC program `name` up (`-1`) or down (`1`).
    pub fn move_output(&mut self, name: &str, by: isize) {
        if let Some(i) = self.job.outputs.iter().position(|o| o.name == name) {
            shift(&mut self.job.outputs, i, by);
        }
    }

    /// Have NC program `output` write setup `setup`, or not: written, at
    /// `G54`, every operation of it, its files named after it.
    pub fn write_setup(&mut self, output: &str, setup: &str, on: bool) {
        let order: Vec<String> = self.job.setups.iter().map(|s| s.name.clone()).collect();
        let Some(o) = self.output_mut(output) else {
            return;
        };
        if on && !o.includes(setup) {
            o.setups.push(OutputSetup::new(setup));
            // In the job's order of setups.
            o.setups
                .sort_by_key(|s| order.iter().position(|n| *n == s.name));
        } else if !on {
            o.setups.retain(|s| s.name != setup);
        }
    }

    /// Record that the setups `posted` names were written by their NC
    /// programs, each at the fingerprint given: in the job, which then wants
    /// saving, and in every job kept to undo and redo to, so that undoing an
    /// edit made after it comes back to it. It is no edit of its own, to
    /// undo, and no result goes out of date.
    pub fn record_posted(&mut self, posted: &[Posted]) {
        let record = |job: &mut Job| {
            for p in posted {
                if let Some(entry) = job
                    .outputs
                    .iter_mut()
                    .find(|o| o.name == p.output)
                    .and_then(|o| o.setup_mut(&p.setup))
                {
                    entry.posted = Some(p.fingerprint.clone());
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
        for name in posted.iter().map(|p| p.output.as_str()) {
            self.outputs
                .written_from
                .insert(name.to_string(), self.job.clone());
            self.outputs.failed_from.remove(name);
        }
        self.outputs.worked_out = None;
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

    /// Work out again where each NC program stands, as of `now`, where the
    /// job has changed since it last was or a while has gone by.
    pub fn refresh_standings(&mut self, now: Instant) {
        let fresh = self.outputs.worked_out.as_ref().is_some_and(|(job, at)| {
            *job == self.job && now.saturating_duration_since(*at) < STANDINGS_EVERY
        });
        if fresh {
            return;
        }
        let dir = self.dir();
        let contents = &mut self.outputs.contents;
        let standings = self
            .job
            .outputs
            .iter()
            .map(|o| {
                let standing = standing_with(&self.job, o, &dir, &mut |p| contents.of(p));
                (o.name.clone(), standing)
            })
            .collect();
        self.outputs.standings = standings;
        self.outputs.worked_out = Some((self.job.clone(), now));
    }

    /// Where NC program `name` stands, as last worked out
    /// ([`Document::refresh_standings`]).
    pub fn output_state(&self, name: &str) -> OutputState {
        if self.outputs.writing.iter().any(|n| n == name) {
            return OutputState::Writing;
        }
        match self.outputs.standings.iter().find(|(n, _)| n == name) {
            None | Some((_, Standing::NotOutput)) => OutputState::NotOutput,
            Some((_, Standing::Current)) => OutputState::Current,
            Some((_, Standing::OutOfDate(setups))) => {
                OutputState::OutOfDate(self.what_changed(name, setups))
            }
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
                let op = (0..ops).find(|&i| {
                    let (a, b) = (was.operations.get(i), now.operations.get(i));
                    a != b
                        || a.and_then(|o| o.tool.as_ref())
                            .is_some_and(|t| then.tools.get(t) != self.job.tools.get(t))
                });
                let program = |j: &Job| {
                    j.output(output).map(|o| {
                        let mut o = o.clone();
                        for s in &mut o.setups {
                            s.posted = None;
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
            _ => format!("setup '{setup}' has changed since it was output"),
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
            return Some("it writes no setup: tick one".into());
        }
        let beside = o
            .folder
            .as_deref()
            .is_none_or(|f| !Path::new(f).is_absolute());
        if self.path.is_none() && beside {
            return Some("save the job first: its programs are written beside it".into());
        }
        let machine = o.machine.as_deref();
        let on = machine.map_or_else(String::new, |m| format!(" for machine '{m}'"));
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

    /// The runs NC program `name` writes its setups from, each by the setup's
    /// place and the machine it ran for: each setup's last run for the NC
    /// program's machine.
    pub fn runs_for_output(&self, name: &str) -> Vec<(usize, Option<String>, Ran)> {
        let Some(o) = self.output(name) else {
            return Vec::new();
        };
        let machine = o.machine.as_deref();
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
    /// job is as it was then.
    pub fn outputs_to_post(&self) -> Vec<String> {
        self.job
            .outputs
            .iter()
            .filter(|o| o.auto && !o.setups.is_empty())
            .filter(|o| !self.outputs.writing.contains(&o.name))
            .filter(|o| {
                !matches!(
                    self.outputs.standings.iter().find(|(n, _)| *n == o.name),
                    Some((_, Standing::Current))
                )
            })
            .filter(|o| self.outputs.failed_from.get(&o.name) != Some(&self.job))
            .filter(|o| {
                o.setups.iter().all(|s| {
                    matches!(
                        self.status_for(&s.name, o.machine.as_deref()),
                        Status::Verified | Status::Warnings
                    )
                })
            })
            .filter(|o| self.output_blocker(&o.name).is_none())
            .map(|o| o.name.clone())
            .collect()
    }
}
