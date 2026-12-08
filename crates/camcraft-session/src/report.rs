//! What a run found, as one document a program can read: the command line's
//! `--json` (docs/command-line.md).
//!
//! The document is built from typed structs here, not by formatting text, so
//! the app or anything else that runs a job can give the same document. Every
//! length is in millimetres, every time in seconds and every volume in cubic
//! millimetres, whatever unit the job is written in; a key's name says its
//! unit where it has one (`_mm`, `_s`, `_mm3`). Points are in the setup's
//! frame, measured from its work zero, as its programs are.
//!
//! A key is never left out: a figure a run does not have is `null`, a list
//! with nothing in it is empty. A key added or taken away changes [`FORMAT`]
//! or is a decision recorded with the test that holds the keys
//! (`report/tests.rs`).

use std::path::Path;

use camcraft_core::fixtures::Fixtures;
use camcraft_core::job::{Job, NcProgram, ToolKind};
use camcraft_core::load::sense::{KINDS, Sense, seconds_of};
use camcraft_core::load::{Chips, State, Unknown};
use camcraft_core::path::toolpath::{MoveKind, MoveRole, Toolpath};
use camcraft_core::run::{Made, OperationResult};
use glam::DVec3;
use serde::Serialize;

use crate::checks::{self, Level};
use crate::chips::{Stock, Worked};
use crate::compare::{Compared, Figures};
use crate::{Program, Ran};

/// The document's own format: raised when a key changes meaning or is taken
/// away. One added is not a new format, and is said in the changelog.
pub const FORMAT: u32 = 1;

/// Everything one command found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    /// The document's format, [`FORMAT`].
    pub format: u32,
    /// The camcraft that wrote it: its version and commit, as each program's
    /// header names it.
    pub camcraft: String,
    /// The command: `job`, `post` or `compare`.
    pub command: String,
    /// The job file, or for `post` the model, as it was given.
    pub file: String,
    /// Whether nothing stopped the command and every setup asked for passed
    /// its checks. A program written with `--force` that failed one did not.
    pub passed: bool,
    /// What stopped the command, in the sentence the command line says it
    /// in: `null` where nothing did.
    pub error: Option<String>,
    /// Each setup run, once for each machine it was generated for, in the
    /// order they ran.
    pub setups: Vec<SetupReport>,
    /// Each NC program the command kept to, and what it wrote.
    pub programs: Vec<ProgramReport>,
    /// Each comparison `compare` made, in the order asked.
    pub compared: Vec<ComparedReport>,
}

impl Document {
    /// A document for `command` reading `file`, as given, with nothing in it
    /// yet.
    pub fn new(command: &str, file: &Path) -> Self {
        Self {
            format: FORMAT,
            camcraft: crate::BUILD_NAME.to_string(),
            command: command.to_string(),
            file: slashed(file),
            passed: false,
            error: None,
            setups: Vec::new(),
            programs: Vec::new(),
            compared: Vec::new(),
        }
    }

    /// Closed with the command's outcome: `error` where something stopped
    /// it. It passed where nothing did and every setup asked for passed.
    pub fn close(&mut self, error: Option<String>) {
        self.passed = error.is_none() && self.setups.iter().all(|s| s.passed || !s.asked);
        self.error = error;
    }

    /// The document as JSON, laid out to be read, ending in a new line.
    ///
    /// # Errors
    ///
    /// Where it cannot be written as JSON, which a document of plain
    /// structs, strings, numbers and lists never is.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }
}

/// A point in a setup's frame, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
    /// Z.
    pub z: f64,
}

impl From<DVec3> for Point {
    fn from(p: DVec3) -> Self {
        Self {
            x: p.x,
            y: p.y,
            z: p.z,
        }
    }
}

/// A box, by its least and greatest corners.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bounds {
    /// The least corner.
    pub min: Point,
    /// The greatest corner.
    pub max: Point,
}

/// One setup's run for one machine.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetupReport {
    /// The setup's name.
    pub setup: String,
    /// The machine it was generated for, by name: `null` for none.
    pub machine: Option<String>,
    /// Whether it was asked for, rather than run only because a setup asked
    /// for starts from what it leaves. Only those asked for are written.
    pub asked: bool,
    /// Whether it may be posted: it ran to the end, its material verified
    /// and no check failed.
    pub passed: bool,
    /// The setups whose material it started from, in the order they ran.
    pub started_from: Vec<String>,
    /// The box round all its stock, in its frame.
    pub stock: Option<Bounds>,
    /// How its finished material compares with the part.
    pub verified: Verified,
    /// How long its operations take, added up.
    pub time: Time,
    /// How many checks found each level.
    pub counts: Counts,
    /// Every check, the setup's first, then each operation's in order, each
    /// group's failures first.
    pub checks: Vec<Check>,
    /// What the run said is worth a person's attention, as the text says it.
    pub warnings: Vec<String>,
    /// What the run said happened, line by line, as the text says it: for
    /// people, not to be read by a program.
    pub notes: Vec<String>,
    /// How many threads the run worked on: the one figure that depends on
    /// the computer, not the job.
    pub threads: usize,
    /// Each operation, in order.
    pub operations: Vec<OperationReport>,
}

/// How the finished material compares with the part.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Verified {
    /// Columns compared.
    pub columns: u64,
    /// Columns below the part by more than the budget.
    pub gouged: u64,
    /// The deepest of them, in millimetres.
    pub deepest_gouge_mm: f64,
    /// How far below the part a column may be, in millimetres.
    pub budget_mm: f64,
    /// Columns with material well above the part (CC206).
    pub leftover: u64,
    /// The most material left on the part anywhere, in millimetres.
    pub tallest_leftover_mm: f64,
}

/// How long something takes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Time {
    /// At the feeds the program asks for, in seconds: where the machine says
    /// how it moves, each rapid at the most its axes go; where it does not, at
    /// 5000 mm/min.
    pub asked_s: f64,
    /// On the machine it was generated for, getting going and slowing down,
    /// in seconds: `null` where the job does not say how that machine moves.
    pub machine_s: Option<f64>,
}

/// How many checks found each level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// Failures: the program must not be run.
    pub fail: usize,
    /// Warnings: worth a look before deciding.
    pub warning: usize,
    /// Notes: for information.
    pub note: usize,
    /// Failures checked for and not found.
    pub pass: usize,
}

/// How serious a check's finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckLevel {
    /// The program must not be run.
    Fail,
    /// Worth a look before deciding.
    Warning,
    /// For information.
    Note,
    /// A failure checked for and not found.
    Pass,
}

/// One check's finding.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    /// Its code, `CC101` and so on (docs/jobs.md).
    pub code: String,
    /// How serious it is.
    pub level: CheckLevel,
    /// What was found, in a sentence.
    pub message: String,
    /// Its supporting numbers, in words: `null` where there are none.
    pub detail: Option<String>,
    /// The line the text prints for it.
    pub line: String,
    /// The operation it is about, by name: `null` for the setup as a whole.
    pub operation: Option<String>,
    /// That operation's place in the setup, from 0.
    pub operation_index: Option<usize>,
    /// The move it is at, by its place in the operation's path, from 0:
    /// `null` where it is at none.
    pub at_move: Option<usize>,
    /// Where that move ends.
    pub at: Option<Point>,
}

/// How an operation's paths came to be in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MadeReport {
    /// Worked out in this run.
    Generated,
    /// Its passes kept from an earlier run and linked again.
    Relinked,
    /// Kept from an earlier run.
    Kept,
    /// Not worked out.
    Skipped,
    /// Turned off in the job.
    Disabled,
}

impl From<Made> for MadeReport {
    fn from(m: Made) -> Self {
        match m {
            Made::Generated => Self::Generated,
            Made::Relinked => Self::Relinked,
            Made::Kept => Self::Kept,
            Made::Skipped => Self::Skipped,
            Made::Disabled => Self::Disabled,
        }
    }
}

/// The tool an operation cuts with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolReport {
    /// Its name in the job's tools: `null` where the operation names none.
    pub name: Option<String>,
    /// Its shape, as the job names it: `null` where the job has no such tool.
    pub kind: Option<ToolKind>,
    /// Its diameter, in millimetres.
    pub diameter_mm: Option<f64>,
    /// Its number in the program.
    pub number: u32,
    /// Its spindle speed, in revolutions a minute.
    pub rpm: u32,
    /// What the program's comment calls it.
    pub comment: String,
}

/// How an operation's moves go down into material.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Entries {
    /// Down a helix.
    pub helix: usize,
    /// Down a ramp.
    pub ramp: usize,
    /// Straight down.
    pub straight: usize,
}

/// What linking did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LinksReport {
    /// Links that stayed down.
    pub stayed_down: u64,
    /// Ramps down into material.
    pub ramps: u64,
    /// Helices down into material.
    pub helixes: u64,
    /// Leads off the part along its normal.
    pub leads_off_the_part: u64,
    /// Leads that had no room and went upright instead.
    pub leads_without_room: u64,
}

/// One operation of a setup's run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OperationReport {
    /// Its place in the setup, from 0.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// Its strategy, as the job file names it.
    pub strategy: String,
    /// How its paths came to be.
    pub made: MadeReport,
    /// Its tool.
    pub tool: ToolReport,
    /// Cutting passes.
    pub passes: u64,
    /// Moves in its path.
    pub moves: usize,
    /// How far it feeds, in millimetres.
    pub fed_mm: f64,
    /// How far it goes at rapid, in millimetres.
    pub rapid_mm: f64,
    /// How many times it lifts out: each run of retracts.
    pub lifts: usize,
    /// How it goes down: each run of ramps and plunges, where the run read
    /// what its tool met only those that meet material.
    pub entries: Entries,
    /// The lowest its tool's tip goes, in millimetres: `null` with no moves.
    pub lowest_z_mm: Option<f64>,
    /// Where it arrives and leaves, in millimetres.
    pub clearance_z_mm: f64,
    /// How long it takes.
    pub time: Time,
    /// How much material it removed, in cubic millimetres.
    pub removed_mm3: f64,
    /// Rapid moves through material.
    pub rapid_contacts: u64,
    /// The deepest of them went into material, in millimetres.
    pub deepest_rapid_contact_mm: f64,
    /// Descents at cutting feed steeper than a plunge.
    pub steep_cut_descents: u64,
    /// The deepest of them, in millimetres.
    pub deepest_cut_descent_mm: f64,
    /// What linking did.
    pub links: LinksReport,
    /// What the run said of it worth a person's attention.
    pub warnings: Vec<String>,
    /// What its tool met along its path: `null` where the run did not read
    /// it (`--chips` on the command line).
    pub load: Option<Load>,
}

/// What an operation's tool met along its path, as the app's Analyze tab
/// and the checks read it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Load {
    /// How long it is in material, in seconds.
    pub in_material_s: f64,
    /// How long it is out of it, in seconds, by the same clock as `time`.
    pub in_air_s: f64,
    /// How far above the tip the material it met reached, at most, in
    /// millimetres: `null` where it met none.
    pub deepest_mm: Option<f64>,
    /// How far it cut across its whole width, in millimetres.
    pub full_width_mm: f64,
    /// How deep the material stood across it there, at most, in millimetres.
    pub full_width_deepest_mm: f64,
    /// The chip each tooth takes: `null` where it could not be worked out,
    /// and `no_chips` says why.
    pub chips: Option<ChipsReport>,
    /// Why there are no chips, in words: `null` where there are.
    pub no_chips: Option<String>,
    /// Whether its path makes sense: what CC241 to CC246 read.
    pub sense: SenseReport,
}

/// Seconds or millimetres below, inside and above a chip window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ByWindow {
    /// With the chip thinner than the window.
    pub below: f64,
    /// Within it.
    pub inside: f64,
    /// Thicker than it.
    pub above: f64,
}

impl From<camcraft_core::load::ByState> for ByWindow {
    fn from(b: camcraft_core::load::ByState) -> Self {
        Self {
            below: b.of(State::Below),
            inside: b.of(State::Inside),
            above: b.of(State::Above),
        }
    }
}

/// An operation's chips (decision 0054).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChipsReport {
    /// The kind of material whose chart the window is from.
    pub material: String,
    /// Whether that kind was assumed, the stock not saying what it is made of.
    pub assumed: bool,
    /// A steel's grade whose figures the window is from: `null` for any
    /// other kind.
    pub grade: Option<String>,
    /// Whether that grade was assumed, the steel not saying its grade.
    pub grade_assumed: bool,
    /// In a metal, what the tool the window is for is made of: `null` in
    /// wood, a board or a plastic, whose charts are for carbide bits.
    pub tool: Option<String>,
    /// Whether that was assumed, the tool not saying what it is made of.
    pub tool_assumed: bool,
    /// The bit's diameter the window is for, in millimetres.
    pub diameter_mm: f64,
    /// The thinnest chip that cuts rather than rubs, in millimetres.
    pub least_mm: f64,
    /// The thickest it should take, in millimetres.
    pub most_mm: f64,
    /// Whether the speeds are those the machine reaches, rather than the
    /// feeds asked.
    pub at_machine_speeds: bool,
    /// How long it is in material with its chip so, in seconds.
    pub seconds: ByWindow,
    /// How far it goes in material so, in millimetres.
    pub length_mm: ByWindow,
    /// Its largest chip, in millimetres.
    pub largest_mm: Option<f64>,
    /// Where.
    pub largest_at: Option<Point>,
    /// In a metal, what it asks of the spindle and how far it bends its tool
    /// (decision 0083): `null` in wood, a board or a plastic, where none is
    /// worked out.
    pub power: Option<PowerReport>,
}

/// What an operation in a metal asks of the spindle and of its tool
/// (decision 0083).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PowerReport {
    /// The metal's specific cutting force for a chip 1 mm thick, in N/mm².
    pub kc1: f64,
    /// How fast it rises as the chip thins: `kc = kc1 · h^(−mc)`.
    pub mc: f64,
    /// How long it is in material with its power worked out, in seconds.
    pub worked_s: f64,
    /// How long it cuts with its end alone, not going straight down, where
    /// its power is not worked out, in seconds.
    pub not_worked_s: f64,
    /// The most power it asks, in kW.
    pub most_kw: Option<f64>,
    /// Where.
    pub most_at: Option<Point>,
    /// The power half its time worked out asks or less, in kW.
    pub typical_kw: Option<f64>,
    /// The most torque it asks, in N·m.
    pub most_torque_nm: Option<f64>,
    /// The torque the spindle has at its speed, in N·m: `null` where the
    /// machine does not say its power, or says it but neither the speed it
    /// has it from nor its fastest.
    pub spindle_torque_nm: Option<f64>,
    /// The most it asks as a share of that, from 0: `null` likewise.
    pub torque_share: Option<f64>,
    /// How long it asks more than that, in seconds: `null` likewise.
    pub over_spindle_s: Option<f64>,
    /// The most its tool bends at the tip, in millimetres.
    pub most_bend_mm: Option<f64>,
    /// Where.
    pub most_bend_at: Option<Point>,
    /// How far it may bend: camcraft's own figure where it leaves stock for
    /// a later operation, else the job's tolerance, in millimetres.
    pub bend_limit_mm: f64,
    /// How long it bends further, in seconds.
    pub over_bend_s: f64,
    /// How far the tool is taken to stick out of its holder, in millimetres.
    pub stickout_mm: f64,
    /// Whether that was taken, the tool not saying.
    pub stickout_assumed: bool,
}

/// Seconds and millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Span {
    /// How long, in seconds.
    pub seconds: f64,
    /// How far, in millimetres.
    pub mm: f64,
}

/// Something for each kind of fed move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct ByKind<T> {
    /// Cuts.
    pub cut: T,
    /// Leads on and off.
    pub lead: T,
    /// Links that stay down.
    pub link: T,
    /// Ramps.
    pub ramp: T,
    /// Helices.
    pub helix: T,
    /// Plunges.
    pub plunge: T,
    /// Retracts at feed.
    pub retract: T,
}

impl<T: Copy + Default> ByKind<T> {
    /// From one figure for each kind, in [`KINDS`]' order.
    fn of(each: [T; KINDS.len()]) -> Self {
        let [cut, lead, link, ramp, helix, plunge, retract] = each;
        Self {
            cut,
            lead,
            link,
            ramp,
            helix,
            plunge,
            retract,
        }
    }
}

/// Whether a path makes sense, measure by measure (decision 0058).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SenseReport {
    /// Helix or ramp entries into material.
    pub entries: usize,
    /// Of them, those that took less than the tool's own body would sunk
    /// straight down (CC241).
    pub starved: usize,
    /// How long and far each kind of fed move goes through air.
    pub air: ByKind<Span>,
    /// How long entries are fed down through air before meeting material, in
    /// seconds.
    pub above_s: f64,
    /// The most any is, in millimetres: `null` with no entries.
    pub highest_above_mm: Option<f64>,
    /// Lifts out of material and back down.
    pub lifts: usize,
    /// Of them, those that could have stayed down (CC243).
    pub needless_lifts: usize,
    /// How long those take, in seconds.
    pub needless_s: f64,
    /// How long it is in material with the material on the climb side, the
    /// conventional side and both, in seconds.
    pub sides_s: Sides,
    /// Passes cut with material on one side.
    pub passes: usize,
    /// Of them, those mostly the way not asked (CC244).
    pub against: usize,
    /// Turns back in material, by the kind of the move after.
    pub turns: ByKind<usize>,
    /// The sharpest turn back, in degrees.
    pub sharpest_turn_deg: Option<f64>,
    /// How much longer its moves in material take on the machine than at the
    /// feeds asked, in seconds: `null` where the machine does not say how it
    /// moves.
    pub slowing_s: Option<f64>,
    /// A finish's cuts deeper than half its bit.
    pub deeper_than_half: Span,
    /// A finish's cuts deeper than all of its bit.
    pub deeper_than_bit: Span,
    /// A finish's deepest cut, in millimetres.
    pub deepest_finish_mm: Option<f64>,
    /// How long it is in material, in seconds.
    pub in_material_s: f64,
    /// Of that, at the ramp or plunge feed, in seconds.
    pub entry_feed_s: f64,
}

/// Seconds with the material on each side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Sides {
    /// On the climb side only.
    pub climb: f64,
    /// On the conventional side only.
    pub conventional: f64,
    /// On both, as in a slot, or straight ahead.
    pub both: f64,
}

/// One NC program and what it wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProgramReport {
    /// Its name.
    pub name: String,
    /// The post it is written with: a builtin profile's name or a profile
    /// file's path, as the job gives it.
    pub post: String,
    /// The machine it is for, by name: an NC program always names one;
    /// `null` for `camcraft post`'s, which is for none.
    pub machine: Option<String>,
    /// The setups it writes, of those run.
    pub setups: Vec<String>,
    /// Whether its files were written.
    pub written: bool,
    /// Why not, in words: `null` where they were.
    pub reason: Option<String>,
    /// Each file written.
    pub files: Vec<FileReport>,
}

/// One file written.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileReport {
    /// Where: relative to the job file's folder where it is inside it, else
    /// as the command was given it; `/` between folders on every system.
    pub path: String,
    /// The setup it cuts.
    pub setup: String,
    /// The operations it cuts, in order.
    pub operations: Vec<String>,
    /// The machine profile it was rendered with.
    pub profile: String,
    /// Its lines.
    pub lines: u64,
    /// Its blocks that move the machine.
    pub motion_blocks: u64,
}

/// One operation's program compared with another (`compare`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComparedReport {
    /// The setup.
    pub setup: String,
    /// The operation.
    pub operation: String,
    /// How far apart the material may be and still be alike, in millimetres.
    pub tolerance_mm: f64,
    /// camcraft's program.
    pub camcraft: ComparedSide,
    /// The other program.
    pub other: ComparedSide,
    /// The grid the material is compared on, its pitch in millimetres.
    pub pitch_mm: f64,
    /// Columns either program cut.
    pub columns_cut: usize,
    /// Of them, those alike.
    pub alike: usize,
    /// Columns camcraft cut lower than the other.
    pub camcraft_lower: usize,
    /// The most, in millimetres.
    pub camcraft_lower_most_mm: f64,
    /// Columns the other cut lower than camcraft.
    pub other_lower: usize,
    /// The most, in millimetres.
    pub other_lower_most_mm: f64,
    /// The difference either way at the 50th, 95th and 99th percentiles and
    /// the most, in millimetres.
    pub difference_mm: [f64; 4],
    /// The difference seen from above, a character a patch: ` ` neither cut,
    /// `.` alike, `+` camcraft lower, `x` the other lower, `#` both; +Y up.
    pub map: Vec<String>,
}

/// One side of a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ComparedSide {
    /// Blocks that move the tool.
    pub moves: usize,
    /// Of them, arcs and helices.
    pub arcs: usize,
    /// How far it feeds, in millimetres.
    pub fed_mm: f64,
    /// How far at rapid, in millimetres.
    pub rapid_mm: f64,
    /// How long feeding, at the feeds asked, in seconds.
    pub feeding_s: f64,
    /// Feed moves straight down.
    pub plunges: usize,
    /// Rapid moves straight up.
    pub lifts: usize,
    /// The lowest the tip goes, in millimetres.
    pub lowest_z_mm: f64,
    /// How much it removed, in cubic millimetres.
    pub removed_mm3: f64,
    /// Material it left on the part, in cubic millimetres.
    pub left_on_part_mm3: f64,
    /// Columns below the part.
    pub gouged: u64,
    /// The deepest, in millimetres.
    pub deepest_gouge_mm: f64,
    /// Rapids into material.
    pub rapid_contacts: u64,
}

/// `path` as a document says it: `/` between its parts on every system.
pub fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// `path` relative to `dir` where it is inside it, else as it is
/// ([`slashed`]): a file of a job's own is named from the job's folder, so no
/// folder of the computer it ran on is in the document.
pub fn shown(path: &Path, dir: &Path) -> String {
    let dir = if dir == Path::new(".") {
        Path::new("")
    } else {
        dir
    };
    match path.strip_prefix(dir) {
        Ok(rest) if !dir.as_os_str().is_empty() => slashed(rest),
        _ => slashed(path.strip_prefix(".").unwrap_or(path)),
    }
}

/// The post NC program `output` of `job` is written with, as the job gives
/// it, its machine's ([decision 0081]): the one place the document reads it
/// from. Empty where the job has no machine of its name, which a job that
/// was read never is.
///
/// [decision 0081]: ../../../docs/decisions/0081-the-post-is-the-machines.md
pub fn post_of<'a>(job: &'a Job, output: &'a NcProgram) -> &'a str {
    job.post_of(output).unwrap_or_default()
}

/// Setup `index` of `job`'s run `ran`, `asked` for or run only for another
/// to start from.
pub fn setup_report(job: &Job, index: usize, ran: &Ran, asked: bool) -> SetupReport {
    let machine = ran.machine.as_deref();
    let fixtures = Fixtures::of(&ran.prepared.fixtures);
    // What the setup's stocks are, once for all its operations.
    let stock = job
        .setups
        .get(index)
        .map(|s| Stock::of(job, s, &ran.result.frame))
        .unwrap_or_default();
    let operations: Vec<OperationReport> = ran
        .result
        .operations
        .iter()
        .enumerate()
        .map(|(i, op)| operation_report(job, (index, machine), i, op, (&stock, &fixtures)))
        .collect();
    let time = Time {
        asked_s: operations.iter().map(|o| o.time.asked_s).sum(),
        machine_s: crate::timing::motion_of(job, machine)
            .map(|_| operations.iter().filter_map(|o| o.time.machine_s).sum()),
    };
    let (checks, counts) = checks_of(&ran.checks, ran);
    let r = &ran.result;
    SetupReport {
        setup: r.setup.clone(),
        machine: ran.machine.clone(),
        asked,
        passed: ran.passed(),
        started_from: r.started_from.clone(),
        stock: camcraft_geom::mesh::Aabb::union_all(&r.stocks).map(|b| Bounds {
            min: b.min.into(),
            max: b.max.into(),
        }),
        verified: Verified {
            columns: r.verify.compared,
            gouged: r.verify.gouged,
            deepest_gouge_mm: r.verify.deepest_gouge_mm,
            budget_mm: r.verify_budget,
            leftover: r.verify.leftover,
            tallest_leftover_mm: r.verify.tallest_leftover_mm,
        },
        time,
        counts,
        checks,
        warnings: ran.warnings.clone(),
        notes: ran.notes.clone(),
        threads: r.threads,
        operations,
    }
}

/// Every finding of `checks`, with where each is, and how many of each
/// level.
fn checks_of(checks: &checks::Checks, ran: &Ran) -> (Vec<Check>, Counts) {
    let mut counts = Counts::default();
    let mut out = Vec::new();
    for group in &checks.groups {
        let op = group.op.and_then(|i| ran.result.operations.get(i));
        for f in &group.findings {
            let level = match f.level {
                Level::Fail => {
                    counts.fail += 1;
                    CheckLevel::Fail
                }
                Level::Warn => {
                    counts.warning += 1;
                    CheckLevel::Warning
                }
                Level::Note => {
                    counts.note += 1;
                    CheckLevel::Note
                }
                Level::Pass => {
                    counts.pass += 1;
                    CheckLevel::Pass
                }
            };
            let at = f
                .at_move
                .zip(op)
                .and_then(|(k, op)| op.path.moves().get(k))
                .map(|m| m.to.into());
            out.push(Check {
                code: f.code.to_string(),
                level,
                message: f.message.clone(),
                detail: (!f.detail.is_empty()).then(|| f.detail.clone()),
                line: f.line(group),
                operation: op.map(|o| o.name.clone()),
                operation_index: group.op,
                at_move: f.at_move,
                at,
            });
        }
    }
    (out, counts)
}

/// Operation `i` of setup `setup` of `job`, generated for `machine`, as
/// `op` made it, from the setup's `stock` among its `fixtures`.
fn operation_report(
    job: &Job,
    (setup, machine): (usize, Option<&str>),
    i: usize,
    op: &OperationResult,
    (stock, fixtures): (&Stock, &Fixtures),
) -> OperationReport {
    let spec = job.setups.get(setup).and_then(|s| s.operations.get(i));
    let tool = spec.and_then(|s| job.tool_for(s));
    let motion = crate::timing::motion_of(job, machine).map(|(_, m)| m);
    let worked = Worked::of(op, i, motion, stock);
    let path = &op.path;
    let time = Time {
        asked_s: worked.planned.as_ref().map_or_else(
            || seconds_of(path, None).iter().sum::<f64>() + crate::chips::paused(op),
            |p| p.asked_seconds(),
        ),
        machine_s: worked.planned.as_ref().map(|p| p.seconds()),
    };
    let met = op.engagement.as_deref();
    let (fed, rapid, lowest) = lengths(path);
    let load = met.map(|met| {
        // A lift a fixture forced is not one that could have stayed down,
        // as CC243, the app and the proof count them.
        let sense = spec
            .and_then(|s| {
                let held = crate::sense::held_over(job, s, op, fixtures);
                crate::sense::sense_of(op, s, worked.planned.as_ref(), held.as_ref())
            })
            .unwrap_or_default();
        let total = time.machine_s.unwrap_or(time.asked_s);
        let (mut deepest, mut full_width, mut full_width_deepest) = (None::<f64>, 0.0, 0.0_f64);
        for (k, (from, m)) in path.steps().enumerate() {
            let read = met.met(k);
            if !read.engaged() {
                continue;
            }
            let depth = f64::from(read.depth);
            deepest = Some(deepest.map_or(depth, |d| d.max(depth)));
            if read.full_width() {
                full_width += from.map_or(0.0, |f| m.length(f));
                full_width_deepest = full_width_deepest.max(f64::from(read.full_width_depth));
            }
        }
        let power = match &worked.power {
            Some(Ok(p)) => Some(power_report(
                p,
                job.machine(machine),
                crate::power::bend_limit_of(job, spec),
            )),
            _ => None,
        };
        let (chips, no_chips) = match &worked.chips {
            Some(Ok(c)) => (
                Some(ChipsReport {
                    power,
                    ..chips_report(c)
                }),
                None,
            ),
            Some(Err(e)) => (None, Some(why(*e))),
            None => (None, Some("not read on this run".to_string())),
        };
        Load {
            in_material_s: sense.in_material,
            in_air_s: (total - sense.in_material).max(0.0),
            deepest_mm: deepest,
            full_width_mm: full_width,
            full_width_deepest_mm: full_width_deepest,
            chips,
            no_chips,
            sense: sense_report(&sense),
        }
    });
    OperationReport {
        index: i,
        name: op.name.clone(),
        strategy: op.strategy.to_string(),
        made: op.made.into(),
        tool: ToolReport {
            name: spec.and_then(|s| s.tool.clone()),
            kind: tool.map(|t| t.kind),
            diameter_mm: tool.map(|t| t.diameter),
            number: op.tool_number,
            rpm: op.rpm,
            comment: op.tool_comment.clone(),
        },
        passes: op.passes,
        moves: path.len(),
        fed_mm: fed,
        rapid_mm: rapid,
        lifts: lifts(path),
        entries: entries(path, met),
        lowest_z_mm: lowest,
        clearance_z_mm: op.clearance_z,
        time,
        removed_mm3: op.sim.removed_mm3,
        rapid_contacts: op.sim.rapid_contacts,
        deepest_rapid_contact_mm: op.sim.deepest_rapid_contact_mm,
        steep_cut_descents: op.steep_cut_descents,
        deepest_cut_descent_mm: op.deepest_cut_descent_mm,
        links: LinksReport {
            stayed_down: op.links.stayed_down,
            ramps: op.links.ramps,
            helixes: op.links.helixes,
            leads_off_the_part: op.links.leads_off_the_part,
            leads_without_room: op.links.leads_without_room,
        },
        warnings: op.warnings.clone(),
        load,
    }
}

/// How far `path` feeds and goes at rapid, in millimetres, and the lowest
/// its tip goes.
fn lengths(path: &Toolpath) -> (f64, f64, Option<f64>) {
    let (mut fed, mut rapid, mut lowest) = (0.0, 0.0, None::<f64>);
    for (from, m) in path.steps() {
        let z = m.to.z;
        lowest = Some(lowest.map_or(z, |l| l.min(z)));
        let Some(from) = from else { continue };
        let length = m.length(from);
        if m.feed.is_some() {
            fed += length;
        } else {
            rapid += length;
        }
    }
    (fed, rapid, lowest)
}

/// How many times `path` lifts out: each run of retracts.
fn lifts(path: &Toolpath) -> usize {
    let mut count = 0;
    let mut lifting = false;
    for m in path.moves() {
        let now = m.role == MoveRole::Retract;
        if now && !lifting {
            count += 1;
        }
        lifting = now;
    }
    count
}

/// How `path` goes down: each run of ramps and plunges, down a helix where
/// any of it goes round, else down a ramp where any of it slopes, else
/// straight down; where `met` says what its tool met, only the runs that met
/// material.
fn entries(path: &Toolpath, met: Option<&camcraft_core::load::Engagement>) -> Entries {
    let down = |role: MoveRole| matches!(role, MoveRole::Ramp | MoveRole::Plunge);
    let mut e = Entries::default();
    let moves = path.moves();
    let mut k = 0;
    while k < moves.len() {
        let run = moves.iter().skip(k).take_while(|m| down(m.role)).count();
        if run == 0 {
            k += 1;
            continue;
        }
        let these = moves.get(k..k + run).unwrap_or_default();
        let meets = met.is_none_or(|met| (k..k + run).any(|i| met.met(i).engaged()));
        if meets {
            if these.iter().any(|m| matches!(m.kind, MoveKind::Arc(_))) {
                e.helix += 1;
            } else if these.iter().any(|m| m.role == MoveRole::Ramp) {
                e.ramp += 1;
            } else {
                e.straight += 1;
            }
        }
        k += run;
    }
    e
}

/// Why an operation has no chips, in words.
fn why(unknown: Unknown) -> String {
    match unknown {
        Unknown::Flutes => "its tool does not say how many flutes it has".into(),
        Unknown::Spindle => "it has no spindle speed".into(),
        Unknown::Window(kind) => format!(
            "no chart of the chips a bit wants in {} was found",
            kind.name()
        ),
    }
}

fn chips_report(c: &Chips) -> ChipsReport {
    ChipsReport {
        material: c.window.kind.name().to_string(),
        assumed: c.assumed,
        grade: c.window.grade.map(|g| g.name().to_string()),
        grade_assumed: c.grade_assumed,
        tool: c.window.tool.map(|t| t.name().to_string()),
        tool_assumed: c.tool_assumed,
        diameter_mm: c.window.diameter,
        least_mm: c.window.least,
        most_mm: c.window.most,
        at_machine_speeds: c.machine,
        seconds: c.seconds.into(),
        length_mm: c.length.into(),
        largest_mm: c.largest.map(|p| p.value),
        largest_at: c.largest.map(|p| p.point.into()),
        power: None,
    }
}

/// What `p` asks, on machine `def`'s spindle where the job names one, its
/// tool held to bending `bend_limit` millimetres.
fn power_report(
    p: &camcraft_core::load::power::Power,
    def: Option<&camcraft_core::job::Machine>,
    bend_limit: f64,
) -> PowerReport {
    let torque = p.most_torque();
    let spindle = def.and_then(|d| d.torque_at(p.rpm));
    PowerReport {
        kc1: p.law.kc1,
        mc: p.law.mc,
        worked_s: p.seconds,
        not_worked_s: p.unworked,
        most_kw: p.most.map(|m| m.value),
        most_at: p.most.map(|m| m.point.into()),
        typical_kw: p.typical(),
        most_torque_nm: torque,
        spindle_torque_nm: spindle,
        torque_share: spindle
            .filter(|s| *s > 0.0)
            .and_then(|s| torque.map(|t| t / s)),
        over_spindle_s: def
            .and_then(|d| d.power_at(p.rpm))
            .map(|has| p.seconds_over(has)),
        most_bend_mm: p.most_bend.map(|b| b.value),
        most_bend_at: p.most_bend.map(|b| b.point.into()),
        bend_limit_mm: bend_limit,
        over_bend_s: p.seconds_bent_over(bend_limit),
        stickout_mm: p.beam.stickout,
        stickout_assumed: p.beam.stickout_assumed,
    }
}

fn sense_report(s: &Sense) -> SenseReport {
    let [climb, conventional, both] = s.sides;
    SenseReport {
        entries: s.entries.len(),
        starved: s.starved().count(),
        air: ByKind::of(s.air.map(|(seconds, mm)| Span { seconds, mm })),
        above_s: s.entries.iter().map(|e| e.above_seconds).sum(),
        highest_above_mm: s
            .entries
            .iter()
            .map(|e| e.above)
            .fold(None, |m: Option<f64>, a| Some(m.map_or(a, |m| m.max(a)))),
        lifts: s.lifts.len(),
        needless_lifts: s.needless().count(),
        needless_s: s.needless_seconds,
        sides_s: Sides {
            climb,
            conventional,
            both,
        },
        passes: s.passes,
        against: s.against.len(),
        turns: ByKind::of(s.turns),
        sharpest_turn_deg: s.sharpest.map(|(_, a)| a),
        slowing_s: s.slowing,
        deeper_than_half: Span {
            seconds: s.deeper_than_half.seconds,
            mm: s.deeper_than_half.length,
        },
        deeper_than_bit: Span {
            seconds: s.deeper_than_bit.seconds,
            mm: s.deeper_than_bit.length,
        },
        deepest_finish_mm: s.deepest.map(|(_, d)| d),
        in_material_s: s.in_material,
        entry_feed_s: s.entry_feed,
    }
}

/// NC program `output` of `job` as it is reported: kept to the setups it
/// writes that ran, `setups`; with the files of `written` that are its own,
/// each named from `job_dir` ([`shown`]), or, where none were written,
/// `reason`.
pub fn program_report(
    job: &Job,
    output: &NcProgram,
    setups: Vec<String>,
    written: &[Program],
    job_dir: &Path,
    reason: Option<String>,
) -> ProgramReport {
    let files: Vec<FileReport> = written
        .iter()
        .filter(|p| p.output == output.name)
        .map(|p| file_report(p, job_dir))
        .collect();
    ProgramReport {
        name: output.name.clone(),
        post: post_of(job, output).to_string(),
        machine: Some(output.machine.clone()),
        setups,
        written: reason.is_none(),
        reason,
        files,
    }
}

/// Program `p` as written, its path named from `job_dir` ([`shown`]).
pub fn file_report(p: &Program, job_dir: &Path) -> FileReport {
    FileReport {
        path: shown(&p.path, job_dir),
        setup: p.setup.clone(),
        operations: p.ops.clone(),
        profile: p.profile.clone(),
        lines: p.report.lines,
        motion_blocks: p.report.motion_blocks,
    }
}

/// One comparison, `c`, of an operation of setup `setup` at `tolerance`.
pub fn compared_report(setup: &str, c: &Compared, tolerance: f64) -> ComparedReport {
    let d = &c.difference;
    let side = |f: &Figures,
                cut: &camcraft_sim::stock::SimReport,
                verify: &camcraft_sim::stock::VerifyReport,
                removed: f64,
                left: f64| ComparedSide {
        moves: f.moves,
        arcs: f.arcs,
        fed_mm: f.fed,
        rapid_mm: f.rapid,
        feeding_s: f.feed_minutes * 60.0,
        plunges: f.plunges,
        lifts: f.lifts,
        lowest_z_mm: f.lowest,
        removed_mm3: removed,
        left_on_part_mm3: left,
        gouged: verify.gouged,
        deepest_gouge_mm: verify.deepest_gouge_mm,
        rapid_contacts: cut.rapid_contacts,
    };
    ComparedReport {
        setup: setup.to_string(),
        operation: c.op.clone(),
        tolerance_mm: tolerance,
        camcraft: side(&c.ours, &c.ours_cut, &c.ours_verify, d.removed.0, d.left.0),
        other: side(
            &c.theirs,
            &c.theirs_cut,
            &c.theirs_verify,
            d.removed.1,
            d.left.1,
        ),
        pitch_mm: d.pitch,
        columns_cut: d.cut,
        alike: d.agree,
        camcraft_lower: d.ours_lower.0,
        camcraft_lower_most_mm: d.ours_lower.1,
        other_lower: d.theirs_lower.0,
        other_lower_most_mm: d.theirs_lower.1,
        difference_mm: d.quantiles,
        map: d.map.clone(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
