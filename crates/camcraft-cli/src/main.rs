//! Command-line interface for camcraft.
//!
//! Argument parsing, logging and file writing. Everything else goes through
//! `camcraft-session`, which the desktop app shares, so the two cannot disagree
//! about what a file means, what runs or what is allowed to be posted.
//!
//! Every subcommand runs through one engine path, the one the desktop app runs.
//! `post` describes a single finishing operation with flags, and is turned into a
//! one-operation job before anything is computed; `job` reads a job file, with its
//! models, stocks and setups. What the app draws and what the post writes
//! therefore come from the same path, move for move.
//!
//! Every run is checked ([`camcraft_session::checks`]), and the list is printed.
//! `job` without `--post` or `--out` stops there: it runs and checks, and writes
//! nothing. With `--json`, what was found is also written to standard output
//! as one document ([`camcraft_session::runs::report`]), and nothing else is.
//!
//! `picture` runs a setup the same way and draws it, in software ([`mod@picture`]).

mod args;
mod compare;
mod job;
mod picture;
mod post;

use std::path::Path;
use std::process::ExitCode;

use camcraft_core::job::{Job as JobSpec, Setup};
use camcraft_core::threads::Threads;
use camcraft_session::checks::{Checks, Level};
use camcraft_session::files::fs::write_atomically;
use camcraft_session::runs::report::{self, Document};
use camcraft_session::{Model, Passed, Program, Ran, SessionError, gate, open_job};
use clap::Parser;

use args::{Cli, Command};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

/// Every allocation the program makes, made by mimalloc: generation
/// allocates and frees much from many threads at once, which it does faster
/// than the system's allocator (decision 0126).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    // Logs and errors go to stderr, as a command-line tool's should: stdout is kept
    // clean for anything a caller might pipe.
    tracing_subscriber::fmt()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    // The document `--json` asks for, filled in as the command goes.
    let mut doc = match &cli.command {
        Command::Job(a) => a.json.then(|| Document::new("job", &a.job)),
        Command::Post(a) => a.json.then(|| Document::new("post", &a.model)),
        Command::Compare(a) => a.json.then(|| Document::new("compare", &a.job)),
        Command::Picture(_) => None,
    };
    let outcome = threads_of(cli.threads).and_then(|threads| match cli.command {
        Command::Job(args) => job::job(args, &threads, &mut doc),
        Command::Post(args) => post::post(args, &threads, &mut doc),
        Command::Compare(args) => compare::compare(args, &threads, &mut doc),
        Command::Picture(args) => picture::command::picture(args, &threads),
    });
    // Standard output holds the document and nothing else; what went
    // wrong is in it too, in the sentence logged.
    if let Some(mut doc) = doc {
        doc.close(outcome.as_ref().err().map(ToString::to_string));
        match doc.to_json() {
            Ok(text) => print!("{text}"),
            Err(e) => {
                tracing::error!("the JSON report could not be written: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    match outcome {
        Ok(0) => ExitCode::SUCCESS,
        Ok(n) => {
            tracing::warn!("{n} warning(s) or failed check(s); review before cutting");
            ExitCode::from(2)
        }
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The threads `--threads` asks for; when not given, the shared pool
/// ([`Threads::all`]).
fn threads_of(count: Option<u32>) -> Fallible<Threads> {
    Ok(match count {
        Some(n) => Threads::new(usize::try_from(n)?)?,
        None => Threads::all()?,
    })
}

/// Say a session error the way this command line would, naming its flags.
fn explain(e: SessionError) -> Box<dyn std::error::Error> {
    match e {
        SessionError::StlNeedsUnits => "an STL file carries no units: pass --units mm or \
                                        --units inch. Guessing would make an inch part \
                                        25.4 times too small."
            .into(),
        SessionError::UnitsDisagree { said, file } => format!(
            "--units {said} was given, but the file is in {file}. A STEP file states \
             its own units; drop --units, or check this is the right file."
        )
        .into(),
        SessionError::InModel { name, source }
            if matches!(*source, SessionError::StlNeedsUnits) =>
        {
            format!(
                "model '{name}' is an STL, which carries no units: give it \
                 units = \"mm\" or units = \"inch\" in the job. Guessing would make an \
                 inch part 25.4 times too small."
            )
            .into()
        }
        other => other.into(),
    }
}

/// Log what loading `model` did, each line after `name` when there are several.
fn log_notes(name: Option<&str>, model: &Model) {
    for n in &model.notes {
        match name {
            Some(name) => tracing::info!("{name}: {n}"),
            None => tracing::info!("{n}"),
        }
    }
}

/// Log what `model`, named `name` (`model` where it has none), measures for
/// choosing a tool, as its panel says it, lengths in `unit`, the job's; and
/// put it in the document where there is one. Worked out here, as a
/// model's measures are only when asked for.
fn log_measures(
    name: Option<&str>,
    model: &Model,
    unit: camcraft_core::job::LengthUnit,
    doc: &mut Option<Document>,
) {
    let name = name.unwrap_or("model");
    for line in model.measure_lines(unit) {
        tracing::info!("{name}: {line}");
    }
    if let Some(doc) = doc.as_mut() {
        doc.models.push(report::model_report(name, model));
    }
}

/// Log `ran`'s notes, where its time went, and its warnings.
fn log_run(ran: &Ran) {
    for n in &ran.notes {
        tracing::info!("{n}");
    }
    for line in ran.timing_lines() {
        tracing::info!("{line}");
    }
    for w in &ran.warnings {
        tracing::warn!("{w}");
    }
}
/// The shared verification policy, with this command line's explanation.
///
/// The failures themselves were printed with the checks.
fn check_gate(ran: &Ran, force: bool, look_first: &str) -> Fallible<()> {
    match gate(ran, force) {
        Ok(Passed::Verified) => Ok(()),
        Ok(Passed::Forced) => {
            tracing::warn!("--force given: writing a program that did NOT pass its checks");
            Ok(())
        }
        Err(e) => {
            tracing::error!(
                "refusing to write a program that did not pass its checks. Look at it \
                 first:\n  {look_first}\n\
                 If you understand why the checks object, re-run with --force."
            );
            Err(e.into())
        }
    }
}

/// Make what the checks of `runs`, of `job` in the folder `job_dir`, say of
/// their programs true of the job's tools and their numbers
/// ([`camcraft_session::check_programs`]), posted with `profile` where it is
/// given in place of each machine's own. A post that cannot be read is said
/// where it is posted with, not here.
fn check_programs(
    job: &JobSpec,
    job_dir: &Path,
    profile: Option<&str>,
    runs: &mut [camcraft_session::SetupRun],
) {
    for ((index, machine), ran) in runs {
        let post = match profile {
            Some(p) => camcraft_session::load_profile(p, Some(job_dir)).ok(),
            None => camcraft_session::setup_post(job, *index, machine.as_deref(), job_dir)
                .ok()
                .map(|(post, _)| post),
        };
        let uses_numbers = post.is_some_and(|p| p.uses_tool_numbers());
        camcraft_session::check_programs(ran, job, *index, uses_numbers);
    }
}

/// Print what the checks found: failures as errors, advisories as warnings and
/// notes, and a line for what passed.
fn report_checks(title: &str, checks: &Checks) {
    let mut passed = 0;
    for group in &checks.groups {
        for f in &group.findings {
            let line = f.line(group);
            match f.level {
                Level::Fail => tracing::error!("{line}"),
                Level::Warn => tracing::warn!("{line}"),
                Level::Note => tracing::info!("{line}"),
                Level::Pass => passed += 1,
            }
        }
    }
    let failed = checks.failures().count();
    if failed == 0 {
        tracing::info!("{title}: all {passed} checks passed");
    } else {
        tracing::error!("{title}: {failed} check(s) FAILED. Do not run this program.");
    }
}

/// Say what was written.
fn report_program(p: &Program) {
    tracing::info!(
        "{}: {} lines, {} motion blocks for {} -> {}",
        p.ops.join(", "),
        p.report.lines,
        p.report.motion_blocks,
        p.profile,
        p.path.display()
    );
}

/// Read job file `path`, saying which camcraft saved it and, for a file of
/// an older format, which it was read from.
fn read_job_saying(path: &Path) -> Result<JobSpec, SessionError> {
    let file = open_job(path)?;
    let name = path.display().to_string();
    if let Some(note) = file.saved_by(&name) {
        tracing::info!("{note}");
    }
    if let Some(note) = file.read_from_older(&name) {
        tracing::warn!("{note}");
    }
    Ok(file.job)
}

/// The place of setup `name` in `job`, or its first where none is named:
/// refused where it has no such setup, naming those it has, or none at all.
fn setup_named(job: &JobSpec, name: Option<&str>) -> Fallible<usize> {
    match name {
        Some(name) => job
            .setups
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| {
                format!(
                    "the job has no setup called '{name}': its setups are {}",
                    listed(job.setups.iter().map(|s| s.name.as_str()))
                )
                .into()
            }),
        None if job.setups.is_empty() => Err("the job has no setups".into()),
        None => Ok(0),
    }
}

/// The place of operation `name` in setup `spec`: refused where it has none,
/// naming those it has, and where it has more than one, naming their places,
/// as a job may hold two of one name in a setup.
fn operation_named(spec: &Setup, name: &str) -> Fallible<usize> {
    let found: Vec<usize> = (0..spec.operations.len())
        .filter(|&i| spec.operations.get(i).is_some_and(|o| o.name == name))
        .collect();
    match found.as_slice() {
        [i] => Ok(*i),
        [] => Err(format!(
            "setup '{}' has no operation called '{name}': its operations are {}",
            spec.name,
            listed(spec.operations.iter().map(|o| o.name.as_str()))
        )
        .into()),
        places => Err(format!(
            "setup '{}' has {} operations called '{name}', the {}: rename one to choose it",
            spec.name,
            places.len(),
            places
                .iter()
                .map(|i| ordinal(i + 1))
                .collect::<Vec<_>>()
                .join(" and the ")
        )
        .into()),
    }
}

/// `n` as a place in a list: `1st`, `2nd`, `3rd`, `4th`, `11th`, `21st`.
fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Refuse to begin what would end in writing `out` where it cannot be
/// written: in a folder that is not there.
fn writable(out: &Path) -> Fallible<()> {
    match out.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(folder) if !folder.is_dir() => Err(format!(
            "cannot write {}: there is no folder {}",
            out.display(),
            folder.display()
        )
        .into()),
        _ => Ok(()),
    }
}

/// Write `contents` to `out`, naming it where it cannot be written.
fn write_to(out: &Path, contents: impl AsRef<[u8]>) -> Fallible<()> {
    write_atomically(out, contents)
        .map_err(|e| format!("cannot write {}: {e}", out.display()).into())
}

/// `names`, each quoted, joined by commas: `none` where there are none.
fn listed<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let names: Vec<String> = names.into_iter().map(|n| format!("'{n}'")).collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
