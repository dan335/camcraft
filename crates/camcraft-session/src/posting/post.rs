//! Posting: programs' files named, rendered and written.
//!
//! A program ([`JobMachine`]) says everything of one machine: the machine,
//! whose post it is written with, the work offset each setup is cut at, its
//! folder and how its files are named. Each setup it writes is posted from the
//! setup's run for its machine.
//!
//! A [`Posting`] is made first, with every program rendered, then written in one
//! go. It says what stands in the way, setups that did not pass their checks
//! and files where its programs go that the job did not write, so a front end
//! can ask before anything is written. Several setups are all posted or none
//! are: half a job's programs are a trap on the machine. The command line and
//! the app both come through here, so they write the same files under the
//! same names.
//!
//! **Whose a file is** ([decision 0112]). A job records each file it writes,
//! by name and content ([`crate::posting::on_disk`]). A program writes over a file
//! without asking only where that record says the job wrote it and it is
//! still as written, or where it already holds what would be written; any
//! other file where a program goes is in the way ([`InTheWay`]), and nothing
//! is written until the person says to replace it. A posting removes only
//! files so recorded and still as written. A setup posted by a build before
//! files were recorded is taken, once, to have written the programs camcraft
//! wrote that are named as it names its own, and its next posting records
//! them. Written into another folder than the programs' own, nothing is
//! recorded, so nothing is asked and nothing removed.
//!
//! [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md

use std::path::{Path, PathBuf};

use camcraft_engine::run::{OperationResult, SetupResult, StrategyDetail, TopStands};
use camcraft_geom::mesh::Aabb;
use camcraft_job::{
    DEFAULT_POST, DEFAULT_WCS, Files, Job, JobMachine, PinRole, PostedFile, PostedOperation,
    Program, ProgramOf, Setup, file_safe,
};
use camcraft_post::op::{DrillCycles, ProgramSpec, Source, lower_traced};
use camcraft_post::profile::{Profile, ProfileError};
use camcraft_post::readback;
use camcraft_post::render::{RenderReport, render_traced, written_by_camcraft};
use camcraft_post::work_zero::{Corner, Earlier, Face, OnPins, StockAround, WorkZero};
use glam::{DVec2, DVec3};

use crate::checks::{Finding, Level, finding};
use crate::files::fs;
use crate::files::model::quoted;
use crate::posting::fingerprint::{
    Contents, content_of, file_content, fingerprint_with, operation_fingerprints,
};
use crate::posting::on_disk::{FileNow, Recorded, look, recorded_files};
use crate::{Ran, SessionError};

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

/// The profile machine `machine` of a job posts with: `profile` when given, or
/// its post, found from `job_dir`.
pub fn machine_profile(
    machine: &JobMachine,
    job_dir: &Path,
    profile: Option<&str>,
) -> Result<Profile, SessionError> {
    read_machine_profile(machine, job_dir, profile).map(|(p, _)| p)
}

/// A machine profile file read: where from, and its content as the
/// fingerprint takes it ([`content_of`]).
pub type ProfileRead = (PathBuf, String);

/// [`machine_profile`], and, where it is a file, where it was read from and its
/// content, taken from the bytes it was read from: so what is recorded as
/// posted is of the profile the programs were rendered with, read once.
fn read_machine_profile(
    machine: &JobMachine,
    job_dir: &Path,
    profile: Option<&str>,
) -> Result<(Profile, Option<ProfileRead>), SessionError> {
    let name = profile.unwrap_or(&machine.spec.post);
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
    read.map_err(|source| SessionError::OnMachine {
        machine: machine.name.clone(),
        source: Box::new(source),
    })
}

/// How setup `index` of `job`, generated for `machine`, is posted where only
/// one way is wanted: the machine's post and its program's work offset, where the
/// machine cuts it, or the defaults, [`DEFAULT_POST`] at [`DEFAULT_WCS`]. Its post's profile is loaded, found
/// from `job_dir`.
pub fn setup_post(
    job: &Job,
    index: usize,
    machine: Option<&str>,
    job_dir: &Path,
) -> Result<(Profile, u8), SessionError> {
    let setup = job.setups.get(index);
    let first = machine.and_then(|m| job.program(m, &setup?.name));
    match first {
        Some(of) => Ok((machine_profile(of.machine, job_dir, None)?, of.program.wcs)),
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
/// [decision 0101]: ../../../../docs/decisions/0101-the-program-says-its-work-zero.md
/// [decision 0108]: ../../../../docs/decisions/0108-the-stock-as-it-stands.md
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
/// [decision 0108]: ../../../../docs/decisions/0108-the-stock-as-it-stands.md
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
        pins: on_pins(job, setup, None),
    }
}

/// What `setup` of `job` has to do with dowel pins, as its programs say it
/// (decision 0125): the work offset of the setup that bored the holes taken
/// from machine `machine` where one is given, else from the first that cuts
/// both setups.
fn on_pins(job: &Job, setup: &Setup, machine: Option<&str>) -> Option<OnPins> {
    let index = job.setups.iter().position(|s| s.name == setup.name)?;
    Some(match job.pin_role(index)? {
        PinRole::Bores { located } => OnPins::Bores { located },
        PinRole::On { from } => OnPins::On {
            from,
            offset: job.pinned_offsets(index, machine).map(|(_, from)| from),
        },
    })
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
    let numbered = numbered_on(job, Some(machine), setup, &result.operations);
    let mut programs: Vec<String> = Vec::new();
    let of = job.program(machine, &setup.name)?;
    let files = of.machine.files;
    if files == Files::PerSetup {
        return None;
    }
    for (name, _, _, places) in setup_programs(files, setup, of.program, &numbered) {
        let first = places.first().copied().unwrap_or(0);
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
            "An earlier program of this setup cuts away the top that Z0 is set on, before {them} \
             {} {start}.",
            quoted(programs.iter().map(String::as_str))
        ),
        format!(
            "{each} how to set Z on the stock as it now stands. Do not touch off on what is \
             left of the top as before. Post the setup as one program to set Z once, before \
             anything is cut."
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

/// An operation as its run made it, and what its tool is to the program that
/// writes it: a run knows a cutter, and only the machine it is posted for
/// says its number, so that a number changed makes nothing again.
#[derive(Debug, Clone)]
pub struct Numbered<'r> {
    /// The operation.
    pub op: &'r OperationResult,
    /// Its tool's number on the machine ([`Job::tool_number_on`]), 0 where it
    /// names no tool the job has.
    pub tool: u32,
    /// What the program calls the tool (`called`).
    pub called: String,
}

impl std::ops::Deref for Numbered<'_> {
    type Target = OperationResult;

    fn deref(&self) -> &OperationResult {
        self.op
    }
}

/// What a program calls the job's tool `name`, described by `comment`, in the
/// list at its top and where it changes to it: its description, written for
/// the operator, or where it has none its name in the job, as a number alone
/// says nothing of what to load.
pub fn called(name: &str, comment: &str) -> String {
    let comment = comment.trim();
    if comment.is_empty() { name } else { comment }.to_string()
}

/// `operations`, what a run made of `setup` of `job` in the order `setup` has
/// them, each with its tool as machine `machine` numbers it
/// ([`Job::tool_numbers_on`]).
pub(crate) fn numbered_on<'r>(
    job: &Job,
    machine: Option<&str>,
    setup: &Setup,
    operations: &'r [OperationResult],
) -> Vec<Numbered<'r>> {
    let numbers = job.tool_numbers_on(machine);
    operations
        .iter()
        .enumerate()
        .map(|(k, op)| {
            let name = setup.operations.get(k).and_then(|o| o.tool.as_deref());
            Numbered {
                op,
                tool: name.and_then(|t| numbers.get(t)).map_or(0, |n| n.number),
                called: called(name.unwrap_or_default(), &op.tool_comment),
            }
        })
        .collect()
}

impl Ran {
    /// Its operations as they are posted for the machine it was generated
    /// for, in the order cut: `setup` is the one of `job` it ran.
    pub fn numbered(&self, job: &Job, setup: &Setup) -> Vec<Numbered<'_>> {
        let cut = self.result.cut_setup(setup);
        numbered_on(job, self.machine.as_deref(), &cut, &self.result.operations)
    }
}

/// Everything one operation's program needs besides its path, for `profile`:
/// cut at work offset `G<wcs>`, whose zero and the stock round it are
/// `zero` ([`work_zero`]).
pub fn program_spec(op: &Numbered<'_>, wcs: u8, zero: &WorkZero, profile: &Profile) -> ProgramSpec {
    ProgramSpec {
        op_name: op.name.clone(),
        strategy: op.strategy.to_string(),
        tool: op.tool,
        tool_comment: op.called.clone(),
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
        // [decision 0101]: ../../../../docs/decisions/0101-the-program-says-its-work-zero.md
        work_zero: Some(zero.clone()),
    }
}

/// Render one operation as a program for `profile`, at work offset `G<wcs>`
/// whose zero and stock are `zero`, and read it back as a controller would: a
/// program that does not cut the path it was posted from is refused, never
/// written.
pub fn program(
    op: &Numbered<'_>,
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport), SessionError> {
    program_traced(op, wcs, zero, profile, name).map(|(text, report, _)| (text, report))
}

/// [`program`], and which move of the operation's path each line of it
/// does, as the post records it beside the text and reading it back checks
/// it ([`readback::check_traced`]): one for each line, none where a line
/// moves no part of the path. The text is [`program`]'s.
pub fn program_traced(
    op: &Numbered<'_>,
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport, Vec<Option<Source>>), SessionError> {
    let spec = program_spec(op, wcs, zero, profile);
    posted(&[(&*op.path, &spec)], profile, name)
}

/// `parts` lowered as one program named `name` and rendered for `profile`,
/// with each line's source, and read back as a controller would, each line
/// held to the move its source says.
pub(crate) fn posted(
    parts: &[(&camcraft_toolpath::path::toolpath::Toolpath, &ProgramSpec)],
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport, Vec<Option<Source>>), SessionError> {
    let (ops, from) = lower_traced(parts)?;
    let (text, report, lines) = render_traced(&ops, &from, profile, name, crate::BUILD_NAME)?;
    readback::check_traced(&text, parts, profile, &lines).map_err(|problem| {
        SessionError::ReadsBackWrong {
            name: name.to_string(),
            problem,
        }
    })?;
    Ok((text, report, lines))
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
/// [decision 0074]: ../../../../docs/decisions/0074-one-program-for-a-setup.md
/// [decision 0111]: ../../../../docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md
pub fn setup_program(
    ops: &[&Numbered<'_>],
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport), SessionError> {
    setup_program_traced(ops, wcs, zero, profile, name).map(|(text, report, _)| (text, report))
}

/// [`setup_program`], and which move of which of `ops` each line of it
/// does ([`Source::op`] the operation's place in `ops`), as
/// [`program_traced`] says of one. The text is [`setup_program`]'s.
pub fn setup_program_traced(
    ops: &[&Numbered<'_>],
    wcs: u8,
    zero: &WorkZero,
    profile: &Profile,
    name: &str,
) -> Result<(String, RenderReport, Vec<Option<Source>>), SessionError> {
    one_program_of(ops, profile, name)?;
    let specs: Vec<ProgramSpec> = ops
        .iter()
        .map(|op| program_spec(op, wcs, zero, profile))
        .collect();
    let parts: Vec<_> = ops.iter().map(|op| &*op.path).zip(&specs).collect();
    posted(&parts, profile, name)
}

/// Whether `ops` can be one program named `name` for `profile`, as
/// [`setup_program`] holds them: refused where they cut with more than one
/// tool and the profile cannot change tools inside a program, or where the
/// profile has no safe retract.
pub(crate) fn one_program_of(
    ops: &[&Numbered<'_>],
    profile: &Profile,
    name: &str,
) -> Result<(), SessionError> {
    if !profile.changes_tools_in_program() {
        let mut tools: Vec<u32> = Vec::new();
        for op in ops {
            if !tools.contains(&op.tool) {
                tools.push(op.tool);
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
    Ok(())
}

/// One program, rendered.
#[derive(Debug, Clone)]
pub struct ProgramFile {
    /// Where it goes.
    pub path: PathBuf,
    /// What it says.
    pub text: String,
    /// The machine its program is of.
    pub machine: String,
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
    /// Every program's files, in the order of the programs and what they cut.
    pub programs: Vec<ProgramFile>,
    /// Setups that did not pass their checks, each with what failed.
    pub refused: Vec<(String, Vec<String>)>,
    /// Each setup of each program written, with its fingerprint
    /// ([`crate::posting::fingerprint`]): what is recorded as posted once it is
    /// written. Empty where the programs are not the programs' own: written
    /// with another profile, or into another folder.
    pub posted: Vec<Posted>,
    /// Each machine profile file the programs were rendered with, where it
    /// was read from and its content: what a front end that does not read
    /// files to say where a program stands knows it as from then on.
    pub profiles: Vec<ProfileRead>,
    /// How each setup of each program written names its files, and the
    /// profile they are written with: where the files an earlier posting of
    /// it wrote and this one does not are looked for once it is written
    /// ([`write_posting`]).
    pub names: Vec<(Naming, Profile)>,
    /// How every setup of every program of the job names its files: a
    /// file another one's could be is never taken for one of
    /// [`Posting::names`]'.
    pub claims: Vec<Naming>,
    /// Every file the job records writing, wherever its programs' own
    /// folders are ([`recorded_files`]): a file among them, holding what is
    /// recorded, is the job's own.
    pub recorded: Vec<Recorded>,
    /// The files where its programs go that are not the job's own, as they
    /// were when it was rendered ([`Posting::files_in_the_way`]): writing
    /// replaces these only where told to ([`write_posting`]).
    pub in_the_way: Vec<InTheWay>,
}

/// A file where a program is to be written that the job did not write, or
/// that is not as the job wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InTheWay {
    /// The file.
    pub path: PathBuf,
    /// The machine its program is of.
    pub machine: String,
    /// The setup it is of.
    pub setup: String,
    /// What it is.
    pub what: NotOurs,
}

/// What a file in the way of a program is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotOurs {
    /// The job recorded writing a file of this name, and this is not what
    /// it wrote: another job's program, this job's from changes that were
    /// not saved, or the file edited.
    Changed,
    /// A program camcraft wrote that the job has no record of writing:
    /// another job's, most likely.
    AnotherProgram,
    /// A file camcraft did not write.
    NotCamcrafts,
    /// Not known: it is there and could not be read, and why.
    Unread(String),
}

impl NotOurs {
    /// What the file is, in plain sentences, the last without its full
    /// stop.
    pub fn said(&self) -> String {
        match self {
            Self::Changed => "This file has changed since this job wrote it. Another job may \
                              have written it, or this job from changes that were not saved, or \
                              someone edited it"
                .into(),
            Self::AnotherProgram => "This job has no record of writing this program. Another \
                                     job most likely wrote it"
                .into(),
            Self::NotCamcrafts => "This file was not written by camcraft".into(),
            Self::Unread(why) => format!("This file cannot be read ({why})"),
        }
    }
}

impl InTheWay {
    /// The file, then what it is ([`NotOurs::said`]), the last sentence
    /// without its full stop.
    pub fn said(&self) -> String {
        format!("{}: {}", self.path.display(), self.what.said())
    }
}

/// What a program's entry for a setup says of the files it wrote, as a
/// posting takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrote {
    /// These, recorded when it was last posted.
    Files(Vec<PostedFile>),
    /// Not recorded: it was posted by a build before files were (0.24.0 or
    /// earlier). It is taken to have written the programs camcraft wrote
    /// that are named as it names its own.
    BeforeRecords,
    /// Nothing: it has not been posted.
    Nothing,
    /// Not known: the posting writes into another folder than the
    /// program's own, where the job records nothing.
    Elsewhere,
}

/// How a program names the files of one setup, and where they go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Naming {
    /// The machine its program is of.
    pub machine: String,
    /// The setup.
    pub setup: String,
    /// The folder its files go into.
    pub dir: PathBuf,
    /// What they are named after ([`Program::file_name`]).
    pub file: String,
    /// What it says it wrote there.
    pub wrote: Wrote,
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

/// A file an earlier posting of a program wrote that the next did not, removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// The machine its program is of.
    pub machine: String,
    /// The setup.
    pub setup: String,
    /// The file.
    pub path: PathBuf,
}

/// What writing a posting did besides writing its programs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    /// How many programs were written.
    pub programs: usize,
    /// The files an earlier posting of a program wrote that this one did not,
    /// removed.
    pub removed: Vec<Removed>,
    /// What was left or could not be done, each in words: a file an earlier
    /// posting wrote that is no longer as written, one named as a program
    /// of this posting's would be that the job has no record of, or one
    /// that could not be removed. Never a failure of the posting.
    pub warnings: Vec<String>,
}

/// A setup of a program, as posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posted {
    /// The machine its program is of.
    pub machine: String,
    /// The setup.
    pub setup: String,
    /// Its fingerprint.
    pub fingerprint: String,
    /// The fingerprint of each operation it writes, by name, in the setup's
    /// order ([`crate::posting::fingerprint::operation_fingerprints`]).
    pub operations: Vec<PostedOperation>,
    /// Each file written of it, by its name and the SHA-256 of what it
    /// holds, in the order written.
    pub files: Vec<PostedFile>,
}

impl Posted {
    /// Record it in program entry `entry`, the entry for its setup: the
    /// setup's fingerprint, each operation's, and the files written.
    /// Whether anything changed.
    pub fn record_in(&self, entry: &mut Program) -> bool {
        let changed = entry.posted.as_deref() != Some(self.fingerprint.as_str())
            || entry.posted_operations != self.operations
            || entry.posted_files.as_deref() != Some(self.files.as_slice());
        entry.posted = Some(self.fingerprint.clone());
        entry.posted_operations.clone_from(&self.operations);
        entry.posted_files = Some(self.files.clone());
        changed
    }
}

/// The key a file is known by among those a posting writes and a job
/// records: its folder as the file system has it, where it is there, its
/// name, and no case, as a file system that ignores case sees it. A folder not
/// there yet is known by its path without its `.` and `..`, from the nearest
/// folder that is there: `nc` and `./nc` are one folder before either is made.
fn file_key(path: &Path) -> String {
    use std::path::Component;
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(plain.components().next_back(), Some(Component::Normal(_))) =>
            {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    let there = plain.ancestors().skip(1).find_map(|folder| {
        let from = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let whole = std::fs::canonicalize(from).ok()?;
        Some(whole.join(plain.strip_prefix(folder).ok()?))
    });
    there.unwrap_or(plain).display().to_string().to_lowercase()
}

/// What the file at `path` is, where a program of a setup that says it
/// `wrote` these is to be written with `profile`, if it is in the way: none
/// where there is no file, or it is the job's own. It is the job's own
/// where `recorded`, the files the job records writing, has it there with
/// what it holds now; where it holds `would`, what is to be written, when
/// that is known; and, for a setup posted before files were recorded, where
/// it begins as a program camcraft wrote under its name. Nothing is in the
/// way in another folder than the program's own. Reads the file.
fn not_ours(
    path: &Path,
    would: Option<&str>,
    recorded: &[Recorded],
    wrote: &Wrote,
    profile: &Profile,
) -> Option<NotOurs> {
    if *wrote == Wrote::Elsewhere {
        return None;
    }
    let bytes = match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(NotOurs::Unread(e.to_string())),
        Ok(bytes) => bytes,
    };
    if would.is_some_and(|text| text.as_bytes() == bytes) {
        return None;
    }
    let key = file_key(path);
    let now = content_of(&bytes);
    let records: Vec<&Recorded> = recorded
        .iter()
        .filter(|r| file_key(&r.path) == key)
        .collect();
    if records.iter().any(|r| r.content == now) {
        return None;
    }
    let head = bytes.get(..bytes.len().min(HEAD)).unwrap_or_default();
    let camcrafts = path
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| written_by_camcraft(profile, stem, &String::from_utf8_lossy(head)));
    match (!records.is_empty(), camcrafts) {
        (true, _) => Some(NotOurs::Changed),
        (false, true) if *wrote == Wrote::BeforeRecords => None,
        (false, true) => Some(NotOurs::AnotherProgram),
        (false, false) => Some(NotOurs::NotCamcrafts),
    }
}

/// What program entry `entry` says it wrote where a posting writes
/// ([`Wrote`]): into `into`, another folder than the program's own,
/// nothing is known.
fn wrote_of(entry: &Program, into: Option<&Path>) -> Wrote {
    match (&entry.posted_files, into) {
        (_, Some(_)) => Wrote::Elsewhere,
        (Some(files), None) => Wrote::Files(files.clone()),
        (None, None) if entry.posted_before_files() => Wrote::BeforeRecords,
        (None, None) => Wrote::Nothing,
    }
}

/// The files in the way of those programs `programs` of
/// `job` are expected to write into their own folders, found before
/// anything is run, so that a file in the way does not cost a whole run:
/// each program named as posting names it, of the operations each setup
/// takes that are turned on, with `profile`'s extension where one is given
/// in place of the machine's post. An operation that turns out to cut
/// nothing writes no file, which only its run can tell, and a file that
/// already holds what would be written is not known to yet; so this may
/// name a file the posting itself would not ([`Posting::in_the_way`]),
/// never fewer.
pub fn expected_in_the_way(
    job: &Job,
    programs: &[ProgramOf<'_>],
    job_dir: &Path,
    profile: Option<&str>,
) -> Result<Vec<InTheWay>, SessionError> {
    let recorded = recorded_files(job, job_dir);
    let mut found = Vec::new();
    for of in programs {
        let (on, entry) = (of.machine, of.program);
        let loaded = machine_profile(on, job_dir, profile)?;
        let dir = program_folder(entry, job_dir, None);
        let Some(setup) = job.setups.iter().find(|s| s.name == entry.setup) else {
            continue;
        };
        let wrote = wrote_of(entry, None);
        for name in expected_names(job, setup, *of) {
            let path = dir.join(format!("{name}.{}", loaded.extension));
            if let Some(what) = not_ours(&path, None, &recorded, &wrote, &loaded) {
                found.push(InTheWay {
                    path,
                    machine: on.name.clone(),
                    setup: entry.setup.clone(),
                    what,
                });
            }
        }
    }
    Ok(found)
}

impl Posting {
    /// Whether anything must be confirmed before writing: a setup that did
    /// not pass its checks, or a file where a program goes that is not the
    /// job's own.
    pub fn needs_confirming(&self) -> bool {
        !self.refused.is_empty() || !self.in_the_way.is_empty()
    }

    /// The files where its programs go, as they are now, that are not the
    /// job's own ([decision 0112]). A file is the job's own where the job
    /// records writing it and it holds what was recorded; one that holds
    /// what would be written is not in the way either. For a setup posted
    /// by a build before files were recorded, a program camcraft wrote under
    /// that name is taken as its own. None where the posting writes into
    /// another folder than the programs' own. Reads each file there is.
    ///
    /// [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md
    pub fn files_in_the_way(&self) -> Vec<InTheWay> {
        let mut found = Vec::new();
        for p in &self.programs {
            let Some((naming, profile)) = self
                .names
                .iter()
                .find(|(n, _)| n.machine == p.machine && n.setup == p.setup)
            else {
                continue;
            };
            let would = Some(p.text.as_str());
            if let Some(what) = not_ours(&p.path, would, &self.recorded, &naming.wrote, profile) {
                found.push(InTheWay {
                    path: p.path.clone(),
                    machine: p.machine.clone(),
                    setup: p.setup.clone(),
                    what,
                });
            }
        }
        found
    }

    /// Record in `job` that its setups were posted as this says: each
    /// program's entry for each setup given the fingerprint it was posted
    /// at, and its operations' ([`Posted::record_in`]). Whether anything
    /// changed.
    pub fn record(&self, job: &mut Job) -> bool {
        let mut changed = false;
        for p in &self.posted {
            let machine = job.machine_mut(&p.machine);
            if let Some(entry) = machine.and_then(|m| m.program_mut(&p.setup)) {
                changed |= p.record_in(entry);
            }
        }
        changed
    }
}

/// What the files of program `of`, for setup `setup` of `job`, are expected
/// to be called, but for their extension: of the operations it takes that are
/// turned on. One that cuts nothing writes none, which only its run can tell.
fn expected_names(job: &Job, setup: &Setup, of: ProgramOf<'_>) -> Vec<String> {
    let (on, entry) = (of.machine, of.program);
    let made: Vec<Made<'_>> = setup
        .operations
        .iter()
        .enumerate()
        .filter(|(_, op)| op.enabled && entry.takes(&op.name))
        .map(|(place, op)| Made {
            place,
            name: op.name.as_str(),
            tool: op
                .tool
                .as_deref()
                .and_then(|t| job.tool_number_on(Some(&on.name), t))
                .map_or(0, |n| n.number),
        })
        .collect();
    program_names(on.files, entry, &made)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// Refuse program `of` of `job` where a file it writes, among `written`, is
/// one another program of the job is to write into its own folder: posted by
/// itself, it would otherwise take that one's place without a word. One whose
/// machine profile cannot be read is refused when it is posted itself.
fn not_anothers(
    job: &Job,
    of: ProgramOf<'_>,
    job_dir: &Path,
    written: &[ProgramFile],
) -> Result<(), SessionError> {
    let is = |p: &ProgramFile, of: ProgramOf<'_>| {
        p.machine == of.machine.name && p.setup == of.program.setup
    };
    let mine: Vec<(String, &ProgramFile)> = written
        .iter()
        .filter(|p| is(p, of))
        .map(|p| (file_key(&p.path), p))
        .collect();
    for other in job.programs() {
        if other.machine.name == of.machine.name && other.program.setup == of.program.setup {
            continue;
        }
        let Some(setup) = job.setups.iter().find(|s| s.name == other.program.setup) else {
            continue;
        };
        let dir = program_folder(other.program, job_dir, None);
        let names = expected_names(job, setup, other);
        // Its extension is read only where a name is the same.
        let same = |name: &String, p: &ProgramFile| {
            p.path
                .file_stem()
                .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name))
        };
        if !names.iter().any(|n| mine.iter().any(|(_, p)| same(n, p))) {
            continue;
        }
        let Ok(profile) = machine_profile(other.machine, job_dir, None) else {
            continue;
        };
        for name in names {
            let path = dir.join(format!("{name}.{}", profile.extension));
            let key = file_key(&path);
            if let Some((_, p)) = mine.iter().find(|(k, _)| *k == key) {
                let whose = |of: ProgramOf<'_>| {
                    format!("machine '{}' setup '{}'", of.machine.name, of.program.setup)
                };
                return Err(SessionError::SameProgram {
                    path: p.path.display().to_string(),
                    first: whose(of),
                    second: whose(other),
                });
            }
        }
    }
    Ok(())
}

/// Where the files of program `entry` go: `into` when given, or its own
/// folder, found from `job_dir`, or the job's own.
pub fn program_folder(entry: &Program, job_dir: &Path, into: Option<&Path>) -> PathBuf {
    match (into, &entry.folder) {
        (Some(dir), _) => dir.to_path_buf(),
        (None, Some(folder)) => fs::resolve(job_dir, folder),
        (None, None) => job_dir.to_path_buf(),
    }
}

/// Render every program programs `outputs` of `job` write, writing
/// nothing: for each, each setup it writes, from its run for the
/// program's machine, `runs(setup index, machine)`; one file for each setup
/// or for each operation, as it says, of the operations it takes; with its
/// post and each setup's work offset; named after the setup's file name, in
/// its folder.
///
/// An machine's post names a builtin profile or a file, found
/// from `job_dir`; `profile`, when given, is used for every one instead. `into`,
/// when given, is the folder every one is written into instead of its own.
/// With either, what is written is not the programs' own, and nothing is
/// to be recorded as posted.
///
/// What is recorded as posted takes each model's content as its file is now
/// ([`crate::posting::fingerprint::file_content`]); [`plan_posting_with`] takes it as
/// the models were loaded.
pub fn plan_posting<'r>(
    job: &Job,
    programs: &[ProgramOf<'_>],
    runs: &dyn Fn(usize, Option<&str>) -> Option<&'r Ran>,
    job_dir: &Path,
    into: Option<&Path>,
    profile: Option<&str>,
) -> Result<Posting, SessionError> {
    plan_posting_with(
        job,
        programs,
        runs,
        job_dir,
        (into, profile),
        &mut file_content,
    )
}

/// [`plan_posting`], what is recorded as posted taking each model's content
/// from `models` ([`crate::posting::fingerprint::fingerprint_with`]): as the models the
/// runs were made from were loaded ([`crate::Loaded::contents`],
/// [`crate::posting::fingerprint::known`]), so it is of what the
/// programs were made from. A machine profile file is read once, to render
/// with, and taken as it was read. `into` and `profile` are as
/// [`plan_posting`] takes them.
pub fn plan_posting_with<'r>(
    job: &Job,
    programs: &[ProgramOf<'_>],
    runs: &dyn Fn(usize, Option<&str>) -> Option<&'r Ran>,
    job_dir: &Path,
    (into, profile): (Option<&Path>, Option<&str>),
    models: &mut Contents<'_>,
) -> Result<Posting, SessionError> {
    job.check_machines()?;
    let mut out = Posting {
        programs: Vec::new(),
        refused: Vec::new(),
        posted: Vec::new(),
        profiles: Vec::new(),
        names: Vec::new(),
        claims: job.programs().map(|of| naming(of, job_dir, into)).collect(),
        recorded: recorded_files(job, job_dir),
        in_the_way: Vec::new(),
    };
    // Each program's file, by what a file system that ignores case sees, and
    // whose it is: two names can come to one file.
    let mut taken: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    // Each machine's profile, read once however many of its programs are posted.
    let mut profiles: std::collections::HashMap<&str, (Profile, Option<ProfileRead>)> =
        std::collections::HashMap::new();
    for &of in programs {
        let (on, entry) = (of.machine, of.program);
        if !profiles.contains_key(on.name.as_str()) {
            let read = read_machine_profile(on, job_dir, profile)?;
            profiles.insert(&on.name, read);
        }
        let Some((loaded, read)) = profiles.get(on.name.as_str()) else {
            continue;
        };
        if let Some(read) = read
            && !out.profiles.contains(read)
        {
            out.profiles.push(read.clone());
        }
        // Each file's content as read for this posting: the profile as it
        // was read to render with, each model as `models` has it.
        let mut contents = |path: &Path| match read {
            Some((at, content)) if at == path => Ok(content.clone()),
            _ => models(path),
        };
        let machine = Some(on.name.as_str());
        let failed = |source| SessionError::OnMachine {
            machine: on.name.clone(),
            source: Box::new(SessionError::InSetup {
                setup: entry.setup.clone(),
                source: Box::new(source),
            }),
        };
        let Some((index, setup)) = job
            .setups
            .iter()
            .enumerate()
            .find(|(_, s)| s.name == entry.setup)
        else {
            continue;
        };
        let ran = runs(index, machine)
            .filter(|ran| ran.machine.as_deref() == machine)
            .ok_or_else(|| SessionError::NotGenerated {
                setup: setup.name.clone(),
                machine: on.name.clone(),
            })?;
        if !ran.passed() && !out.refused.iter().any(|(n, _)| *n == setup.name) {
            let mut why = ran.checks.failure_lines();
            if why.is_empty() {
                why.push("the simulator did not verify it".into());
            }
            out.refused.push((setup.name.clone(), why));
        }
        // Its operations in the order cut (decision 0122).
        let cut = ran.result.cut_setup(setup);
        let setup: &Setup = &cut;
        let numbered = numbered_on(job, machine, setup, &ran.result.operations);
        let naming = naming(of, job_dir, into);
        let mut files: Vec<PostedFile> = Vec::new();
        for (name, whose, ops, places) in setup_programs(on.files, setup, entry, &numbered) {
            let (text, report, _) = one_of_setup(
                (job, setup, ran),
                (on.files, entry.wcs, loaded, machine),
                (&name, &ops, &places),
            )
            .map_err(failed)?;
            let file = format!("{name}.{}", loaded.extension);
            let path = naming.dir.join(&file);
            // As it is written: these bytes ([`write_programs`]).
            files.push(PostedFile {
                name: file,
                content: content_of(text.as_bytes()),
            });
            let whose = format!("machine '{}' {whose}", on.name);
            if let Some(first) = taken.insert(file_key(&path), whose.clone()) {
                return Err(SessionError::SameProgram {
                    path: path.display().to_string(),
                    first,
                    second: whose,
                });
            }
            out.programs.push(ProgramFile {
                path,
                text,
                machine: on.name.clone(),
                setup: setup.name.clone(),
                ops: ops.iter().map(|op| op.name.clone()).collect(),
                profile: loaded.name.clone(),
                report,
            });
        }
        out.names.push((naming, loaded.clone()));
        if into.is_none() && profile.is_none() {
            not_anothers(job, of, job_dir, &out.programs)?;
            out.posted.push(Posted {
                machine: on.name.clone(),
                setup: setup.name.clone(),
                fingerprint: fingerprint_with(job, of, job_dir, &mut contents).map_err(failed)?,
                operations: operation_fingerprints(job, entry).map_err(failed)?,
                files,
            });
        }
    }
    out.in_the_way = out.files_in_the_way();
    Ok(out)
}

/// How program `of` names its files, and where they go: into `into` when
/// given, or its own folder, found from `job_dir`.
fn naming(of: ProgramOf<'_>, job_dir: &Path, into: Option<&Path>) -> Naming {
    Naming {
        machine: of.machine.name.clone(),
        setup: of.program.setup.clone(),
        dir: program_folder(of.program, job_dir, into),
        file: of.program.file_name(),
        wrote: wrote_of(of.program, into),
    }
}

/// The programs `files` asks for of `setup`, as program entry `entry`
/// writes it from `made`, the operations of its run as the program's
/// machine numbers their tools ([`numbered_on`]): each one's name, whose it
/// is, its operations, and the place in the setup of its first. Only the
/// operations it takes; one turned off or left out of the run has no
/// program, nor a place in its setup's one. Each operation's program is
/// numbered by its place in the setup.
pub(crate) fn setup_programs<'r>(
    files: Files,
    setup: &Setup,
    entry: &Program,
    made: &'r [Numbered<'r>],
) -> Vec<(String, String, Vec<&'r Numbered<'r>>, Vec<usize>)> {
    let taken = entry.taken(setup);
    let made: Vec<(usize, &Numbered<'_>)> = made
        .iter()
        .enumerate()
        .filter(|(k, op)| taken.contains(k) && op.made.has_paths())
        .collect();
    let named: Vec<Made<'_>> = made
        .iter()
        .map(|&(k, op)| Made {
            place: k,
            name: op.name.as_str(),
            tool: op.tool,
        })
        .collect();
    program_names(files, entry, &named)
        .into_iter()
        .map(|(name, places)| {
            let ops: Vec<&Numbered<'_>> = made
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
                    op.tool
                ),
                _ => format!("setup '{}'", setup.name),
            };
            (name, whose, ops, places)
        })
        .collect()
}

/// One program of setup `setup` as `ran` made it, named `name`, of its
/// operations `ops` at their `places` in the setup, posted for `profile` at
/// work offset `wcs` as program `output` (none: as the app shows it)
/// writing `files` posts it, with each line's source, its operation by its
/// place in the setup: zeroed against the stock as it stands when its first
/// starts. A program of one operation
/// is that operation's own, but for the one program of a whole setup, which
/// is held to what one program of several is held to whatever it holds.
fn one_of_setup(
    (job, setup, ran): (&Job, &Setup, &Ran),
    (files, wcs, profile, machine): (Files, u8, &Profile, Option<&str>),
    (name, ops, places): (&str, &[&Numbered<'_>], &[usize]),
) -> Result<(String, RenderReport, Vec<Option<Source>>), SessionError> {
    let first = places.first().copied().unwrap_or(0);
    let zero = WorkZero {
        pins: on_pins(job, setup, machine),
        ..work_zero_at(job, setup, ran, first)
    };
    let (text, report, mut lines) = match ops {
        [op] if files != Files::PerSetup => program_traced(op, wcs, &zero, profile, name),
        _ => setup_program_traced(ops, wcs, &zero, profile, name),
    }?;
    for source in lines.iter_mut().flatten() {
        let place = places
            .get(source.op as usize)
            .copied()
            .unwrap_or(usize::MAX);
        source.op = u32::try_from(place).unwrap_or(u32::MAX);
    }
    Ok((text, report, lines))
}

/// One program of a setup as posted ([`listing`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// Its file's name, as posting writes it.
    pub file: String,
    /// What it says, as posting writes it.
    pub text: String,
    /// Which moves each of its lines does, one for each line in order: of
    /// the operation at [`Source::op`] in the setup, counted as its run
    /// counts them, from 0; none for a line that moves along no path.
    pub lines: Vec<Option<Source>>,
}

/// A setup's programs as they are posted for the machine a run of it is
/// for ([`listing`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    /// The machine they are posted for: none where it does not cut the setup, and they are posted as one program with
    /// [`DEFAULT_POST`] at [`DEFAULT_WCS`], as [`setup_post`] has it.
    pub machine: Option<String>,
    /// The machine profile they are rendered for, by its name.
    pub profile: String,
    /// Each file, in the order they are cut: none where nothing is made.
    pub programs: Vec<Listed>,
}

/// The programs `ran`, a run of `setup` of `job`, is posted as, each line
/// with the move it does: as the first machine that cuts the setup on
/// the run's machine posts them, every file of the setup it writes, named,
/// numbered and zeroed as [`plan_posting`] posts them, the same text; or,
/// where none writes it there, as one program for [`DEFAULT_POST`] at
/// [`DEFAULT_WCS`]. A profile that is a file is found from `job_dir`. What
/// the app shows of a setup's program; nothing is written.
pub fn listing(
    job: &Job,
    setup: &Setup,
    ran: &Ran,
    job_dir: &Path,
) -> Result<Listing, SessionError> {
    // Its operations in the order cut (decision 0122).
    let cut = ran.result.cut_setup(setup);
    let setup: &Setup = &cut;
    let shown = shown(job, setup, ran, job_dir, None)?;
    let mut programs = Vec::new();
    for (name, _, ops, places) in setup_programs(shown.files, setup, &shown.entry, &shown.made) {
        let (text, _, lines) = one_of_setup(
            (job, setup, ran),
            (
                shown.files,
                shown.entry.wcs,
                &shown.profile,
                shown.of.map(|of| of.machine.name.as_str()),
            ),
            (&name, &ops, &places),
        )?;
        programs.push(Listed {
            file: format!("{name}.{}", shown.profile.extension),
            text,
            lines,
        });
    }
    Ok(Listing {
        machine: shown.of.map(|of| of.machine.name.clone()),
        profile: shown.profile.name.clone(),
        programs,
    })
}

/// How a setup's programs are posted where one way of posting them is
/// shown ([`shown`]).
pub(crate) struct Shown<'j, 'r> {
    /// The program they are posted as: none where the run's machine does not
    /// cut the setup.
    pub of: Option<ProgramOf<'j>>,
    /// The machine profile they are rendered for.
    pub profile: Profile,
    /// The program's entry for the setup, or the default's.
    pub entry: Program,
    /// How it writes the setup's files.
    pub files: Files,
    /// The run's operations, each tool numbered as the machine numbers it
    /// ([`numbered_on`]).
    pub made: Vec<Numbered<'r>>,
}

/// How the programs of `ran`, a run of `setup` of `job`, are posted where
/// one way is shown: as program `output` posts them, when named, which
/// must write the setup on the run's machine; else as the first program
/// that writes the setup on the run's machine; or, where none does, as one
/// program for [`DEFAULT_POST`] at [`DEFAULT_WCS`]. A profile that is a file
/// is found from `job_dir`.
pub(crate) fn shown<'j, 'r>(
    job: &'j Job,
    setup: &'j Setup,
    ran: &'r Ran,
    job_dir: &Path,
    machine: Option<&str>,
) -> Result<Shown<'j, 'r>, SessionError> {
    let on = ran.machine.as_deref();
    if let Some(name) = machine {
        let not_cut = || SessionError::NotWritten {
            machine: name.to_string(),
            setup: setup.name.clone(),
        };
        job.machine(name)
            .ok_or_else(|| SessionError::NoMachine(name.to_string()))?
            .program(&setup.name)
            .ok_or_else(not_cut)?;
        if on != Some(name) {
            return Err(SessionError::NotGenerated {
                machine: name.to_string(),
                setup: setup.name.clone(),
            });
        }
    }
    let made = numbered_on(job, on, setup, &ran.result.operations);
    let of = on.and_then(|m| job.program(m, &setup.name));
    Ok(match of {
        Some(ProgramOf { machine, program }) => Shown {
            of,
            profile: machine_profile(machine, job_dir, None)?,
            entry: program.clone(),
            files: machine.files,
            made,
        },
        None => Shown {
            of,
            profile: load_profile(DEFAULT_POST, Some(job_dir))?,
            entry: Program {
                wcs: DEFAULT_WCS,
                ..Program::new(setup.name.clone())
            },
            files: Files::PerSetup,
            made,
        },
    })
}

/// An operation of a setup that is written and makes paths, as its programs
/// are named from it ([`program_names`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Made<'a> {
    /// Its place in the setup, from zero.
    pub place: usize,
    /// Its name.
    pub name: &'a str,
    /// The number of the tool it cuts with, as its machine
    /// numbers it ([`Job::tool_number_on`]).
    pub tool: u32,
}

/// The names of the programs `files` asks for of a setup as program entry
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
    entry: &Program,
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

/// Whether programs for machine profile `post` use tools by their numbers
/// ([`Profile::uses_tool_numbers`]), `post` and `content` as
/// [`program_extension`] takes them; none where that is not known.
pub fn uses_tool_numbers(post: &str, content: Option<&str>) -> Option<bool> {
    Some(post_profile(post, content)?.uses_tool_numbers())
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
/// Nothing is written while a file where a program goes is not the job's
/// own ([`Posting::files_in_the_way`], looked for again now): `replace`
/// says to write over those the posting found when it was rendered
/// ([`Posting::in_the_way`]), which the person was shown; one that has come
/// to be in the way since refuses the posting whatever `replace` says.
///
/// Then each program an earlier posting of a setup wrote that this one does
/// not is removed ([`remove_stale`]), so none is left beside the new ones
/// to be run by mistake: after a tool or an order changed, `top-02-T2.nc`
/// beside the new `top-02-T3.nc`. Says how many were written, what was
/// removed, and what was left or could not be removed.
pub fn write_posting(posting: &Posting, replace: bool) -> Result<Written, SessionError> {
    let unasked: Vec<InTheWay> = posting
        .files_in_the_way()
        .into_iter()
        .filter(|now| {
            !replace
                || !posting
                    .in_the_way
                    .iter()
                    .any(|shown| shown.path == now.path)
        })
        .collect();
    if !unasked.is_empty() {
        return Err(SessionError::InTheWay(unasked));
    }
    let programs = write_programs(posting)?;
    let mut written = Written {
        programs,
        ..Written::default()
    };
    remove_stale(posting, &mut written);
    Ok(written)
}

/// Remove the files an earlier posting of each setup `posting` writes wrote
/// that this one does not, by what the job says it wrote there
/// ([`Wrote`], [decision 0112]):
///
/// - **files recorded**: each recorded file this posting does not write,
///   where it is still as written. One that holds something else is left,
///   and said so: it is not the file the job wrote. One another setup of the
///   job records too is that one's.
/// - **posted before files were recorded** (0.24.0 or earlier): each file
///   in the folder that is not one of this posting's programs; is named as
///   the program names that setup's programs, `<file>.<ext>` or
///   `<file>-NN-<anything>.<ext>`, with its own `<file>` and its profile's
///   extension, and as no other setup of the job's in that folder names its
///   own; and begins as a program camcraft wrote under that name
///   ([`written_by_camcraft`], only its head read). One named so that does
///   not begin so is left, and said so.
/// - **never posted**: nothing.
/// - **written into another folder than the program's own**: nothing,
///   since nothing says the job wrote what is there; each file the rule
///   before would have removed is said to have been left.
///
/// Nothing else is ever removed. One that cannot be removed is said so, and
/// the posting stands.
///
/// [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md
fn remove_stale(posting: &Posting, written: &mut Written) {
    let ours: std::collections::HashSet<String> =
        posting.programs.iter().map(|p| file_key(&p.path)).collect();
    let remove =
        |written: &mut Written, naming: &Naming, path: PathBuf| match std::fs::remove_file(&path) {
            Ok(()) => written.removed.push(Removed {
                machine: naming.machine.clone(),
                setup: naming.setup.clone(),
                path,
            }),
            Err(e) => written.warnings.push(format!(
                "{}, which machine '{}' no longer writes, could not be removed: {e}",
                path.display(),
                naming.machine
            )),
        };
    for (naming, profile) in &posting.names {
        match &naming.wrote {
            Wrote::Nothing => {}
            Wrote::Files(files) => {
                for f in files {
                    let path = naming.dir.join(&f.name);
                    let key = file_key(&path);
                    let anothers = posting.recorded.iter().any(|r| {
                        (&r.machine, &r.setup) != (&naming.machine, &naming.setup)
                            && file_key(&r.path) == key
                    });
                    if ours.contains(&key)
                        || anothers
                        || written.removed.iter().any(|r| r.path == path)
                    {
                        continue;
                    }
                    match look(&path, &f.content, None).now {
                        FileNow::AsWritten => remove(written, naming, path),
                        FileNow::Missing => {}
                        FileNow::Changed => written.warnings.push(format!(
                            "{}, which machine '{}' no longer writes, was left: it is not \
                             the file this job wrote",
                            path.display(),
                            naming.machine
                        )),
                        FileNow::Unreadable(why) => written.warnings.push(format!(
                            "{}, which machine '{}' no longer writes, was left: it cannot \
                             be read ({why})",
                            path.display(),
                            naming.machine
                        )),
                    }
                }
            }
            Wrote::BeforeRecords | Wrote::Elsewhere => {
                for (path, camcrafts) in named_as(posting, naming, profile, &ours) {
                    if written.removed.iter().any(|r| r.path == path) {
                        continue;
                    }
                    match (&naming.wrote, camcrafts) {
                        (Wrote::BeforeRecords, true) => remove(written, naming, path),
                        (Wrote::BeforeRecords, false) => written.warnings.push(format!(
                            "{} is not this posting's and was left: it is named as machine '{}' \
                             names setup '{}''s programs, but does not begin as a program \
                             camcraft wrote",
                            path.display(),
                            naming.machine,
                            naming.setup
                        )),
                        (_, true) => written.warnings.push(format!(
                            "{} is not this posting's and was left: it is named as machine '{}' \
                             names setup '{}''s programs, and the job keeps no record of \
                             what it writes into a folder other than the program's own. \
                             Remove it if it is an old program of this job",
                            path.display(),
                            naming.machine,
                            naming.setup
                        )),
                        (_, false) => {}
                    }
                }
            }
        }
    }
}

/// The files in the folder `naming` writes a setup's files into that are
/// not among `ours`, this posting's programs; are named as it names that
/// setup's programs, with `profile`'s extension; and are named so by no
/// other setup of the job's in that folder: each with whether it begins as
/// a program camcraft wrote under its name. In the order of their names.
fn named_as(
    posting: &Posting,
    naming: &Naming,
    profile: &Profile,
    ours: &std::collections::HashSet<String>,
) -> Vec<(PathBuf, bool)> {
    let same = |a: &Path, b: &Path| match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    let Ok(entries) = std::fs::read_dir(&naming.dir) else {
        return Vec::new();
    };
    let others: Vec<&Naming> = posting
        .claims
        .iter()
        .filter(|c| (&c.machine, &c.setup) != (&naming.machine, &naming.setup))
        .filter(|c| same(&c.dir, &naming.dir))
        .collect();
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .collect();
    found.sort();
    found
        .into_iter()
        .filter(|path| !ours.contains(&file_key(path)))
        .filter_map(|path| {
            let (stem, ext) = (
                path.file_stem().and_then(|s| s.to_str())?,
                path.extension().and_then(|s| s.to_str())?,
            );
            if !ext.eq_ignore_ascii_case(&profile.extension)
                || !naming.names(stem)
                || others.iter().any(|o| o.names(stem))
            {
                return None;
            }
            let camcrafts =
                head_of(&path).is_some_and(|head| written_by_camcraft(profile, stem, &head));
            Some((path, camcrafts))
        })
        .collect()
}

/// The start of the file at `path`, as text: enough for a program's header.
/// None where it cannot be read.
fn head_of(path: &Path) -> Option<String> {
    use std::io::Read as _;
    let mut head = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(HEAD as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(String::from_utf8_lossy(&head).into_owned())
}

/// How much of a file is read to know whether camcraft wrote it, in bytes.
const HEAD: usize = 4096;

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
    // Each on the disk before it is moved into place, as a saved job is
    // ([`fs::write_atomically`]): a power cut never leaves a program's name
    // over an empty or half-written file.
    for p in &posting.programs {
        if let Err(e) = fs::write_synced(&temp(&p.path), p.text.as_bytes()) {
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
    for p in &posting.programs {
        fs::sync_folder(&p.path);
    }
    Ok(posting.programs.len())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
pub(crate) mod frames;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
pub(crate) mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_files;
