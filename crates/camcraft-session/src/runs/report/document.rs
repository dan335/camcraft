//! The document's keys: a type for each object of it, as
//! docs/command-line.md gives them. What fills them in is in
//! [`super`].

use std::path::Path;

use camcraft_engine::run::Made;
use camcraft_job::chip_window::State;
use camcraft_job::{NumberFrom, ToolKind};
use camcraft_toolpath::load::sense::KINDS;
use glam::DVec3;
use serde::Serialize;

use super::slashed;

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
    /// Each model the command loaded, by name, with what it measures.
    pub models: Vec<ModelReport>,
    /// Each setup run, once for each machine it was generated for, in the
    /// order they ran.
    pub setups: Vec<SetupReport>,
    /// Each NC program the command kept to, and what it wrote.
    pub programs: Vec<ProgramReport>,
    /// Each comparison `compare` made, in the order asked.
    pub compared: Vec<ComparedReport>,
    /// The program `job --from-operation` wrote, resuming a setup partway:
    /// `null` where none was asked for or none was written.
    pub resumed: Option<ResumedReport>,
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
            models: Vec::new(),
            setups: Vec::new(),
            programs: Vec::new(),
            compared: Vec::new(),
            resumed: None,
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
    /// What each stage of the run took (decision 0126): of the computer, not
    /// the job, like `threads`.
    pub timings: Timings,
    /// Each operation, in order.
    pub operations: Vec<OperationReport>,
}

/// What each stage of a setup's run took, in the order each was first
/// started.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timings {
    /// The run's own stages: laying out, the stock, the setup's end and what
    /// is read off it.
    pub run: Vec<StageTiming>,
    /// Each operation's, in the order cut, as `operations` are.
    pub operations: Vec<OperationTimings>,
}

/// What each stage of one operation took.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OperationTimings {
    /// Its place among the setup's operations as cut, as its report's.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// Its stages; none for one neither worked out nor cut.
    pub stages: Vec<StageTiming>,
}

/// What one stage took.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StageTiming {
    /// Its name, its parts joined by `/`: `plan/passes` is within `plan`.
    pub stage: String,
    /// Its wall time, in seconds, over every time it was started: `null`
    /// for a stage only metered.
    pub wall_s: Option<f64>,
    /// How many times it was started.
    pub count: u64,
    /// The time its pieces or calls took, summed over every thread, in
    /// seconds: `null` where none were timed.
    pub thread_s: Option<f64>,
    /// How many pieces or calls were timed.
    pub pieces: u64,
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
    /// Its strategy's own paths kept from an earlier run, its passes worked
    /// out again from them and linked.
    Replanned,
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
            Made::Replanned => Self::Replanned,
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
    /// Its number on the machine the setup was generated for, as its programs
    /// write it.
    pub number: u32,
    /// Where that came from: `null` where the job has no such tool.
    pub number_from: Option<NumberFrom>,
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
    /// How a finishing operation's surfaces meet the stock's grain (decision
    /// 0097): `null` where the stock gives no grain level in the setup, or
    /// the operation clears material.
    pub grain: Option<GrainReport>,
}

/// How far a finishing operation cuts in material, and of that how far it
/// makes a surface with the stock's grain, neither, and against it, and how
/// the against is cut: each in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GrainReport {
    /// How far it goes in material.
    pub in_material_mm: f64,
    /// With the grain: the fibres ahead of the edge run out of the part.
    pub with_mm: f64,
    /// Neither: level ground, fibres nearly in the surface, end grain, or
    /// no surface the operation keeps.
    pub neutral_mm: f64,
    /// Against the grain: the fibres ahead of the edge run into the part.
    pub against_mm: f64,
    /// Of the against, cut conventional: the edge leaves the surface lifting
    /// its fibres.
    pub against_conventional_mm: f64,
    /// Of the against, cut climbing: the edge comes to the surface pressing
    /// them in.
    pub against_climbing_mm: f64,
    /// Of the against, going across the edge's way, or straight down.
    pub against_across_mm: f64,
    /// What *Use grain direction* did, its feeds eased through the stretches
    /// cut against the grain: `null` where it is off, or the stock gives it
    /// no grain to use (CC255).
    pub eased: Option<EasedReport>,
    /// What *Use grain direction* did to its closed passes round walls:
    /// each started on long grain, and the corners where its edge would
    /// leave end grain cut first. `null` where it is off, or the
    /// operation cuts no closed pass round a wall: only contour finishing,
    /// a profile and a 2D chamfer do.
    pub walls: Option<WallsReport>,
    /// What *Use grain direction* did to a finish that cuts both ways: each
    /// stretch it cut conventional against the grain turned to climb.
    /// `null` where it is off, the operation cuts one way, or it is a flat
    /// finish, a 3D spiral or a grain finish.
    pub ways: Option<WaysReport>,
}

/// What turning a finish's stretches cut conventional against the grain to
/// climb did, as read on its passes before they were linked.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WaysReport {
    /// How far its passes cut conventional against the grain as laid, in
    /// millimetres.
    pub conventional_mm: f64,
    /// Of that, how far is still cut so, in millimetres: conventional either
    /// way, or where nothing is turned.
    pub left_mm: f64,
    /// Closed passes turned round.
    pub rings_turned: u32,
    /// Open passes cut from their other end.
    pub passes_turned: u32,
    /// Stretches cut backwards on their own.
    pub stretches: u32,
    /// How long those are, in millimetres.
    pub stretches_mm: f64,
    /// Links added, each lifted.
    pub links_added: u32,
    /// How much further the tool goes between cuts, seen from above, in
    /// millimetres: an estimate made before linking.
    pub air_added_mm: f64,
}

impl From<camcraft_toolpath::path::grain::ways::Ways> for WaysReport {
    fn from(w: camcraft_toolpath::path::grain::ways::Ways) -> Self {
        Self {
            conventional_mm: w.conventional,
            left_mm: w.left,
            rings_turned: w.rings,
            passes_turned: w.passes,
            stretches: w.stretches,
            stretches_mm: w.length,
            links_added: w.links,
            air_added_mm: w.air,
        }
    }
}

/// What reading an operation's closed passes round walls against the grain
/// came to: each a count.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WallsReport {
    /// Closed passes at the walls read, each started on the side most
    /// along the grain; a pass at each level counted at it.
    pub passes: u64,
    /// Outside corners they turn.
    pub corners: u64,
    /// Of those, weak: the edge leaves end grain there for long grain.
    pub weak_corners: u64,
    /// Weak corners cut on their own, from past them, before their pass
    /// went round.
    pub cut_first: u64,
    /// Weak corners with no room to be cut so, clear of the part and within
    /// the area: cut as the pass went round.
    pub no_room: u64,
}

impl From<camcraft_toolpath::path::walls::WallCount> for WallsReport {
    fn from(c: camcraft_toolpath::path::walls::WallCount) -> Self {
        Self {
            passes: c.passes,
            corners: c.corners,
            weak_corners: c.weak,
            cut_first: c.first,
            no_room: c.no_room,
        }
    }
}

/// What easing an operation's feeds against the grain did, over the length
/// it cuts against it as read on its passes before they were linked.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct EasedReport {
    /// How far its passes cut against the grain, in millimetres, as read
    /// before they were linked: a little other than `against_mm`, read on
    /// the program.
    pub against_mm: f64,
    /// Of that, how far is cut slower than before, in millimetres.
    pub eased_mm: f64,
    /// Of that, how far the floor held faster than the share asked, the
    /// chip there being no thinner than an edge cuts, in millimetres.
    pub held_by_floor_mm: f64,
    /// Whether the floor was worked out: the tool's flutes and the spindle's
    /// speed known. Where not, the share alone set every feed.
    pub floor_known: bool,
    /// The feeds along the against length, each a mean over it.
    pub mean: EasedFeeds,
    /// The feeds on the stretch weighed most against the grain: `null`
    /// where none was.
    pub worst: Option<EasedFeeds>,
    /// Where that stretch is.
    pub worst_at: Option<Point>,
    /// The slowest feed any of it is cut at, in mm/min: `null` where
    /// nothing was eased.
    pub slowest_mm_min: Option<f64>,
    /// Where the middle of that stretch is.
    pub slowest_at: Option<Point>,
    /// How much longer the operation takes at the feeds asked, in seconds.
    pub longer_s: f64,
}

/// A stretch's feeds, in mm/min: as asked, as the share alone would have
/// it, and as eased, after the floor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct EasedFeeds {
    /// As the path asked.
    pub asked_mm_min: f64,
    /// As the share alone would have it.
    pub share_mm_min: f64,
    /// As eased.
    pub eased_mm_min: f64,
}

impl From<camcraft_toolpath::path::grain::Feeds> for EasedFeeds {
    fn from(f: camcraft_toolpath::path::grain::Feeds) -> Self {
        Self {
            asked_mm_min: f.asked,
            share_mm_min: f.share,
            eased_mm_min: f.eased,
        }
    }
}

impl From<camcraft_toolpath::path::grain::Eased> for EasedReport {
    fn from(e: camcraft_toolpath::path::grain::Eased) -> Self {
        Self {
            against_mm: e.against,
            eased_mm: e.eased,
            held_by_floor_mm: e.held,
            floor_known: e.floor,
            mean: e.mean.into(),
            worst: e.worst.map(|(f, _)| f.into()),
            worst_at: e.worst.map(|(_, p)| p.into()),
            slowest_mm_min: e.slowest.map(|(f, _)| f),
            slowest_at: e.slowest.map(|(_, p)| p.into()),
            longer_s: e.longer,
        }
    }
}

impl From<camcraft_toolpath::load::GrainFigures> for GrainReport {
    fn from(f: camcraft_toolpath::load::GrainFigures) -> Self {
        Self {
            in_material_mm: f.in_material,
            with_mm: f.with,
            neutral_mm: f.neutral,
            against_mm: f.against,
            against_conventional_mm: f.conventional,
            against_climbing_mm: f.climbing,
            against_across_mm: f.across,
            eased: None,
            walls: None,
            ways: None,
        }
    }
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

impl From<camcraft_toolpath::load::ByState> for ByWindow {
    fn from(b: camcraft_toolpath::load::ByState) -> Self {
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
    pub(super) fn of(each: [T; KINDS.len()]) -> Self {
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
    /// How long it is in material cutting climbing, conventional and on
    /// both sides, in seconds.
    pub sides_s: Sides,
    /// How `sides_s`, `passes`, `held` and `against` are read: `"surface"`, a
    /// finish's, at the surface it makes; `"cut"`, from where what the tool
    /// takes lies.
    pub sides_read: &'static str,
    /// Passes that cut.
    pub passes: usize,
    /// Of them, those held to the way it is asked to cut: none where it is
    /// asked no one way; not those laid back and forth.
    pub held: usize,
    /// Of those, the ones mostly the way not asked (CC244).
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

/// A program that resumes a setup partway, as `job --from-operation`
/// wrote it ([decision 0124](../../../../../docs/decisions/0124-resuming-a-program.md)).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResumedReport {
    /// The setup.
    pub setup: String,
    /// The NC program it is of: `null` where none writes the setup on the
    /// machine, and it is of the one program the default post writes.
    pub output: Option<String>,
    /// The operation it resumes, by name.
    pub operation: String,
    /// The operation's place in its setup, from 1.
    pub operation_number: usize,
    /// The move it was asked to resume at, as camcraft counts them: 0 is
    /// the move to the operation's start.
    pub asked_move: usize,
    /// The move it resumes at: the one asked, or before it where that is
    /// in a hole, a plunge, a ramp or a helix, at the start of it.
    pub from_move: usize,
    /// The file written, as [`FileReport::path`] gives one.
    pub path: String,
    /// The file it resumes, as posting names it.
    pub resumes: String,
    /// The files to run after it, as posting names them: those of the
    /// setup after the one it resumes, where there is more than one.
    pub then: Vec<String>,
    /// Its lines.
    pub lines: u64,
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
    /// Each file an earlier posting of it wrote that this one did not,
    /// removed, its path as [`FileReport::path`] gives one.
    pub removed: Vec<String>,
    /// Where it stands once the command is done, by the job and by the
    /// files the job records writing ([`crate::posting::fingerprint::Standing`]);
    /// `null` for `camcraft post`'s, which is no job's.
    pub standing: Option<Stands>,
    /// Each file the job records it writing that is not as it wrote it;
    /// empty where each is, or none is recorded.
    pub not_as_posted: Vec<FileStanding>,
}

/// Where an NC program stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stands {
    /// No setup it writes has been posted by it.
    NotPosted,
    /// Every setup it writes is as it was posted, and each file recorded is
    /// as written.
    Current,
    /// A setup it writes has changed since it was posted, or was not.
    OutOfDate,
    /// The job is as it was posted, but a file recorded is missing, holds
    /// something else or cannot be read: see `not_as_posted`.
    NotAsPosted,
    /// Whether it is as posted cannot be told: a file it is made from could
    /// not be read.
    NotKnown,
}

/// A file a job records writing that is not as it wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileStanding {
    /// Where, as [`FileReport::path`] gives one.
    pub path: String,
    /// How it is.
    pub state: FileState,
}

/// How a file a job records writing is, where it is not as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileState {
    /// Not there.
    Missing,
    /// There, holding something else than was written.
    Changed,
    /// There, and it cannot be read.
    Unreadable,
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

/// A model the command loaded, and what it measures for choosing a tool
/// ([decision 0100](../../../../../docs/decisions/0100-a-models-measures.md)).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelReport {
    /// Its name in the job; `model` for `post`'s.
    pub model: String,
    /// Its measures, seen from above as its job reads its file, its points
    /// in the model's own frame, not a setup's; `null` for a model with
    /// nothing to measure.
    pub measures: Option<MeasuresReport>,
}

/// A model's measures, seen from above.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeasuresReport {
    /// Whether its corners and holes were read from exact faces; `false`
    /// where they are estimated from its triangles, as an STL's are.
    pub exact: bool,
    /// Inside corners between walls, round the tool's axis.
    pub wall_corners: CornersReport,
    /// Inside corners at the foot of a wall, between it and the floor.
    pub foot_corners: CornersReport,
    /// Hollow curves that are no wall's foot, as a bowl's side.
    pub hollows: CurvesReport,
    /// Its holes.
    pub holes: HolesReport,
    /// Its pockets.
    pub pockets: PocketsReport,
    /// How far its lowest point seen from above is below its top.
    pub below_top_mm: f64,
}

/// Inside corners of one kind a tool from above can reach.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CornersReport {
    /// The smallest round one's radius; `null` where none is round.
    pub smallest_radius_mm: Option<f64>,
    /// A point on it.
    pub smallest_at: Option<Point>,
    /// How many have that radius.
    pub smallest_count: u32,
    /// How many are round.
    pub round: u32,
    /// How many are sharp.
    pub sharp: u32,
    /// A point on one sharp one; `null` where none is.
    pub sharp_at: Option<Point>,
}

/// Hollow curves that are no corner: the largest round end that fits them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CurvesReport {
    /// The tightest one's radius; `null` where there is none.
    pub smallest_radius_mm: Option<f64>,
    /// A point on it.
    pub smallest_at: Option<Point>,
    /// How many there are.
    pub count: u32,
}

/// A model's holes, their axes up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct HolesReport {
    /// The smallest one's diameter; `null` where there is none.
    pub smallest_diameter_mm: Option<f64>,
    /// The middle of its top.
    pub smallest_at: Option<Point>,
    /// Whether it goes through the model.
    pub smallest_through: Option<bool>,
    /// How many holes.
    pub count: u32,
    /// How many go through.
    pub through: u32,
}

/// A model's pockets: where water poured on it from above would stand.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PocketsReport {
    /// The deepest one's depth, from its rim, where it would overflow, to its
    /// lowest point; `null` where there is none.
    pub deepest_mm: Option<f64>,
    /// How wide it is: the widest circle that fits in its deeper half.
    pub width_mm: Option<f64>,
    /// Its lowest point.
    pub deepest_at: Option<Point>,
    /// How many pockets.
    pub count: u32,
    /// The grid they were found on.
    pub pitch_mm: f64,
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
