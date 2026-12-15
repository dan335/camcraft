//! What a run produced: each operation's paths and reports, and the setup's
//! material, verified.

use std::sync::Arc;

use camcraft_geom::mesh::Aabb;
use camcraft_sim::stock::{LeftoverPlace, PackedStock, PartSurface, SimReport, VerifyReport};

use crate::cutter::assembly::{Assembly, PieceKind};
use glam::DVec2;

use super::Planned;
use crate::job::{Coolant, HeightContext, Resolved, SpindleDirection};
use crate::load::Engagement;
use crate::load::plunges::Plunges;
use crate::path::linker::LinkReport;
use crate::path::toolpath::Toolpath;
use crate::setup::Placed;
use crate::strategy::adaptive::AdaptiveReport;
use crate::strategy::chamfer::ChamferReport;
use crate::strategy::drilling::DrillReport;
use crate::strategy::engrave::EngraveReport;
use crate::strategy::flat::FlatReport;
use crate::strategy::grain_finish::GrainFinishReport;
use crate::strategy::lay::LayReport;
use crate::strategy::morph::MorphedSpiralReport;
use crate::strategy::morph_curves::MorphCurvesReport;
use crate::strategy::pencil::PencilReport;
use crate::strategy::planar::PlanarReport;
use crate::strategy::pocket_clearing::ClearingReport;
use crate::strategy::projected::ProjectReport;
use crate::strategy::ramp::RampReport;
use crate::strategy::round::RoundReport;
use crate::strategy::scallop::ScallopReport;
use crate::strategy::slot::SlotReport;
use crate::strategy::spiral_3d::Spiral3dReport;
use crate::strategy::thread::ThreadReport;
use crate::strategy::trace::TraceReport;
use crate::strategy::waterline::WaterlineReport;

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
    /// to, where it read any ([`crate::path::walls`]): contour finishing's,
    /// a profile's and a 2D chamfer's, with *Use grain direction* on.
    pub fn walls(&self) -> Option<crate::path::walls::WallCount> {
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
    /// Whether it has paths: worked out now, linked again, or kept from
    /// before.
    pub fn has_paths(self) -> bool {
        matches!(self, Made::Generated | Made::Relinked | Made::Kept)
    }
}

/// What a run is to do with one operation: the less there is to do, the more
/// of what an earlier run made is used.
#[derive(Debug, Clone)]
pub enum Plan {
    /// Work it out.
    Generate,
    /// Link again, over the material as this run leaves it, the passes an
    /// earlier run worked out ([`OperationResult::planned`]): what the
    /// operation, its tool and the part were then, they are now; and, for a
    /// strategy that clears what the operations before it left
    /// ([`Uses::rest`](crate::job::Uses::rest)), those operations too.
    Relink(Arc<Planned>),
    /// Keep what an earlier run made of it, unchanged since.
    Keep(Box<Kept>),
    /// Leave it out.
    Skip,
}

/// An operation an earlier run made, for a run to keep.
#[derive(Debug, Clone)]
pub struct Kept {
    /// What it made of it.
    pub result: OperationResult,
    /// The material as it left it, where it is known: put back as it was
    /// rather than cut again, where everything before it is kept too and the
    /// material is on the same grid.
    pub after: Option<Arc<PackedStock>>,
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
    /// Tool number, for the post.
    pub tool_number: u32,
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
    pub smoothing: Option<crate::path::fit::FitReport>,
    /// What feed optimisation did, where it was asked for.
    pub corners: Option<crate::path::corners::CornerReport>,
    /// What easing its feeds against the grain did, where *Use grain
    /// direction* is on and the stock gives a grain ([`crate::path::grain`]).
    pub grain_eased: Option<crate::path::grain::Eased>,
    /// What turning its stretches cut conventional against the grain to
    /// climb did, where it cuts both ways, *Use grain direction* is on and
    /// the stock gives a grain ([`crate::path::grain::ways`]).
    pub grain_ways: Option<crate::path::grain::ways::Ways>,
    /// The clearance height, resolved: where the tool arrives and leaves, and
    /// where a drilling cycle crosses between holes; raised, where the setup
    /// has fixtures, to every fixture's top and its clearance, if that is
    /// higher. Between cuts it flies over the material by the safe distance
    /// (or at the retract height, with a full retraction), never lower than
    /// the operation's clearance height where the material is unknown, and
    /// over any fixture in its way.
    pub clearance_z: f64,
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
    /// ([`crate::load`]): what the chip each tooth takes is worked out from.
    /// `None` where it was not cut.
    pub engagement: Option<Arc<Engagement>>,
    /// Which of its moves went straight down into material, read as the
    /// path was cut into it ([`crate::load::plunges`]): only where its tool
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
    /// [`Operation::resolve`]: crate::job::Operation::resolve
    pub resolved: Option<Resolved>,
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
    /// Tolerance the comparison allowed.
    pub verify_budget: f64,
    /// Material further above the part than this, in millimetres, was
    /// counted as left over ([`super::leftover_limit`]): what anything
    /// drawing the material classifies it by.
    pub leftover_limit: f64,
    /// Each block of stock.
    pub stocks: Vec<Aabb>,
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
    /// How many threads the run worked on: every operation's work was found,
    /// from inside it, to be on them.
    pub threads: usize,
    /// The setups whose material it started from, by name, in the order
    /// they ran, the one it names last ([`Job::starts`](crate::job::Job::starts)):
    /// the first of its keyframes is carried from what they left. Empty for
    /// one that started from fresh blocks.
    pub started_from: Vec<String>,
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
    /// The material when its last operation was done: its last keyframe,
    /// shared, not copied.
    pub material: Arc<PackedStock>,
}

impl SetupResult {
    /// What it left, for a setup that starts from it: its last keyframe,
    /// its places and its blocks. `None` for a result with no keyframes,
    /// which no run gives.
    pub fn left(&self) -> Option<Left> {
        Some(Left {
            setup: self.setup.clone(),
            places: self.places.clone(),
            blocks: self.stocks.clone(),
            material: Arc::clone(self.keyframes.last()?),
        })
    }

    /// Whether the whole setup verified.
    pub fn is_clean(&self) -> bool {
        self.verify.is_clean() && self.operations.iter().all(OperationResult::is_clean)
    }

    /// Everything worth a person's attention, across every operation.
    pub fn warnings(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .operations
            .iter()
            .flat_map(|o| o.warnings.iter().map(|w| format!("{}: {w}", o.name)))
            .collect();
        if self.verify.gouged > 0 {
            out.push(format!(
                "finished stock is below the part in {} column(s), deepest {:.3} mm \
                 against a {:.3} mm budget",
                self.verify.gouged, self.verify.deepest_gouge_mm, self.verify_budget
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
    },
}
