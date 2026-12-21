//! Running one operation: its strategy's paths, ordered, linked over the material
//! as it stands, and cut into it.

use std::sync::Arc;

use crate::say::{Lengths, many};

use camcraft_geom::contour::Region;
use camcraft_geom::timer::Timer;
use camcraft_sim::stock::{Guard, SimReport, Stock};
use glam::{DVec2, DVec3, dvec2};

use super::error::in_op;
use super::{
    Contact, LeftBy, Made, OperationResult, PLUNGE_RATIO, RunError, Skipped, StrategyDetail,
};
use crate::control::Watch;
use crate::cutter::allowance::{Allowance, EffectiveTool};
use crate::cutter::assembly::{Assembly, Body};
use crate::cutter::surfaces::{PartSurfaces, Seat};
use crate::cutter::tool::{ToolError, ToolProfile};
use crate::fixtures::{ClearOfFixtures, Fixtures, Held as FixturesHeld};
use crate::job::{
    Compensation, ContourOrder, CutDirection, Depths, Entry, FaceDirection, HeightContext,
    HolderMode, Job, KeepsClear, Links, Machine, Operation, Own, PassOrder, Passes, Pecks, Picks,
    ProjectDirection, RadialDirection, Resolved, Retraction, Selection, StrategySpec, ToolSpec,
};
use crate::load::plunges::PlungeWatch;
use crate::load::{GrainReading, Grains, Reading, Recorder, THINNEST};
use crate::path::avoid::machined_only;
use crate::path::corners::{CornerParams, CornerReport, slow_corners};
use crate::path::fit::{FitReport, fit_arcs};
use crate::path::grain::ways::{Ways, WaysParams, ways};
use crate::path::grain::{EaseParams, Eased, ease};
use crate::path::held::{
    Clear, HeldClearance, HeldDrop, clear_of_fixtures, keep_clear, skip_unreached,
};
use crate::path::linker::{
    BetweenParts, ClearanceField, EntryKind, LinkParams, LinkReport, Material, Parts, Ramp,
    StayDown, Surface, cells_under, highest_under, link_watched,
};
use crate::path::ordering::{OrderReport, by_groups, nearer_ends, order_passes};
use crate::path::simadapt::{sim_moves, sim_moves_of};
use crate::path::tabs::{LiftParams, lift_over};
use crate::path::tangent::fit_tangent_arcs;
use crate::path::toolpath::{Lay, Move, MoveRole, Toolpath};
use crate::path::trim::within_heights;
use crate::path::walls::WallGrain;
use crate::setup::features::{Chain, FeatureError, Picking, picked_chains};
use crate::setup::{Bodies, Level, Prepared};
use crate::strategy::adaptive::rest::Earlier;
use crate::strategy::adaptive::{
    AdaptiveParams, AdaptiveReport, Shallow, adaptive_clear, adaptive_rough, peak_heights,
};
use crate::strategy::curve::Curve as Picked;
use crate::strategy::drilling::{
    DrillParams, DrillReport, Hole, drill, drill_hole, holes, nearest_first,
};
use crate::strategy::face::{FaceParams, Held, LevelsAsked, Padding, face, faced_area};
use crate::strategy::flat::{FlatParams, flat_finish};
use crate::strategy::grain_finish::{GrainFinishParams, Refused, grain_finish};
use crate::strategy::lay::{LayParams, LayReport, follow};
use crate::strategy::morph::{MorphParams, MorphedSpiralReport, morphed_spiral};
use crate::strategy::morph_curves::{MorphCurvesParams, morph_curves};
use crate::strategy::parallel::{ParallelParams, parallel_finish_within};
use crate::strategy::patterns::{Centred, radial, reaching, spiral};
use crate::strategy::pencil::{PencilParams, pencil};
use crate::strategy::planar::{
    Area, LeadArc, PlanarParams, PlanarReport, Spiral, WallFinish, areas, centre_offset, pocket,
    profile,
};
use crate::strategy::pocket_clearing::{ClearingParams, pocket_clearing};
use crate::strategy::project::{ProjectCurvesParams, project_curves};
use crate::strategy::projected::{Curve, ProjectParams, ProjectReport, project};
use crate::strategy::ramp::{RampParams, ramp};
use crate::strategy::reach::{LevelReach, PieceReach};
use crate::strategy::round::{Round, RoundReport};
use crate::strategy::scallop::{ScallopParams, scallop_finish};
use crate::strategy::slope::steep_ground;
use crate::strategy::slot::{Slot, SlotReport};
use crate::strategy::spiral_3d::{Spiral3dParams, spiral_3d_finish};
use crate::strategy::trace::{Beside, TraceReport};
use crate::strategy::waterline::{WallFinishing, WaterlineParams, finished_waterline, waterline};
use crate::world::World;

mod clearing;
mod curves;
mod finishing;
mod link;
mod round;

#[cfg(test)]
pub(super) use clearing::hole_bottom;
use clearing::{
    Adaptive2dAsked, AdaptiveAsked, AdaptiveShared, adaptive_2d_paths, adaptive_paths, drill_paths,
    drilled_from_the_stock, face_paths, planar_paths, pocket_clearing_paths,
};
pub(super) use clearing::{drill_holes, heights_of, planar_areas};
#[cfg(test)]
pub(super) use curves::edge_curve;
use curves::{
    ChamferAsked, EngraveAsked, TraceAsked, chamfer_paths, engrave_paths, slot_paths, trace_paths,
};
pub(super) use curves::{
    Chamfers, chamfers_picked, curve_tolerance, curves_picked, engravings_picked, slots_picked,
};
use finishing::{
    PencilAsked, contour_paths, flat_paths, grain_paths, morph_paths, morphed_spiral_paths,
    parallel_paths, pencil_paths, project_paths, radial_paths, ramp_paths, scallop_paths,
    spiral_3d_paths, spiral_paths,
};
use link::{Cutting, OnPart, link_params};
pub(super) use round::round_walls;
use round::{RoundAsked, ThreadAsked, bore_paths, circular_paths, thread_paths};

/// One operation, and everything its strategy works from.
pub(super) struct Work<'a> {
    /// The setup as laid out, asked everything the operation reads of the
    /// part: how low its tool can go, where it may be at a level, whether a
    /// move is clear ([`World`]).
    pub(super) world: &'a World<'a>,
    /// The job it is in.
    pub(super) job: &'a Job,
    /// The operation's name, which every fault its work meets names it by.
    /// Nothing else of the operation as given is here: what its settings
    /// come to is [`Work::resolved`], so a setting is read nowhere else.
    pub(super) name: &'a str,
    /// Its strategy's name.
    pub(super) strategy: &'static str,
    /// The name its tool has in the job.
    pub(super) tool_name: &'a str,
    /// Whether the machine it is generated for can change its moves
    /// ([`machine_shapes`]): read only through [`Work::machine`].
    pub(super) machine_shapes: bool,
    /// Whether the stock's grain can change its moves ([`grain_shapes`]):
    /// read only through [`Work::grain`].
    pub(super) grain_shapes: bool,
    /// Its tool, as the job describes it.
    pub(super) spec: &'a ToolSpec,
    /// Its tool as it cuts: grown by the stock to leave.
    pub(super) tool: &'a EffectiveTool,
    /// The part as its tool meets it.
    pub(super) surfaces: &'a PartSurfaces<'a>,
    /// What its heights resolve against.
    pub(super) heights: &'a HeightContext,
    /// Every value its run uses, resolved for its tool on the machine it is
    /// generated for ([`Operation::resolve`]).
    pub(super) resolved: &'a Resolved,
    /// The setup, laid out: its part, and what is found from it once.
    pub(super) prepared: &'a Prepared,
    /// The stock's footprint in XY, lower and upper corner.
    pub(super) bounds: (DVec2, DVec2),
    /// The blocks of material the setup starts from, each its footprint's lower
    /// and upper corner and its top.
    pub(super) blocks: &'a [(DVec2, DVec2, f64)],
    /// The operations before it in the setup, as cut, for a strategy that
    /// clears what they left ([`Uses::rest`](crate::job::Uses::rest)); none
    /// for any other.
    pub(super) before: &'a [Earlier],
    /// What its work tells how far it has got, and asks whether to stop.
    pub(super) watch: Watch,
    /// The machine it is generated for, where there is one, whose nose holds
    /// a tool that has no holder of its own, or on a tool changer stands
    /// above its holder: read only through [`Work::machine`], for its moves,
    /// and [`Work::held_on`], for what is read of them.
    pub(super) generated_for: Option<&'a Machine>,
    /// How the setup's places lay its stock's grain in the setup's level: a
    /// unit vector along it where the stock gives one and every place lays
    /// it alike, looking down on its layout's top or its bottom: read only
    /// through [`Work::grain`].
    pub(super) stock_grain: Level,
    /// How the setup's places lay its stock's grain, block by block where
    /// they lay it differently, as the reading of its moves takes it: read
    /// only through [`Work::grains`].
    pub(super) stock_grains: &'a Grains,
    /// The material the setup starts from, where it starts from what earlier
    /// setups left ([decision 0079]): what a clearing that starts from its
    /// blocks reads where they still hold material.
    ///
    /// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
    pub(super) carried: Option<&'a Arc<Stock>>,
    /// The setup's fixtures, which its moves between cuts keep clear of
    /// ([decision 0080]): none where it has none.
    ///
    /// [decision 0080]: ../../../../docs/decisions/0080-fixtures.md
    pub(super) fixtures: &'a Fixtures,
    /// The setup's tabs, which it leaves standing ([decision 0120]): none
    /// where its layouts ask for none.
    ///
    /// [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md
    pub(super) tabs: &'a super::tabs::SetupTabs,
    /// A flag for each of the setup's fixtures, by its place, set where its
    /// region at a level took something out of where a clearing would have
    /// gone: the operation went round it.
    pub(super) went_round: Arc<[std::sync::atomic::AtomicBool]>,
}

/// An operation as the run reads it itself, beside what it resolves to
/// ([`Resolved`]): its name, which every fault names it by, and what it
/// picks on the part. What the target finders are given.
#[derive(Clone, Copy)]
pub(super) struct Named<'a> {
    /// Its name.
    pub(super) name: &'a str,
    /// Its picks.
    pub(super) selection: &'a Selection,
}

impl<'a> Named<'a> {
    /// `op`'s name and picks.
    pub(super) fn of(op: &'a Operation) -> Self {
        Self {
            name: &op.name,
            selection: &op.selection,
        }
    }
}

/// Whether the machine an operation is generated for can change its moves,
/// and not only what is read of them: where its Shaft and Holder settings
/// keep the rest of the tool clear of the material ([`Work::held_body`]), a
/// machine's spindle nose being the rest of a tool with no holder of its own;
/// or where adaptive clearing feeds from the cut, as far as the machine's top
/// speeds let it (decision 0070). Anywhere else its passes and paths are the
/// same whatever machine it is cut on, and a run for another machine takes
/// them as they are and reads them anew: the rest of the tool against the
/// material, the times on it, the chips.
///
/// The moves read the machine only through [`Work::machine`], which gives it
/// only where this holds: a new use of the machine in making them is said
/// here, or does nothing.
pub fn machine_shapes(op: &Operation) -> bool {
    op.passes.holder.mode != HolderMode::Off
        || matches!(
            op.strategy,
            StrategySpec::Adaptive {
                feed_from_cut: true,
                ..
            } | StrategySpec::Adaptive2d {
                feed_from_cut: true,
                ..
            }
        )
}

/// Whether the grain of the stock an operation cuts can change its moves:
/// a grain finish lays its lines along it ([decision 0067]), and a finish
/// asked to *Use grain direction* eases its feeds against it
/// ([decision 0097]); no other operation's moves read it. What is read of
/// every operation's moves does,
/// the walls cut against it (CC240), so a run made again after the grain
/// turned keeps every other operation's paths, before the first this holds
/// of, and reads them anew ([decision 0061]).
///
/// The moves read the grain only through [`Work::grain`] and
/// [`Work::grains`], which give it only where this holds.
///
/// [decision 0067]: ../../../../docs/decisions/0067-grain-finish.md
/// [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md
/// [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
pub fn grain_shapes(op: &Operation) -> bool {
    matches!(op.strategy, StrategySpec::GrainFinish { .. })
        || (op.passes.use_grain && op.strategy.uses().grain)
}

/// Whether an operation that resolved to `own` turns the stretches it cuts
/// conventional against the grain to climb, where it asks to *Use grain
/// direction* ([decision 0107]): a finish that cuts both ways, as
/// [`StrategySpec::cuts_both_ways`] says, laid back and forth or asked both
/// ways. Not the flat finish, whose rings' way is its own question; nor the
/// 3D spiral, nor the grain finish, whose turns are 3D spirals: which way one
/// goes round a boss is its own question too, and the grain finish's lines
/// run along the grain, where nothing is against it.
///
/// [decision 0107]: ../../../../docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md
fn turns_by_grain(own: &Own) -> bool {
    match *own {
        Own::Parallel { .. } => true,
        Own::Radial { direction, .. } => direction == RadialDirection::BothWays,
        Own::Project { direction, .. } | Own::Morph { direction } => {
            direction == ProjectDirection::BothWays
        }
        Own::Scallop { direction, .. }
        | Own::Contour { direction, .. }
        | Own::Ramp { direction, .. }
        | Own::Pencil { direction, .. }
        | Own::Spiral { direction, .. }
        | Own::MorphedSpiral { direction, .. } => direction == CutDirection::BothWays,
        _ => false,
    }
}

/// Whether the material a setup starts from, where it starts from what other
/// setups left ([`Setup::starts_from`](crate::job::Setup::starts_from)), can
/// change an operation's passes: adaptive clearing, 3D or 2D, clears only
/// where that material stands ([`Work::carried`], read by its parameters);
/// and a strategy that clears what the operations before it left
/// ([`Uses::rest`](crate::job::Uses::rest)) plans over the material as it
/// stands, which starts as that. Every other strategy's passes are found from
/// the part alone, beyond the material. Every operation's heights and work
/// zero are measured on the stock as that material stands (decision 0108),
/// which the setup's keys hold its passes to apart from this.
pub fn start_shapes(op: &Operation) -> bool {
    op.strategy.uses().rest
        || matches!(
            op.strategy,
            StrategySpec::Adaptive { .. } | StrategySpec::Adaptive2d { .. }
        )
}

/// Whether what `shapes` says can change an operation's moves (as
/// [`machine_shapes`] says of the machine) can change the paths of operation
/// `i` of `ops`: it can change that one's moves, or those of one before it,
/// which leaves the material that one's links are laid over. The operations
/// before the first it can change are the same however it is.
pub fn reaches_paths(ops: &[Operation], i: usize, shapes: fn(&Operation) -> bool) -> bool {
    ops.iter().take(i + 1).any(|op| op.enabled && shapes(op))
}

/// Whether what `shapes` says can change an operation's moves can change
/// the passes of operation `i` of `ops`, before they are linked: that one's
/// moves, or, for one that clears what the operations before it left
/// ([`Uses::rest`](crate::job::Uses::rest)), the paths of any of them. Passes
/// it cannot change are linked again as they are ([`Plan::Relink`]).
///
/// [`Plan::Relink`]: super::Plan::Relink
pub fn reaches_passes(ops: &[Operation], i: usize, shapes: fn(&Operation) -> bool) -> bool {
    ops.get(i).is_some_and(|op| {
        shapes(op)
            || (op.strategy.uses().rest && ops.iter().take(i).any(|o| o.enabled && shapes(o)))
    })
}

impl<'a> Work<'a> {
    /// The machine as the operation's moves may read it: the one it is
    /// generated for, where it can change them ([`machine_shapes`]); else
    /// none, so nothing of the machine reaches them.
    fn machine(&self) -> Option<&'a Machine> {
        self.generated_for.filter(|_| self.machine_shapes)
    }

    /// The machine the tool is held on, as what is read of its moves takes
    /// it: the rest of the tool, watched for meeting the material.
    fn held_on(&self) -> Option<&'a Machine> {
        self.generated_for
    }

    /// The grain as the operation's moves may read it: along the stock's,
    /// where they follow it ([`grain_shapes`]); else none.
    fn grain(&self) -> Level {
        if self.grain_shapes {
            self.stock_grain
        } else {
            Level::One(None)
        }
    }

    /// The grain as easing its feeds reads it, sample by sample: the stock's,
    /// where it asks for them eased ([`grain_shapes`]); else none.
    fn grains(&self) -> Option<&'a Grains> {
        (self.grain_shapes && self.resolved.passes.against_grain.is_some())
            .then_some(self.stock_grains)
            .filter(|g| !g.is_none())
    }

    /// How its closed passes round walls read the grain, where it asks for
    /// them to ([`grain_shapes`]) and the setup's places lay the stock's
    /// grain one way: started on long grain, and the faces their edge leaves
    /// end grain from cut first ([`crate::path::walls`]). Else none.
    fn walls(&self) -> Option<WallGrain> {
        let Level::One(Some(grain)) = self.grain() else {
            return None;
        };
        self.resolved
            .passes
            .against_grain
            .is_some()
            .then_some(WallGrain {
                grain: grain.try_normalize()?,
                clockwise: self.clockwise(),
            })
    }

    /// Its tool held over the part as it meets it, to drop onto it.
    fn seat(&self) -> Result<Seat<'a>, RunError> {
        self.seat_of(self.tool)
    }

    /// `tool`, its own grown or shrunk, held over the part as it meets it.
    fn seat_of(&self, tool: &EffectiveTool) -> Result<Seat<'a>, RunError> {
        Ok(self.world.drop(self.surfaces, tool)?)
    }

    /// Where at a level its tool may not be, against the part as it meets it,
    /// to `tolerance`.
    fn reach(&self, tolerance: f64) -> Result<LevelReach<'a>, RunError> {
        self.world
            .level(self.surfaces, self.tool, tolerance)
            .map_err(in_op(self.name))
    }

    /// The widest its tool is grown to meet any of the part: how far from the
    /// part, seen from above, it touches it.
    fn widest(&self) -> f64 {
        self.surfaces.widest(self.tool)
    }

    /// Where its tool touches the part, seen from above, as each group of
    /// it is met ([`PartSurfaces::contact`]).
    fn contact(&self) -> Result<Region, RunError> {
        let shadow = self.prepared.shadow().map_err(in_op(self.name))?;
        self.surfaces
            .contact(shadow, self.tool, self.job.tolerance)
            .map_err(in_op(self.name))
    }

    /// The rest of its tool, the shank and what holds it, grown by the
    /// clearances its Shaft and Holder asks for, as what must keep off the
    /// material; `None` where it asks nothing, or there is nothing to it.
    fn held_body(&self) -> Option<Body> {
        let asked = &self.resolved.passes.holder;
        (asked.mode != HolderMode::Off)
            .then(|| {
                Assembly::of(self.spec, self.machine())
                    .body(asked.shank_clearance, asked.holder_clearance)
            })
            .filter(|b| !b.is_empty())
    }

    /// `reach`, where a level may be, kept off the part by the rest of the
    /// tool too where the operation asks: at a level, the region it may clear
    /// shrinks, which is trimming, the only way to keep clear at a fixed
    /// height ([decision 0021]).
    ///
    /// [decision 0021]: ../../../../docs/decisions/0021-shank-and-holder.md
    fn held<'m>(&self, reach: LevelReach<'m>) -> LevelReach<'m> {
        let asked = &self.resolved.passes.holder;
        // Kept clear by its clearance, and by a quarter of it more at most.
        let slack = 0.25 * asked.shank_clearance.min(asked.holder_clearance);
        match self.held_body() {
            Some(body) => reach.with_body(&body.cylinders(self.job.tolerance), slack),
            None => reach,
        }
    }

    /// The rest of its tool as it keeps every fixture's clearance: its shank
    /// and what holds it, as the operation's moves may read the machine
    /// ([`Work::machine`]), grown by nothing, the clearance being the
    /// fixture's.
    fn fixture_body(&self) -> Body {
        Assembly::of(self.spec, self.machine()).body(0.0, 0.0)
    }

    /// Where at a level its tool may not be for the setup's fixtures, the
    /// whole tool kept all of each clearance from it ([decision 0080]); none
    /// where it has none.
    ///
    /// [decision 0080]: ../../../../docs/decisions/0080-fixtures.md
    ///
    /// A clearing plans round the setup's tabs too ([`Work::rounds_tabs`]),
    /// each its cutter kept off it: its solids follow the fixtures', which
    /// alone keep count of what they took.
    fn fixtures_reach(&self) -> Result<Option<PieceReach<'a>>, RunError> {
        let tabs = if self.rounds_tabs() {
            self.tabs.meshes()
        } else {
            &[]
        };
        Ok(self
            .fixtures
            .reach_with(
                self.tool.base(),
                &self.fixture_body(),
                self.job.tolerance,
                tabs,
            )
            .map_err(in_op(self.name))?
            .map(|r| r.logging_to(Arc::clone(&self.went_round))))
    }

    /// Whether it plans its levels round the setup's tabs, as a clearing
    /// plans round its fixtures, rather than having its moves lifted over
    /// them: what clears by levels, so that its load is as it planned it and
    /// it never cuts across a tab with the whole of the tool
    /// ([decision 0120]).
    ///
    /// [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md
    fn rounds_tabs(&self) -> bool {
        let uses = self.resolved.uses;
        uses.clears && uses.fixtures == KeepsClear::Planned
    }

    /// Its tool held over the setup's fixtures as its moves keep clear of
    /// them: the cutter and the rest of it ([`Work::fixture_body`]), all of
    /// each clearance kept, its arcs to the job's tolerance. `None` where it
    /// has none.
    fn fixtures_held(&self) -> Result<Option<FixturesHeld<'a>>, RunError> {
        if self.fixtures.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.fixtures.held(
            self.tool.base(),
            &self.fixture_body(),
            0.0,
            self.job.tolerance,
        )?))
    }

    /// `reach`, kept out of the setup's fixtures too, which a strategy that
    /// clears by levels plans round as it plans round the part, while what
    /// it reads of the part sees nothing of them.
    fn round_fixtures(&self, reach: LevelReach<'a>) -> Result<LevelReach<'a>, RunError> {
        Ok(reach.with_fixtures(self.fixtures_reach()?))
    }

    /// Whether its tool's spindle turns clockwise, seen from above: a pass
    /// climbs with what it cuts on its right.
    fn clockwise(&self) -> bool {
        self.resolved.tool.clockwise
    }

    /// Whether the material being cut is on the tool's right: climbing with a
    /// clockwise spindle, or conventional with the other.
    fn kept_on_right(&self) -> bool {
        self.resolved.kept_on_right
    }

    /// The heights of the part's flat faces, `which` of them, raised by the
    /// stock to leave down, and each group's of its own by its axial offset,
    /// where flat area detection adds a level.
    fn flat_levels(&self, which: Flats) -> Vec<f64> {
        let (avoided, tops) = match which {
            Flats::None => return Vec::new(),
            Flats::All => (true, false),
            Flats::Machined => (false, false),
            Flats::AllAndTops => (true, true),
        };
        let axial = self.resolved.passes.stock_to_leave.axial;
        let tolerance = self.job.tolerance;
        match self.surfaces.flat_heights(tolerance, avoided, tops) {
            Some(grouped) => grouped.iter().map(|z| z + axial).collect(),
            None => self
                .prepared
                .flat_heights(tolerance, tops)
                .iter()
                .map(|z| z + axial)
                .collect(),
        }
    }

    /// The range of slopes its strategy keeps to, in radians from level: every
    /// slope where it has none.
    fn slopes(&self) -> (f64, f64) {
        let [from, to] = self.resolved.slopes;
        (from.to_radians(), to.to_radians())
    }

    /// Which way a spiral cut in `order` goes: outward or not, and turning
    /// anticlockwise or not. Going outward, what is still to finish is outside:
    /// on the tool's right going anticlockwise.
    fn turning(&self, order: PassOrder) -> (bool, bool) {
        let outward = order == PassOrder::InsideOut;
        (outward, outward == self.kept_on_right())
    }

    /// Where the tool's centre may sweep: the stock's footprint, plus the tool,
    /// plus whatever extra was asked for.
    fn sweep(&self) -> (DVec2, DVec2) {
        let (lo, hi) = self.bounds;
        let reach = self.tool.max_radius() + self.resolved.margin;
        (
            dvec2(lo.x - reach, lo.y - reach),
            dvec2(hi.x + reach, hi.y + reach),
        )
    }

    /// The setup's blocks in the groups it machines apart ([`block_groups`],
    /// each grown by [`apart_room`]): one group where they all meet, or
    /// where there are none.
    pub(super) fn groups(&self) -> Vec<Vec<usize>> {
        let groups = block_groups(
            self.blocks,
            apart_room(self.tool, self.resolved.margin, self.job.tolerance),
        );
        if groups.is_empty() {
            vec![Vec::new()]
        } else {
            groups
        }
    }

    /// Which of `groups` of its blocks `region` is cut in, by its place
    /// among them: the one whose box is nearest the middle of the box round
    /// it, seen from above, the first of two as near.
    pub(super) fn group_at(&self, groups: &[Vec<usize>], region: &Region) -> usize {
        let Some((lo, hi)) = region.bounds() else {
            return 0;
        };
        let middle = (lo + hi) / 2.0;
        let off = |k: usize| {
            groups.get(k).map_or(f64::INFINITY, |g| {
                let (lo, hi, _) = group_box(self.blocks, g);
                (lo - middle).max(middle - hi).max(DVec2::ZERO).length()
            })
        };
        (0..groups.len())
            .min_by(|&a, &b| off(a).total_cmp(&off(b)))
            .unwrap_or(0)
    }

    /// The sweep as a region: the box round each group of blocks it machines
    /// apart ([`Work::groups`]), grown as the sweep is, so a strategy that
    /// follows the part where the sweep lets it runs nowhere over the air
    /// between blocks apart. One group, one block or blocks that meet, is the
    /// sweep's box itself.
    fn sweep_area(&self) -> Result<Region, RunError> {
        self.sweep_area_past(0.0)
    }

    /// The sweep as a region ([`Work::sweep_area`]), each box `past` wider
    /// all round.
    fn sweep_area_past(&self, past: f64) -> Result<Region, RunError> {
        let reach = self.tool.max_radius() + self.resolved.margin + past;
        let groups = self.groups();
        if groups.len() <= 1 {
            let (lo, hi) = self.sweep();
            return Ok(Region::rectangle(
                lo - DVec2::splat(past),
                hi + DVec2::splat(past),
            ));
        }
        let boxes: Vec<Region> = groups
            .iter()
            .map(|g| {
                let (lo, hi, _) = group_box(self.blocks, g);
                Region::rectangle(lo - DVec2::splat(reach), hi + DVec2::splat(reach))
            })
            .collect();
        Region::union_all(&boxes).map_err(in_op(self.name))
    }
}

/// How far past each block the tool of an operation may stand while it
/// clears or finishes it, its centre a whole tool off the block's side
/// beyond the margin asked for: `tool`'s widest radius and its cutter's,
/// the margin and the tolerance. Blocks further apart than twice this are
/// machined apart, each group whole before the next: what the tool does at
/// one never reaches the material of another.
pub(super) fn apart_room(tool: &EffectiveTool, margin: f64, tolerance: f64) -> f64 {
    tool.max_radius() + tool.cutter_radius() + margin.max(0.0) + tolerance
}

/// `blocks`, each its footprint's lower and upper corner and its top, in
/// groups: two whose footprints, each grown by `grow`, meet or overlap seen
/// from above are in one group, and so is a block that meets any of a
/// group's. Each group's blocks in their order, and the groups in the order
/// of their first blocks: one group where every block meets the next.
pub(super) fn block_groups(blocks: &[(DVec2, DVec2, f64)], grow: f64) -> Vec<Vec<usize>> {
    let meet = |a: &(DVec2, DVec2, f64), b: &(DVec2, DVec2, f64)| {
        let g = 2.0 * grow;
        a.0.x <= b.1.x + g && b.0.x <= a.1.x + g && a.0.y <= b.1.y + g && b.0.y <= a.1.y + g
    };
    // Block by block, with every group so far that it meets.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        let (meeting, apart): (Vec<Vec<usize>>, Vec<Vec<usize>>) = groups
            .into_iter()
            .partition(|g| g.iter().any(|&k| blocks.get(k).is_some_and(|a| meet(a, b))));
        let mut joined: Vec<usize> = meeting.into_iter().flatten().collect();
        joined.push(i);
        joined.sort_unstable();
        groups = apart;
        groups.push(joined);
    }
    groups.sort_unstable_by_key(|g| g.first().copied());
    groups
}

/// The box round the blocks `group` names among `blocks`, seen from above,
/// and the highest of their tops.
pub(super) fn group_box(blocks: &[(DVec2, DVec2, f64)], group: &[usize]) -> (DVec2, DVec2, f64) {
    group.iter().filter_map(|&i| blocks.get(i)).fold(
        (
            DVec2::splat(f64::INFINITY),
            DVec2::splat(f64::NEG_INFINITY),
            f64::NEG_INFINITY,
        ),
        |(lo, hi, top), b| (lo.min(b.0), hi.max(b.1), top.max(b.2)),
    )
}

/// Which of the part's flat faces a strategy has a level at
/// ([`Work::flat_levels`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Flats {
    /// None.
    None,
    /// Every one, those of faces avoided too: a wall machined standing on
    /// one has its foot there, the face's clearance above it.
    All,
    /// Only those of faces it machines, as flat finishing clears them: a
    /// flat avoided has no level, so no ring on it, not even along its
    /// edges, where a flat end mill resting on it touches the top of the
    /// face machined beside it, and would be kept as touching both.
    Machined,
    /// Every one, and every top too, where the part stops rising: the
    /// levels roughing adds, so it leaves no slab over a crown.
    AllAndTops,
}

impl Flats {
    /// Every flat where `on`, as flat area detection asks; otherwise none.
    pub(super) fn all_if(on: bool) -> Self {
        if on { Self::All } else { Self::None }
    }

    /// Every flat and every top where `on`, as roughing's flat area detection
    /// asks; otherwise none.
    pub(super) fn with_tops_if(on: bool) -> Self {
        if on { Self::AllAndTops } else { Self::None }
    }
}

/// A strategy's paths, before ordering and linking: the path, how many passes it
/// has, and what the strategy reported.
type Paths = (Toolpath, u64, StrategyDetail);

/// How far apart, in the cutter's radii, a move not clear of the setup's
/// fixtures all the way is looked at where its passes are trimmed clear of
/// them ([`clear_of_fixtures`]): half the radius.
const FIXTURE_STEP: f64 = 0.5;

/// How near, in the cutter's radii, a piece of a pass trimmed clear of the
/// fixtures must start to where the last ended to go next
/// ([`clear_of_fixtures`]): the tool's width, which a link at the level is
/// let cut as a pass does.
const FIXTURE_REACH: f64 = 2.0;

/// What an operation is cut to, found before its strategy runs.
pub(super) enum Target {
    /// The machining boundary its tool's centre is kept to, if any.
    Limit(Option<Region>),
    /// A drilling operation's holes, in order.
    Holes(Vec<Hole>),
    /// A 2D operation's areas, each with its floor.
    Areas(Vec<Area>),
    /// A bore's, a circular's or a thread's round walls, in order.
    Rounds(Vec<Round>),
    /// A slot operation's slots, in order.
    Slots(Vec<Slot>),
    /// A trace's curves, in the order picked.
    Curves(Vec<Picked>),
    /// A project's or a morph's boundary its tool's centre is kept to, if
    /// any, and the curves it runs along or between, in the order picked.
    Along(Option<Region>, Vec<Picked>),
    /// A 2D chamfer's edges, and the faces they do not join.
    Chamfers(Chamfers),
    /// An engraving's shapes, in the order picked.
    Engravings(Vec<crate::strategy::engrave::Shape>),
}

impl Target {
    /// The boundary its tool's centre is kept to, where it has one.
    fn limit(&self) -> Option<&Region> {
        match self {
            Target::Limit(limit) | Target::Along(limit, _) => limit.as_ref(),
            _ => None,
        }
    }

    /// Its holes: none but a drilling's.
    fn holes(&self) -> &[Hole] {
        match self {
            Target::Holes(holes) => holes,
            _ => &[],
        }
    }

    /// Its areas: none but a 2D operation's.
    fn areas(&self) -> &[Area] {
        match self {
            Target::Areas(areas) => areas,
            _ => &[],
        }
    }

    /// Its round walls: none but a bore's, a circular's or a thread's.
    fn rounds(&self) -> &[Round] {
        match self {
            Target::Rounds(rounds) => rounds,
            _ => &[],
        }
    }

    /// Its slots: none but a slot operation's.
    fn slots(&self) -> &[Slot] {
        match self {
            Target::Slots(slots) => slots,
            _ => &[],
        }
    }

    /// The curves it runs along or between: none but a trace's, a
    /// project's or a morph's.
    fn curves(&self) -> &[Picked] {
        match self {
            Target::Curves(curves) | Target::Along(_, curves) => curves,
            _ => &[],
        }
    }

    /// A 2D chamfer's edges, where it is one.
    fn chamfers(&self) -> Option<&Chamfers> {
        match self {
            Target::Chamfers(chamfers) => Some(chamfers),
            _ => None,
        }
    }

    /// An engraving's shapes, where it is one.
    fn engravings(&self) -> Option<&[crate::strategy::engrave::Shape]> {
        match self {
            Target::Engravings(shapes) => Some(shapes),
            _ => None,
        }
    }
}

/// An operation's passes, worked out and put in order, lifted over the
/// setup's tabs where they do not plan round them: ready
/// to be linked over the material and cut into it, and kept with its result,
/// for a later run to link again over other material
/// ([`Plan::Relink`](super::Plan::Relink)).
#[derive(Debug)]
pub struct Planned {
    /// The passes, with the links between them still to make.
    ordered: Toolpath,
    /// How many passes the strategy made.
    passes: u64,
    /// What the strategy reported.
    detail: StrategyDetail,
    /// What is worth a person's attention so far.
    warnings: Vec<String>,
    /// How much shorter ordering made the travel between passes, as a share.
    travel_saved: f64,
    /// What smoothing did, where it was asked for.
    smoothing: Option<FitReport>,
    /// What feed optimisation did, where it was asked for.
    corners: Option<CornerReport>,
    /// What the setup's fixtures made it leave, for each that made it leave
    /// anything.
    fixtures: Vec<LeftBy>,
}

impl Planned {
    /// The passes, with the links between them still to make.
    pub(super) fn passes(&self) -> &Toolpath {
        &self.ordered
    }
}

/// `ordered`, an operation's passes, kept clear of the part and of `stock`,
/// the material as it stands before it, by the rest of the tool as the
/// operation's Shaft and Holder says, and how many passes it is then: `None`
/// where it says nothing, or there is nothing to keep clear.
///
/// The material is as it stands before the operation: what the operation
/// itself cuts first is not counted on, so what is kept clear is clear
/// whatever it cuts first.
fn held_clear(
    work: &Work<'_>,
    ordered: &Toolpath,
    stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Option<(Toolpath, u64)>, RunError> {
    let (name, r) = (work.name, work.resolved);
    let mode = r.passes.holder.mode;
    let Some(body) = work.held_body() else {
        return Ok(None);
    };
    // How each keeps clear: a finish over the part as asked; one at levels
    // by trimming, a fixed height being all it has; a hole by not being
    // drilled. Clearing has kept off the part already, by the region each
    // level may clear ([`Work::held`]), and is trimmed here where the levels
    // above it left material over it that it would meet. Failing, any of
    // them that would meet it stops.
    let how = match r.own {
        // Slot, Trace, 2D Adaptive, Engrave and Thread have no shaft and
        // holder settings: the checks still sweep the whole tool.
        Own::Slot { .. }
        | Own::Trace { .. }
        | Own::Adaptive2d { .. }
        | Own::Engrave { .. }
        | Own::Thread { .. } => {
            return Ok(None);
        }
        _ if mode == HolderMode::Fail => Some(Clear::Trim),
        // 2D Chamfer has one, and is linked over the part: its passes
        // are lifted or trimmed as a finishing pass's are.
        _ if r.uses.links == Links::OverPart => Some(match mode {
            HolderMode::PullAway => Clear::PullAway,
            _ => Clear::Trim,
        }),
        Own::Contour { .. }
        | Own::Ramp { .. }
        | Own::Flat { .. }
        | Own::Adaptive { .. }
        | Own::PocketClearing { .. } => Some(Clear::Trim),
        Own::Drill { .. } => None,
        _ => return Ok(None),
    };
    let tolerance = work.job.tolerance;
    let guard = Guard::new(stock, &body, tolerance);
    // The material before it holds the part, which no operation cuts into:
    // asked of it alone, a holder however wide is quick to keep clear.
    let held = HeldDrop::over_stock(&guard, stock, &body, tolerance);
    let (kept, report) = match how {
        Some(how) => keep_clear(ordered, &held, how, tolerance)?,
        None => skip_unreached(ordered, &held, tolerance)?,
    };
    let Some(at) = report.first else {
        return Ok(None);
    };
    if mode == HolderMode::Fail {
        return Err(RunError::Held {
            op: name.to_owned(),
            at,
        });
    }
    warnings.push(match how {
        Some(Clear::PullAway) => format!(
            "The tool's shank or holder would hit the stock, so the tool is pulled away from it \
             in {}, leaving stock there.",
            many(report.stretches, "place", "places")
        ),
        Some(Clear::Trim) => format!(
            "The tool's shank or holder would hit the stock, so the cut is left out in {}, \
             leaving stock there.",
            many(report.stretches, "place", "places")
        ),
        None => format!(
            "The tool's shank or holder would hit the stock, so {} not drilled.",
            many(report.stretches, "hole is", "holes are")
        ),
    });
    Ok(Some((kept, report.after)))
}

/// Work out one operation's passes, to `target`, and put them in order. Only a
/// strategy that clears what the operations before it left
/// ([`Uses::rest`](crate::job::Uses::rest)) reads `stock`, the material as it
/// stands; every other works from the part alone, so may be worked out at once
/// with the operations before it.
///
/// Its stages are timed on `timer` (decision 0126), the strategy's within
/// `passes`, on the timer `work`'s watch carries.
pub(super) fn plan_operation(
    work: &Work<'_>,
    target: &Target,
    stock: &Stock,
    timer: &Timer,
) -> Result<Planned, RunError> {
    let (name, uses) = (work.name, work.resolved.uses);
    let mut warnings = Vec::new();

    // What the setup's fixtures leave of it: a feature none of whose
    // passes can be cut whole clear of them is not cut at all.
    let fixtures_held = work.fixtures_held()?;
    let reached;
    let (target, mut left) = match fixtures_held.as_ref() {
        Some(held) if uses.fixtures.whole_features() => {
            let (t, left) =
                timer.time("fixtures", || reached_features(work, target, stock, held))?;
            reached = t;
            (&reached, left)
        }
        _ => (target, nothing_left(work)),
    };
    // The strategy's passes, kept to its heights, to the faces it machines
    // and clear of the fixtures; then put in order, tabbed, smoothed and
    // slowed at their corners, each as the operation asks.
    let (raw, passes, detail) = timer.time("passes", || {
        strategy_paths(work, target, stock, &mut warnings)
    })?;
    let trimming = timer.start("trim");
    let (raw, passes) = within_top_and_bottom(work, (raw, passes), &mut warnings)?;
    let (raw, passes) = on_faces_machined(work, (raw, passes), &mut warnings)?;
    let (raw, passes) = match fixtures_held.as_ref() {
        Some(held) if uses.fixtures.trims() => {
            clear_of_the_fixtures(work, raw, held, &mut left, &mut warnings)?
        }
        _ => (raw, passes),
    };
    trimming.end();
    for (l, round) in left.iter_mut().zip(work.went_round.iter()) {
        l.went_round = round.load(std::sync::atomic::Ordering::Relaxed);
    }
    left.retain(LeftBy::left_anything);
    let (ordered, order) = timer.time("order", || in_order(work, raw))?;
    let ordered = timer.time("tabs", || over_the_tabs(work, ordered))?;
    let (ordered, smoothing) = timer.time("smooth", || smoothed(work, ordered))?;
    let (ordered, corners) = timer.time("corners", || corners_slowed(work, ordered))?;
    indexed(name, &ordered)?;
    Ok(Planned {
        ordered,
        passes,
        detail,
        warnings,
        travel_saved: order.saved(),
        smoothing,
        corners,
        fixtures: left,
    })
}

/// A finishing path over the part, `raw` and its passes, kept above its
/// Bottom, as given or its strategy's own, and below its Top where it is
/// given: what goes past either is trimmed away, and what is left is passes
/// for the linker to join (decision 0104). A trace has no Top or Bottom: it
/// follows its curves where they are.
fn within_top_and_bottom(
    work: &Work<'_>,
    (raw, passes): (Toolpath, u64),
    warnings: &mut Vec<String>,
) -> Result<(Toolpath, u64), RunError> {
    let (name, r) = (work.name, work.resolved);
    let (uses, heights) = (r.uses, r.heights);
    let top = (uses.links == Links::OverPart && uses.top.is_some() && heights.top.is_given())
        .then(|| heights.levels_3d(work.heights).0);
    let bottom = trimmed_bottom(work);
    if top.is_none() && bottom.is_none() {
        return Ok((raw, passes));
    }
    let (trimmed, report) =
        within_heights(&raw, top, bottom, work.job.tolerance).map_err(in_op(name))?;
    if report.after == 0 && report.before > 0 {
        warnings.push("This operation found nothing to finish between its Top and Bottom.".into());
    }
    Ok((trimmed, report.after))
}

/// The Bottom `work`'s passes are kept above, where it finishes over the part
/// with a Bottom ([`Uses::bottom`](crate::job::Uses::bottom)): as given, or
/// its strategy's own where it is not. A tool dropped onto the part beside a
/// foot that stands on nothing comes to rest on its side against the foot's
/// edge, its tip below the foot, as far down as its radius; kept above its
/// Bottom, it goes no lower than the foot, and nor do its leads
/// ([`LinkParams::floor`]).
pub(super) fn trimmed_bottom(work: &Work<'_>) -> Option<f64> {
    let (uses, heights) = (work.resolved.uses, work.resolved.heights);
    (uses.links == Links::OverPart && uses.bottom.is_some())
        .then(|| heights.levels_3d(work.heights).1)
}

/// `raw` and its passes kept to the faces the operation machines: what rests
/// only on faces it avoids is cut out, and what is left is passes for the
/// linker to join.
fn on_faces_machined(
    work: &Work<'_>,
    (raw, passes): (Toolpath, u64),
    warnings: &mut Vec<String>,
) -> Result<(Toolpath, u64), RunError> {
    if !work.surfaces.avoids_any() {
        return Ok((raw, passes));
    }
    let (kept, report) =
        machined_only(&raw, &work.seat()?, work.job.tolerance).map_err(in_op(work.name))?;
    if report.after == 0 && report.before > 0 {
        warnings.push("This operation found nothing to finish on the faces it is to cut.".into());
    }
    Ok((kept, report.after))
}

/// `raw` kept clear of the setup's fixtures as `held` holds them, and how
/// many passes it is then: what would bring the tool within a clearance is
/// cut out, as the check of them asks it, and what is left is passes for the
/// linker to join over them (decision 0080), what each fixture so left out
/// added to its part of `left`. The clearings went round them already, and a
/// feature is cut whole or not.
fn clear_of_the_fixtures(
    work: &Work<'_>,
    raw: Toolpath,
    held: &FixturesHeld<'_>,
    left: &mut [LeftBy],
    warnings: &mut Vec<String>,
) -> Result<(Toolpath, u64), RunError> {
    let step = FIXTURE_STEP * work.tool.cutter_radius();
    let reach = FIXTURE_REACH * work.tool.cutter_radius();
    let (kept, report, lengths) = clear_of_fixtures(&raw, held, (step, reach), work.job.tolerance)
        .map_err(in_op(work.name))?;
    if report.after == 0 && report.before > 0 {
        warnings.push("This operation found nothing to cut clear of the fixtures.".into());
    }
    for (l, length) in left.iter_mut().zip(lengths) {
        l.left_out += length;
    }
    Ok((kept, report.after))
}

/// `raw`, operation `op`'s passes, in the order they are cut, and what
/// ordering them did. Ordering is a Toolpath -> Toolpath transform, applied
/// before linking so the retracts it needs are planned around the order
/// actually used. Holes are already in order, and a hole reversed would be
/// drilled from the bottom up. A 2D operation's order is its own: holes
/// before the outline that frees a part, a pocket's middle before its walls.
/// One that keeps its own order, and cuts both ways, still takes each piece
/// from its nearer end, as cut pieces go back and forth.
///
/// One that clears or finishes over an area cuts blocks apart group by
/// group ([`Work::groups`], [`by_groups`]), each whole before the next, the
/// nearest next: facing groups its own blocks, and what is cut along picks
/// or at holes keeps the order it has.
fn in_order(work: &Work<'_>, raw: Toolpath) -> Result<(Toolpath, OrderReport), RunError> {
    let (name, r) = (work.name, work.resolved);
    let (uses, reverses) = (r.uses, r.linking.reverses);
    let order = |raw: &Toolpath| {
        Ok(if r.linking.reorders {
            let by_level = uses.depths != Depths::None;
            order_passes(raw, reverses, by_level)?
        } else if uses.nearer_ends && reverses {
            nearer_ends(raw)?
        } else {
            (raw.clone(), OrderReport::default())
        })
    };
    let groups = work.groups();
    if groups.len() < 2 || !over_an_area(&r.own) {
        return order(&raw).map_err(in_op(name));
    }
    let boxes: Vec<(DVec2, DVec2)> = groups
        .iter()
        .map(|g| {
            let (lo, hi, _) = group_box(work.blocks, g);
            (lo, hi)
        })
        .collect();
    by_groups(&raw, &boxes, order).map_err(in_op(name))
}

/// Whether an operation of `own` clears or finishes over an area, rather
/// than facing, or cutting along its picks or at holes in an order of its
/// own: what is cut group by group where blocks stand apart.
fn over_an_area(own: &Own) -> bool {
    matches!(
        own,
        Own::Adaptive { .. }
            | Own::Adaptive2d { .. }
            | Own::PocketClearing { .. }
            | Own::Pocket { .. }
            | Own::Profile { .. }
            | Own::Contour { .. }
            | Own::Parallel { .. }
            | Own::Scallop { .. }
            | Own::Spiral3d { .. }
            | Own::GrainFinish { .. }
            | Own::Ramp { .. }
            | Own::Pencil { .. }
            | Own::Flat { .. }
            | Own::Spiral { .. }
            | Own::Radial { .. }
            | Own::MorphedSpiral { .. }
            | Own::Project { .. }
            | Own::Morph { .. }
    )
}

/// `ordered` with every move that would cut into one of the setup's tabs
/// lifted over it, where the operation does not plan round them already
/// ([`Work::rounds_tabs`]): another `Toolpath -> Toolpath` transform, on the
/// order used, before linking, so that the linker, which cuts the passes into
/// the material as it links them, plans round the tabs left standing. A
/// drill's holes are not lifted: a hole is drilled whole or not at all.
fn over_the_tabs(work: &Work<'_>, ordered: Toolpath) -> Result<Toolpath, RunError> {
    let r = work.resolved;
    if work.tabs.is_empty() || work.rounds_tabs() || matches!(r.own, Own::Drill { .. }) {
        return Ok(ordered);
    }
    let params = LiftParams {
        bars: work.tabs.bars(),
        tool_radius: work.tool.cutter_radius(),
        plunge_feed: r.feeds.plunge,
    };
    let (lifted, _) = lift_over(&ordered, &params).map_err(in_op(work.name))?;
    Ok(lifted)
}

/// `ordered` smoothed, where the operation asks it, and what smoothing did.
/// Smoothing comes last, on the passes as they will be cut: the linker joins
/// them, and the simulator cuts and checks them, as they are fitted, so what
/// is verified is the program. A strategy whose arcs must join tangentially
/// has them fitted so.
fn smoothed(work: &Work<'_>, ordered: Toolpath) -> Result<(Toolpath, Option<FitReport>), RunError> {
    let (name, r) = (work.name, work.resolved);
    let Some(tolerance) = r.passes.smoothing else {
        return Ok((ordered, None));
    };
    let fit = if r.uses.tangent_arcs {
        fit_tangent_arcs
    } else {
        fit_arcs
    };
    let (fitted, report) = fit(&ordered, tolerance).map_err(in_op(name))?;
    Ok((fitted, Some(report)))
}

/// `ordered` with its corners slowed, where the operation asks for feed
/// optimisation, and what that did: on the fitted passes, whose arcs say how
/// tight they turn, so the corners the program has are the ones slowed.
fn corners_slowed(
    work: &Work<'_>,
    ordered: Toolpath,
) -> Result<(Toolpath, Option<CornerReport>), RunError> {
    let (name, r) = (work.name, work.resolved);
    let Some(f) = r.passes.feed_optimization else {
        return Ok((ordered, None));
    };
    let params = CornerParams {
        most_turn: f.max_directional_change.to_radians(),
        radius: f.radius,
        distance: f.distance,
        feed: f.feed,
        only_inner: f.only_inner_corners,
        material_on_right: r.one_way.then_some(r.kept_on_right),
    };
    let (slowed, report) = slow_corners(&ordered, &params).map_err(in_op(name))?;
    Ok((slowed, Some(report)))
}

/// Operation `work`'s passes, `ordered`, cut by the grain where it asks to
/// *Use grain direction* and the stock gives one ([decision 0097]): read as
/// [`grain_read`] reads them, each stretch cut conventional against the
/// grain turned to climb where the operation cuts both ways
/// ([`crate::path::grain::ways`], [`turns_by_grain`]), then fed slower
/// through what it cuts against the grain ([`crate::path::grain`]), read
/// anew where any was turned. The passes as cut, what turning them did,
/// where it was asked, and what easing them did; none where the operation
/// does not ask, or the stock gives no grain.
///
/// [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md
fn by_the_grain(
    work: &Work<'_>,
    ordered: &Toolpath,
    stock: &Stock,
) -> Result<Option<(Toolpath, Option<Ways>, Eased)>, RunError> {
    let r = work.resolved;
    let (Some(worst), Some(grains)) = (r.passes.against_grain, work.grains()) else {
        return Ok(None);
    };
    let turning = turns_by_grain(&r.own);
    let Some(mut read) = grain_read(work, ordered, stock, grains, turning) else {
        return Ok(None);
    };
    let mut turned = None;
    if let Some(back) = &read.back {
        let params = WaysParams {
            margin: work.tool.cutter_radius(),
            stay_down: r.linking.stay_down,
            tolerance: work.job.tolerance,
        };
        let (path, report) =
            ways(ordered, (&read.ahead, back), &params).map_err(in_op(work.name))?;
        if report.rings + report.passes + report.stretches > 0 {
            let Some(again) = grain_read(work, &path, stock, grains, false) else {
                return Ok(None);
            };
            read = again;
            indexed(work.name, &path)?;
            turned = Some((path, report));
        } else {
            turned = Some((ordered.clone(), report));
        }
    }
    let (path, ways) = match turned {
        Some((path, report)) => (path, Some(report)),
        None => (ordered.clone(), None),
    };
    // The chip is known where the spindle's speed and the flutes are.
    let teeth = work
        .spec
        .flutes
        .filter(|&f| f > 0 && r.feeds.rpm > 0)
        .map(|f| f64::from(f) * f64::from(r.feeds.rpm));
    let params = EaseParams {
        feed: r.feeds.feed,
        worst,
        teeth,
        thinnest: THINNEST,
        // A tenth of the tool: a change of feed over less is over before
        // the tool has passed it.
        shortest: 0.1 * work.spec.diameter,
    };
    let (eased, report) = ease(&path, &read.ahead, &read.met, &params).map_err(in_op(work.name))?;
    Ok(Some((eased, ways, report)))
}

/// A path read against the grain ([`grain_read`]): as it is cut, and, where
/// asked, as each move would meet it cut backwards; and what its tool met.
struct GrainRead {
    /// As it is cut.
    ahead: GrainReading,
    /// Cut backwards, where asked.
    back: Option<GrainReading>,
    /// What its tool met.
    met: crate::load::Engagement,
}

/// `path`, operation `work`'s passes, read against the grain `grains` lays,
/// as it is cut and, where `both`, backwards ([`GrainReading::both_ways`]);
/// none where its tool's meeting the material cannot be read. Read on a copy
/// of `stock`, the material as it stands before the operation, with the
/// passes cut into it unlinked: the surface they leave, which the reading
/// reads, is what linking them leaves, links cutting nothing of it.
fn grain_read(
    work: &Work<'_>,
    path: &Toolpath,
    stock: &Stock,
    grains: &Grains,
    both: bool,
) -> Option<GrainRead> {
    let tool = work.tool.base();
    let mut after = stock.clone();
    let mut recorder = Recorder::new(tool, work.spec.flutes, &after)?;
    // Each run of passes between two unplanned links cut on its own, as the
    // linker cuts what it links: a link is a straight line from one pass to
    // the next, which the simulator would cut as a rapid, through material
    // the next pass is to cut, and a move that cuts nothing reads nothing.
    let moves = path.moves();
    let mut start = 0;
    for end in (1..moves.len())
        .filter(|&k| moves.get(k).is_some_and(|m| m.role == MoveRole::Link))
        .chain([moves.len()])
    {
        let chunk = moves.get(start..end).unwrap_or_default();
        if chunk.len() > 1 {
            let mut reading = Reading::new(Some(&mut recorder), chunk, start);
            after.sweep_watched(&sim_moves_of(chunk), work.tool, &mut reading);
        }
        start = end;
    }
    let met = recorder.finish();
    let spindle = work.spec.spindle;
    let (ahead, back) = if both {
        let (ahead, back) = GrainReading::both_ways(path, &met, grains, spindle, &after, tool);
        (ahead, Some(back))
    } else {
        (
            GrainReading::of(path, &met, grains, spindle, &after, tool),
            None,
        )
    };
    Some(GrainRead { ahead, back, met })
}

/// `target`, less each feature whose own passes, worked out alone, would
/// bring the tool within a fixture's clearance as `held` holds it, and what
/// each fixture so kept from being cut: a feature half cut, a hole drilled
/// part of the way round or a thread milled in pieces, is no feature, so it
/// is cut whole or not at all. Of a 2D chamfer's edges, only one round a hole
/// is a feature so; the rest are trimmed as a finish is.
fn reached_features(
    work: &Work<'_>,
    target: &Target,
    stock: &Stock,
    held: &FixturesHeld<'_>,
) -> Result<(Target, Vec<LeftBy>), RunError> {
    let mut left = nothing_left(work);
    // Fixture in the way of the paths of `target` alone, if any.
    let blocked = |one: &Target| -> Result<Option<usize>, RunError> {
        let (path, ..) = strategy_paths(work, one, stock, &mut Vec::new())?;
        Ok(first_within(&path, held))
    };
    let mut skip = |fixture: usize, what: &'static str, at: glam::DVec2| {
        if let Some(l) = left.get_mut(fixture) {
            l.skipped.push(Skipped {
                what,
                at: [at.x, at.y],
            });
        }
    };
    let reached = match target {
        Target::Holes(holes) => {
            let mut kept = Vec::new();
            for h in holes {
                match blocked(&Target::Holes(vec![*h]))? {
                    Some(f) => skip(f, "hole", h.at),
                    None => kept.push(*h),
                }
            }
            Target::Holes(kept)
        }
        Target::Rounds(rounds) => {
            let mut kept = Vec::new();
            for r in rounds {
                match blocked(&Target::Rounds(vec![*r]))? {
                    Some(f) => skip(f, if r.boss { "boss" } else { "round wall" }, r.at),
                    None => kept.push(*r),
                }
            }
            Target::Rounds(kept)
        }
        Target::Slots(slots) => {
            let mut kept = Vec::new();
            for s in slots {
                match blocked(&Target::Slots(vec![s.clone()]))? {
                    Some(f) => skip(f, "slot", s.middle.start.truncate()),
                    None => kept.push(s.clone()),
                }
            }
            Target::Slots(kept)
        }
        Target::Engravings(shapes) => {
            let mut kept = Vec::new();
            for s in shapes {
                match blocked(&Target::Engravings(vec![s.clone()]))? {
                    Some(f) => {
                        let at = s
                            .loops
                            .first()
                            .map_or(glam::DVec2::ZERO, |l| l.start.truncate());
                        skip(f, "shape", at);
                    }
                    None => kept.push(s.clone()),
                }
            }
            Target::Engravings(kept)
        }
        Target::Chamfers(chamfers) => {
            let tolerance = work.job.tolerance;
            let mut edges = Vec::new();
            for e in &chamfers.edges {
                // Round a hole: closed, the part outside it.
                let hole =
                    e.curve.is_closed(tolerance) && (e.curve.signed_area() > 0.0) != e.part_on_left;
                let one = || Chamfers {
                    edges: vec![e.clone()],
                    others: chamfers.others.clone(),
                };
                match hole
                    .then(|| blocked(&Target::Chamfers(one())))
                    .transpose()?
                    .flatten()
                {
                    Some(f) => skip(f, "chamfer round a hole", e.curve.start.truncate()),
                    None => edges.push(e.clone()),
                }
            }
            Target::Chamfers(Chamfers {
                edges,
                others: chamfers.others.clone(),
            })
        }
        Target::Limit(limit) => Target::Limit(limit.clone()),
        Target::Areas(areas) => Target::Areas(areas.clone()),
        Target::Curves(curves) => Target::Curves(curves.clone()),
        Target::Along(limit, curves) => Target::Along(limit.clone(), curves.clone()),
    };
    Ok((reached, left))
}

/// The fixture, by its place, whose clearance `path`'s passes, each from
/// where it starts, would first bring the tool within, as `held` holds it;
/// `None` where they keep out of all of them. Each pass is gone down to
/// from above, which keeps out where its start does: a fixture is met from
/// above.
fn first_within(path: &Toolpath, held: &FixturesHeld<'_>) -> Option<usize> {
    path.pass_list().find_map(|pass| {
        let mut moves = pass.join_moves.iter().chain(pass.body);
        let start = moves.next()?.to;
        if let Some(i) = held.inside_at(start) {
            return Some(i.fixture);
        }
        let mut at = start;
        moves.find_map(|m| {
            let within = held.along(at, m).map(|i| i.fixture);
            at = m.to;
            within
        })
    })
}

/// What each of the setup's fixtures made `work`'s operation leave, in
/// their order, nothing yet.
fn nothing_left(work: &Work<'_>) -> Vec<LeftBy> {
    work.fixtures
        .iter()
        .enumerate()
        .map(|(fixture, f)| LeftBy {
            fixture,
            name: f.name().to_string(),
            ..LeftBy::default()
        })
        .collect()
}

/// Operation `work`'s strategy's paths, to `target`, before they are kept
/// to its heights and faces, ordered and linked: `stock`, the material as it
/// stands, read only by a strategy that clears what was left.
fn strategy_paths(
    work: &Work<'_>,
    target: &Target,
    stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let limit = target.limit();
    match work.resolved.own {
        Own::Adaptive {
            direction,
            flat_areas,
            machine_cavities,
            min_cutting_radius,
            order,
            rest_machining,
            ignore_stock_less_than,
            min_flat_stepdown,
            min_axial_engagement,
            shallow_areas,
            min_shallow_stepdown,
            max_shallow_stepover,
            slot_clearing,
            stay_down_level,
            stay_down_clearance,
            lift_height,
            feed_from_cut,
            machine,
        } => adaptive_paths(
            work,
            AdaptiveAsked {
                shared: AdaptiveShared {
                    direction,
                    min_cutting_radius,
                    slot_clearing,
                    stay_down_level,
                    stay_down_clearance,
                    lift_height,
                    feed_from_cut,
                    machine,
                },
                flat_areas,
                machine_cavities,
                order,
                rest_machining,
                ignore_stock_less_than,
                min_flat_stepdown,
                min_axial_engagement,
                shallow_areas,
                min_shallow_stepdown,
                max_shallow_stepover,
            },
            limit,
            warnings,
        ),
        Own::Adaptive2d {
            direction,
            min_cutting_radius,
            even_stepdowns,
            order,
            slot_clearing,
            stay_down_level,
            stay_down_clearance,
            lift_height,
            feed_from_cut,
            machine,
        } => adaptive_2d_paths(
            work,
            Adaptive2dAsked {
                shared: AdaptiveShared {
                    direction,
                    min_cutting_radius,
                    slot_clearing,
                    stay_down_level,
                    stay_down_clearance,
                    lift_height,
                    feed_from_cut,
                    machine,
                },
                even_stepdowns,
                order,
            },
            target.areas(),
            warnings,
        ),
        Own::Spiral3d { order, .. } => spiral_3d_paths(work, order, limit, warnings),
        Own::GrainFinish { split, .. } => grain_paths(work, split, limit, warnings),
        Own::Contour { direction, order } => {
            contour_paths(work, (direction, order), limit, warnings)
        }
        Own::Face {
            angle,
            direction,
            pass_extension,
            stock_offset,
            padding_left,
            padding_right,
            padding_front,
            padding_back,
        } => face_paths(
            work,
            (angle, direction),
            (
                pass_extension,
                stock_offset,
                Padding {
                    left: padding_left,
                    right: padding_right,
                    front: padding_front,
                    back: padding_back,
                },
            ),
            warnings,
        ),
        Own::Drill { .. } => drill_paths(work, target.holes(), warnings),
        Own::Parallel { angle } => parallel_paths(work, angle, limit, warnings),
        Own::Scallop { direction, order } => {
            scallop_paths(work, (direction, order), limit, warnings)
        }
        Own::Ramp {
            direction,
            flat_areas,
        } => ramp_paths(work, (direction, flat_areas), limit, warnings),
        Own::Pencil {
            direction,
            bitangency_angle,
            overthickness,
            stepovers,
        } => pencil_paths(
            work,
            &PencilAsked {
                direction,
                bitangency_angle,
                overthickness,
                stepovers,
            },
            limit,
            warnings,
        ),
        Own::Project {
            direction,
            axial_offset,
        } => project_paths(
            work,
            (direction, axial_offset),
            (limit, target.curves()),
            warnings,
        ),
        Own::Morph { direction } => {
            morph_paths(work, direction, (limit, target.curves()), warnings)
        }
        Own::Flat { order, .. } => flat_paths(work, order, limit, warnings),
        Own::Spiral {
            centre,
            inner_radius,
            outer_radius,
            order,
            ..
        } => spiral_paths(
            work,
            (centre, inner_radius, outer_radius),
            order,
            limit,
            warnings,
        ),
        Own::Radial {
            centre,
            inner_radius,
            outer_radius,
            angle_from,
            angle_to,
            direction,
        } => radial_paths(
            work,
            (centre, inner_radius, outer_radius),
            (angle_from, angle_to, direction),
            limit,
            warnings,
        ),
        Own::MorphedSpiral { centre, order, .. } => {
            morphed_spiral_paths(work, centre, order, limit, warnings)
        }
        Own::PocketClearing {
            min_ring_length,
            flat_areas,
            ..
        } => pocket_clearing_paths(work, min_ring_length, flat_areas, limit, stock, warnings),
        Own::Profile { .. } | Own::Pocket { .. } => planar_paths(work, target.areas(), warnings),
        Own::Bore {
            down,
            stepovers,
            repeat,
            lead_to_center,
            ..
        } => bore_paths(
            work,
            down,
            RoundAsked {
                stepovers,
                repeat,
                lead_to_center,
            },
            target.rounds(),
            warnings,
        ),
        Own::Circular {
            stepovers,
            repeat,
            even_stepdowns,
            lead_to_center,
            ..
        } => circular_paths(
            work,
            RoundAsked {
                stepovers,
                repeat,
                lead_to_center,
            },
            even_stepdowns,
            target.rounds(),
            warnings,
        ),
        Own::Thread {
            pitch,
            pitch_diameter_offset,
            hand,
            stepovers,
            helical_leads,
            lead_to_center,
            ..
        } => thread_paths(
            work,
            ThreadAsked {
                pitch,
                offset: pitch_diameter_offset,
                hand,
                stepovers,
                helical: helical_leads,
                lead_to_center,
            },
            target.rounds(),
            warnings,
        ),
        Own::Slot {
            backoff_distance,
            ramp_clearance_height,
            repeat,
            ramp_stepdown,
            ..
        } => slot_paths(
            work,
            (backoff_distance, ramp_clearance_height, repeat),
            ramp_stepdown,
            target.slots(),
        ),
        Own::Trace {
            compensation,
            axial_offset,
            pass_extension,
            max_angle,
            stepdowns,
            order,
            both_ways,
            repeat,
            preserve_order,
            ..
        } => trace_paths(
            work,
            TraceAsked {
                beside: match compensation {
                    Compensation::Center => Beside::On,
                    Compensation::Left => Beside::Left,
                    Compensation::Right => Beside::Right,
                },
                axial_offset,
                pass_extension,
                max_angle,
                stepdowns,
                by_depth: order == ContourOrder::ByDepth,
                both_ways,
                repeat,
                preserve_order,
            },
            target.curves(),
            warnings,
        ),
        Own::Chamfer2d {
            width,
            tip_offset,
            clearance,
            finishing_overlap,
            preserve_order,
            lead,
        } => chamfer_paths(
            work,
            ChamferAsked {
                width,
                tip_offset,
                clearance,
                finishing_overlap,
                preserve_order,
                lead,
            },
            target.chamfers().ok_or_else(|| {
                in_op(work.name)(crate::strategy::chamfer::ChamferError::NothingPicked)
            })?,
            warnings,
        ),
        Own::Engrave {
            depth,
            sharp_corner_angle,
        } => engrave_paths(
            work,
            EngraveAsked {
                depth,
                sharp_corner_angle,
            },
            target.engravings().ok_or_else(|| {
                in_op(work.name)(crate::strategy::engrave::EngraveError::NothingPicked)
            })?,
            warnings,
        ),
    }
}

/// In a debug build, that the index of `path`'s passes fits its moves
/// ([`Toolpath::check`]): where operation `name`'s path is planned, kept clear
/// of the holder and linked, so every test that runs an operation holds it.
/// A release build leaves it to the tests.
fn indexed(name: &str, path: &Toolpath) -> Result<(), RunError> {
    if cfg!(debug_assertions) {
        path.check().map_err(in_op(name))?;
    }
    Ok(())
}

/// Link `planned`, operation `work`'s passes, over `stock`, the material as the
/// operations before it left it, and cut them into it as they are linked,
/// telling `watch` how far it has got.
pub(super) fn cut_operation(
    work: &Work<'_>,
    planned: &Arc<Planned>,
    stock: &mut Stock,
    watch: &Watch,
) -> Result<OperationResult, RunError> {
    let name = work.name;
    let Planned {
        ordered,
        passes,
        detail,
        warnings,
        travel_saved,
        smoothing,
        corners,
        fixtures,
    } = &**planned;
    let (passes, travel_saved, smoothing, corners) = (*passes, *travel_saved, *smoothing, *corners);
    let mut detail = detail.clone();
    let mut warnings = warnings.clone();
    // Its stages are timed within the operation's `cut` (decision 0126).
    let timer = watch.timer().within("cut");

    // The rest of the tool kept clear of the part and the material as the
    // operation asks, before the passes are linked.
    let held = timer.time("hold clear", || {
        held_clear(work, ordered, stock, &mut warnings)
    })?;
    if let Some((kept, _)) = &held {
        mark_undrilled(kept, &mut detail);
    }
    let (ordered, passes) = match &held {
        Some((kept, after)) => (kept, *after),
        None => (ordered, passes),
    };
    indexed(name, ordered)?;
    // A drilling's holes drilled from the top of the stock over each as it
    // stands, where that is above the rim.
    let from_the_stock = drilled_from_the_stock(work, ordered, stock, &mut detail)?;
    let ordered = from_the_stock.as_ref().unwrap_or(ordered);
    indexed(name, ordered)?;
    // Cut by the grain, where it asks: its stretches against it turned to
    // climb where it cuts both ways, and fed slower, read on the material it
    // really cuts, as it stands now.
    let grained = timer.time("grain", || by_the_grain(work, ordered, stock))?;
    let (ordered, grain_ways, grain_eased) = match &grained {
        Some((path, ways, eased)) => (path, *ways, Some(*eased)),
        None => (ordered, None, None),
    };
    indexed(name, ordered)?;

    // Traverses clear the material as it stood before the operation, and go
    // from one part of the setup to another as its retraction says; the tool
    // comes and goes over the highest of it.
    let stood_z = highest(stock);
    let (clearance, parts, (arrive_z, retract_z)) = traverses(work, stock, stood_z)?;
    let clearance = BetweenParts {
        inner: &clearance,
        parts: &parts,
        retract: retract_z,
    };
    // From one group of blocks apart to another, never staying down and at
    // the clearance height, over whatever stands between them that the job
    // does not know of, as a clamp may.
    let apart = blocks_apart(work);
    let clearance = BetweenParts {
        inner: &clearance,
        parts: &apart,
        retract: arrive_z,
    };

    // Linked over the material as each pass leaves it, and cut into it as linked.
    let before = stock.volume();
    let surface = OnPart::new(work.world, work.surfaces, work.tool, work.job.tolerance)?;
    let tolerance = work.job.tolerance;
    let (assembly, body) = watched(work.job, work.resolved, work.spec, work.held_on());
    let assembly = Some(assembly);
    // Links lift over the material by the rest of the tool too, where the
    // operation keeps it clear: the material as it stood before it, as the
    // cutter's own clearance is.
    let link_body = work.held_body();
    let stood = link_body.as_ref().map(|_| stock.clone());
    let link_guard = link_body
        .as_ref()
        .zip(stood.as_ref())
        .map(|(body, stood)| Guard::new(stood, body, tolerance));
    let clearance = HeldClearance {
        inner: &clearance,
        held: link_guard.as_ref().zip(stood.as_ref()),
    };
    // And over every fixture, the whole tool kept all of each clearance
    // from it: the cutter and the rest of it, as the operation's moves may
    // read the machine ([`Work::machine`]).
    let fixtures_held = work.fixtures_held()?;
    let clearance = ClearOfFixtures {
        inner: &clearance,
        held: fixtures_held.as_ref(),
    };
    let mut cutting = Cutting::new(
        stock,
        (work.tool, work.spec),
        body.as_ref(),
        tolerance,
        watch.reads_chips(),
    );
    let (path, mut links) = timer
        .time("link and cut", || {
            link_watched(
                ordered,
                &clearance,
                &mut cutting,
                &surface,
                &link_params(work, arrive_z),
                watch,
            )
        })
        .map_err(in_op(name))?;
    indexed(name, &path)?;
    // Adaptive clearing makes its own links at the level, and its own helixes
    // and ramps: they are the operation's as much as the linker's are.
    if let StrategyDetail::Adaptive(r) | StrategyDetail::Adaptive2d(r) = &detail {
        links.links_resolved += r.stayed_down;
        links.stayed_down += r.stayed_down;
        links.helixes += r.helixes;
        links.ramps += r.ramps;
    }
    let sim = SimReport {
        removed_mm3: (before - cutting.stock.volume()).max(0.0),
        rapid_contacts: cutting.rapid_contacts,
        deepest_rapid_contact_mm: cutting.deepest,
    };
    let engagement = cutting.recorder.take().map(|r| Arc::new(r.finish()));
    let plunges = cutting.plunges.take().map(|w| Arc::new(w.finish()));
    let contacts = body
        .as_ref()
        .map_or_else(Vec::new, |b| contacts_of(b, &cutting.contacts));
    let (steep, deepest) = cut_warnings(
        (work.resolved.passes.max_cut_step, Lengths(work.job.unit)),
        &path,
        (&links, &sim, &contacts),
        &mut warnings,
    );

    Ok(OperationResult {
        path: Arc::new(path),
        sim,
        passes,
        travel_saved,
        links,
        clearance_z: arrive_z,
        stood_z,
        steep_cut_descents: steep,
        deepest_cut_descent_mm: deepest,
        smoothing,
        corners,
        grain_eased,
        grain_ways,
        warnings,
        planned: Some(Arc::clone(planned)),
        assembly,
        contacts,
        engagement,
        plunges,
        fixtures: fixtures.clone(),
        // The rest is the operation's own: its name, strategy, tool and what
        // it resolved to.
        ..result_of(
            (name, work.strategy, detail),
            (Some(work.resolved), Some(work.spec)),
            Made::Generated,
        )
    })
}

/// A drilling's report, `detail`, saying which holes keeping the rest of
/// the tool clear left undrilled: those whose pass is gone from `kept`.
fn mark_undrilled(kept: &Toolpath, detail: &mut StrategyDetail) {
    if let StrategyDetail::Drill(report) = detail {
        let drilled: Vec<u32> = kept.pass_list().filter_map(|p| p.facts.target).collect();
        report.undrilled = (0..report.holes.len())
            .filter(|&i| u32::try_from(i).is_ok_and(|i| !drilled.contains(&i)))
            .collect();
    }
}

/// What `work`'s traverses keep clear of over `stock`, the material as it
/// stood before the operation, the highest of which is `stood`, and the parts
/// of the setup they go between; the height the tool arrives and leaves at,
/// and the retract height.
///
/// Traverses clear the material as it stood before the operation: never
/// lower than it will stand, so they are safe whatever the operation cuts
/// first. Between cuts, the safe distance over it, the least it lifts; with a
/// full one, the retract height or higher. The clearance height is where the
/// tool arrives and leaves: no lower than the highest of the stock and the
/// safe distance over it, nor than every fixture's top and its
/// clearance, where the setup has any, since where the tool comes from to the
/// first move, goes to after the last and crosses at between tool changes is
/// not known.
fn traverses(
    work: &Work<'_>,
    stock: &Stock,
    stood: Option<f64>,
) -> Result<(ClearanceField, Parts, (f64, f64)), RunError> {
    let (name, ctx, r) = (work.name, work.heights, work.resolved);
    let clearance_z = r.heights.clearance.resolve(ctx);
    let over_stock = stood.map(|z| z + r.linking.safe_distance);
    let arrive_z = [over_stock, work.fixtures.above_all()]
        .into_iter()
        .flatten()
        .fold(clearance_z, f64::max);
    let retract_z = r.heights.retract.resolve(ctx);
    let clearance = ClearanceField::new(stock.top().clone(), r.linking.safe_distance, clearance_z)
        .map_err(in_op(name))?;
    // With a minimum retraction, from one part of the setup to another at
    // the retract height or higher, lifting first; a full one is at it
    // everywhere already.
    let (clearance, parts) = match r.linking.retraction {
        Retraction::Minimum => (
            clearance,
            Parts::of(work.prepared.shadow().map_err(in_op(name))?.area()),
        ),
        Retraction::Full => (clearance.at_least(retract_z), Parts::default()),
    };
    Ok((clearance, parts, (arrive_z, retract_z)))
}

/// The highest `stock` stands anywhere: `None` where it stands nowhere.
fn highest(stock: &Stock) -> Option<f64> {
    stock
        .top()
        .data()
        .iter()
        .copied()
        .filter(|h| h.is_finite())
        .map(f64::from)
        .reduce(f64::max)
}

/// The groups of the setup's blocks that `work`'s operation machines apart
/// ([`Work::groups`]), each the box round its blocks, as parts a link goes
/// between ([`BetweenParts`]): none where they all meet.
fn blocks_apart(work: &Work<'_>) -> Parts {
    let groups = work.groups();
    if groups.len() < 2 {
        return Parts::default();
    }
    Parts::of_pieces(
        groups
            .iter()
            .map(|g| {
                let (lo, hi, _) = group_box(work.blocks, g);
                Region::rectangle(lo, hi)
            })
            .collect(),
    )
}

/// What an operation's `path` is worth a person's attention for once cut,
/// added to `warnings`: where the rest of the tool met the material
/// (`contacts`), plunges the linker (`links`) did not start above the
/// surface, links left unresolved, rapids the simulator (`sim`) found in
/// material, and a steep descent at cutting feed deeper than the operation
/// allows, `max_cut_step`, each length said in `u`. How many steep descents
/// it has, and the deepest, in millimetres.
fn cut_warnings(
    (max_cut_step, u): (f64, Lengths),
    path: &Toolpath,
    (links, sim, contacts): (&LinkReport, &SimReport, &[Contact]),
    warnings: &mut Vec<String>,
) -> (u64, f64) {
    warnings.extend(contact_warning(contacts, u));
    if links.suspicious_plunges > 0 {
        warnings.push(format!(
            "{} above the surface.",
            many(
                links.suspicious_plunges,
                "plunge does not start",
                "plunges do not start"
            )
        ));
    }
    if path.has_unplanned_links() {
        warnings.push(
            "The toolpath has gaps between cuts with no planned move, so it cannot be run.".into(),
        );
    }
    if sim.rapid_contacts > 0 {
        warnings.push(format!(
            "{} through the stock, up to {} deep.",
            many(sim.rapid_contacts, "rapid move goes", "rapid moves go"),
            u.len(sim.deepest_rapid_contact_mm, 2)
        ));
    }
    let start = path.moves().first().map_or(glam::DVec3::ZERO, |m| m.to);
    let (steep, deepest) = path.steep_cut_descents(start, PLUNGE_RATIO);
    if deepest > max_cut_step {
        warnings.push(format!(
            "A cutting move plunges {} down at once, more than the {} the tool may take ({} \
             in all).",
            u.len(deepest, 2),
            u.len(max_cut_step, 2),
            many(steep, "steep plunge", "steep plunges")
        ));
    }
    (steep, deepest)
}

/// The whole tool `spec` as it is held on `machine`, and the rest of it,
/// above the flutes, as it is watched for meeting the material as an
/// operation that resolved to `r` cuts: `None` where there is nothing above
/// the flutes.
///
/// Narrower by twice its tolerance, the job's and smoothing's together: the
/// wall one pass left and the tool on another are each where they should be
/// to within it, so two passes along one wall at different levels may be
/// that far apart, and a shank as wide as its cutter rides against what the
/// other left without, past what the job allows, meeting it.
fn watched(
    job: &Job,
    r: &Resolved,
    spec: &ToolSpec,
    machine: Option<&Machine>,
) -> (Assembly, Option<Body>) {
    let assembly = Assembly::of(spec, machine);
    let shrink = -2.0 * r.total_tolerance(job.tolerance);
    let body = Some(assembly.body(shrink, shrink)).filter(|b| !b.is_empty());
    (assembly, body)
}

/// Where `body`, the rest of the tool, met the material, from what the
/// simulator found (`met`: the move, how far in, how far from the axis).
fn contacts_of(body: &Body, met: &[(usize, f64, f64)]) -> Vec<Contact> {
    met.iter()
        .filter_map(|&(at, depth, distance)| {
            let (piece, _) = body.piece_at(distance)?;
            Some(Contact { at, piece, depth })
        })
        .collect()
}

/// What an operation's result says of `contacts`, where the rest of the tool
/// met the material: the deepest, and how many, where it met any, how deep
/// said in `u`.
fn contact_warning(contacts: &[Contact], u: Lengths) -> Option<String> {
    let c = contacts.iter().max_by(|a, b| a.depth.total_cmp(&b.depth))?;
    Some(format!(
        "The tool's {} hits the stock on {}, up to {} deep.",
        c.piece.name(),
        many(contacts.len(), "move", "moves"),
        u.len(c.depth, 2)
    ))
}

/// `made`, the result of an operation that resolves to `r`, kept from a run
/// for another machine, its tool `spec` cutting as `tool`, with what is read
/// of the rest of the tool
/// read anew as it is held on `machine`: its path cut again into `stock`,
/// the material before it, the rest of the tool watched as it goes, what the
/// tool meets read again where the run reads it (`chips`). Its path is as it
/// was: a result is kept from a run for another machine only where the
/// machine cannot change its moves ([`machine_shapes`]), and so it holds no
/// warning of its Shaft and Holder settings, and the one of what the rest of
/// the tool met is the first after those of its passes.
pub(super) fn held_anew(
    (job, r): (&Job, &Resolved),
    (spec, tool): (&ToolSpec, &EffectiveTool),
    machine: Option<&Machine>,
    made: &mut OperationResult,
    (stock, chips): (&mut Stock, bool),
) {
    let (assembly, body) = watched(job, r, spec, machine);
    let mut recorder = Recorder::if_read(chips, tool.base(), spec.flutes, stock);
    let mut plunges = PlungeWatch::if_watched(spec, tool);
    let sim = sim_moves(&made.path);
    let mut reading =
        Reading::new(recorder.as_mut(), made.path.moves(), 0).with_plunges(plunges.as_mut());
    let before = stock.volume();
    made.stood_z = highest(stock);
    let (swept, met) = match &body {
        Some(b) => {
            let mut guard = Guard::new(stock, b, job.tolerance);
            let (swept, met) = stock.sweep_guarded(&sim, tool, &mut guard, &mut reading);
            let met: Vec<(usize, f64, f64)> =
                met.iter().map(|c| (c.at, c.depth, c.distance)).collect();
            (swept, met)
        }
        None => (stock.sweep_watched(&sim, tool, &mut reading), Vec::new()),
    };
    made.sim = SimReport {
        removed_mm3: (before - stock.volume()).max(0.0),
        rapid_contacts: swept.rapid_contacts,
        deepest_rapid_contact_mm: swept.deepest_rapid_contact_mm,
    };
    made.engagement = recorder.map(|r| Arc::new(r.finish()));
    made.plunges = plunges.map(|w| Arc::new(w.finish()));
    let contacts = body
        .as_ref()
        .map_or_else(Vec::new, |b| contacts_of(b, &met));
    // The warning of what the rest of the tool met, in its place.
    let u = Lengths(job.unit);
    let at = made.planned.as_ref().map_or(0, |p| p.warnings.len());
    if contact_warning(&made.contacts, u).is_some() && at < made.warnings.len() {
        made.warnings.remove(at);
    }
    if let Some(w) = contact_warning(&contacts, u) {
        made.warnings.insert(at.min(made.warnings.len()), w);
    }
    made.contacts = contacts;
    made.assembly = Some(assembly);
}

/// What stands for operation `op` left out of a run: no paths, nothing cut.
/// `spec` is its tool, if it names one the job has, and `r` what it resolves
/// to with it, as a run of it would. Of `op` itself it reads only its name
/// and which strategy it is.
pub(super) fn not_made(
    op: &Operation,
    (r, spec): (Option<&Resolved>, Option<&ToolSpec>),
    made: Made,
) -> OperationResult {
    let detail = match op.strategy {
        StrategySpec::Parallel { .. } => StrategyDetail::Parallel(Default::default()),
        StrategySpec::Scallop { .. } => StrategyDetail::Scallop(Default::default()),
        StrategySpec::Spiral3d { .. } => StrategyDetail::Spiral3d(Default::default()),
        StrategySpec::GrainFinish { .. } => StrategyDetail::GrainFinish(Default::default()),
        StrategySpec::Contour { .. } => StrategyDetail::Contour(Default::default()),
        StrategySpec::Ramp { .. } => StrategyDetail::Ramp(Default::default()),
        StrategySpec::Pencil { .. } => StrategyDetail::Pencil(Default::default()),
        StrategySpec::Project { .. } => StrategyDetail::Project(Default::default()),
        StrategySpec::Morph { .. } => StrategyDetail::Morph(Default::default()),
        StrategySpec::Flat { .. } => StrategyDetail::Flat(Default::default()),
        StrategySpec::Spiral { .. } => StrategyDetail::Spiral(Default::default()),
        StrategySpec::Radial { .. } => StrategyDetail::Radial(Default::default()),
        StrategySpec::MorphedSpiral { .. } => StrategyDetail::MorphedSpiral(Default::default()),
        StrategySpec::PocketClearing { .. } => StrategyDetail::PocketClearing(Default::default()),
        StrategySpec::Adaptive { .. } => StrategyDetail::Adaptive(Default::default()),
        StrategySpec::Profile { .. } => StrategyDetail::Profile(Default::default()),
        StrategySpec::Pocket { .. } => StrategyDetail::Pocket(Default::default()),
        StrategySpec::Face { .. } => StrategyDetail::Face(Default::default()),
        StrategySpec::Drill { .. } => StrategyDetail::Drill(no_holes(r)),
        StrategySpec::Bore { .. } => StrategyDetail::Bore(RoundReport::default()),
        StrategySpec::Circular { .. } => StrategyDetail::Circular(RoundReport::default()),
        StrategySpec::Thread { .. } => StrategyDetail::Thread(Default::default()),
        StrategySpec::Slot { .. } => StrategyDetail::Slot(SlotReport::default()),
        StrategySpec::Trace { .. } => StrategyDetail::Trace(TraceReport::default()),
        StrategySpec::Chamfer2d { .. } => StrategyDetail::Chamfer2d(Default::default()),
        StrategySpec::Engrave { .. } => StrategyDetail::Engrave(Default::default()),
        StrategySpec::Adaptive2d { .. } => StrategyDetail::Adaptive2d(Default::default()),
    };
    result_of((&op.name, op.strategy.name(), detail), (r, spec), made)
}

/// A drilling's report before it drills a hole: its pecks, its dwell and its
/// feed down as its run would use them, `r`; none without a tool.
fn no_holes(r: Option<&Resolved>) -> DrillReport {
    let mut report = DrillReport {
        holes: Vec::new(),
        undrilled: Vec::new(),
        peck: None,
        peck_by_depth: false,
        dwell: None,
        feed: 0.0,
    };
    if let Some(r) = r
        && let Own::Drill {
            pecks,
            peck_given,
            dwell,
            ..
        } = r.own
    {
        report.peck = peck_given;
        report.peck_by_depth = matches!(pecks, Pecks::ByDepth { .. });
        report.dwell = dwell;
        report.feed = r.feeds.plunge;
    }
    report
}

/// An operation's result with no paths, nothing cut: operation `name`, of
/// `strategy`, its report `detail`, made as `made`, with tool `spec` and
/// what it resolved to with it, `r`, where it names one the job has.
///
/// Its name, strategy, tool and what it resolved to are what any result of
/// the operation carries, so a result worked out takes them from here too.
fn result_of(
    (name, strategy, detail): (&str, &'static str, StrategyDetail),
    (r, spec): (Option<&Resolved>, Option<&ToolSpec>),
    made: Made,
) -> OperationResult {
    OperationResult {
        name: name.to_owned(),
        strategy,
        path: Arc::new(Toolpath::new()),
        tool_number: spec.map_or(0, |t| t.number),
        rpm: r.map_or(0, |r| r.feeds.rpm),
        tool_comment: spec.map(|t| t.comment.clone()).unwrap_or_default(),
        spindle: spec.map(|t| t.spindle).unwrap_or_default(),
        coolant: spec.map(|t| t.coolant).unwrap_or_default(),
        sim: SimReport::default(),
        passes: 0,
        travel_saved: 0.0,
        detail,
        links: LinkReport::default(),
        smoothing: None,
        corners: None,
        grain_eased: None,
        grain_ways: None,
        clearance_z: 0.0,
        stood_z: None,
        steep_cut_descents: 0,
        deepest_cut_descent_mm: 0.0,
        // Without a tool, the cut step of a strategy that has none.
        max_cut_step: r.map_or(Passes::default().max_cut_step, |r| r.passes.max_cut_step),
        warnings: Vec::new(),
        made,
        planned: None,
        assembly: None,
        contacts: Vec::new(),
        engagement: None,
        plunges: None,
        fixtures: Vec::new(),
        resolved: r.cloned(),
    }
}
