//! Posting: NC programs' files named, rendered and written.
//!
//! An NC program ([`NcProgram`]) says everything of one machine: the machine,
//! whose post it is written with, the work offset each setup is cut at, its
//! folder and how its files are named. Each setup it writes is posted from the
//! setup's run for its machine.
//!
//! A [`Posting`] is made first, with every program rendered, then written in one
//! go. It says what stands in the way, setups that did not pass their checks,
//! so a front end can ask before anything is written; an NC program replaces its
//! own files without asking. Several setups are all posted or none are: half a
//! job's programs are a trap on the machine. The command line and the app both
//! come through here, so they write the same files under the same names.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use camcraft_core::job::{
    DEFAULT_POST, DEFAULT_WCS, Files, Job, NcProgram, OutputSetup, PostedOperation, Setup,
    file_safe,
};
use camcraft_core::run::{OperationResult, SetupResult, StrategyDetail, TopStands};
use camcraft_geom::mesh::Aabb;
use camcraft_post::op::{DrillCycles, ProgramSpec, lower, lower_all};
use camcraft_post::profile::{Profile, ProfileError};
use camcraft_post::readback;
use camcraft_post::render::{RenderReport, render, written_by_camcraft};
use camcraft_post::work_zero::{Corner, Earlier, Face, StockAround, WorkZero};
use glam::{DVec2, DVec3};

use crate::checks::{Finding, Level, finding};
use crate::fingerprint::{
    Contents, content_of, file_content, fingerprint_with, operation_fingerprints,
};
use crate::model::quoted;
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

/// The machine profile NC program `output` of `job` posts with: `profile`
/// when given, or its machine's post, named from `job_dir`.
pub fn output_profile(
    job: &Job,
    output: &NcProgram,
    job_dir: &Path,
    profile: Option<&str>,
) -> Result<Profile, SessionError> {
    read_output_profile(job, output, job_dir, profile).map(|(p, _)| p)
}

/// A machine profile file read: where from, and its content as the
/// fingerprint takes it ([`content_of`]).
pub type ProfileRead = (PathBuf, String);

/// [`output_profile`], and, where it is a file, where it was read from and its
/// content, taken from the bytes it was read from: so what is recorded as
/// posted is of the profile the programs were rendered with, read once.
fn read_output_profile(
    job: &Job,
    output: &NcProgram,
    job_dir: &Path,
    profile: Option<&str>,
) -> Result<(Profile, Option<ProfileRead>), SessionError> {
    let name = match profile {
        Some(p) => p,
        None => job.post_of(output)?,
    };
    let read = match Profile::builtin(name) {
        Some(p) => p.map(|p| (p, None)).map_err(SessionError::from),
        None => {
            let path = fs::resolve(job_dir, name);
            let failed = |source| ProfileError::Io {
                path: path.display().to_string(),
                source,
            };
            std::fs::read(&path)
                .map_err(failed)
                .and_then(|bytes| {
                    let text = std::str::from_utf8(&bytes).map_err(|e| {
                        failed(std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                    })?;
                    Ok((Profile::from_toml(text)?, content_of(&bytes)))
                })
                .map(|(p, content)| (p, Some((path.clone(), content))))
                .map_err(SessionError::from)
        }
    };
    read.map_err(|source| SessionError::InOutput {
        output: output.name.clone(),
        source: Box::new(source),
    })
}

/// How setup `index` of `job`, generated for `machine`, is posted where only
/// one way is wanted: the machine's post and the work offset of the first NC
/// program that writes it on that machine, or the defaults, [`DEFAULT_POST`]
/// at [`DEFAULT_WCS`], where none does. Its post's profile is loaded, found
/// from `job_dir`.
pub fn setup_post(
    job: &Job,
    index: usize,
    machine: Option<&str>,
    job_dir: &Path,
) -> Result<(Profile, u8), SessionError> {
    let setup = job.setups.get(index);
    let first = setup.and_then(|s| {
        job.outputs_of(&s.name)
            .filter(|o| Some(o.machine.as_str()) == machine)
            .find_map(|o| Some((o, o.setup(&s.name)?)))
    });
    match first {
        Some((output, entry)) => Ok((output_profile(job, output, job_dir, None)?, entry.wcs)),
        None => Ok((load_profile(DEFAULT_POST, Some(job_dir))?, DEFAULT_WCS)),
    }
}

/// The machine profiles built in, by name.
pub fn builtin_posts() -> impl Iterator<Item = &'static str> {
    Profile::builtin_names()
}

/// Whether `post`, as a machine names it, is one of the profiles built in,
/// in any case of letters, rather than a profile file's path.
pub fn is_builtin_post(post: &str) -> bool {
    builtin_posts().any(|b| b.eq_ignore_ascii_case(post))
}

/// The program name for the `index`-th operation (from zero) of setup
/// `setup`, named after it: `top-01-rough`.
///
/// The name is kept usable as a file name ([`file_safe`]).
pub fn program_name(setup: &str, index: usize, op_name: &str) -> String {
    operation_program_name(&file_safe(setup), index, op_name)
}

/// The program name for the `index`-th operation (from zero) of a setup
/// whose files are named `file`, a name a file can have as it is:
/// `top-01-rough`, the operation's name kept usable as a file name.
pub fn operation_program_name(file: &str, index: usize, op_name: &str) -> String {
    format!("{file}-{:02}-{}", index + 1, file_safe(op_name))
}

/// What a program of `setup` of `job`, as `ran` made it, that starts with
/// the setup says of its work zero ([decision 0101]): where the setup puts
/// it, and the stock's blocks as they stand when the setup starts
/// ([decision 0108]), measured from it, the tolerance the job posts at
/// deciding whether it is on a face of them.
///
/// [decision 0101]: ../../../docs/decisions/0101-the-program-says-its-work-zero.md
/// [decision 0108]: ../../../docs/decisions/0108-the-stock-as-it-stands.md
pub fn work_zero(job: &Job, setup: &Setup, ran: &Ran) -> WorkZero {
    work_zero_at(job, setup, ran, 0)
}

/// What a program of `setup` of `job`, as `ran` made it, whose first
/// operation is the setup's `first`, from nought, says of its work zero:
/// as [`work_zero`], but each block's top and bottom as they stand when it
/// starts, after the operations before it ([decision 0108]). Across, each
/// block as the setup started with it: X and Y are zeroed once, before
/// anything is cut. Where the setup's earlier operations have cut the top
/// it started with, it says how much of it is left, so a program zeroed on
/// its own says how to set Z0 against what stands.
///
/// [decision 0108]: ../../../docs/decisions/0108-the-stock-as-it-stands.md
pub fn work_zero_at(job: &Job, setup: &Setup, ran: &Ran, first: usize) -> WorkZero {
    work_zero_of(job, setup, &ran.result, first)
}

/// As [`work_zero_at`], of the run's result `r`.
fn work_zero_of(job: &Job, setup: &Setup, r: &SetupResult, first: usize) -> WorkZero {
    let now = r.stood.get(first).filter(|_| first > 0);
    let blocks: Vec<(DVec3, DVec3)> = r
        .standing
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let s = (*s)?;
            match now {
                None => Some((s.min, s.max)),
                Some(now) => {
                    let n = (*now.blocks.get(i)?)?;
                    Some((
                        s.min.truncate().extend(n.min.z),
                        s.max.truncate().extend(n.max.z),
                    ))
                }
            }
        })
        .collect();
    let mut stock = StockAround::of(&blocks, job.tolerance);
    if let (Some(now), Some(start), Some(around)) = (now, r.stood.first(), stock.as_mut()) {
        let started = Aabb::union_all(&r.standing_blocks());
        let face = match now.top_against(start) {
            TopStands::Whole => Face::Whole,
            TopStands::Gone => Face::Gone,
            TopStands::Part(uncut) => Face::Part(started.and_then(|b| nearest_corner(&b, uncut))),
        };
        if let Some(b) = started {
            *around = around.after(Earlier { top: b.max.z, face });
        }
    }
    WorkZero {
        origin: setup.origin.clone(),
        stock,
    }
}

/// CC257: a setup posted in several programs on `machine`, of which a later
/// one is zeroed on the top the setup started with and an earlier one cut
/// some or all of that top away (decision 0108). Its programs say where Z0
/// is against the stock as it then stands and how to set it, but a person
/// who sets Z as before on what is left cuts too deep. A setup posted as
/// one program is zeroed once, before anything is cut, and has none.
pub(crate) fn cut_zero(
    job: &Job,
    index: usize,
    machine: Option<&str>,
    result: &SetupResult,
) -> Option<Finding> {
    let setup = job.setups.get(index)?;
    let machine = machine?;
    let mut programs: Vec<String> = Vec::new();
    for output in job.outputs.iter().filter(|o| o.machine == machine) {
        if output.files == Files::PerSetup {
            continue;
        }
        for entry in output.setups.iter().filter(|e| e.name == setup.name) {
            let numbered = numbered_on(job, machine, setup, &result.operations);
            for (name, _, _, first) in setup_programs(output.files, setup, entry, &numbered) {
                let zero = work_zero_of(job, setup, result, first);
                let Some(stock) = zero.stock else {
                    continue;
                };
                let near = |mm: f64| mm.abs() <= stock.tolerance;
                let cut = stock
                    .earlier
                    .is_some_and(|e| near(e.top) && !near(stock.min.z) && e.face != Face::Whole);
                if cut && !programs.contains(&name) {
                    programs.push(name);
                }
            }
        }
    }
    if programs.is_empty() {
        return None;
    }
    let (them, start, each) = if programs.len() == 1 {
        ("program", "starts", "That program says")
    } else {
        ("programs", "start", "Each of those programs says")
    };
    Some(finding(
        Level::Warn,
        "CC257",
        format!(
            "an earlier program of this setup cuts away the top that Z0 is on, before {them} \
             {} {start}",
            quoted(programs.iter().map(String::as_str))
        ),
        format!(
            "{each} how to set Z on the stock as it now stands. Do not touch off on what is \
             left of the top as before. Post the setup as one program to set Z once, before \
             anything is cut"
        ),
    ))
}

/// Of the corners of `stock`, measured from the zero, that `uncut` says are
/// (front left, front right, back left, back right), the one nearest the
/// zero seen from above, where the operator is: `None` where none is.
fn nearest_corner(stock: &Aabb, uncut: [bool; 4]) -> Option<Corner> {
    let (lo, hi) = (stock.min.truncate(), stock.max.truncate());
    let corners = [
        (Corner::FrontLeft, lo),
        (Corner::FrontRight, DVec2::new(hi.x, lo.y)),
        (Corner::BackLeft, DVec2::new(lo.x, hi.y)),
        (Corner::BackRight, hi),
    ];
    corners
        .into_iter()
        .zip(uncut)
        .filter(|(_, u)| *u)
        .map(|(c, _)| c)
        .min_by(|a, b| a.1.length().total_cmp(&b.1.length()))
        .map(|(c, _)| c)
}

/// Everything one operation's program needs besides its path, for `profile`:
/// cut at work offset `G<wcs>`, whose zero and the stock round it are
/// `zero` ([`work_zero`]).
pub fn program_spec(
    op: &OperationResult,
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
) -> ProgramSpec {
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
        // passes, never the report's. A dwell of nothing is none, as below.
        drill: match &op.detail {
            StrategyDetail::Drill(r) if profile.drill_cycles => Some(DrillCycles {
                peck: r.peck,
                dwell: r.dwell.filter(|&s| s > 0.0),
                feed: r.feed,
                clearance: op.clearance_z,
            }),
            _ => None,
        },
        // Where its holes are posted as their moves, a pause at the bottom of
        // each, as asked.
        hole_dwell: match &op.detail {
            StrategyDetail::Drill(r) => r.dwell.filter(|&s| s > 0.0),
            _ => None,
        },
        // Where its zero is, said in the program's header for the operator
        // ([decision 0101]).
        //
        // [decision 0101]: ../../../docs/decisions/0101-the-program-says-its-work-zero.md
        work_zero: Some(zero.clone()),
    }
}

/// Render one operation as a program for `profile`, at work offset `G<wcs>`
/// whose zero and stock are `zero`, and read it back as a controller would: a
/// program that does not cut the path it was posted from is refused, never
/// written.
pub fn program(
    op: &OperationResult,
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport), SessionError> {
    let spec = program_spec(op, wcs, zero, profile);
    let ops = lower(&op.path, &spec)?;
    let (text, report) = render(&ops, profile, name, crate::BUILD_NAME)?;
    readback::check(&text, &op.path, &spec, profile).map_err(|problem| {
        SessionError::ReadsBackWrong {
            name: name.to_string(),
            problem,
        }
    })?;
    Ok((text, report))
}

/// The program name of a setup's one program, its files named after `setup`:
/// `top`, kept usable as a file name ([`file_safe`]).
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
/// Refused, too, where the operations cut with more than one tool and the
/// profile cannot change tools inside a program
/// ([`Profile::changes_tools_in_program`], [decision 0111]): a control with
/// no tool change, or one that stops for the operator but takes no jog while
/// stopped, as GRBL; nothing in such a program can zero the second tool.
///
/// [decision 0074]: ../../../docs/decisions/0074-one-program-for-a-setup.md
/// [decision 0111]: ../../../docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md
pub fn setup_program(
    ops: &[&OperationResult],
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport), SessionError> {
    if !profile.changes_tools_in_program() {
        let mut tools: Vec<u32> = Vec::new();
        for op in ops {
            if !tools.contains(&op.tool_number) {
                tools.push(op.tool_number);
            }
        }
        if tools.len() > 1 {
            return Err(SessionError::NoToolChange {
                name: name.to_string(),
                profile: profile.name.clone(),
                tools: tools
                    .iter()
                    .map(|t| format!("T{t}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            });
        }
    }
    if profile.safe_retract.is_empty() {
        return Err(SessionError::NoSafeRetract {
            profile: profile.name.clone(),
        });
    }
    let specs: Vec<ProgramSpec> = ops
        .iter()
        .map(|op| program_spec(op, wcs, zero, profile))
        .collect();
    let parts: Vec<_> = ops.iter().map(|op| &*op.path).zip(&specs).collect();
    let ops = lower_all(&parts)?;
    let (text, report) = render(&ops, profile, name, crate::BUILD_NAME)?;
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
    /// The NC program it is of.
    pub output: String,
    /// The setup it cuts.
    pub setup: String,
    /// The operations it cuts, in order: one, or for one program of
    /// several, of a whole setup or of a tool's run of them, each.
    pub ops: Vec<String>,
    /// The machine profile it was rendered for.
    pub profile: String,
    /// What rendering it wrote.
    pub report: RenderReport,
}

/// What posting would write, and what stands in the way.
#[derive(Debug, Clone)]
pub struct Posting {
    /// Every program, in NC program, setup and operation order.
    pub programs: Vec<Program>,
    /// Setups that did not pass their checks, each with what failed.
    pub refused: Vec<(String, Vec<String>)>,
    /// Each setup of each NC program written, with its fingerprint
    /// ([`crate::fingerprint`]): what is recorded as posted once it is
    /// written. Empty where the programs are not the NC programs' own: written
    /// with another profile, or into another folder.
    pub posted: Vec<Posted>,
    /// Each machine profile file the programs were rendered with, where it
    /// was read from and its content: what a front end that does not read
    /// files to say where an NC program stands knows it as from then on.
    pub profiles: Vec<ProfileRead>,
    /// How each setup of each NC program written names its files, and the
    /// profile they are written with: where the files an earlier posting of
    /// it wrote and this one does not are looked for once it is written
    /// ([`write_posting`]).
    pub names: Vec<(Naming, Profile)>,
    /// How every setup of every NC program of the job names its files: a
    /// file another one's could be is never taken for one of
    /// [`Posting::names`]'.
    pub claims: Vec<Naming>,
}

/// How an NC program names the files of one setup, and where they go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Naming {
    /// The NC program.
    pub output: String,
    /// The setup.
    pub setup: String,
    /// The folder its files go into.
    pub dir: PathBuf,
    /// What they are named after ([`OutputSetup::file_name`]).
    pub file: String,
}

impl Naming {
    /// The name `name`, a file's name without its extension, would be one
    /// of its programs' by: `<file>`, or `<file>-NN-<anything>`, `NN` its
    /// place, two digits or more, as [`program_names`] names them.
    fn names(&self, name: &str) -> bool {
        let Some(rest) = name.strip_prefix(self.file.as_str()) else {
            return false;
        };
        let Some(rest) = rest.strip_prefix('-') else {
            return rest.is_empty();
        };
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits >= 2
            && rest
                .get(digits..)
                .and_then(|r| r.strip_prefix('-'))
                .is_some_and(|r| !r.is_empty())
    }
}

/// What writing a posting did besides writing its programs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    /// How many programs were written.
    pub programs: usize,
    /// The files an earlier posting of an NC program wrote that this one did
    /// not, removed: each with the NC program's name.
    pub removed: Vec<(String, PathBuf)>,
    /// What was left or could not be done, each in words: a file named as
    /// a program of this posting's would be that camcraft did not write, or
    /// one that could not be removed. Never a failure of the posting.
    pub warnings: Vec<String>,
}

/// A setup of an NC program, as posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posted {
    /// The NC program.
    pub output: String,
    /// The setup.
    pub setup: String,
    /// Its fingerprint.
    pub fingerprint: String,
    /// The fingerprint of each operation it writes, by name, in the setup's
    /// order ([`crate::fingerprint::operation_fingerprints`]).
    pub operations: Vec<PostedOperation>,
}

impl Posted {
    /// Record it in NC program entry `entry`, the entry for its setup: the
    /// setup's fingerprint and each operation's. Whether anything changed.
    pub fn record_in(&self, entry: &mut OutputSetup) -> bool {
        let changed = entry.posted.as_deref() != Some(self.fingerprint.as_str())
            || entry.posted_operations != self.operations;
        entry.posted = Some(self.fingerprint.clone());
        entry.posted_operations.clone_from(&self.operations);
        changed
    }
}

impl Posting {
    /// Whether anything must be confirmed before writing: a setup that did
    /// not pass its checks. An NC program replaces its own files without
    /// asking.
    pub fn needs_confirming(&self) -> bool {
        !self.refused.is_empty()
    }

    /// Record in `job` that its setups were posted as this says: each NC
    /// program's entry for each setup given the fingerprint it was posted
    /// at, and its operations' ([`Posted::record_in`]). Whether anything
    /// changed.
    pub fn record(&self, job: &mut Job) -> bool {
        let mut changed = false;
        for p in &self.posted {
            if let Some(entry) = job
                .outputs
                .iter_mut()
                .find(|o| o.name == p.output)
                .and_then(|o| o.setup_mut(&p.setup))
            {
                changed |= p.record_in(entry);
            }
        }
        changed
    }
}

/// Where the files of NC program `output` go: `into` for every NC program
/// when given, or its own folder, found from `job_dir`, or the job's own.
pub fn output_folder(output: &NcProgram, job_dir: &Path, into: Option<&Path>) -> PathBuf {
    match (into, &output.folder) {
        (Some(dir), _) => dir.to_path_buf(),
        (None, Some(folder)) => fs::resolve(job_dir, folder),
        (None, None) => job_dir.to_path_buf(),
    }
}

/// Render every program NC programs `outputs` of `job` write, writing
/// nothing: for each, each setup it writes, from its run for the NC
/// program's machine, `runs(setup index, machine)`; one file for each setup
/// or for each operation, as it says, of the operations it takes; with its
/// post and each setup's work offset; named after the setup's file name, in
/// its folder.
///
/// An NC program's machine's post names a builtin profile or a file, found
/// from `job_dir`; `profile`, when given, is used for every one instead. `into`,
/// when given, is the folder every one is written into instead of its own.
/// With either, what is written is not the NC programs' own, and nothing is
/// to be recorded as posted.
///
/// What is recorded as posted takes each model's content as its file is now
/// ([`crate::fingerprint::file_content`]); [`plan_posting_with`] takes it as
/// the models were loaded.
pub fn plan_posting<'r>(
    job: &Job,
    outputs: &[&NcProgram],
    runs: &dyn Fn(usize, Option<&str>) -> Option<&'r Ran>,
    job_dir: &Path,
    into: Option<&Path>,
    profile: Option<&str>,
) -> Result<Posting, SessionError> {
    plan_posting_with(
        job,
        outputs,
        runs,
        job_dir,
        (into, profile),
        &mut file_content,
    )
}

/// [`plan_posting`], what is recorded as posted taking each model's content
/// from `models` ([`crate::fingerprint::fingerprint_with`]): as the models the
/// runs were made from were loaded ([`crate::Loaded::contents`],
/// [`crate::fingerprint::known`]), so it is of what the
/// programs were made from. A machine profile file is read once, to render
/// with, and taken as it was read. `into` and `profile` are as
/// [`plan_posting`] takes them.
pub fn plan_posting_with<'r>(
    job: &Job,
    outputs: &[&NcProgram],
    runs: &dyn Fn(usize, Option<&str>) -> Option<&'r Ran>,
    job_dir: &Path,
    (into, profile): (Option<&Path>, Option<&str>),
    models: &mut Contents<'_>,
) -> Result<Posting, SessionError> {
    job.check_outputs()?;
    let mut out = Posting {
        programs: Vec::new(),
        refused: Vec::new(),
        posted: Vec::new(),
        profiles: Vec::new(),
        names: Vec::new(),
        claims: job
            .outputs
            .iter()
            .flat_map(|o| {
                let dir = output_folder(o, job_dir, into);
                o.setups.iter().map(move |e| Naming {
                    output: o.name.clone(),
                    setup: e.name.clone(),
                    dir: dir.clone(),
                    file: e.file_name(),
                })
            })
            .collect(),
    };
    // Each program's file, by what a file system that ignores case sees, and
    // whose it is: two names can come to one file.
    let mut taken: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for output in outputs {
        let in_output = |source| SessionError::InOutput {
            output: output.name.clone(),
            source: Box::new(source),
        };
        let (loaded, read) = read_output_profile(job, output, job_dir, profile)?;
        if let Some(read) = &read
            && !out.profiles.contains(read)
        {
            out.profiles.push(read.clone());
        }
        // Each file's content as read for this posting: the profile as it
        // was read to render with, each model as `models` has it.
        let mut contents = |path: &Path| match &read {
            Some((at, content)) if at == path => Ok(content.clone()),
            _ => models(path),
        };
        let dir = output_folder(output, job_dir, into);
        let machine = Some(output.machine.as_str());
        for entry in &output.setups {
            let in_setup = |source| {
                in_output(SessionError::InSetup {
                    setup: entry.name.clone(),
                    source: Box::new(source),
                })
            };
            let Some((index, setup)) = job
                .setups
                .iter()
                .enumerate()
                .find(|(_, s)| s.name == entry.name)
            else {
                continue;
            };
            let not_generated = || SessionError::NotGenerated {
                output: output.name.clone(),
                setup: setup.name.clone(),
                machine: format!("for machine '{}'", output.machine),
            };
            let ran = runs(index, machine).ok_or_else(not_generated)?;
            if ran.machine.as_deref() != machine {
                return Err(not_generated());
            }
            if !ran.passed() && !out.refused.iter().any(|(n, _)| *n == setup.name) {
                let mut why = ran.checks.failure_lines();
                if why.is_empty() {
                    why.push("the simulator did not verify it".into());
                }
                out.refused.push((setup.name.clone(), why));
            }
            let numbered = numbered_on(job, &output.machine, setup, &ran.result.operations);
            for (name, whose, ops, first) in setup_programs(output.files, setup, entry, &numbered) {
                // Where its zero is against the stock as it stands when it
                // starts.
                let zero = work_zero_at(job, setup, ran, first);
                // A program of one operation is that operation's own, but for
                // the one program of a whole setup, which is held to what one
                // program of several is held to whatever it holds.
                let (text, report) = match ops.as_slice() {
                    [op] if output.files != Files::PerSetup => {
                        program(op, entry.wcs, &zero, &loaded, &name)
                    }
                    _ => setup_program(&ops, entry.wcs, &zero, &loaded, &name),
                }
                .map_err(in_setup)?;
                let path = dir.join(format!("{name}.{}", loaded.extension));
                let whose = format!("NC program '{}' {whose}", output.name);
                let key = path.display().to_string().to_lowercase();
                if let Some(first) = taken.insert(key, whose.clone()) {
                    return Err(SessionError::SameProgram {
                        path: path.display().to_string(),
                        first,
                        second: whose,
                    });
                }
                out.programs.push(Program {
                    path,
                    text,
                    output: output.name.clone(),
                    setup: setup.name.clone(),
                    ops: ops.iter().map(|op| op.name.clone()).collect(),
                    profile: loaded.name.clone(),
                    report,
                });
            }
            out.names.push((
                Naming {
                    output: output.name.clone(),
                    setup: setup.name.clone(),
                    dir: dir.clone(),
                    file: entry.file_name(),
                },
                loaded.clone(),
            ));
            if into.is_none() && profile.is_none() {
                out.posted.push(Posted {
                    output: output.name.clone(),
                    setup: setup.name.clone(),
                    fingerprint: fingerprint_with(job, output, entry, job_dir, &mut contents)
                        .map_err(in_setup)?,
                    operations: operation_fingerprints(job, entry).map_err(in_setup)?,
                });
            }
        }
    }
    Ok(out)
}

/// The operations `ran` made of `setup` of `job`, each its tool numbered as
/// machine `machine` numbers it ([`Job::tool_number_on`]), in the setup's
/// order. A run carries each tool's own number, the job's: what a machine
/// numbers it is no stage's, so a machine's numbers make nothing again, and
/// are put on the operations only here, as they are posted for it. Only a
/// tool the machine numbers otherwise than the job is renumbered: the others
/// keep the run's number, so a job whose machines number nothing posts
/// exactly what its run says. One not renumbered is not copied.
fn numbered_on<'r>(
    job: &Job,
    machine: &str,
    setup: &Setup,
    operations: &'r [OperationResult],
) -> Vec<Cow<'r, OperationResult>> {
    operations
        .iter()
        .enumerate()
        .map(|(k, op)| {
            let number = setup
                .operations
                .get(k)
                .and_then(|o| o.tool.as_deref())
                .and_then(|t| {
                    let on = job.tool_number_on(machine, t)?;
                    (job.tools.get(t)?.number != on).then_some(on)
                });
            match number {
                Some(n) if n != op.tool_number => Cow::Owned(OperationResult {
                    tool_number: n,
                    ..op.clone()
                }),
                _ => Cow::Borrowed(op),
            }
        })
        .collect()
}

/// The programs `files` asks for of `setup`, as NC program entry `entry`
/// writes it from `made`, the operations of its run as the NC program's
/// machine numbers their tools ([`numbered_on`]): each one's name, whose it
/// is, its operations, and the place in the setup of its first. Only the
/// operations it takes; one turned off or left out of the run has no
/// program, nor a place in its setup's one. Each operation's program is
/// numbered by its place in the setup.
fn setup_programs<'r>(
    files: Files,
    setup: &Setup,
    entry: &OutputSetup,
    made: &'r [Cow<'r, OperationResult>],
) -> Vec<(String, String, Vec<&'r OperationResult>, usize)> {
    let taken = entry.taken(setup);
    let made: Vec<(usize, &OperationResult)> = made
        .iter()
        .map(AsRef::as_ref)
        .enumerate()
        .filter(|(k, op)| taken.contains(k) && op.made.has_paths())
        .collect();
    let named: Vec<Made<'_>> = made
        .iter()
        .map(|&(k, op)| Made {
            place: k,
            name: op.name.as_str(),
            tool: op.tool_number,
        })
        .collect();
    program_names(files, entry, &named)
        .into_iter()
        .map(|(name, places)| {
            let ops: Vec<&OperationResult> = made
                .iter()
                .filter(|(k, _)| places.contains(k))
                .map(|&(_, op)| op)
                .collect();
            let whose = match (files, ops.as_slice()) {
                (Files::PerOperation, [op]) => {
                    format!("setup '{}' operation '{}'", setup.name, op.name)
                }
                (Files::PerTool, [op, ..]) => format!(
                    "setup '{}' operations '{}' with tool {}",
                    setup.name,
                    ops.iter()
                        .map(|op| op.name.as_str())
                        .collect::<Vec<_>>()
                        .join("', '"),
                    op.tool_number
                ),
                _ => format!("setup '{}'", setup.name),
            };
            let first = places.first().copied().unwrap_or(0);
            (name, whose, ops, first)
        })
        .collect()
}

/// An operation of a setup that is written and makes paths, as its programs
/// are named from it ([`program_names`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Made<'a> {
    /// Its place in the setup, from zero.
    pub place: usize,
    /// Its name.
    pub name: &'a str,
    /// The number of the tool it cuts with, as the NC program's machine
    /// numbers it ([`Job::tool_number_on`]).
    pub tool: u32,
}

/// The names of the programs `files` asks for of a setup as NC program entry
/// `entry` writes it, `made` the operations written that make paths, in the
/// setup's order: each program's name, without its extension, and the places
/// of its operations. One for the setup, named after its file name; one for
/// each operation, numbered by its place in the setup; or one for each run of
/// operations one after another with one tool, numbered from 1 in the order
/// they are cut and named for the tool ([`tool_program_name`]). None where
/// nothing is made. Posting names its files so, and the app shows them so
/// before they are written.
pub fn program_names(
    files: Files,
    entry: &OutputSetup,
    made: &[Made<'_>],
) -> Vec<(String, Vec<usize>)> {
    let file = entry.file_name();
    match files {
        Files::PerOperation => made
            .iter()
            .map(|m| {
                (
                    operation_program_name(&file, m.place, m.name),
                    vec![m.place],
                )
            })
            .collect(),
        Files::PerSetup if made.is_empty() => Vec::new(),
        Files::PerSetup => vec![(file, made.iter().map(|m| m.place).collect())],
        Files::PerTool => {
            let mut runs: Vec<(u32, Vec<usize>)> = Vec::new();
            for m in made {
                match runs.last_mut() {
                    Some((tool, places)) if *tool == m.tool => places.push(m.place),
                    _ => runs.push((m.tool, vec![m.place])),
                }
            }
            runs.into_iter()
                .enumerate()
                .map(|(n, (tool, places))| (tool_program_name(&file, n, tool), places))
                .collect()
        }
    }
}

/// The program name for the `index`-th run of operations with one tool
/// (from zero) of a setup whose files are named `file`, that tool numbered
/// `tool`: `top-01-T3`, so a setup's files sort in the order they are cut.
pub fn tool_program_name(file: &str, index: usize, tool: u32) -> String {
    format!("{file}-{:02}-T{tool}", index + 1)
}

/// The extension the programs of machine profile `post` are written with:
/// a built-in profile's, or, where `post` names a file, that of `content`,
/// its text as read. None where it is a file not read, or does not read as
/// a profile.
pub fn program_extension(post: &str, content: Option<&str>) -> Option<String> {
    Some(post_profile(post, content)?.extension)
}

/// Whether a program for machine profile `post` can change tools inside it
/// ([`Profile::changes_tools_in_program`]): false for one whose programs
/// hold one tool each, fitted and zeroed before each is started, as GRBL's
/// and CutControl's. `post` and `content` as [`program_extension`] takes
/// them; none where that is not known.
pub fn changes_tools(post: &str, content: Option<&str>) -> Option<bool> {
    Some(post_profile(post, content)?.changes_tools_in_program())
}

/// Machine profile `post`: a built-in one, or, where it names a file, the
/// profile `content` reads as.
fn post_profile(post: &str, content: Option<&str>) -> Option<Profile> {
    match Profile::builtin(post) {
        Some(p) => p.ok(),
        None => Profile::from_toml(content?).ok(),
    }
}

/// Write every program in `posting`: each beside its place first, and only once
/// all are written is each moved into it, so a failure writing any of them
/// leaves every program as it was, not some of this posting's and some of the
/// last's. A move that fails part-way through the moves can still leave some
/// of each.
///
/// Then each program an earlier posting of a setup wrote that this one does
/// not is removed ([`remove_stale`]), so none is left beside the new ones
/// to be run by mistake: after a tool or an order changed, `top-02-T2.nc`
/// beside the new `top-02-T3.nc`. Says how many were written, what was
/// removed, and what was left or could not be removed.
pub fn write_posting(posting: &Posting) -> Result<Written, SessionError> {
    let programs = write_programs(posting)?;
    let mut written = Written {
        programs,
        ..Written::default()
    };
    remove_stale(posting, &mut written);
    Ok(written)
}

/// Remove, from each folder `posting` writes a setup's files into, each
/// file that is
///
/// - not one of this posting's programs;
/// - named as the NC program names that setup's programs: `<file>.<ext>` or
///   `<file>-NN-<anything>.<ext>`, with its own `<file>` and its profile's
///   extension, and as no other setup of the job's in that folder names its
///   own;
/// - camcraft's own: its head names it, its name without its extension, and
///   camcraft, in the profile's comment style, as every program camcraft
///   writes begins ([`written_by_camcraft`]). Only its head is read.
///
/// Nothing else is ever removed. A file that is the first two but not the
/// third is left, and said so; one that cannot be removed is said so, and
/// the posting stands.
fn remove_stale(posting: &Posting, written: &mut Written) {
    let ours: std::collections::HashSet<String> = posting
        .programs
        .iter()
        .map(|p| p.path.display().to_string().to_lowercase())
        .collect();
    let same = |a: &Path, b: &Path| match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    for (naming, profile) in &posting.names {
        let Ok(entries) = std::fs::read_dir(&naming.dir) else {
            continue;
        };
        let others: Vec<&Naming> = posting
            .claims
            .iter()
            .filter(|c| (&c.output, &c.setup) != (&naming.output, &naming.setup))
            .filter(|c| same(&c.dir, &naming.dir))
            .collect();
        let mut found: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .collect();
        found.sort();
        for path in found {
            if ours.contains(&path.display().to_string().to_lowercase())
                || written.removed.iter().any(|(_, p)| *p == path)
            {
                continue;
            }
            let (Some(stem), Some(ext)) = (
                path.file_stem().and_then(|s| s.to_str()),
                path.extension().and_then(|s| s.to_str()),
            ) else {
                continue;
            };
            if !ext.eq_ignore_ascii_case(&profile.extension)
                || !naming.names(stem)
                || others.iter().any(|o| o.names(stem))
            {
                continue;
            }
            if !head_of(&path).is_some_and(|head| written_by_camcraft(profile, stem, &head)) {
                written.warnings.push(format!(
                    "{} is not this posting's and was left: it is named as NC program '{}' \
                     names setup '{}''s programs, but does not begin as a program camcraft wrote",
                    path.display(),
                    naming.output,
                    naming.setup
                ));
                continue;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => written.removed.push((naming.output.clone(), path)),
                Err(e) => written.warnings.push(format!(
                    "{}, which NC program '{}' no longer writes, could not be removed: {e}",
                    path.display(),
                    naming.output
                )),
            }
        }
    }
}

/// The start of the file at `path`, as text: enough for a program's header.
/// None where it cannot be read.
fn head_of(path: &Path) -> Option<String> {
    use std::io::Read as _;
    let mut head = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut head)
        .ok()?;
    Some(String::from_utf8_lossy(&head).into_owned())
}

/// How much of a file is read to know whether camcraft wrote it, in bytes.
const HEAD: u64 = 4096;

/// Write every program in `posting` into place, as [`write_posting`] says:
/// how many were written.
fn write_programs(posting: &Posting) -> Result<usize, SessionError> {
    let failed = |path: &Path| {
        let path = path.display().to_string();
        move |source| SessionError::ProgramWrite { path, source }
    };
    for dir in posting.programs.iter().filter_map(|p| p.path.parent()) {
        std::fs::create_dir_all(dir).map_err(failed(dir))?;
    }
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
