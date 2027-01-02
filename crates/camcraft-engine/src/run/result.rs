//! What a run produced: each operation's paths and reports, and the setup's
//! material, verified.

use std::borrow::Cow;
use std::sync::Arc;

use camcraft_geom::mesh::Aabb;
use camcraft_sim::stock::{
    LeftoverPlace, Openings, PackedStock, PartSurface, SimReport, VerifyReport,
};

use camcraft_job::{Coolant, HeightContext, Job, Resolved, Setup, SpindleDirection};
use camcraft_strategy::adaptive::AdaptiveReport;
use camcraft_strategy::chamfer::ChamferReport;
use camcraft_strategy::engrave::EngraveReport;
use camcraft_strategy::flat::FlatReport;
use camcraft_strategy::grain_finish::GrainFinishReport;
use camcraft_strategy::lay::LayReport;
use camcraft_strategy::morph::MorphedSpiralReport;
use camcraft_strategy::morph_curves::MorphCurvesReport;
use camcraft_strategy::pencil::PencilReport;
use camcraft_strategy::planar::PlanarReport;
use camcraft_strategy::pocket_clearing::ClearingReport;
use camcraft_strategy::projected::ProjectReport;
use camcraft_strategy::ramp::RampReport;
use camcraft_strategy::round::RoundReport;
use camcraft_strategy::scallop::ScallopReport;
use camcraft_strategy::slot::SlotReport;
use camcraft_strategy::spiral_3d::Spiral3dReport;
use camcraft_strategy::thread::ThreadReport;
use camcraft_strategy::trace::TraceReport;
use camcraft_strategy::waterline::WaterlineReport;
use camcraft_toolpath::cutter::assembly::{Assembly, PieceKind};
use camcraft_toolpath::keep::{Keep, Key};
use camcraft_toolpath::load::Engagement;
use camcraft_toolpath::load::plunges::Plunges;
use camcraft_toolpath::path::drilling::DrillReport;
use camcraft_toolpath::path::linker::LinkReport;
use camcraft_toolpath::path::toolpath::Toolpath;
use glam::DVec2;

use super::Planned;
use crate::setup::Placed;

/// What a strategy reported, in its own terms.
///
/// Carried through rather than flattened into warnings, so that anything looking
/// at a result -- the app, the command line and the tests alike -- sees the same
/// numbers the run did.
#[derive(Debug, Clone, PartialEq)]
pub enum StrategyDetail {
    /// Raster finishing.
    Parallel(LayReport),
    /// Scallop finishing.
    Scallop(ScallopReport),
    /// 3D spiral finishing.
    Spiral3d(Spiral3dReport),
    /// Grain finishing: lines along the grain and a 3D spiral round each
    /// steep ring.
    GrainFinish(GrainFinishReport),
    /// Contour finishing: a waterline.
    Contour(WaterlineReport),
    /// Ramp finishing: down each wall without stopping.
    Ramp(RampReport),
    /// Pencil finishing: along where the tool touches the part twice.
    Pencil(PencilReport),
    /// Project finishing: picked curves dropped onto the part.
    Project(ProjectReport),
    /// Morph finishing: passes between two picked curves, dropped onto the
    /// part.
    Morph(MorphCurvesReport),
    /// Flat finishing.
    Flat(FlatReport),
    /// Spiral finishing.
    Spiral(ProjectReport),
    /// Radial finishing.
    Radial(ProjectReport),
    /// Morphed spiral finishing.
    MorphedSpiral(MorphedSpiralReport),
    /// Z-level clearing.
    PocketClearing(ClearingReport),
    /// Adaptive clearing.
    Adaptive(AdaptiveReport),
    /// A 2D profile.
    Profile(PlanarReport),
    /// A 2D pocket.
    Pocket(PlanarReport),
    /// Facing.
    Face(PlanarReport),
    /// Drilling.
    Drill(DrillReport),
    /// Bore.
    Bore(RoundReport),
    /// Circular.
    Circular(RoundReport),
    /// Thread.
    Thread(ThreadReport),
    /// Slot.
    Slot(SlotReport),
    /// Trace.
    Trace(TraceReport),
    /// 2D chamfer.
    Chamfer2d(ChamferReport),
    /// Engraving.
    Engrave(EngraveReport),
    /// 2D adaptive clearing.
    Adaptive2d(AdaptiveReport),
}

impl StrategyDetail {
    /// What reading its closed passes round walls against the grain came
    /// to, where it read any ([`camcraft_toolpath::path::walls`]): contour finishing's,
    /// a profile's and a 2D chamfer's, with *Use grain direction* on.
    pub fn walls(&self) -> Option<camcraft_toolpath::path::walls::WallCount> {
        let count = match self {
            Self::Contour(r) => r.walls,
            Self::Profile(r) => r.walls,
            Self::Chamfer2d(r) => r.walls,
            _ => return None,
        };
        (count.passes > 0).then_some(count)
    }
}

/// How an operation's paths came to be in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// Worked out in this run.
    Generated,
    /// Its strategy's own paths kept from an earlier run, for what they are
    /// made from (decision 0127), and its passes worked out again from them
    /// and linked over this run's material: what changed since reaches only
    /// its passes and after.
    Replanned,
    /// Its passes kept from an earlier run, and linked again over this run's
    /// material: the operation and the part as they were, and the material
    /// before it not.
    Relinked,
    /// Kept from an earlier run, as it was, and cut again into this run's
    /// material.
    Kept,
    /// Not worked out: no paths, and it cuts nothing.
    Skipped,
    /// Turned off in the job: no paths, cuts nothing, and is not posted.
    Disabled,
}

impl Made {
    /// Whether it has paths: worked out now, from its paths, or linked
    /// again, or kept from before.
    pub fn has_paths(self) -> bool {
        matches!(
            self,
            Made::Generated | Made::Replanned | Made::Relinked | Made::Kept
        )
    }
}

/// What a run is to do with one operation: the less there is to do, the more
/// of what an earlier run made is used.
#[derive(Debug, Clone)]
pub enum Plan {
    /// Work it out, keeping nothing of the work.
    Generate,
    /// Work it out, each stage of the work asked of a keep by its key and
    /// made only where the keep does not hold it ([`Stages`]).
    Make(Stages),
    /// Link again, over the material as this run leaves it, the passes an
    /// earlier run worked out ([`OperationResult::planned`]): what the
    /// operation, its tool and the part were then, they are now; and, for a
    /// strategy that clears what the operations before it left
    /// ([`Uses::rest`](camcraft_job::Uses::rest)), those operations too.
    ///
    /// With the keep its cut is asked of, where one is given ([`Stages`]).
    Relink(Arc<Planned>, Option<Stages>),
    /// Keep what an earlier run made of it, unchanged since.
    Keep(Box<Kept>),
    /// Leave it out.
    Skip,
}

impl Plan {
    /// Whether the run works the operation out.
    pub fn makes(&self) -> bool {
        matches!(self, Plan::Generate | Plan::Make(_))
    }

    /// The keep its stages are kept in and their keys, where it gives them.
    pub fn stages(&self) -> Option<&Stages> {
        match self {
            Plan::Make(stages) => Some(stages),
            Plan::Relink(_, stages) => stages.as_ref(),
            _ => None,
        }
    }
}

/// Where the stages of an operation's work are kept, and the key of each
/// ([decision 0127]): what it cuts, its strategy's own paths, and its passes
/// ready to link. Each key is written from everything its stage is made
/// from, by whoever plans the run; the run only asks. The last stage, its
/// passes linked and cut into the stock, is kept there too, by a key the run
/// writes itself, from where the tool goes ([decision 0131]).
///
/// [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md
/// [decision 0131]: ../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md
#[derive(Debug, Clone)]
pub struct Stages {
    /// What keeps them, and what the setup's world keeps its answers in.
    pub keep: Arc<Keep>,
    /// The ground the setup's world stands on: what shapes the part every
    /// operation meets.
    pub world: Key,
    /// What it cuts.
    pub target: Key,
    /// Its strategy's own paths.
    pub paths: Key,
    /// Its passes, ready to link.
    pub passes: Key,
}

/// An operation an earlier run made, for a run to keep.
#[derive(Debug, Clone)]
pub struct Kept {
    /// What it made of it.
    pub result: OperationResult,
    /// The material it was cut into and what it left of it, where they are
    /// known ([`SetupResult::between`]): put back as it left it rather than
    /// cut again, where the material before it is the same.
    pub between: Option<Between>,
}

/// The material before an operation, by what it is called, and after it.
#[derive(Debug, Clone)]
pub struct Between {
    /// What the material it was cut into is called ([`SetupResult::named`]).
    pub before: Key,
    /// What the material it left is called.
    pub after_named: Key,
    /// The material it left.
    pub after: Arc<PackedStock>,
}

impl camcraft_toolpath::keep::Kept for Kept {
    /// Its moves and the material after it, beside its own size: what it
    /// shares with the run that made it is counted, as the keep cannot tell
    /// what is shared.
    fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.result.path.len()
                * std::mem::size_of::<camcraft_toolpath::path::toolpath::Move>()
            + self.between.as_ref().map_or(0, |b| b.after.bytes())
    }
}

/// What one operation produced.
#[derive(Debug, Clone)]
pub struct OperationResult {
    /// The operation's name.
    pub name: String,
    /// Which strategy produced it, for the program's section comment.
    pub strategy: &'static str,
    /// The machinable path: shared, by what draws it, replays it and rests
    /// against it, rather than copied.
    pub path: Arc<Toolpath>,
    /// Spindle speed.
    pub rpm: u32,
    /// Tool description.
    pub tool_comment: String,
    /// Which way the spindle turns.
    pub spindle: SpindleDirection,
    /// Coolant while cutting.
    pub coolant: Coolant,
    /// What the simulator saw while this operation ran.
    pub sim: SimReport,
    /// Cutting passes produced.
    pub passes: u64,
    /// Inter-pass travel removed by reordering, as a fraction.
    pub travel_saved: f64,
    /// What the strategy reported.
    pub detail: StrategyDetail,
    /// What linking did.
    pub links: LinkReport,
    /// What smoothing did, where it was asked for.
    pub smoothing: Option<camcraft_toolpath::path::fit::FitReport>,
    /// What feed optimisation did, where it was asked for.
    pub corners: Option<camcraft_toolpath::path::corners::CornerReport>,
    /// What easing its feeds against the grain did, where *Use grain
    /// direction* is on and the stock gives a grain ([`camcraft_toolpath::path::grain`]).
    pub grain_eased: Option<camcraft_toolpath::path::grain::Eased>,
    /// What turning its stretches cut conventional against the grain to
    /// climb did, where it cuts both ways, *Use grain direction* is on and
    /// the stock gives a grain ([`camcraft_toolpath::path::grain::ways`]).
    pub grain_ways: Option<camcraft_toolpath::path::grain::ways::Ways>,
    /// The clearance height, resolved: where the tool arrives and leaves, and
    /// where a drilling cycle crosses between holes; raised, where that is
    /// higher, to the stock's top as it stood before the operation and the
    /// safe distance over it ([`stood_z`](Self::stood_z)), and, where the
    /// setup has fixtures, to every fixture's top and its clearance. Between
    /// cuts it flies over the stock by the safe distance (or at the
    /// retract height, with a full retraction), never lower than the
    /// operation's clearance height where the stock is unknown, and over
    /// any fixture in its way.
    pub clearance_z: f64,
    /// The highest the stock stood anywhere as the operation started: what
    /// its program comes to its first cut and leaves its last above, since
    /// where it goes across from and to there is not known (CC106). `None`
    /// where it was not cut, or no stock stood.
    pub stood_z: Option<f64>,
    /// Continuous cutting descents steeper than [`PLUNGE_RATIO`](super::PLUNGE_RATIO).
    pub steep_cut_descents: u64,
    /// Deepest of those, in millimetres.
    pub deepest_cut_descent_mm: f64,
    /// How deep a steep descent may be before it is a plunge, in millimetres: the
    /// operation's `max_cut_step`.
    pub max_cut_step: f64,
    /// Anything the caller should look at.
    pub warnings: Vec<String>,
    /// How its paths came to be in this run.
    pub made: Made,
    /// Its passes as worked out, before they were linked: for a later run to
    /// link again ([`Plan::Relink`]). `None` where it was not worked out.
    pub planned: Option<Arc<Planned>>,
    /// The whole tool it cut with, shank and holder or spindle nose and all,
    /// as it was checked: `None` where it was not cut.
    pub assembly: Option<Assembly>,
    /// Where the tool's shank, holder or the spindle's nose met the material
    /// ([decision 0021]): the moves, in order.
    ///
    /// [decision 0021]: ../../../../docs/decisions/0021-shank-and-holder.md
    pub contacts: Vec<Contact>,
    /// What of the tool was in material along each move, as the simulator
    /// read it while cutting the path into the material
    /// ([`camcraft_toolpath::load`]): what the chip each tooth takes is worked out from.
    /// `None` where it was not cut.
    pub engagement: Option<Arc<Engagement>>,
    /// Which of its moves went straight down into material, read as the
    /// path was cut into it ([`camcraft_toolpath::load::plunges`]): only where its tool
    /// says it does not cut at its centre, `None` elsewhere and where it was
    /// not cut.
    pub plunges: Option<Arc<Plunges>>,
    /// What the setup's fixtures made it leave ([decision 0080]): one for
    /// each fixture that did, in the setup's order; none where none did.
    ///
    /// [decision 0080]: ../../../../docs/decisions/0080-fixtures.md
    pub fixtures: Vec<LeftBy>,
    /// Every value its run used, as it resolved them for its tool on the
    /// machine it was generated for ([`Operation::resolve`]): what a check or
    /// a figure of it reads, rather than the operation's settings and its own
    /// copy of their rules. `None` where it names no tool the job has.
    ///
    /// [`Operation::resolve`]: camcraft_job::Operation::resolve
    pub resolved: Option<Resolved>,
}

/// What a setup's tabs hold when it is cut ([`camcraft_toolpath::path::tabs`],
/// [decision 0120]).
///
/// [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md
#[derive(Debug, Clone, PartialEq)]
pub struct TabsHeld {
    /// Each tab, outline by outline round the part.
    pub tabs: Vec<TabHeld>,
    /// How many of the outlines that were to have tabs were too short for
    /// any.
    pub too_short: u64,
}

/// What one tab holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabHeld {
    /// Where the least of it is left across the cut that frees the part, seen
    /// from above: its middle, where no place holds less.
    pub at: [f64; 2],
    /// The height asked of it, from the stock's bottom, in millimetres.
    pub asked: f64,
    /// How much stock stands there above the stock's bottom and under its
    /// top, a mean over its width, in the stock as the setup leaves it, in
    /// millimetres.
    pub held: f64,
}

/// What one of a setup's fixtures made an operation leave
/// ([decision 0080]): the material itself stands in the simulation.
///
/// [decision 0080]: ../../../../docs/decisions/0080-fixtures.md
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeftBy {
    /// Which fixture, by its place in the setup's order.
    pub fixture: usize,
    /// Its name.
    pub name: String,
    /// Whether a clearing went round it: its region at a level took
    /// something out of where the clearing would have gone.
    pub went_round: bool,
    /// How long a stretch of passes was cut out where they would have
    /// brought the tool within its clearance, in millimetres.
    pub left_out: f64,
    /// The features it kept from being cut, each not cut at all.
    pub skipped: Vec<Skipped>,
}

impl LeftBy {
    /// Whether it made the operation leave anything.
    pub fn left_anything(&self) -> bool {
        self.went_round || self.left_out > 0.0 || !self.skipped.is_empty()
    }
}

/// A feature a fixture kept an operation from cutting whole, so not cut at
/// all: a hole, a round wall, a slot, a shape engraved or a chamfer round a
/// hole.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    /// What it is, in words: `"hole"`, `"round wall"`, `"boss"`, `"slot"`,
    /// `"shape"` or `"chamfer round a hole"`.
    pub what: &'static str,
    /// Where it is, seen from above: a hole's or a round wall's axis, where
    /// a slot, a shape or a chamfer starts.
    pub at: [f64; 2],
}

/// A move where a part of the tool that does not cut met the material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// The move, by its place in the operation's path.
    pub at: usize,
    /// What met it.
    pub piece: PieceKind,
    /// How far into the material it would have gone, in millimetres: how much
    /// higher it would have had to be.
    pub depth: f64,
}

impl OperationResult {
    /// How far the tool would have to stick out of its holder, or the
    /// spindle's nose, for neither to meet the material, where either did:
    /// as it is, raised by the deepest they went in.
    pub fn stickout_needed(&self) -> Option<f64> {
        let a = self.assembly.as_ref()?;
        self.contacts
            .iter()
            .filter(|c| !c.piece.is_shank())
            .map(|c| c.depth)
            .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))))
            .map(|d| a.stickout + d)
    }
}

impl OperationResult {
    /// Whether this operation is safe to run as it stands.
    ///
    /// A plunge at cutting feed is as unsafe as a rapid through material, so a
    /// steep descent deeper than the allowance fails the operation, not just warns.
    pub fn is_clean(&self) -> bool {
        self.sim.is_clean()
            && !self.path.has_unplanned_links()
            && self.deepest_cut_descent_mm <= self.max_cut_step
            && self.contacts.is_empty()
    }
}

/// What one setup produced. Everything in it is in the setup's frame.
#[derive(Debug, Clone)]
pub struct SetupResult {
    /// Which setup.
    pub setup: String,
    /// Its places, in order: each its layout, how that layout's coordinates
    /// became the setup's, and which of its blocks are the place's.
    pub places: Vec<Placed>,
    /// Each operation, in order.
    pub operations: Vec<OperationResult>,
    /// The part the setup was supposed to produce, shared with whatever replays
    /// the run.
    pub part: Arc<PartSurface>,
    /// How the finished stock compares with the part.
    pub verify: VerifyReport,
    /// Where it leaves material well above the part, place by place, the
    /// largest first ([`camcraft_sim::stock::Stock::leftover_places`]).
    pub leftover: Vec<LeftoverPlace>,
    /// Where the part has an opening no tool of the setup, or of the setups
    /// it starts from, fits into ([`PartSurface::openings`]): `None` where
    /// another setup starts from it, which is asked instead, or none of them
    /// has a tool that cuts sideways.
    pub openings: Option<Arc<Openings>>,
    /// Where it leaves stock standing in those openings, more than
    /// `leftover_limit` above the part's bottom, place by place, the largest
    /// first ([`camcraft_sim::stock::Stock::left_in`]).
    pub opened: Vec<LeftoverPlace>,
    /// Tolerance the comparison allowed.
    pub verify_budget: f64,
    /// Material further above the part than this, in millimetres, was
    /// counted as left over ([`super::leftover_limit`]): what anything
    /// drawing the material classifies it by.
    pub leftover_limit: f64,
    /// Each block of stock as it was bought, place by place: what the
    /// simulator lays, and what a setup started from it carries.
    pub stocks: Vec<Aabb>,
    /// Each block as it stands when the setup starts, in the order of
    /// [`SetupResult::stocks`] ([`Prepared::standing`](crate::setup::Prepared::standing)):
    /// in a setup that starts from others, the box round what they left of
    /// it, `None` where they left nothing; else the block itself. What its
    /// heights and work zero are measured on (decision 0108).
    pub standing: Vec<Option<Aabb>>,
    /// What stood of the stock at each keyframe, one for each
    /// ([`SetupResult::keyframes`]): what a program starting there says of
    /// its work zero.
    pub stood: Vec<Stood>,
    /// Footprint of all the stock in XY, lower corner.
    pub stock_min: DVec2,
    /// Footprint of all the stock in XY, upper corner.
    pub stock_max: DVec2,
    /// The heights symbolic references resolved against.
    pub heights: HeightContext,
    /// The material before the first operation, then after each: one more than
    /// there are operations, the last being the finished material. The keyframes a replay
    /// starts from, packed (a full sheet's raw heights are hundreds of megabytes,
    /// and machined material packs small) and shared with it rather than copied.
    pub keyframes: Vec<Arc<PackedStock>>,
    /// What the material at each keyframe is called, one for each: a key of
    /// what made it, the blocks or the setups it started from and each path
    /// cut into it with its tool ([decision 0131]). Two materials of one
    /// name are the same bit for bit.
    ///
    /// [decision 0131]: ../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md
    pub named: Vec<Key>,
    /// How many threads the run worked on: every operation's work was found,
    /// from inside it, to be on them.
    pub threads: usize,
    /// The setups whose material it started from, by name, in the order
    /// they ran, the one it names last ([`Job::starts`](camcraft_job::Job::starts)):
    /// the first of its keyframes is carried from what they left. Empty for
    /// one that started from fresh blocks.
    pub started_from: Vec<String>,
    /// What the tabs its layouts ask for hold, in the stock as it leaves it
    /// ([decision 0120]): `None` where none ask for any.
    ///
    /// [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md
    pub tabs: Option<TabsHeld>,
    /// What it cut loose that nothing held, and the fixtures it found
    /// standing over stock cut away, read before its first operation and
    /// after each ([decision 0123]).
    ///
    /// [decision 0123]: ../../../../docs/decisions/0123-workholding-checks.md
    pub workholding: super::Workholding,
    /// The order its operations were cut in, each by its place in the
    /// setup, where the setup groups them by tool and that moved any
    /// ([`Setup::group_by_tool`], [decision 0122]); empty where they were
    /// cut as listed. Where it is not empty, [`SetupResult::operations`],
    /// its keyframes and what stood are in the order cut, as
    /// [`SetupResult::as_cut`] lists the setup's operations.
    ///
    /// [decision 0122]: ../../../../docs/decisions/0122-group-operations-by-tool.md
    pub order: Vec<usize>,
}

/// What a setup left: its material when it was done, with what a later
/// setup that starts from it needs to read it, in that setup's own frame
/// ([`SetupResult::left`]).
#[derive(Debug, Clone)]
pub struct Left {
    /// Which setup, by name.
    pub setup: String,
    /// Its places, in order, as [`SetupResult::places`].
    pub places: Vec<Placed>,
    /// Each of its blocks of stock, fresh, in its frame, place by place.
    pub blocks: Vec<Aabb>,
    /// Each of them as it was left, in the same order: the box round its
    /// material, in its frame, `None` where nothing is left of it
    /// ([`Stood::blocks`]).
    pub stood: Vec<Option<Aabb>>,
    /// The material when its last operation was done: its last keyframe,
    /// shared, not copied.
    pub material: Arc<PackedStock>,
    /// What it is called ([`SetupResult::named`]).
    pub named: Key,
}

/// What stood of a setup's stock at one of its keyframes (decision 0108):
/// each block's material, and how much of the top the setup started with.
#[derive(Debug, Clone, PartialEq)]
pub struct Stood {
    /// Each block's material, in the order of [`SetupResult::stocks`]: the
    /// box round it in the setup's frame
    /// ([`Stock::material_within`](camcraft_sim::stock::Stock::material_within)),
    /// each of its faces where the block stood at the setup's start
    /// ([`SetupResult::standing`]) while it is within the job's tolerance of
    /// it; `None` for a block with nothing left.
    pub blocks: Vec<Option<Aabb>>,
    /// How many columns of the stock still reach the top it started with,
    /// to within the job's tolerance.
    pub top_columns: u64,
    /// Which of the corners of the box round the stock as it started still
    /// reach that top all over: front left, front right, back left, back
    /// right ([`CORNER`]).
    pub top_corners: [bool; 4],
}

/// How far into the stock from each corner, along each side, a corner of
/// its top is looked at to say whether it is still uncut, in millimetres:
/// room to touch a tool off on, or at most half the stock's width or depth.
pub const CORNER: f64 = 10.0;

/// How much of the top a setup started with still stands at a keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopStands {
    /// All of it: nothing has cut into it.
    Whole,
    /// Some of it, with which corners of the stock are still uncut
    /// ([`Stood::top_corners`]).
    Part([bool; 4]),
    /// None of it: it has been cut away.
    Gone,
}

impl Stood {
    /// How much of the top the setup started with, whose columns
    /// `start.top_columns` counts, still stands here.
    pub fn top_against(&self, start: &Stood) -> TopStands {
        if self.top_columns == 0 {
            TopStands::Gone
        } else if self.top_columns >= start.top_columns {
            TopStands::Whole
        } else {
            TopStands::Part(self.top_corners)
        }
    }

    /// The box round every block that has material, `None` where none has.
    pub fn bounds(&self) -> Option<Aabb> {
        self.blocks
            .iter()
            .flatten()
            .copied()
            .reduce(|a, b| a.union(&b))
    }
}

impl SetupResult {
    /// `setup`, the setup it is a result of, with its operations in the
    /// order they were cut ([`SetupResult::order`]): itself, where they were
    /// cut as listed. Its operations line up with
    /// [`SetupResult::operations`] place by place.
    pub fn cut_setup<'s>(&self, setup: &'s Setup) -> Cow<'s, Setup> {
        if self.order.is_empty() {
            Cow::Borrowed(setup)
        } else {
            Cow::Owned(setup.in_order(&self.order))
        }
    }

    /// `job` with the setup it is a result of, found by its name, as
    /// [`SetupResult::cut_setup`] gives it: `job` itself, where its
    /// operations were cut as listed or it has no such setup.
    pub fn as_cut<'j>(&self, job: &'j Job) -> Cow<'j, Job> {
        let found = job.setups.iter().position(|s| s.name == self.setup);
        match found {
            Some(i) if !self.order.is_empty() => {
                let mut cut = job.clone();
                if let Some(s) = cut.setups.get_mut(i) {
                    *s = s.in_order(&self.order);
                }
                Cow::Owned(cut)
            }
            _ => Cow::Borrowed(job),
        }
    }

    /// The place among [`SetupResult::operations`] of the setup's operation
    /// `index`, by its place in the setup as listed.
    pub fn place_of(&self, index: usize) -> usize {
        if self.order.is_empty() {
            index
        } else {
            self.order.iter().position(|&i| i == index).unwrap_or(index)
        }
    }

    /// The setup's operation, by its place as listed, that
    /// [`SetupResult::operations`]' `place` is of.
    pub fn listed_at(&self, place: usize) -> usize {
        self.order.get(place).copied().unwrap_or(place)
    }

    /// What it left, for a setup that starts from it: its last keyframe,
    /// its places, its blocks and what stood of them. `None` for a result
    /// with no keyframes, which no run gives.
    pub fn left(&self) -> Option<Left> {
        Some(Left {
            setup: self.setup.clone(),
            places: self.places.clone(),
            blocks: self.stocks.clone(),
            stood: self
                .stood
                .last()
                .map_or_else(|| self.standing.clone(), |s| s.blocks.clone()),
            material: Arc::clone(self.keyframes.last()?),
            named: *self.named.get(self.keyframes.len().checked_sub(1)?)?,
        })
    }

    /// The material before and after its operation `place`, by its place
    /// among [`SetupResult::operations`]: for a later run to keep it with
    /// ([`Kept`]). `None` where it has no such operation.
    pub fn between(&self, place: usize) -> Option<Between> {
        Some(Between {
            before: *self.named.get(place)?,
            after_named: *self.named.get(place + 1)?,
            after: Arc::clone(self.keyframes.get(place + 1)?),
        })
    }

    /// Each block as it stands when the setup starts, leaving out any with
    /// nothing left ([`SetupResult::standing`]).
    pub fn standing_blocks(&self) -> Vec<Aabb> {
        self.standing.iter().flatten().copied().collect()
    }

    /// Whether the whole setup verified.
    pub fn is_clean(&self) -> bool {
        self.verify.is_clean() && self.operations.iter().all(OperationResult::is_clean)
    }

    /// Everything worth a person's attention, across every operation, its
    /// lengths said in `u`.
    pub fn warnings(&self, u: camcraft_job::say::Lengths) -> Vec<String> {
        let mut out: Vec<String> = self
            .operations
            .iter()
            .flat_map(|o| o.warnings.iter().map(|w| format!("{}: {w}", o.name)))
            .collect();
        if self.verify.gouged > 0 {
            out.push(format!(
                "The program cuts into the model, up to {} deep where {} is allowed, at {}.",
                u.len(self.verify.deepest_gouge_mm, 3),
                u.len(self.verify_budget, 3),
                camcraft_job::say::many(self.verify.gouged, "point", "points")
            ));
        }
        out
    }
}

/// Where a run has got to, as it goes: what it has started on. Operations'
/// passes are worked out at once, so several may be under way together;
/// they are cut into the material one after another, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Laying the models and stock out in the setup's frame.
    Preparing,
    /// Working out operation `i`'s passes, from 0.
    Operation(usize),
    /// Linking operation `i`'s passes over the material the ones before it
    /// left, and cutting them into it.
    Cutting(usize),
    /// Measuring the finished material against the part.
    Verifying,
    /// Running the setup's checks on what it made.
    Checking,
}

/// What a run tells as it goes.
#[derive(Debug, Clone, Copy)]
pub enum Progress<'a> {
    /// It has started on a [`Stage`].
    Stage(Stage),
    /// The setup's material and part are laid out: a result with all a
    /// result holds but its operations, which come as each is made, and its
    /// verification, which comes at the end.
    Begun(&'a SetupResult),
    /// Operation `index` is done with, made, kept or left out, and this is
    /// the material after it.
    Made {
        /// Which operation, from 0.
        index: usize,
        /// What it is.
        op: &'a OperationResult,
        /// The material after it.
        after: &'a Arc<PackedStock>,
        /// What that stock is called ([`SetupResult::named`]).
        named: Key,
        /// What stood of the stock after it.
        stood: &'a Stood,
    },
}
