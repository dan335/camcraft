//! Posting: a setup's programs named, rendered and written.
//!
//! A [`Posting`] is made first, with every program rendered, then written in one
//! go. It says what stands in the way — setups that did not pass their checks, and
//! files that would be replaced — so a front end can ask before anything is
//! written. Several setups are all posted or none are: half a job's programs are a
//! trap on the machine. The command line's `--out` and the app's Post both come
//! through here, so they write the same files under the same names.

use std::path::{Path, PathBuf};

use camcraft_core::job::{Programs, Setup};
use camcraft_core::run::{OperationResult, StrategyDetail};
use camcraft_post::op::{DrillCycles, ProgramSpec, lower, lower_all};
use camcraft_post::profile::Profile;
use camcraft_post::readback;
use camcraft_post::render::{RenderReport, render};

use crate::{Ran, SessionError, fs};

/// A builtin machine profile by name, or a TOML profile by path. A relative path
/// is found from `job_dir`, when there is one.
pub fn load_profile(name: &str, job_dir: Option<&Path>) -> Result<Profile, SessionError> {
    Ok(match Profile::builtin(name) {
        Some(p) => p?,
        None => match job_dir {
            Some(dir) => Profile::load(fs::resolve(dir, name))?,
            None => Profile::load(name)?,
        },
    })
}

/// The machine profile `setup` is posted with: `profile` for every setup when
/// given, or its own, named from `job_dir`.
pub fn setup_profile(
    setup: &Setup,
    job_dir: &Path,
    profile: Option<&str>,
) -> Result<Profile, SessionError> {
    load_profile(profile.unwrap_or(&setup.post), Some(job_dir)).map_err(|source| {
        SessionError::InSetup {
            setup: setup.name.clone(),
            source: Box::new(source),
        }
    })
}

/// The machine profiles built in, by name.
pub fn builtin_posts() -> impl Iterator<Item = &'static str> {
    Profile::builtin_names()
}

fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// The program name for the `index`-th operation (from zero) of a setup:
/// `top-01-rough`.
///
/// The name is kept usable as a file name.
pub fn program_name(setup: &str, index: usize, op_name: &str) -> String {
    format!(
        "{}-{:02}-{}",
        file_safe(setup),
        index + 1,
        file_safe(op_name)
    )
}

/// Everything one operation's program needs besides its path, for `profile`.
pub fn program_spec(op: &OperationResult, wcs: u8, profile: &Profile) -> ProgramSpec {
    ProgramSpec {
        op_name: op.name.clone(),
        strategy: op.strategy.to_string(),
        tool: op.tool_number,
        tool_comment: op.tool_comment.clone(),
        wcs,
        rpm: op.rpm,
        spin: op.spindle,
        coolant: op.coolant,
        units: profile.units,
        // How its holes are drilled, for cycles: the holes are the path's
        // passes, never the report's.
        drill: match &op.detail {
            StrategyDetail::Drill(r) if profile.drill_cycles => Some(DrillCycles {
                peck: r.peck,
                dwell: r.dwell,
                feed: r.feed,
                clearance: op.clearance_z,
            }),
            _ => None,
        },
    }
}

/// Render one operation as a program for `profile`, and read it back as a
/// controller would: a program that does not cut the path it was posted from
/// is refused, never written.
pub fn program(
    op: &OperationResult,
    wcs: u8,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport), SessionError> {
    let spec = program_spec(op, wcs, profile);
    let ops = lower(&op.path, &spec)?;
    let (text, report) = render(&ops, profile, name, crate::BUILD_NAME);
    readback::check(&text, &op.path, &spec, profile).map_err(|problem| {
        SessionError::ReadsBackWrong {
            name: name.to_string(),
            problem,
        }
    })?;
    Ok((text, report))
}

/// The program name of a setup's one program: `top`, kept usable as a file
/// name.
pub fn setup_program_name(setup: &str) -> String {
    file_safe(setup)
}

/// Render `ops`, in order, as one program for `profile`, the tool changed
/// inside it where the next operation's is another ([decision 0074]), and read
/// it back as a controller would, each operation against its own path, as
/// [`program`] reads back one.
///
/// Refused for a profile with no safe retract: between two operations the tool
/// goes straight up clear of everything, and without one nothing says how.
///
/// [decision 0074]: ../../../docs/decisions/0074-one-program-for-a-setup.md
pub fn setup_program(
    ops: &[&OperationResult],
    wcs: u8,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport), SessionError> {
    if profile.safe_retract.is_empty() {
        return Err(SessionError::NoSafeRetract {
            profile: profile.name.clone(),
        });
    }
    let specs: Vec<ProgramSpec> = ops
        .iter()
        .map(|op| program_spec(op, wcs, profile))
        .collect();
    let parts: Vec<_> = ops.iter().map(|op| &*op.path).zip(&specs).collect();
    let ops = lower_all(&parts)?;
    let (text, report) = render(&ops, profile, name, crate::BUILD_NAME);
    readback::check_all(&text, &parts, profile).map_err(|problem| {
        SessionError::ReadsBackWrong {
            name: name.to_string(),
            problem,
        }
    })?;
    Ok((text, report))
}

/// One program, rendered.
#[derive(Debug, Clone)]
pub struct Program {
    /// Where it goes.
    pub path: PathBuf,
    /// What it says.
    pub text: String,
    /// The operation it cuts; for one program of a whole setup, each of its
    /// operations, in order, joined by `, `.
    pub op: String,
    /// The machine profile it was rendered for.
    pub profile: String,
    /// What rendering it wrote.
    pub report: RenderReport,
}

/// What posting would write, and what stands in the way.
#[derive(Debug, Clone)]
pub struct Posting {
    /// The folder the programs go into.
    pub dir: PathBuf,
    /// Every program, in setup and operation order.
    pub programs: Vec<Program>,
    /// Setups that did not pass their checks, each with what failed.
    pub refused: Vec<(String, Vec<String>)>,
    /// Programs that would replace a file already there.
    pub overwrites: Vec<PathBuf>,
}

impl Posting {
    /// Whether anything must be confirmed before writing.
    pub fn needs_confirming(&self) -> bool {
        !self.refused.is_empty() || !self.overwrites.is_empty()
    }
}

/// Render every program of `setups` (each with its run) into `dir`, writing
/// nothing: one per operation, or one for the whole setup, as each setup's
/// `programs` says.
///
/// A setup's `post` names a builtin profile or a file, found from `job_dir`;
/// `profile`, when given, is used for every setup instead.
pub fn plan_posting(
    setups: &[(&Setup, &Ran)],
    job_dir: &Path,
    dir: &Path,
    profile: Option<&str>,
) -> Result<Posting, SessionError> {
    let mut out = Posting {
        dir: dir.to_path_buf(),
        programs: Vec::new(),
        refused: Vec::new(),
        overwrites: Vec::new(),
    };
    // Each program's file, by what a file system that ignores case sees, and
    // whose it is: two names can come to one file.
    let mut taken: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (setup, ran) in setups {
        let in_setup = |source| SessionError::InSetup {
            setup: setup.name.clone(),
            source: Box::new(source),
        };
        let loaded = setup_profile(setup, job_dir, profile)?;
        if !ran.passed() {
            let mut why = ran.checks.failure_lines();
            if why.is_empty() {
                why.push("the simulator did not verify it".into());
            }
            out.refused.push((setup.name.clone(), why));
        }
        // An operation turned off or left out of the run has no program, nor a
        // place in its setup's one.
        let made: Vec<(usize, &OperationResult)> = ran
            .result
            .operations
            .iter()
            .enumerate()
            .filter(|(_, op)| op.made.has_paths())
            .collect();
        let programs: Vec<(String, String, Vec<&OperationResult>)> = match setup.programs {
            Programs::PerOperation => made
                .iter()
                .map(|&(k, op)| {
                    let whose = format!("setup '{}' operation '{}'", setup.name, op.name);
                    (program_name(&setup.name, k, &op.name), whose, vec![op])
                })
                .collect(),
            Programs::PerSetup if made.is_empty() => Vec::new(),
            Programs::PerSetup => vec![(
                setup_program_name(&setup.name),
                format!("setup '{}'", setup.name),
                made.iter().map(|&(_, op)| op).collect(),
            )],
        };
        for (name, whose, ops) in programs {
            let (text, report) = match ops.as_slice() {
                [op] if setup.programs == Programs::PerOperation => {
                    program(op, setup.wcs, &loaded, &name)
                }
                _ => setup_program(&ops, setup.wcs, &loaded, &name),
            }
            .map_err(in_setup)?;
            let path = dir.join(format!("{name}.{}", loaded.extension));
            let key = path.display().to_string().to_lowercase();
            if let Some(first) = taken.insert(key, whose.clone()) {
                return Err(SessionError::SameProgram {
                    path: path.display().to_string(),
                    first,
                    second: whose,
                });
            }
            if path.exists() {
                out.overwrites.push(path.clone());
            }
            let op = ops
                .iter()
                .map(|op| op.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            out.programs.push(Program {
                path,
                text,
                op,
                profile: loaded.name.clone(),
                report,
            });
        }
    }
    Ok(out)
}

/// Write every program in `posting`: each beside its place first, and only once
/// all are written is each moved into it, so a failure writing any of them
/// leaves every program as it was, not some of this posting's and some of the
/// last's. A move that fails part-way through the moves can still leave some
/// of each. Returns how many were written.
pub fn write_posting(posting: &Posting) -> Result<usize, SessionError> {
    let failed = |path: &Path| {
        let path = path.display().to_string();
        move |source| SessionError::ProgramWrite { path, source }
    };
    std::fs::create_dir_all(&posting.dir).map_err(failed(&posting.dir))?;
    let temp = |path: &Path| fs::beside(path, "posting");
    let clean = || {
        for p in &posting.programs {
            let _ = std::fs::remove_file(temp(&p.path));
        }
    };
    for p in &posting.programs {
        if let Err(e) = std::fs::write(temp(&p.path), &p.text) {
            clean();
            return Err(failed(&p.path)(e));
        }
    }
    for p in &posting.programs {
        if let Err(e) = std::fs::rename(temp(&p.path), &p.path) {
            clean();
            return Err(failed(&p.path)(e));
        }
    }
    Ok(posting.programs.len())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
pub(crate) mod frames;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
