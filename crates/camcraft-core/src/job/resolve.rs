//! An operation resolved: every value its run uses, worked out once from the
//! operation, its tool, its job and the machine it is generated for, so that
//! nothing is left to work out later ([decision 0085]).
//!
//! A setting a job file leaves out reads as its format's default
//! ([`super::defaults`]), and for some settings that default is "worked out
//! when the job runs": a ramp feed from the cutting feed, lead sizes from the
//! tool, a drill's peck from its diameter. Those rules are here, in
//! [`Operation::resolve`], and [`Resolved`] holds what they give. An option
//! left in it means off, never "work it out"; where the part decides (a
//! height measured from the stock, a spiral's centre, how deep each hole is)
//! the value is a named rule, so the record of what this gives
//! (`crates/camcraft-core/job-resolved/`) still shows it.
//!
//! What is resolved is never saved: a job keeps what it says, and the
//! fingerprint of a posted program hashes the setup as saved.
//!
//! [decision 0085]: ../../../../docs/decisions/0085-an-operation-resolved.md

use serde::Serialize;

use super::{
    Compensation, ContourOrder, CutDirection, Entry, FaceDirection, FeedOptimizationSizes,
    FinishingSizes, Height, HeightContext, HeightRef, HolderClearance, HolderMode, Job, LeadSizes,
    Links, Machine, Operation, Outline, PassOrder, Picks, ProfileSide, ProjectDirection,
    RadialDirection, Retraction, SpindleDirection, StockToLeave, StrategySpec, Tabs, ThreadHand,
    ToolSpec, Uses,
};
use crate::cutter::tool::Cutter;
use crate::strategy::drilling::{PECK_DIAMETERS, break_through_depth, point_depth};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;

/// A rule that works out a value left out as a share of something, the
/// tool's diameter or the cutting feed, and the words a panel says it in:
/// the rule reads its share from here, so the number and its words cannot
/// part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    /// How much of it.
    pub part: f64,
    /// The rule, in words, as a panel says it beside what it comes to.
    pub words: &'static str,
}

impl Share {
    /// Its part of `whole`.
    pub fn of(self, whole: f64) -> f64 {
        self.part * whole
    }
}

/// A ramp's or a helix's feed left out: of the cutting feed.
pub const RAMP_FEED: Share = Share {
    part: 0.6,
    words: "60% of the cutting feed",
};

/// The radius of a finish's vertical leads, and each size of a profile's or
/// a pocket's leads, left out: of the tool's diameter.
pub const LEAD_SIZE: Share = Share {
    part: 0.1,
    words: "a tenth of the tool",
};

/// The stepover of a pocket's finishing passes left out: of the tool's
/// diameter.
pub const FINISHING_STEPOVER: Share = Share {
    part: 0.1,
    words: "a tenth of the tool",
};

/// How many finishing passes a pocket has, left out.
pub const FINISHING_PASSES: u32 = 1;

/// The feed along a pocket's last finishing pass left out, in words: the
/// cutting feed.
pub const FINISHING_FEED: &str = "the cutting feed";

/// The radius an arc is slowed along under feed optimisation, left out: of
/// the tool's radius.
pub const REDUCED_FEED_RADIUS: Share = Share {
    part: 0.1,
    words: "a twentieth of the tool",
};

/// How far before and after a corner feed optimisation slows, left out: of
/// the tool's radius.
pub const REDUCED_FEED_DISTANCE: Share = Share {
    part: 0.4,
    words: "a fifth of the tool",
};

/// The feed slowed to, left out: of the cutting feed.
pub const REDUCED_FEED: Share = Share {
    part: 0.5,
    words: "half the cutting feed",
};

/// The spindle's speed left out, in words: the tool's.
pub const SPINDLE_SPEED: &str = "the tool's";

/// A face's pass extension left out, in words: the tool's radius, each
/// pass's tool centre just clear of the faced area's edge.
pub const PASS_EXTENSION: &str = "the tool's radius";

/// An engraving's depth left out: of how deep its tool's flank reaches.
pub const ENGRAVE_DEPTH: Share = Share {
    part: 0.95,
    words: "0.95 of how deep its flank reaches",
};

/// Every value an operation's run uses, resolved against its tool, its job
/// and the machine it is generated for ([`Operation::resolve`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resolved {
    /// Which of the settings every operation has its strategy uses: read
    /// with the rest, and recorded beside it.
    #[serde(skip)]
    pub uses: Uses,
    /// Its tool as the rules read it.
    pub tool: ToolUsed,
    /// Whether the material it cuts is on the tool's right: climbing with a
    /// clockwise spindle, or conventional with the other.
    pub kept_on_right: bool,
    /// Whether every pass cuts the same way, climbing or conventional, so the
    /// material is on the same side of each.
    pub one_way: bool,
    /// The range of slopes it keeps to, in degrees from level: its own, or
    /// every slope where its strategy has none.
    pub slopes: [f64; 2],
    /// How far past the stock's footprint, beyond the tool, a 3D
    /// operation's tool may sweep, in millimetres: the boundary's margin.
    pub margin: f64,
    /// Its feeds and speed.
    pub feeds: Feeds,
    /// How its passes are laid out.
    pub passes: PassesUsed,
    /// How it moves between cuts.
    pub linking: LinkingUsed,
    /// Where it travels, and the levels it cuts between.
    pub heights: HeightsUsed,
    /// What only its strategy has.
    pub own: Own,
}

/// An operation's tool, as the rules that size what is left out read it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ToolUsed {
    /// Its diameter, in millimetres.
    pub diameter: f64,
    /// Its cutter's radius, half the diameter, in millimetres.
    pub radius: f64,
    /// The radius of its corners, in millimetres: a ball's half its
    /// diameter, a flat's none.
    pub corner: f64,
    /// How long its flutes are, in millimetres: as given, or as long as a
    /// tool of its kind and size is taken to have ([`ToolSpec::flute_length`]).
    pub flute_length: f64,
    /// A drill's point angle, in degrees: as given, or 118°. None for a tool
    /// that is no drill.
    pub point_angle: Option<f64>,
    /// Whether its spindle turns clockwise, seen from above.
    pub clockwise: bool,
}

/// An operation's feeds, in mm/min, and its spindle speed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Feeds {
    /// Along a cut.
    pub feed: f64,
    /// Down into material.
    pub plunge: f64,
    /// Up out of a cut.
    pub retract: f64,
    /// Along a ramp or a helix: as given, or 60% of the cutting feed.
    pub ramp: f64,
    /// The spindle's speed, in revolutions a minute: as given, or the tool's.
    pub rpm: u32,
}

/// How an operation's passes are laid out, every value one its strategy
/// reads, the rest as a strategy that has none of it cuts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PassesUsed {
    /// The distance between passes, or for adaptive clearing its load, in
    /// millimetres.
    pub stepover: f64,
    /// The deepest each level may be, in millimetres. None: straight to the
    /// bottom in one, or a strategy that has no levels.
    pub stepdown: Option<f64>,
    /// The fine stepdown, in millimetres. None: no fine levels.
    pub fine_stepdown: Option<f64>,
    /// The stock to leave it cuts with: its own, less what its strategy does
    /// not use.
    pub stock_to_leave: StockToLeave,
    /// The tallest near-vertical drop it cuts down at the cutting feed, in
    /// millimetres: its own, or the default where its strategy has none.
    pub max_cut_step: f64,
    /// Its tabs. None: none.
    pub tabs: Option<Tabs>,
    /// Its finishing passes along the walls, every size its own or the
    /// tool's. None: none.
    pub finishing: Option<FinishingSizes>,
    /// How far its smoothed moves may stray from the passes, in millimetres:
    /// its own, or the job's tolerance. None: no smoothing.
    pub smoothing: Option<f64>,
    /// Its feed optimisation, every size its own or the tool's. None: none.
    pub feed_optimization: Option<FeedOptimizationSizes>,
    /// The feed on the stretch it cuts most against the stock's grain, as a
    /// share of the cutting feed, from above nothing to one: *Use grain
    /// direction* on. None: its feeds are not eased by the grain.
    pub against_grain: Option<f64>,
    /// How its tool's shank and holder are kept off the material.
    pub holder: HolderClearance,
}

/// How an operation moves between cuts, every value the linker and the
/// strategies that link themselves read.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LinkingUsed {
    /// How far above the material the tool stops rapiding down and feeds, in
    /// millimetres.
    pub safe_distance: f64,
    /// How high the tool goes between cuts that are not made staying down.
    pub retraction: Retraction,
    /// Whether its passes are put in the nearest-next order: asked, and a
    /// strategy whose passes have no order of their own.
    pub reorders: bool,
    /// Whether reordering may turn an open pass round where that is nearer.
    pub reverses: bool,
    /// The longest link made without lifting clear, in millimetres: as given,
    /// or the strategy's reach; none, zero, for one that never stays down.
    pub stay_down: f64,
    /// The radius of the vertical arc each pass is entered along, in
    /// millimetres: zero for none.
    pub lead_in: f64,
    /// The radius of the vertical arc each pass is left along, in
    /// millimetres: zero for none.
    pub lead_out: f64,
    /// Whether a finish over the part leaves its passes, and comes onto them,
    /// along the part's normal.
    pub leads_off_the_part: bool,
    /// A profile's or a round wall's level leads, sized for the tool. None:
    /// none.
    pub leads: Option<LeadSizes>,
    /// How a pass that starts in material is entered, for a strategy that
    /// offers a choice: as given, or the first it offers. None: it offers
    /// none.
    pub entry: Option<Entry>,
    /// How the linker enters a pass that starts in material: the entry, but
    /// a profile's ramp, which is its own path, comes straight down onto its
    /// lead, and a strategy that offers no choice ramps.
    pub linker_entry: Entry,
    /// Whether the linker ramps into a pass that starts in material, rather
    /// than the strategy going down its own way.
    pub linker_ramps: bool,
    /// Whether a pass with no room for a helix ramps along its ring, rather
    /// than going straight down, as a profile does beside its lead.
    pub ramp_where_no_helix: bool,
    /// How steeply a ramp or a helix goes down, in degrees from level.
    pub ramp_angle: f64,
    /// The diameter of a helical entry's circle, as the tool's centre goes,
    /// in millimetres: as given, or the strategy's size for the tool.
    pub helix_diameter: f64,
    /// The smallest a helix is made where there is no room for that one, in
    /// millimetres.
    pub least_helix_diameter: f64,
    /// The most a helix or a ramp round a ring descends in one lap, in
    /// millimetres: as given, or the stepdown, or the tool's diameter.
    pub ramp_stepdown: f64,
    /// The most adaptive clearing's slot down an area's middle descends in
    /// one lap, in millimetres: as given, or a third of the tool.
    pub slot_ramp_stepdown: f64,
}

/// Where an operation travels, and the levels it cuts between.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct HeightsUsed {
    /// The height the tool arrives at and leaves at.
    pub clearance: Height,
    /// The height it goes up to between cuts with a full retraction.
    pub retract: Height,
    /// The highest level it cuts at.
    pub top: Bound,
    /// The lowest level it cuts at.
    pub bottom: Bound,
    /// Whether a 2D operation without a Bottom goes down to each piece's
    /// lowest pick, its picks being its outline.
    pub lowest_pick: bool,
}

/// A Top or a Bottom: as the operation gives it, or its strategy's own.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Bound {
    /// As given.
    Given(Height),
    /// Not given: the strategy's own, at this height. Where each feature it
    /// cuts has its own (a hole's, a round wall's, a slot's floor), each
    /// goes to its own, and this is where there is none.
    Own(HeightRef),
}

impl Bound {
    /// Whether it is given.
    pub fn is_given(&self) -> bool {
        matches!(self, Bound::Given(_))
    }
}

/// The top speeds the machine an operation is generated for may be asked
/// for, where it says how it moves: each axis's, and its fastest feed, or
/// the slower of its X and Y top speeds where it gives none.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MachineSpeeds {
    /// Each axis's top speed, in mm/min.
    pub top: [f64; 3],
    /// The fastest feed asked for, in mm/min.
    pub limit: f64,
}

/// Where a pattern about a centre is centred.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Centre {
    /// As given, in the setup's frame.
    Given([f64; 2]),
    /// The middle of the area it finishes.
    AreasMiddle,
    /// The point furthest inside the area it finishes.
    FurthestInside,
}

/// How far out a pattern about a centre reaches.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Reaching {
    /// So far, in millimetres.
    Given(f64),
    /// Out to the whole of the area it finishes.
    WholeArea,
}

/// How a drilling pecks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Pecks {
    /// Not at all: each hole drilled to its bottom at once.
    Off,
    /// Every hole this deep a peck, in millimetres, backing out between.
    Each(f64),
    /// Chosen for each hole by how deep it is in diameters of the tool, this
    /// across, each peck `peck` deep: as given, or one diameter.
    ByDepth {
        /// How deep each peck goes, in millimetres.
        peck: f64,
        /// The tool's diameter, in millimetres.
        diameter: f64,
    },
}

/// How a spot drill spots each hole: down until its point is `across` wide
/// at the hole's top, `depth` below it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Spot {
    /// How wide, in millimetres.
    pub across: f64,
    /// How deep that is with the tool's point, in millimetres. None where
    /// the tool has no point to spot with, which the run refuses.
    pub depth: Option<f64>,
}

/// How a bore goes down each wall's helix.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum BoreDown {
    /// At this angle from level, in degrees.
    Angle(f64),
    /// This far down a turn, in millimetres.
    Pitch(f64),
}

/// What only an operation's strategy has, resolved: each setting as given
/// ([`StrategySpec`] says what each is), or what its rule gives. A
/// strategy's range of slopes is [`Resolved::slopes`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Own {
    /// Raster finishing's.
    Parallel {
        /// Pass direction, in degrees.
        angle: f64,
    },
    /// Scallop finishing's.
    Scallop {
        /// Which way each pass cuts.
        direction: CutDirection,
        /// From the boundary in, or from the middle out.
        order: PassOrder,
    },
    /// The 3D spiral's.
    Spiral3d {
        /// Which way round it goes on an inside wall.
        direction: CutDirection,
        /// From the middle out, or the outside in.
        order: PassOrder,
    },
    /// The grain finish's.
    GrainFinish {
        /// Which way its turns go round.
        direction: CutDirection,
        /// The slope between lines and turns, in degrees from level.
        split: f64,
    },
    /// Contour finishing's.
    Contour {
        /// Which way each pass cuts.
        direction: CutDirection,
        /// Level by level, or each piece all the way down.
        order: ContourOrder,
    },
    /// Ramp finishing's.
    Ramp {
        /// Which way each pass cuts.
        direction: CutDirection,
        /// A level at each flat face too.
        flat_areas: bool,
    },
    /// Pencil finishing's.
    Pencil {
        /// Which way each line cuts.
        direction: CutDirection,
        /// The least angle between the two places it touches, in degrees.
        bitangency_angle: f64,
        /// How much larger a tool its lines are found for, in millimetres.
        overthickness: f64,
        /// Passes either side of each line.
        stepovers: u32,
    },
    /// Project finishing's.
    Project {
        /// Which way each curve runs.
        direction: ProjectDirection,
        /// How far above where the tool rests the passes run, in millimetres.
        axial_offset: f64,
    },
    /// Morph finishing's.
    Morph {
        /// Which way each pass runs.
        direction: ProjectDirection,
    },
    /// Flat finishing's.
    Flat {
        /// Which way each ring cuts.
        direction: CutDirection,
        /// From the edges in, or from the middle out.
        order: PassOrder,
    },
    /// Spiral finishing's.
    Spiral {
        /// Its centre.
        centre: Centre,
        /// Nothing nearer the centre than this, in millimetres.
        inner_radius: f64,
        /// How far out it reaches.
        outer_radius: Reaching,
        /// Which way it turns.
        direction: CutDirection,
        /// In from the outer radius, or out from the inner.
        order: PassOrder,
    },
    /// Radial finishing's.
    Radial {
        /// Its centre.
        centre: Centre,
        /// Nothing nearer the centre than this, in millimetres.
        inner_radius: f64,
        /// How far out it reaches.
        outer_radius: Reaching,
        /// The first spoke's angle, in degrees.
        angle_from: f64,
        /// The last's, in degrees.
        angle_to: f64,
        /// Out and back, or every spoke one way.
        direction: RadialDirection,
    },
    /// Morphed spiral finishing's.
    MorphedSpiral {
        /// Where it turns into.
        centre: Centre,
        /// Which way it turns.
        direction: CutDirection,
        /// In from the boundary, or out from the centre.
        order: PassOrder,
    },
    /// Pocket clearing's.
    PocketClearing {
        /// Rings shorter than this are left out, in millimetres.
        min_ring_length: f64,
        /// Whether it cuts conventional.
        conventional: bool,
        /// A level on each flat face too.
        flat_areas: bool,
    },
    /// Adaptive clearing's.
    Adaptive {
        /// Which way the passes cut.
        direction: CutDirection,
        /// A level on each flat face and peak too.
        flat_areas: bool,
        /// Whether it goes down into what it cannot reach from the side.
        machine_cavities: bool,
        /// The tightest its tool's centre turns, in millimetres.
        min_cutting_radius: f64,
        /// Level by level, or area by area.
        order: ContourOrder,
        /// Whether it clears only what the operations before it left.
        rest_machining: bool,
        /// With rest machining, what is let be thinner than this, in
        /// millimetres.
        ignore_stock_less_than: f64,
        /// The least a flat's level is below the one above, in millimetres.
        min_flat_stepdown: f64,
        /// The least a level between two cuts, in millimetres.
        min_axial_engagement: f64,
        /// Whether it adds levels where terraces are wide.
        shallow_areas: bool,
        /// The closest those levels come to another, in millimetres.
        min_shallow_stepdown: f64,
        /// The widest a terrace is before one is added, in millimetres.
        max_shallow_stepover: f64,
        /// Whether it goes down into a closed area along a slot.
        slot_clearing: bool,
        /// How hard a link tries to stay down, in percent.
        stay_down_level: f64,
        /// How far a link it stays down for keeps off the material, in
        /// millimetres.
        stay_down_clearance: f64,
        /// How far it rises for such a link, in millimetres.
        lift_height: f64,
        /// Whether its cutting moves are fed from the cut.
        feed_from_cut: bool,
        /// The machine's top speeds, where the operation's moves read the
        /// machine and it says how it moves.
        machine: Option<MachineSpeeds>,
    },
    /// A 2D profile's.
    Profile {
        /// Which side of the outline it cuts on.
        side: ProfileSide,
        /// Whether it cuts conventional.
        conventional: bool,
    },
    /// A 2D pocket's.
    Pocket {
        /// Whether it cuts conventional.
        conventional: bool,
        /// The leads onto its first finishing pass and off its last: its
        /// leads where it has finishing passes and they are on.
        leads: Option<LeadSizes>,
    },
    /// Facing's.
    Face {
        /// Pass direction, in degrees.
        angle: f64,
        /// Which way the passes cut.
        direction: FaceDirection,
        /// How far past the faced area each pass's tool centre runs, in
        /// millimetres: as given, or the tool's radius, just clear.
        pass_extension: f64,
        /// How far past the stock's footprint is faced, in millimetres.
        stock_offset: f64,
        /// How much further past its left side, in millimetres.
        padding_left: f64,
        /// Past its right side.
        padding_right: f64,
        /// Past its front.
        padding_front: f64,
        /// Past its back.
        padding_back: f64,
    },
    /// Drilling's.
    Drill {
        /// How each hole is pecked.
        pecks: Pecks,
        /// The peck as the operation gives it, which a program's peck cycle
        /// writes.
        peck_given: Option<f64>,
        /// Seconds to pause at the bottom of each hole. None: no pause.
        dwell: Option<f64>,
        /// How far below a hole through's far face it is drilled, in
        /// millimetres: the tool's point and the break-through asked. None:
        /// each hole to its own bottom.
        past_far_face: Option<f64>,
        /// How each hole is spotted. None: drilled.
        spot: Option<Spot>,
    },
    /// A bore's.
    Bore {
        /// How it goes down each helix.
        down: BoreDown,
        /// How many passes out to each wall: one without multiple passes.
        stepovers: u32,
        /// Whether it cuts conventional.
        conventional: bool,
        /// Whether the last pass is cut twice.
        repeat: bool,
        /// Whether its leads go to the hole's centre.
        lead_to_center: bool,
    },
    /// A circular's.
    Circular {
        /// How many passes out to each wall: one without multiple passes.
        stepovers: u32,
        /// Whether it cuts conventional.
        conventional: bool,
        /// Whether the last pass is cut twice.
        repeat: bool,
        /// Whether its levels are evenly spaced.
        even_stepdowns: bool,
        /// Whether its leads go to the hole's centre.
        lead_to_center: bool,
    },
    /// A thread's.
    Thread {
        /// How far it rises a turn, in millimetres.
        pitch: f64,
        /// How much wider its pitch diameter is cut than the hole, in
        /// millimetres.
        pitch_diameter_offset: f64,
        /// Which way it winds.
        hand: ThreadHand,
        /// Whether it cuts conventional.
        conventional: bool,
        /// How many passes out to the thread: one without multiple passes.
        stepovers: u32,
        /// Whether its leads rise or fall with the helix.
        helical_leads: bool,
        /// Whether its leads go to the hole's centre.
        lead_to_center: bool,
    },
    /// A slot's.
    Slot {
        /// How far the tool backs off the wall before it lifts, in
        /// millimetres.
        backoff_distance: f64,
        /// How far above the Top its ramp starts, in millimetres.
        ramp_clearance_height: f64,
        /// Whether it goes along the floor twice.
        repeat: bool,
        /// Whether the slots are cut in the order picked.
        preserve_order: bool,
        /// The most its ramp falls there and back along it, in millimetres:
        /// as given, or the stepdown, or `min(0.75 flute, 0.1 diameter)`.
        ramp_stepdown: f64,
    },
    /// A trace's.
    Trace {
        /// Where the tool's centre goes against each curve.
        compensation: Compensation,
        /// How far up the passes are moved from the curves, in millimetres.
        axial_offset: f64,
        /// How far an open curve's passes run on past its ends, in
        /// millimetres.
        pass_extension: f64,
        /// The steepest a pass may go, in degrees.
        max_angle: f64,
        /// With multiple depths, how many passes above the last.
        stepdowns: u32,
        /// Level by level, or curve by curve.
        order: ContourOrder,
        /// Whether an open curve's levels go back and forth.
        both_ways: bool,
        /// Whether the last pass of each curve is cut twice.
        repeat: bool,
        /// Whether the curves are followed in the order picked.
        preserve_order: bool,
        /// Whether it goes from pass to pass without lifting where near.
        keep_tool_down: bool,
        /// Whether it comes down onto each pass along a vertical arc.
        lead_in: bool,
        /// Whether it goes up off each pass along a vertical arc.
        lead_out: bool,
    },
    /// A 2D chamfer's.
    Chamfer2d {
        /// How wide a chamfer, in millimetres.
        width: f64,
        /// How far below the chamfer's lower edge the tip goes, in
        /// millimetres.
        tip_offset: f64,
        /// How far the tool keeps off the other faces, in millimetres.
        clearance: f64,
        /// How far past a closed edge's start it goes on, in millimetres.
        finishing_overlap: f64,
        /// Whether the edges are chamfered in the order picked.
        preserve_order: bool,
        /// How far onto and off each pass its straight leads go, in
        /// millimetres: a tenth of the tool.
        lead: f64,
    },
    /// An engraving's.
    Engrave {
        /// How far below each shape's top it goes at most, in millimetres:
        /// as given, or 0.95 of how deep the tool's flank reaches. None
        /// where the tool is no cone, which the run refuses.
        depth: Option<f64>,
        /// Convex corners sharper than this are run into, in degrees.
        sharp_corner_angle: f64,
    },
    /// 2D adaptive clearing's.
    Adaptive2d {
        /// Which way the passes cut.
        direction: CutDirection,
        /// The tightest its tool's centre turns, in millimetres.
        min_cutting_radius: f64,
        /// Whether its levels are evenly spaced.
        even_stepdowns: bool,
        /// Level by level, or pocket by pocket.
        order: ContourOrder,
        /// Whether it goes down into a closed area along a slot.
        slot_clearing: bool,
        /// How hard a link tries to stay down, in percent.
        stay_down_level: f64,
        /// How far a link it stays down for keeps off the material, in
        /// millimetres.
        stay_down_clearance: f64,
        /// How far it rises for such a link, in millimetres.
        lift_height: f64,
        /// Whether its cutting moves are fed from the cut.
        feed_from_cut: bool,
        /// As 3D adaptive's.
        machine: Option<MachineSpeeds>,
    },
}

impl Operation {
    /// Every value this operation's run uses, cutting with `tool` in `job`,
    /// generated for `machine` where there is one: each setting as given, or
    /// what its rule gives for the tool and the strategy. Called after its
    /// expressions are worked out; it saves nothing into the operation.
    ///
    /// It cannot fail: where a value cannot be had (a spot with a tool that
    /// has no point, an engraving's depth with a tool that is no cone), it
    /// holds none, and the run refuses it where it always did.
    pub fn resolve(&self, tool: &ToolSpec, job: &Job, machine: Option<&Machine>) -> Resolved {
        let uses = self.strategy.uses();
        let diameter = tool.diameter;
        let corner = tool.corner_radius();
        let radius = tool.diameter / 2.0;
        let (lead_in, lead_out) = vertical_leads(self, uses, diameter);
        let profile = matches!(self.strategy, StrategySpec::Profile { .. });
        let entry = self.entry();
        let (from, to) = self.strategy.slopes().unwrap_or((0.0, 90.0));
        Resolved {
            uses,
            tool: ToolUsed {
                diameter,
                radius,
                corner,
                flute_length: tool.flute_length(),
                point_angle: tool.point_angle(),
                clockwise: tool.spindle == SpindleDirection::Clockwise,
            },
            kept_on_right: tool.spindle.keeps_on_right(self.strategy.conventional()),
            one_way: self.strategy.one_way(),
            slopes: [from, to],
            margin: self.boundary.margin,
            feeds: Feeds {
                feed: self.passes.feed,
                plunge: self.linking.plunge_feed,
                retract: self.linking.retract_feed,
                ramp: self.ramp_feed(),
                // As given, or the tool's (`SPINDLE_SPEED`).
                rpm: self.passes.rpm.unwrap_or(tool.rpm),
            },
            passes: PassesUsed {
                stepover: self.passes.stepover,
                stepdown: self.stepdown(),
                fine_stepdown: self.fine_stepdown(),
                stock_to_leave: self.stock_to_leave(),
                max_cut_step: self.max_cut_step(),
                tabs: self.passes.tabs.filter(|_| uses.tabs),
                finishing: self.finishing(diameter),
                smoothing: self.smoothing(job.tolerance),
                feed_optimization: self.feed_optimization(radius),
                against_grain: self.against_grain(),
                holder: self.passes.holder,
            },
            linking: LinkingUsed {
                safe_distance: self.linking.safe_distance,
                retraction: self.linking.retraction,
                reorders: self.linking.reorder && uses.reorder,
                reverses: self.reverses(),
                stay_down: self.stay_down(diameter),
                lead_in,
                lead_out,
                // A finish over the part leaves its passes, and comes onto
                // them, along the part's normal. A trace follows its curve at
                // the curve's own height, as a 2D operation does, and keeps
                // the upright lead.
                leads_off_the_part: uses.lead_radius
                    && !matches!(self.strategy, StrategySpec::Trace { .. }),
                leads: self.leads(diameter),
                entry,
                // A profile's ramp is its own path, a spiral down each ring:
                // the linker only brings the tool onto its lead.
                linker_entry: match entry {
                    Some(Entry::Helix) => Entry::Helix,
                    Some(Entry::Plunge) => Entry::Plunge,
                    Some(Entry::Ramp) if profile => Entry::Plunge,
                    Some(Entry::Ramp) | None => Entry::Ramp,
                },
                linker_ramps: linker_ramps(self, uses),
                // A pocket with no room for a helix ramps along its ring; a
                // profile goes straight down beside its lead.
                ramp_where_no_helix: !profile,
                ramp_angle: self.linking.ramp_angle,
                helix_diameter: self.helix_diameter(diameter, corner),
                least_helix_diameter: self.least_helix_diameter(diameter, corner),
                ramp_stepdown: self.ramp_stepdown(diameter),
                slot_ramp_stepdown: self.slot_ramp_stepdown(diameter),
            },
            heights: HeightsUsed::of(self),
            own: self.own(tool, machine),
        }
    }

    /// What only its strategy has, resolved for `tool` on `machine`.
    fn own(&self, tool: &ToolSpec, machine: Option<&Machine>) -> Own {
        let diameter = tool.diameter;
        // How fast the machine may be asked to go, where the operation's
        // moves read it and it says how it moves.
        let speeds = || {
            machine
                .filter(|_| crate::run::machine_shapes(self))
                .and_then(|m| {
                    let top = m.motion.as_ref()?.top_speed;
                    let [x, y, _] = top;
                    Some(MachineSpeeds {
                        top,
                        limit: m.fastest_feed.unwrap_or(x.min(y)),
                    })
                })
        };
        let centre = |given: Option<[f64; 2]>| given.map_or(Centre::AreasMiddle, Centre::Given);
        let reaching = |outer: f64| {
            if outer > 0.0 {
                Reaching::Given(outer)
            } else {
                Reaching::WholeArea
            }
        };
        let passes = |multiple: bool, stepovers: u32| if multiple { stepovers } else { 1 };
        match self.strategy {
            StrategySpec::Parallel { angle } => Own::Parallel { angle },
            StrategySpec::Scallop {
                direction, order, ..
            } => Own::Scallop { direction, order },
            StrategySpec::Spiral3d { direction, order } => Own::Spiral3d { direction, order },
            StrategySpec::GrainFinish { direction, split } => Own::GrainFinish { direction, split },
            StrategySpec::Contour {
                direction, order, ..
            } => Own::Contour { direction, order },
            StrategySpec::Ramp {
                direction,
                flat_areas,
                ..
            } => Own::Ramp {
                direction,
                flat_areas,
            },
            StrategySpec::Pencil {
                direction,
                bitangency_angle,
                overthickness,
                stepovers,
            } => Own::Pencil {
                direction,
                bitangency_angle,
                overthickness,
                stepovers,
            },
            StrategySpec::Project {
                direction,
                axial_offset,
                ..
            } => Own::Project {
                direction,
                axial_offset,
            },
            StrategySpec::Morph { direction, .. } => Own::Morph { direction },
            StrategySpec::Flat { direction, order } => Own::Flat { direction, order },
            StrategySpec::Spiral {
                centre: at,
                inner_radius,
                outer_radius,
                direction,
                order,
                ..
            } => Own::Spiral {
                centre: centre(at),
                inner_radius,
                outer_radius: reaching(outer_radius),
                direction,
                order,
            },
            StrategySpec::Radial {
                centre: at,
                inner_radius,
                outer_radius,
                angle_from,
                angle_to,
                direction,
                ..
            } => Own::Radial {
                centre: centre(at),
                inner_radius,
                outer_radius: reaching(outer_radius),
                angle_from,
                angle_to,
                direction,
            },
            StrategySpec::MorphedSpiral {
                centre: at,
                direction,
                order,
                ..
            } => Own::MorphedSpiral {
                centre: at.map_or(Centre::FurthestInside, Centre::Given),
                direction,
                order,
            },
            StrategySpec::PocketClearing {
                min_ring_length,
                conventional,
                flat_areas,
            } => Own::PocketClearing {
                min_ring_length,
                conventional,
                flat_areas,
            },
            StrategySpec::Adaptive {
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
                // Kept in the file, and read by nothing: the slot is the
                // tool's width (decision 0052).
                slot_width: _,
                stay_down_level,
                stay_down_clearance,
                lift_height,
                feed_from_cut,
            } => Own::Adaptive {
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
                machine: speeds(),
            },
            StrategySpec::Profile { side, conventional } => Own::Profile { side, conventional },
            StrategySpec::Pocket { conventional } => Own::Pocket {
                conventional,
                leads: self
                    .finishing(diameter)
                    .and(self.linking.leads)
                    .map(|l| l.sizes(diameter)),
            },
            StrategySpec::Face {
                angle,
                direction,
                pass_extension,
                stock_offset,
                padding_left,
                padding_right,
                padding_front,
                padding_back,
            } => Own::Face {
                angle,
                direction,
                // As given, or the tool's radius (`PASS_EXTENSION`).
                pass_extension: pass_extension.unwrap_or(tool.diameter / 2.0),
                stock_offset,
                padding_left,
                padding_right,
                padding_front,
                padding_back,
            },
            StrategySpec::Drill {
                peck,
                dwell,
                peck_by_depth,
                break_through,
                spot,
            } => {
                let spot = spot.map(|across| Spot {
                    across,
                    depth: tool.point_angle().and_then(|a| point_depth(across, a)),
                });
                Own::Drill {
                    pecks: match (peck_by_depth, peck) {
                        (true, peck) => Pecks::ByDepth {
                            peck: peck.unwrap_or(PECK_DIAMETERS * diameter),
                            diameter,
                        },
                        (false, Some(p)) => Pecks::Each(p),
                        (false, None) => Pecks::Off,
                    },
                    peck_given: peck,
                    dwell,
                    past_far_face: break_through
                        .filter(|_| spot.is_none())
                        .map(|margin| break_through_depth(diameter, tool.point_angle(), margin)),
                    spot,
                }
            }
            StrategySpec::Bore {
                use_ramp_angle,
                ramp_angle,
                pitch,
                multiple_passes,
                stepovers,
                conventional,
                repeat,
                lead_to_center,
            } => Own::Bore {
                down: if use_ramp_angle {
                    BoreDown::Angle(ramp_angle)
                } else {
                    BoreDown::Pitch(pitch)
                },
                stepovers: passes(multiple_passes, stepovers),
                conventional,
                repeat,
                lead_to_center,
            },
            StrategySpec::Circular {
                multiple_passes,
                stepovers,
                conventional,
                repeat,
                even_stepdowns,
                lead_to_center,
            } => Own::Circular {
                stepovers: passes(multiple_passes, stepovers),
                conventional,
                repeat,
                even_stepdowns,
                lead_to_center,
            },
            StrategySpec::Thread {
                pitch,
                pitch_diameter_offset,
                hand,
                conventional,
                multiple_passes,
                stepovers,
                helical_leads,
                lead_to_center,
            } => Own::Thread {
                pitch,
                pitch_diameter_offset,
                hand,
                conventional,
                stepovers: passes(multiple_passes, stepovers),
                helical_leads,
                lead_to_center,
            },
            StrategySpec::Slot {
                backoff_distance,
                ramp_clearance_height,
                repeat,
                preserve_order,
            } => Own::Slot {
                backoff_distance,
                ramp_clearance_height,
                repeat,
                preserve_order,
                ramp_stepdown: self.ramp_stepdown_for(diameter, tool.flute_length()),
            },
            StrategySpec::Trace {
                compensation,
                axial_offset,
                pass_extension,
                max_angle,
                stepdowns,
                order,
                both_ways,
                repeat,
                preserve_order,
                keep_tool_down,
                lead_in,
                lead_out,
            } => Own::Trace {
                compensation,
                axial_offset,
                pass_extension,
                max_angle,
                stepdowns,
                order,
                both_ways,
                repeat,
                preserve_order,
                keep_tool_down,
                lead_in,
                lead_out,
            },
            StrategySpec::Chamfer2d {
                width,
                tip_offset,
                clearance,
                finishing_overlap,
                preserve_order,
            } => Own::Chamfer2d {
                width,
                tip_offset,
                clearance,
                finishing_overlap,
                preserve_order,
                lead: 0.1 * diameter,
            },
            StrategySpec::Engrave {
                depth,
                sharp_corner_angle,
            } => Own::Engrave {
                depth: depth.or_else(|| super::engrave_depth(tool)),
                sharp_corner_angle,
            },
            StrategySpec::Adaptive2d {
                direction,
                min_cutting_radius,
                even_stepdowns,
                order,
                slot_clearing,
                // Kept in the file, and read by nothing (decision 0052).
                slot_width: _,
                stay_down_level,
                stay_down_clearance,
                lift_height,
                feed_from_cut,
            } => Own::Adaptive2d {
                direction,
                min_cutting_radius,
                even_stepdowns,
                order,
                slot_clearing,
                stay_down_level,
                stay_down_clearance,
                lift_height,
                feed_from_cut,
                machine: speeds(),
            },
        }
    }
}

/// The radii of the vertical arcs `op`'s passes are entered and left along,
/// as its strategy `uses` its settings, with a tool `diameter` across.
fn vertical_leads(op: &Operation, uses: Uses, diameter: f64) -> (f64, f64) {
    // Adaptive clearing's links go straight down into what it has cleared. A
    // profile's vertical lead is part of its leads; a finishing pass's is its
    // own setting. A thread has none: it comes straight down its hole's centre
    // onto its own leads, and goes straight up from it.
    let radius = if uses.links == Links::Own {
        0.0
    } else if uses.lead_radius {
        op.lead_radius(diameter)
    } else if matches!(op.strategy, StrategySpec::Thread { .. }) {
        0.0
    } else {
        op.leads(diameter).map_or(0.0, |l| l.vertical)
    };
    match op.strategy {
        // A trace's vertical leads, in and out, are each on or off, the radius
        // the same.
        StrategySpec::Trace {
            lead_in, lead_out, ..
        } => (
            if lead_in { radius } else { 0.0 },
            if lead_out { radius } else { 0.0 },
        ),
        _ => (radius, radius),
    }
}

/// Whether the linker ramps into a pass of `op`'s that starts in material, as
/// its strategy `uses` its settings, rather than the strategy going down its
/// own way.
fn linker_ramps(op: &Operation, uses: Uses) -> bool {
    // Adaptive clearing goes down its own helixes: a link it leaves is into
    // what it has cleared, straight down. Contour's ramp is its own, down the
    // wall between levels: its leads come down beside the wall, where the
    // linker's test for material, under the tool's whole width, would see the
    // wall's stock and go down a helix for nothing. A ramp's is its own, down
    // each wall; a slot's too, back and forth along it.
    let own = uses.links == Links::Own
        || matches!(
            op.strategy,
            StrategySpec::Contour { .. } | StrategySpec::Ramp { .. } | StrategySpec::Slot { .. }
        );
    uses.ramp && !own
}

impl HeightsUsed {
    /// `op`'s heights: each Top and Bottom as given, or its strategy's own
    /// ([`Uses::top`](super::Uses::top), [`Uses::bottom`](super::Uses::bottom)),
    /// the models' top and bottom where it has none. What
    /// [`Operation::resolve`] gives of them, which reads nothing but the
    /// operation: for what shows its heights before it has a tool.
    pub fn of(op: &Operation) -> Self {
        let uses = op.strategy.uses();
        let h = &op.heights;
        Self {
            clearance: h.clearance,
            retract: h.retract,
            top: h.top.map_or(
                Bound::Own(uses.top.unwrap_or(HeightRef::ModelTop)),
                Bound::Given,
            ),
            bottom: h.bottom.map_or(
                Bound::Own(uses.bottom.unwrap_or(HeightRef::ModelBottom)),
                Bound::Given,
            ),
            lowest_pick: op.outline == Outline::Selection,
        }
    }

    /// Whether its Top or Bottom is given measured from the picks.
    pub fn measured_from_selection(&self) -> bool {
        [self.top, self.bottom]
            .iter()
            .any(|b| matches!(b, Bound::Given(h) if h.from_selection()))
    }

    /// A 3D operation's top and bottom, resolved against `ctx`.
    pub fn levels_3d(&self, ctx: &HeightContext) -> (f64, f64) {
        let top = match self.top {
            Bound::Given(h) => h.resolve_top(ctx),
            Bound::Own(r) => ctx.at(r, ctx.model_top),
        };
        let bottom = match self.bottom {
            Bound::Given(h) => h.resolve_bottom(ctx),
            Bound::Own(r) => ctx.at(r, ctx.model_bottom),
        };
        (top, bottom)
    }

    /// A 2D operation's top and bottom over one piece of its outline with
    /// `picks` in it, if any. A height measured from the selection reads the
    /// piece's picks, or all of them, `ctx.picked`, where it has none. Without
    /// a top, the stock's; without a bottom, the piece's lowest pick when the
    /// picks are the outline, or else the models' bottom.
    pub fn levels_2d(&self, ctx: &HeightContext, picks: Option<Picks>) -> (f64, f64) {
        let own = HeightContext {
            picked: picks.or(ctx.picked),
            ..*ctx
        };
        let top = match self.top {
            Bound::Given(h) => h.resolve_top(&own),
            Bound::Own(_) => ctx.stock_top,
        };
        let bottom = match self.bottom {
            Bound::Given(h) => h.resolve_bottom(&own),
            Bound::Own(_) if self.lowest_pick => picks.map_or(ctx.model_bottom, |p| p.lowest),
            Bound::Own(_) => ctx.model_bottom,
        };
        (top, bottom)
    }
}

impl Resolved {
    /// What its run is held to: the job's `tolerance`, and where it is
    /// smoothed, how far its smoothed moves may stray, on top
    /// ([`super::total_tolerance`]).
    pub fn total_tolerance(&self, tolerance: f64) -> f64 {
        super::total_tolerance(tolerance, self.passes.smoothing)
    }

    /// Whether the rest of its tool is kept off the material as it cuts.
    pub fn holds_clear(&self) -> bool {
        self.passes.holder.mode != HolderMode::Off
    }
}

/// How deep an engraving with `tool` goes when its depth is not given: 0.95
/// of how deep its flank reaches, as a new engraving's bottom starts,
/// `0.95*((tool_diameter-tool_tipDiameter)/2)*tan(90 - tool_taperAngle)`,
/// the flank measured on the cone the tool cuts as. `None` for a tool that
/// is no cone.
pub fn engrave_depth(tool: &ToolSpec) -> Option<f64> {
    match tool.build().ok()? {
        Cutter::Cone(cone) => {
            use crate::cutter::tool::ToolProfile;
            Some(ENGRAVE_DEPTH.of((cone.max_radius() - cone.tip()) * cone.rise()))
        }
        _ => None,
    }
}
