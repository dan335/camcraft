//! Which strategy an operation uses, and the parameters only it has, with the
//! choices they are made from.

use serde::de::value::MapDeserializer;
use serde::{Deserialize, Serialize};

use crate::load::metal::Metal;
use crate::strategy::drilling::BREAK_THROUGH;

use super::{
    Containment, Depths, Entry, Retraction, StockToLeave, is_default, is_ninety, is_yes, ninety,
    yes,
};

/// Strategy and the parameters only it has.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(tag = "strategy", rename_all = "kebab-case")]
pub enum StrategySpec {
    /// Raster finishing.
    Parallel {
        /// Pass direction in degrees; zero runs along +X.
        #[serde(default)]
        angle: f64,
    },
    /// Finishing passes a constant distance apart along the surface, offset in
    /// from the boundary, so the cusp between them is the same on a slope as on
    /// the flat.
    Scallop {
        /// Which way each pass cuts.
        #[serde(default, skip_serializing_if = "is_default")]
        direction: CutDirection,
        /// From the boundary in, or from the middle out.
        #[serde(default, skip_serializing_if = "is_default")]
        order: PassOrder,
        /// Only where the surface is at least this steep, in degrees from level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// One continuous spiral over the surface the tool's tip rides, with no
    /// link between its turns: its turns follow the surface's own edges where
    /// they are near them, the edge of the area at the Bottom and the two
    /// borders of a flat between two sharp edges, as a bowl's rim, and change
    /// shape gradually between; round the floor's one peak they are ovals.
    /// No two neighbouring turns are farther apart than the stepover; where
    /// edges come closer they close up. Shown as "3D spiral".
    #[serde(rename = "3d-spiral")]
    Spiral3d {
        /// Which way round it goes, as cut on an inside wall, one round a
        /// hollow, the wall outside the tool: climbing unless asked. One
        /// spiral cuts an outside wall, round a boss, the other way. It goes
        /// one way only, so not both ways.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// From the middle out, ending once round along the edge of the
        /// area, unless asked; or from the outside in, the same path the
        /// other way.
        #[serde(default = "inside_out", skip_serializing_if = "is_inside_out")]
        order: PassOrder,
    },
    /// Lines along the stock's grain, back and forth, over the ground gentler
    /// than `split`, then round each steeper ring of ground a 3D spiral of its
    /// own, starting along the split's edge over the lines' ends: a bowl's
    /// floor cut with the grain and its walls cut going round. It refuses
    /// where the stock gives no grain, and steep ground that is no ring
    /// ([decision 0067]). Shown as [`GRAIN_FINISH_SHOWN`]; its name in a job
    /// file is [`GRAIN_FINISH`].
    ///
    /// [decision 0067]: ../../../../docs/decisions/0067-grain-finish.md
    #[serde(rename = "grain-finish")]
    GrainFinish {
        /// Which way its turns go round, as a 3D spiral's: climbing unless
        /// asked, as cut on a wall round a hollow.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// The slope from level, in degrees, below which the ground is cut by
        /// lines along the grain and above which by turns going round.
        #[serde(default = "grain_split", skip_serializing_if = "is_grain_split")]
        split: f64,
    },
    /// Passes round the part at levels a stepdown apart ([`Depths::Required`]),
    /// each where the tool touches the walls at its height, and one at the foot
    /// of every wall standing on a flat: a waterline.
    Contour {
        /// Which way each pass cuts; climbing unless asked.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// Level by level, or each piece of the part all the way down.
        #[serde(default, skip_serializing_if = "is_default")]
        order: ContourOrder,
        /// Only where the surface is at least this steep, in degrees from level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// Each wall gone down without stopping, round and round it a stepdown
    /// ([`Depths::Required`]) each time, on the part all the way, from the
    /// wall's top to its foot, and once round there.
    Ramp {
        /// Which way each pass cuts; climbing unless asked.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// A level at each flat face too, so a wall standing on one goes down
        /// to it. On unless turned off.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        flat_areas: bool,
        /// Only where the surface is at least this steep, in degrees from
        /// level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// The tool run along where it touches the part in two places at once,
    /// the inside corners and valleys a larger tool left: the foot of each
    /// wall it reaches, and each crease between faces that meet sharper than
    /// the bitangency angle.
    Pencil {
        /// Which way each line cuts: both ways, from its nearer end, unless
        /// asked; climbing has the wall on the tool's right with a clockwise
        /// spindle.
        #[serde(default, skip_serializing_if = "is_default")]
        direction: CutDirection,
        /// The least angle between the two places the tool touches for it to
        /// be a pencil line, in degrees: 20° unless set.
        #[serde(
            default = "default_bitangency",
            skip_serializing_if = "is_default_bitangency"
        )]
        bitangency_angle: f64,
        /// The lines found for a tool this much larger, in millimetres, and
        /// cut with the tool itself: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        overthickness: f64,
        /// Passes either side of each line, a stepover apart along the
        /// surface: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        stepovers: u32,
    },
    /// Picked edges, open or closed, seen from above and dropped onto the
    /// part: the tool run along each where it rests on the part below it,
    /// within the boundary, in the order picked.
    Project {
        /// Which way each curve runs: both ways unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        direction: ProjectDirection,
        /// How far above where the tool rests the passes run, in millimetres,
        /// negative to go below: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        axial_offset: f64,
        /// Only where the surface is at least this steep, in degrees from
        /// level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// Passes between two picked curves, open or closed, each a step of the
    /// way from the one to the other, no point of one more than a stepover
    /// from its match on the next, seen from above and dropped onto the part
    /// within the boundary.
    Morph {
        /// Which way each pass runs: both ways unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        direction: ProjectDirection,
        /// Only where the surface is at least this steep, in degrees from
        /// level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// Each flat face of the part cleared at its own height, rings a stepover
    /// apart in from its edges, and nothing else.
    Flat {
        /// Which way each ring cuts; climbing unless asked.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// From the edges in, or from the middle out.
        #[serde(default, skip_serializing_if = "is_default")]
        order: PassOrder,
    },
    /// A spiral about a centre, a stepover further out each lap, dropped onto
    /// the part.
    Spiral {
        /// Its centre, in the setup's frame; the boundary's middle unless given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        centre: Option<[f64; 2]>,
        /// Nothing nearer the centre than this, in millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        inner_radius: f64,
        /// Nothing further out than this, in millimetres; out to the whole
        /// boundary if zero.
        #[serde(default, skip_serializing_if = "is_default")]
        outer_radius: f64,
        /// Which way it turns: to climb, or to cut conventional; or both ways,
        /// turning to climb and each piece the part cuts it into taken from
        /// its nearer end. Climbing where a job file leaves it out; a new one
        /// starts both ways ([`StrategySpec::fresh`]).
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// In from the outer radius, or out from the inner.
        #[serde(default, skip_serializing_if = "is_default")]
        order: PassOrder,
        /// Only where the surface is at least this steep, in degrees from level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// Spokes out from a centre, no more than a stepover apart at the outer
    /// radius, dropped onto the part.
    Radial {
        /// Its centre, in the setup's frame; the boundary's middle unless given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        centre: Option<[f64; 2]>,
        /// Nothing nearer the centre than this, in millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        inner_radius: f64,
        /// Nothing further out than this, in millimetres; out to the whole
        /// boundary if zero.
        #[serde(default, skip_serializing_if = "is_default")]
        outer_radius: f64,
        /// The first spoke's angle, in degrees anticlockwise from +X.
        #[serde(default, skip_serializing_if = "is_default")]
        angle_from: f64,
        /// The last's: a whole turn round unless asked.
        #[serde(default = "full_turn", skip_serializing_if = "is_full_turn")]
        angle_to: f64,
        /// Out and back, or every spoke one way.
        #[serde(default, skip_serializing_if = "is_default")]
        direction: RadialDirection,
        /// Only where the surface is at least this steep, in degrees from level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// A spiral that turns from the boundary's shape into a centre, its laps a
    /// stepover apart, dropped onto the part.
    MorphedSpiral {
        /// Where it turns into, in the setup's frame; the point furthest inside
        /// the boundary unless given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        centre: Option<[f64; 2]>,
        /// Which way it turns, as a spiral's: climbing where a job file leaves
        /// it out, both ways as a new one starts.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// In from the boundary, or out from the centre.
        #[serde(default, skip_serializing_if = "is_default")]
        order: PassOrder,
        /// Only where the surface is at least this steep, in degrees from level.
        #[serde(default, skip_serializing_if = "is_default")]
        slope_from: f64,
        /// And at most this steep, in degrees from level.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        slope_to: f64,
    },
    /// Z-level clearing by offsets, a level each stepdown ([`Depths::Required`]):
    /// each level's rings a stepover apart in from its edges, cut from the middle
    /// out, the one along the walls last.
    PocketClearing {
        /// Rings shorter than this are not worth the entry.
        #[serde(default = "default_min_ring")]
        min_ring_length: f64,
        /// Cut conventional rather than climb.
        #[serde(default, skip_serializing_if = "is_default")]
        conventional: bool,
        /// Add a level on each flat face, so floors are left just the stock to
        /// leave down.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        flat_areas: bool,
    },
    /// Z-level clearing with the tool's load held constant: each pass steered
    /// to keep the arc of the tool in material at the optimal load, the
    /// stepover ([`Depths::Required`]).
    Adaptive {
        /// Which way the passes cut; climbing unless asked.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// Add a level on each flat face, so floors are left just the stock to
        /// leave down.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        flat_areas: bool,
        /// Go down into what cannot be reached from the side, a closed pocket.
        /// Off, it only cuts from the outside in, and leaves them.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        machine_cavities: bool,
        /// The tightest the tool's centre turns in an inside corner, in
        /// millimetres. Every corner sharper is blended, leaving material in it
        /// for a smaller tool; nothing narrower than the tool and twice this is
        /// cut. None when zero.
        #[serde(default, skip_serializing_if = "is_default")]
        min_cutting_radius: f64,
        /// Level by level, or each area cleared all the way down before the
        /// next.
        #[serde(default, skip_serializing_if = "is_default")]
        order: ContourOrder,
        /// Clear only what the operations before it in the setup left.
        #[serde(default, skip_serializing_if = "is_default")]
        rest_machining: bool,
        /// With rest machining, material the operations before left thinner
        /// than this is let be, in millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        ignore_stock_less_than: f64,
        /// With flat areas, a level on a flat face or a peak less than this
        /// below the level above it is left out, leaving that much on it, in
        /// millimetres. None when zero.
        #[serde(default, skip_serializing_if = "is_default")]
        min_flat_stepdown: f64,
        /// A level between two a stepdown apart, a fine or a shallow one,
        /// cutting less deep than this is left out, in millimetres. None when
        /// zero.
        #[serde(default, skip_serializing_if = "is_default")]
        min_axial_engagement: f64,
        /// Add levels where the terraces between two are wide.
        #[serde(default, skip_serializing_if = "is_default")]
        shallow_areas: bool,
        /// The closest the levels shallow areas add come to another, in
        /// millimetres.
        #[serde(
            default = "default_min_shallow_stepdown",
            skip_serializing_if = "is_default_min_shallow_stepdown"
        )]
        min_shallow_stepdown: f64,
        /// The widest a terrace between two levels may be before shallow
        /// areas add one between, in millimetres.
        #[serde(
            default = "default_max_shallow_stepover",
            skip_serializing_if = "is_default_max_shallow_stepover"
        )]
        max_shallow_stepover: f64,
        /// A closed area is gone down into along a slot the tool's width down
        /// its middle, ramped a little deeper each lap, and cleared out from
        /// it ([decision 0052]).
        ///
        /// [decision 0052]: ../../../../docs/decisions/0052-open-an-area-along-its-middle.md
        #[serde(default, skip_serializing_if = "is_default")]
        slot_clearing: bool,
        /// How wide the slot was cut, once: read and kept as written, and
        /// used by nothing, since the slot is the tool's width.
        #[serde(default, skip_serializing_if = "is_default")]
        slot_width: f64,
        /// How hard a link tries to stay down round what stands between, in
        /// percent: none, 0, goes only straight; 100 goes round as far as the
        /// maximum stay-down distance allows.
        #[serde(
            default = "default_stay_down_level",
            skip_serializing_if = "is_default_stay_down_level"
        )]
        stay_down_level: f64,
        /// How far the tool keeps off the material along a link it stays
        /// down for, but where it leaves a pass and comes to the next, in
        /// millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        stay_down_clearance: f64,
        /// How far the tool rises for a link it stays down for, in
        /// millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        lift_height: f64,
        /// Each cutting move narrower than the load fed faster, as far as
        /// brings the chip a tooth takes back to what a pass at the load
        /// takes at the feed set, and no further ([decision 0070]).
        ///
        /// [decision 0070]: ../../../../docs/decisions/0070-feed-from-the-cut.md
        #[serde(default, skip_serializing_if = "is_default")]
        feed_from_cut: bool,
    },
    /// A 2D contour: the tool run round the boundary, beside it or on it, level
    /// by level down to its floor.
    Profile {
        /// Which side of the boundary the tool cuts on.
        #[serde(default, skip_serializing_if = "is_default")]
        side: ProfileSide,
        /// Cut conventional rather than climb.
        #[serde(default, skip_serializing_if = "is_default")]
        conventional: bool,
    },
    /// A 2D pocket: the boundary cleared, from its middle out to its walls, level
    /// by level down to its floor.
    Pocket {
        /// Cut conventional rather than climb.
        #[serde(default, skip_serializing_if = "is_default")]
        conventional: bool,
    },
    /// The stock's top cut flat, straight passes side by side across its
    /// footprint, down to the bottom: the model's top unless another is asked
    /// for.
    Face {
        /// Pass direction in degrees; zero runs along +X.
        #[serde(default, skip_serializing_if = "is_default")]
        angle: f64,
        /// Which way the passes cut.
        #[serde(default, skip_serializing_if = "is_default")]
        direction: FaceDirection,
        /// How far past the faced area each pass's tool centre runs, in
        /// millimetres: a new one's, half the tool and the tolerance, takes the
        /// tool just clear. Left out, the tool's radius: just clear.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass_extension: Option<f64>,
        /// How far past the stock's footprint is faced, in millimetres: the
        /// stock offset.
        #[serde(default, skip_serializing_if = "is_default")]
        stock_offset: f64,
        /// How much further past the stock's left side (−X) is faced, on top
        /// of the stock offset, in millimetres: negative leaves that much of
        /// that side standing, the cutter going to it and no further. Nought
        /// unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        padding_left: f64,
        /// The same past its right side (+X).
        #[serde(default, skip_serializing_if = "is_default")]
        padding_right: f64,
        /// The same past its front (−Y).
        #[serde(default, skip_serializing_if = "is_default")]
        padding_front: f64,
        /// The same past its back (+Y).
        #[serde(default, skip_serializing_if = "is_default")]
        padding_back: f64,
    },
    /// Holes, picked by their rims, each drilled straight down.
    Drill {
        /// Depth of each peck, backing out of the hole between; all at once
        /// when not given. Where `peck_by_depth` is on, the depth of each
        /// peck, one diameter of the tool when not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        peck: Option<f64>,
        /// Seconds to pause at the bottom of each hole: a dwell word, or the
        /// cycle's own pause where the holes are posted as canned cycles.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dwell: Option<f64>,
        /// Pecks chosen for each hole by how deep it is in diameters of the
        /// tool: none to three, pecks that back off to break the chip and
        /// stay in the hole to five, and pecks that back out of it past five
        /// ([`crate::strategy::drilling`]). Off unless set: every hole pecked
        /// as `peck` says.
        #[serde(default, skip_serializing_if = "is_default")]
        peck_by_depth: bool,
        /// A hole that opens at its far face, a hole through, is drilled past
        /// that face by the tool's point and this much more, in millimetres,
        /// so the tool's whole diameter comes out. Left out, every hole is
        /// drilled to its own bottom, the point's tip at the far face.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        break_through: Option<f64>,
        /// Spot each hole instead of drilling it: down only until the tool's
        /// point is this wide at the hole's top, in millimetres. Left out, the
        /// holes are drilled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spot: Option<f64>,
    },
    /// Round holes and bosses, picked by their walls, each milled down a helix
    /// round its wall from its top to its bottom, then once round level at the
    /// bottom.
    Bore {
        /// Whether the helix is set by its angle, `ramp_angle`, rather than
        /// its `pitch`: on unless turned off.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        use_ramp_angle: bool,
        /// The helix's angle from level, in degrees: 2° unless set. Each
        /// pass goes down as far a turn as it takes it round its own circle.
        #[serde(
            default = "default_bore_angle",
            skip_serializing_if = "is_default_bore_angle"
        )]
        ramp_angle: f64,
        /// How far the helix goes down in a turn without the angle, in
        /// millimetres: 1 mm unless set.
        #[serde(default = "default_pitch", skip_serializing_if = "is_default_pitch")]
        pitch: f64,
        /// More than one pass out to the wall: off unless asked. Without, the
        /// wall alone.
        #[serde(default, skip_serializing_if = "is_default")]
        multiple_passes: bool,
        /// How many passes out to the wall with them, a stepover apart, the
        /// last at it: 2 unless set.
        #[serde(default = "two", skip_serializing_if = "is_two")]
        stepovers: u32,
        /// Cut conventional rather than climb.
        #[serde(default, skip_serializing_if = "is_default")]
        conventional: bool,
        /// Cut the last pass twice, for a tool that springs from the wall.
        #[serde(default, skip_serializing_if = "is_default")]
        repeat: bool,
        /// Lead onto each pass from the hole's centre and off it back there.
        #[serde(default, skip_serializing_if = "is_default")]
        lead_to_center: bool,
    },
    /// Round holes and bosses, picked by their walls, each cut level by level
    /// down to its bottom: at each level the tool leads onto the wall from the
    /// waste, goes once round it and leads off.
    Circular {
        /// More than one pass out to the wall at each level: off unless asked.
        /// Without, the wall alone.
        #[serde(default, skip_serializing_if = "is_default")]
        multiple_passes: bool,
        /// How many passes out to the wall with them, a stepover apart, the
        /// last at it: 2 unless set.
        #[serde(default = "two", skip_serializing_if = "is_two")]
        stepovers: u32,
        /// Cut conventional rather than climb.
        #[serde(default, skip_serializing_if = "is_default")]
        conventional: bool,
        /// Cut the last pass twice, for a tool that springs from the wall.
        #[serde(default, skip_serializing_if = "is_default")]
        repeat: bool,
        /// Its levels evenly spaced, none deeper than the stepdown, rather than
        /// each a whole stepdown and the last what is left.
        #[serde(default, skip_serializing_if = "is_default")]
        even_stepdowns: bool,
        /// Lead onto each pass from the hole's centre and off it back there.
        #[serde(default, skip_serializing_if = "is_default")]
        lead_to_center: bool,
    },
    /// Round holes, picked by their walls, each threaded with a thread mill:
    /// down the hole's centre, onto the wall along a lead, round a helix at
    /// the pitch from the hole's bottom to its top, or from its top to its
    /// bottom, as the hand and the direction have it, and off along a lead
    /// back to the centre.
    Thread {
        /// How far the thread rises a turn, in millimetres: the tool's own as
        /// a new one starts.
        #[serde(default = "default_pitch", skip_serializing_if = "is_default_pitch")]
        pitch: f64,
        /// How much wider across than the hole the thread's pitch diameter is
        /// cut, in millimetres: none unless set. The tooth goes half of it into
        /// the wall; with none it only touches it.
        #[serde(default, skip_serializing_if = "is_default")]
        pitch_diameter_offset: f64,
        /// Which way the thread winds: right unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        hand: ThreadHand,
        /// Cut conventional rather than climb.
        #[serde(default, skip_serializing_if = "is_default")]
        conventional: bool,
        /// More than one pass out to the thread, each a stepover further in
        /// than the next: off unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        multiple_passes: bool,
        /// How many passes out to the thread with them, the last at it: 2
        /// unless set.
        #[serde(default = "two", skip_serializing_if = "is_two")]
        stepovers: u32,
        /// Lead onto the thread and off it along arcs that rise or fall with
        /// the helix, at its pitch: on unless turned off. Off, they are level.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        helical_leads: bool,
        /// Lead onto each pass from the hole's centre and off it back there:
        /// on unless turned off.
        #[serde(default = "yes", skip_serializing_if = "is_yes")]
        lead_to_center: bool,
    },
    /// Slots, picked by the edges round their floors, each milled along its
    /// middle from end to end: down to each level by ramping back and forth
    /// along the whole of it, then once along it at the level. A tool
    /// narrower than the slot leaves its walls.
    Slot {
        /// How far the tool backs off the wall at the end of each cut before
        /// it lifts, in millimetres: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        backoff_distance: f64,
        /// How far above the Top the ramp down along each slot starts, in
        /// millimetres: 2.5 mm unless set.
        #[serde(
            default = "default_ramp_clearance",
            skip_serializing_if = "is_default_ramp_clearance"
        )]
        ramp_clearance_height: f64,
        /// Go along the floor a second time at the end of each slot, for a
        /// tool that springs from the walls.
        #[serde(default, skip_serializing_if = "is_default")]
        repeat: bool,
        /// Cut the slots in the order picked. Off, the one starting nearest the
        /// work zero first, then always the nearest.
        #[serde(default, skip_serializing_if = "is_default")]
        preserve_order: bool,
    },
    /// Picked edges followed, open or closed: the tool's tip on each, or its
    /// side beside it, at the edge's own height and an axial offset, in one
    /// pass or several above it.
    Trace {
        /// Where the tool's centre goes against each curve: on it, or its
        /// radius to the left or right of it as it runs. On it unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        compensation: Compensation,
        /// How far up the passes are moved from the curves, in millimetres,
        /// negative to go below them: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        axial_offset: f64,
        /// How far an open curve's passes run on past each of its ends, along
        /// it, in millimetres: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        pass_extension: f64,
        /// The steepest a pass may go, in degrees from level: what of it is
        /// steeper is left out. 90° unless set: all of it.
        #[serde(default = "ninety", skip_serializing_if = "is_ninety")]
        max_angle: f64,
        /// With multiple depths, how many passes above the last each curve
        /// gets, a stepdown apart: 1 unless set.
        #[serde(default = "one", skip_serializing_if = "is_one")]
        stepdowns: u32,
        /// With multiple depths, every curve at a level before the next one
        /// down, or each curve all the way down before the next: level by
        /// level unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        order: ContourOrder,
        /// With multiple depths, an open curve's levels cut back and forth,
        /// each the other way from the one above.
        #[serde(default, skip_serializing_if = "is_default")]
        both_ways: bool,
        /// Cut the last pass of each curve twice.
        #[serde(default, skip_serializing_if = "is_default")]
        repeat: bool,
        /// Follow the curves in the order picked. Off, the first picked, then
        /// always the nearest.
        #[serde(default, skip_serializing_if = "is_default")]
        preserve_order: bool,
        /// Go from one pass to the next without lifting where it is near:
        /// off unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        keep_tool_down: bool,
        /// Come down onto each pass along a vertical arc: off unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        lead_in: bool,
        /// Go up off each pass along a vertical arc: off unless asked.
        #[serde(default, skip_serializing_if = "is_default")]
        lead_out: bool,
    },
    /// Picked edges chamfered with a chamfer mill or V-bit run round them: a
    /// sharp edge cut to a chamfer of the width asked, or a chamfer the model
    /// has followed from its lower edge.
    #[serde(rename = "chamfer-2d")]
    Chamfer2d {
        /// How wide a chamfer to cut on a sharp edge, across, in millimetres;
        /// on a chamfer the model has, how far past it to cut. None unless
        /// set.
        #[serde(default, skip_serializing_if = "is_default")]
        width: f64,
        /// How far below the chamfer's lower edge the tool's tip goes, its
        /// flank still on the chamfer, so the cut is made with the flank and
        /// not the point, in millimetres: 1 mm unless set.
        #[serde(
            default = "default_tip_offset",
            skip_serializing_if = "is_default_tip_offset"
        )]
        tip_offset: f64,
        /// How far the tool keeps off the part's faces other than those the
        /// chamfered edges join, in millimetres. Where it would come nearer, it
        /// is lifted, and the chamfer is narrower there. None when zero.
        #[serde(default, skip_serializing_if = "is_default")]
        clearance: f64,
        /// How far past where a closed edge's pass starts it goes on before
        /// it leaves, in millimetres: none unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        finishing_overlap: f64,
        /// Chamfer the edges in the order picked. Off, the first picked, then
        /// always the nearest.
        #[serde(default, skip_serializing_if = "is_default")]
        preserve_order: bool,
    },
    /// Picked shapes engraved with a V-bit or chamfer mill: the tool walked
    /// round each shape's outline, its axis at the centre of the largest circle
    /// that fits in the shape and touches the outline there, as deep as makes
    /// its flank touch the outline, no deeper than its depth: round the outline
    /// at that depth where the shape is wide, along its middle where it is
    /// narrow, and up into its sharp corners.
    Engrave {
        /// How far below each shape's top it goes at most, in millimetres.
        /// Left out, 0.95 of how deep the tool's flank reaches, as a new one
        /// starts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        depth: Option<f64>,
        /// Convex corners whose edges meet at less than this, in degrees, are
        /// run into, up their bisector to the corner at the surface; blunter
        /// ones are gone round. 165° unless set.
        #[serde(
            default = "default_sharp_corner",
            skip_serializing_if = "is_default_sharp_corner"
        )]
        sharp_corner_angle: f64,
    },
    /// The picked pockets, open or closed and with islands, cleared with the
    /// tool's load held constant, as adaptive clearing does, at the 2D
    /// pocket's levels: down to each pocket's floor in one level, or a
    /// stepdown at a time ([`Depths::Optional`]).
    #[serde(rename = "adaptive-2d")]
    Adaptive2d {
        /// Which way the passes cut; climbing unless asked.
        #[serde(default = "climb", skip_serializing_if = "is_climb")]
        direction: CutDirection,
        /// The tightest the tool's centre turns in an inside corner, in
        /// millimetres. None when zero.
        #[serde(default, skip_serializing_if = "is_default")]
        min_cutting_radius: f64,
        /// With multiple depths, the levels evenly spaced, none deeper than
        /// the stepdown, rather than each a whole stepdown and the last what
        /// is left.
        #[serde(default, skip_serializing_if = "is_default")]
        even_stepdowns: bool,
        /// Level by level across every pocket, or each pocket all the way
        /// down before the next.
        #[serde(default, skip_serializing_if = "is_default")]
        order: ContourOrder,
        /// A closed area is gone down into along a slot the tool's width down
        /// its middle, ramped a little deeper each lap, and cleared out from
        /// it ([decision 0052]).
        ///
        /// [decision 0052]: ../../../../docs/decisions/0052-open-an-area-along-its-middle.md
        #[serde(default, skip_serializing_if = "is_default")]
        slot_clearing: bool,
        /// How wide the slot was cut, once: read and kept as written, and
        /// used by nothing, since the slot is the tool's width.
        #[serde(default, skip_serializing_if = "is_default")]
        slot_width: f64,
        /// How hard a link tries to stay down round what stands between, in
        /// percent: 0 goes only straight; 100 goes round as far as the
        /// maximum stay-down distance allows. 0 unless set.
        #[serde(default, skip_serializing_if = "is_default")]
        stay_down_level: f64,
        /// How far the tool keeps off the material along a link it stays
        /// down for, in millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        stay_down_clearance: f64,
        /// How far the tool rises for a link it stays down for, in
        /// millimetres.
        #[serde(default, skip_serializing_if = "is_default")]
        lift_height: f64,
        /// Each cutting move narrower than the load fed faster, as 3D
        /// adaptive's `feed_from_cut` ([decision 0070]).
        ///
        /// [decision 0070]: ../../../../docs/decisions/0070-feed-from-the-cut.md
        #[serde(default, skip_serializing_if = "is_default")]
        feed_from_cut: bool,
    },
}

/// The strategies whose operations the owner has gone over closely, by the
/// name a job file gives them: adaptive clearing, the 3D spiral, the grain
/// finish, contour and facing so far, the others to follow one at a time. A
/// strategy is *untested* ([`UNTESTED`]) until it is reviewed and named here:
/// the app offers it under its Untested group and marks it so. Every strategy
/// opens, runs and posts alike whether here or not.
pub const REVIEWED: &[&str] = &["adaptive", "3d-spiral", GRAIN_FINISH, "contour", "face"];

/// The grain finish's name in a job file, [`StrategySpec::GrainFinish`]'s:
/// a working name, kept here and in its `serde` name beside it, and its shown
/// name in [`GRAIN_FINISH_SHOWN`], so that naming it is one change here.
pub const GRAIN_FINISH: &str = "grain-finish";

/// The grain finish's name as the app shows it.
pub const GRAIN_FINISH_SHOWN: &str = "Grain finish";

/// The grain finish's split to start with, in degrees from level: the
/// owner's first guess, gentler ground than a sixteenth of a turn cut by
/// lines.
pub const GRAIN_SPLIT: f64 = 22.5;

/// What a strategy not reviewed ([`REVIEWED`]), so untested, says after its
/// name or help where it is listed among reviewed ones.
pub const UNTESTED: &str = "(untested)";

impl StrategySpec {
    /// Drilling pecking by `peck` and pausing by `dwell`, the rest as a job
    /// file that gives none has it.
    pub const fn drill(peck: Option<f64>, dwell: Option<f64>) -> Self {
        StrategySpec::Drill {
            peck,
            dwell,
            peck_by_depth: false,
            break_through: None,
            spot: None,
        }
    }

    /// Whether it has been reviewed ([`REVIEWED`]); one that has not is
    /// untested ([`UNTESTED`]).
    pub fn reviewed(&self) -> bool {
        REVIEWED.contains(&self.name())
    }

    /// The strategy a job file calls `name`, each of its parameters as a file
    /// that gives none has it: what a new operation of it starts from.
    pub fn named(name: &str) -> Option<Self> {
        let only = std::iter::once(("strategy", name));
        Self::deserialize(MapDeserializer::<_, serde::de::value::Error>::new(only)).ok()
    }

    /// The strategy's name as a job file writes it, which is also how a program's
    /// section comment names it.
    pub fn name(&self) -> &'static str {
        match self {
            StrategySpec::Parallel { .. } => "parallel",
            StrategySpec::Scallop { .. } => "scallop",
            StrategySpec::Spiral3d { .. } => "3d-spiral",
            StrategySpec::GrainFinish { .. } => GRAIN_FINISH,
            StrategySpec::Contour { .. } => "contour",
            StrategySpec::Ramp { .. } => "ramp",
            StrategySpec::Pencil { .. } => "pencil",
            StrategySpec::Project { .. } => "project",
            StrategySpec::Morph { .. } => "morph",
            StrategySpec::Flat { .. } => "flat",
            StrategySpec::Spiral { .. } => "spiral",
            StrategySpec::Radial { .. } => "radial",
            StrategySpec::MorphedSpiral { .. } => "morphed-spiral",
            StrategySpec::PocketClearing { .. } => "pocket-clearing",
            StrategySpec::Adaptive { .. } => "adaptive",
            StrategySpec::Profile { .. } => "profile",
            StrategySpec::Pocket { .. } => "pocket",
            StrategySpec::Face { .. } => "face",
            StrategySpec::Drill { .. } => "drill",
            StrategySpec::Bore { .. } => "bore",
            StrategySpec::Circular { .. } => "circular",
            StrategySpec::Thread { .. } => "thread",
            StrategySpec::Slot { .. } => "slot",
            StrategySpec::Trace { .. } => "trace",
            StrategySpec::Chamfer2d { .. } => "chamfer-2d",
            StrategySpec::Engrave { .. } => "engrave",
            StrategySpec::Adaptive2d { .. } => "adaptive-2d",
        }
    }

    /// How a new operation of it keeps to the part's silhouette: finishing by
    /// a pattern dropped onto the part keeps the tool's centre inside it;
    /// pocket and adaptive clearing, contour and flat finishing reach in from
    /// outside, since kept inside the part's outline the tool would never
    /// reach its walls. `None` for a 2D operation, whose outline starts as the
    /// silhouette already, and for facing and the strategies that cut holes,
    /// which have no boundary.
    pub fn starting_containment(&self) -> Option<Containment> {
        match *self {
            StrategySpec::Parallel { .. }
            | StrategySpec::Scallop { .. }
            | StrategySpec::Spiral3d { .. }
            | StrategySpec::GrainFinish { .. }
            | StrategySpec::Pencil { .. }
            | StrategySpec::Project { .. }
            | StrategySpec::Morph { .. }
            | StrategySpec::Spiral { .. }
            | StrategySpec::Radial { .. }
            | StrategySpec::MorphedSpiral { .. } => Some(Containment::Center),
            StrategySpec::PocketClearing { .. }
            | StrategySpec::Adaptive { .. }
            | StrategySpec::Contour { .. }
            | StrategySpec::Ramp { .. }
            | StrategySpec::Flat { .. } => Some(Containment::Outside),
            StrategySpec::Profile { .. }
            | StrategySpec::Pocket { .. }
            | StrategySpec::Face { .. }
            | StrategySpec::Drill { .. }
            | StrategySpec::Bore { .. }
            | StrategySpec::Circular { .. }
            | StrategySpec::Thread { .. }
            | StrategySpec::Slot { .. }
            | StrategySpec::Trace { .. }
            | StrategySpec::Chamfer2d { .. }
            | StrategySpec::Engrave { .. }
            | StrategySpec::Adaptive2d { .. } => None,
        }
    }

    /// Which way its passes cut, where that is a setting of its own: a 2D
    /// operation's or pocket clearing's one way or the other, or the
    /// direction it is given. `None` where it is not a setting, as parallel's,
    /// radial's and facing's passes go their own ways.
    pub fn direction(&self) -> Option<CutDirection> {
        let one_way = |conventional: bool| {
            if conventional {
                CutDirection::Conventional
            } else {
                CutDirection::Climb
            }
        };
        match *self {
            StrategySpec::Profile { conventional, .. }
            | StrategySpec::Pocket { conventional }
            | StrategySpec::PocketClearing { conventional, .. }
            | StrategySpec::Bore { conventional, .. }
            | StrategySpec::Circular { conventional, .. }
            | StrategySpec::Thread { conventional, .. } => Some(one_way(conventional)),
            StrategySpec::Adaptive { direction, .. }
            | StrategySpec::Adaptive2d { direction, .. }
            | StrategySpec::Scallop { direction, .. }
            | StrategySpec::Spiral3d { direction, .. }
            | StrategySpec::GrainFinish { direction, .. }
            | StrategySpec::Pencil { direction, .. }
            | StrategySpec::Contour { direction, .. }
            | StrategySpec::Ramp { direction, .. }
            | StrategySpec::Flat { direction, .. }
            | StrategySpec::Spiral { direction, .. }
            | StrategySpec::MorphedSpiral { direction, .. } => Some(direction),
            // A slot's tool is as wide as the slot, cutting both ways at once;
            // a trace's side is its compensation; a chamfer climbs; an
            // engraving's walk goes round each outline anticlockwise, the
            // shape on its left; a project's curves and a morph's passes run
            // clockwise or as picked, not to climb.
            StrategySpec::Parallel { .. }
            | StrategySpec::Project { .. }
            | StrategySpec::Morph { .. }
            | StrategySpec::Radial { .. }
            | StrategySpec::Face { .. }
            | StrategySpec::Drill { .. }
            | StrategySpec::Slot { .. }
            | StrategySpec::Trace { .. }
            | StrategySpec::Chamfer2d { .. }
            | StrategySpec::Engrave { .. } => None,
        }
    }

    /// Whether it cuts conventional rather than climb, where that is a setting of
    /// its own. Facing's direction is its passes' own, and not asked here.
    pub fn conventional(&self) -> bool {
        self.direction() == Some(CutDirection::Conventional)
    }

    /// Set to cut conventional, as a machine that roughs conventional asks
    /// of what clears ([`Operation::fit_metal`](super::Operation::fit_metal)):
    /// adaptive clearing, 2D or 3D, and a pocket, 2D or 3D, every pass
    /// conventional; facing every pass conventional, not back and forth.
    /// Any other strategy is left as it is.
    pub fn cut_conventional(&mut self) {
        match self {
            StrategySpec::Adaptive { direction, .. }
            | StrategySpec::Adaptive2d { direction, .. } => {
                *direction = CutDirection::Conventional;
            }
            StrategySpec::Pocket { conventional }
            | StrategySpec::PocketClearing { conventional, .. } => *conventional = true,
            StrategySpec::Face { direction, .. } => *direction = FaceDirection::Conventional,
            _ => {}
        }
    }

    /// Whether every pass cuts the same way, climbing or conventional, so the
    /// material is on the same side of each: not where they cut both ways, or
    /// where which way is not a setting.
    pub fn one_way(&self) -> bool {
        matches!(
            self.direction(),
            Some(CutDirection::Climb | CutDirection::Conventional)
        )
    }

    /// Whether its passes cut both ways, so an open one may be cut from
    /// whichever end is nearer without going against what it was asked:
    /// parallel's, which run back and forth already, and those of any
    /// strategy whose direction is both ways ([`CutDirection::BothWays`],
    /// [`RadialDirection::BothWays`], [`ProjectDirection::BothWays`],
    /// [`FaceDirection::BothWays`]). Asked to cut one way, climbing or
    /// conventional, outward or inward, each pass goes as it was laid.
    /// Adaptive clearing's both ways is how it steers its passes, cutting
    /// back conventional beside what is left, not which end it takes them
    /// from: not this.
    pub fn cuts_both_ways(&self) -> bool {
        match *self {
            StrategySpec::Parallel { .. } => true,
            StrategySpec::Radial { direction, .. } => direction == RadialDirection::BothWays,
            StrategySpec::Project { direction, .. } | StrategySpec::Morph { direction, .. } => {
                direction == ProjectDirection::BothWays
            }
            StrategySpec::Face { direction, .. } => direction == FaceDirection::BothWays,
            StrategySpec::Adaptive { .. } | StrategySpec::Adaptive2d { .. } => false,
            _ => self.direction() == Some(CutDirection::BothWays),
        }
    }

    /// The range of slopes it keeps to, in degrees from level, where it has one.
    pub fn slopes(&self) -> Option<(f64, f64)> {
        match *self {
            StrategySpec::Scallop {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::Contour {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::Ramp {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::Project {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::Morph {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::Spiral {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::Radial {
                slope_from,
                slope_to,
                ..
            }
            | StrategySpec::MorphedSpiral {
                slope_from,
                slope_to,
                ..
            } => Some((slope_from, slope_to)),
            _ => None,
        }
    }

    /// The stock to leave a new operation of this strategy starts with:
    /// roughing, a 2D pocket among it, leaves half a millimetre each way for
    /// the finish, and the rest cut to size.
    pub fn default_stock_to_leave(&self) -> StockToLeave {
        match self {
            StrategySpec::PocketClearing { .. }
            | StrategySpec::Adaptive { .. }
            | StrategySpec::Adaptive2d { .. }
            | StrategySpec::Pocket { .. } => StockToLeave {
                radial: 0.5,
                axial: 0.5,
            },
            _ => StockToLeave::default(),
        }
    }

    /// The expressions a new operation of this strategy works its settings out
    /// from, so they follow its tool ([decision 0020]). Where they stand in
    /// for what a preset would say, how deep a full-width cut, a roughing
    /// level and a pocket's level go, they are the stock's material's,
    /// `stand_in` ([`StandIn`]): the figures below are wood's, and a stock
    /// that says nothing or a board's or a plastic's.
    ///
    /// - **Stepover:** for parallel finishing and the patterns dropped onto
    ///   the part (scallop, 3D spiral, morph, spiral, radial, morphed
    ///   spiral), the spacing that leaves a cusp no taller than the tolerance with a round end, a quarter
    ///   of the diameter with a square one, to the micron; for 3D and 2D
    ///   pockets, 0.6 of the diameter; adaptive's optimal load, the width at which a
    ///   cut its stepdown deep takes the cross-section of a full-width cut a
    ///   quarter of the tool deep, hardwood's ([`Operation::apply_preset`] puts
    ///   a preset's own in its place, [decision 0064]), no more than 0.4 of the tool; 2D adaptive's, whose
    ///   depth is not known until Multiple Depths is ticked, 0.4 of it;
    ///   flat finishing, 0.3 of it; facing, 0.7 of the flat of the tool's end;
    ///   bore and circular, half the tool, their straight leads a twentieth
    ///   of it.
    /// - **Stepdown:** adaptive's maximum roughing stepdown,
    ///   `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)`; a pocket's,
    ///   3D or 2D, `Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)`; a
    ///   profile's, three quarters of the flutes. Contour finishing's and a
    ///   circular's are a millimetre, [`StrategySpec::default_stepdown`].
    /// - **Fine stepdown:** 3D adaptive's, a quarter of the tool, hardwood's
    ///   full-width depth, and no more than half its stepdown, so there is
    ///   room for it (a preset puts its own depth in its place).
    /// - **Feeds:** plunging at a third of the cutting feed, and ramping at
    ///   the plunge feed; drilling's own.
    /// - **Adaptive's own,** 3D and 2D: a minimum cutting radius of a tenth of
    ///   the tool, and a stay-down clearance of a tenth of it between 2 and
    ///   15 mm. The 2D one's
    ///   stepdown is the 3D one's, read once Multiple Depths is ticked.
    /// - **A 2D chamfer's own:** a chamfer clearance of a tenth of the tool.
    /// - **A thread's own:** the tool's pitch where it is a thread mill; its
    ///   straight leads a twentieth of the tool.
    /// - **Facing's own:** passes running half the tool and the tolerance past
    ///   the stock.
    ///
    /// [decision 0020]: ../../../../docs/decisions/0020-defaults.md
    /// [decision 0064]: ../../../../docs/decisions/0064-how-deep-and-how-wide-adaptive-cuts.md
    pub fn default_expressions(&self, stand_in: StandIn) -> Vec<(&'static str, String)> {
        const CUSP: &str = "tool_cornerRadius > tolerance \
            ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) \
            : Math.roundto(tool_diameter / 4; 0.001)";
        let StandIn {
            full_width,
            roughing,
            pocket,
        } = stand_in;
        // Each stand-in written only for the strategies that read it.
        let stepdown = |share: f64| {
            format!("Math.min(tool_fluteLength * 0.75; tool_diameter * {share})")
        };
        // A new bore's and circular's.
        const ROUND_STEPOVER: &str = "tool_diameter * 0.5";
        const ROUND_LEAD: &str = "tool_diameter * 0.05";
        let plain = |setting: &'static str, text: &str| (setting, text.to_string());
        let mut own: Vec<(&'static str, String)> = match self {
            // A scallop pass is parallel's cusp, kept on a slope too; a
            // morph's Maximum Stepover is the same expression.
            StrategySpec::Parallel { .. }
            | StrategySpec::Scallop { .. }
            | StrategySpec::Spiral3d { .. }
            | StrategySpec::GrainFinish { .. }
            | StrategySpec::Morph { .. }
            | StrategySpec::Spiral { .. }
            | StrategySpec::Radial { .. }
            | StrategySpec::MorphedSpiral { .. } => vec![plain("passes.stepover", CUSP)],
            // A pencil's, between the passes beside its lines.
            StrategySpec::Pencil { .. } => vec![plain("passes.stepover", "tool_diameter * 0.5")],
            StrategySpec::PocketClearing { .. } | StrategySpec::Pocket { .. } => vec![
                plain("passes.stepover", "tool_diameter * 0.6"),
                ("passes.stepdown", stepdown(pocket)),
            ],
            StrategySpec::Flat { .. } => vec![plain("passes.stepover", "tool_diameter * 0.3")],
            StrategySpec::Adaptive { .. } | StrategySpec::Adaptive2d { .. } => vec![
                (
                    "passes.stepover",
                    if matches!(self, StrategySpec::Adaptive { .. }) {
                        // Where no preset says how deep a full-width cut may
                        // go, the stock's material's: hardwood's quarter of
                        // the tool in wood, as the System library's presets
                        // have it, and the material the chip reading takes a
                        // stock that does not say to be.
                        format!(
                            "Math.min(tool_diameter * tool_diameter * {full_width} / \
                             maximumStepdown; tool_diameter * 0.4)"
                        )
                    } else {
                        "tool_diameter * 0.4".to_string()
                    },
                ),
                ("passes.stepdown", stepdown(roughing)),
                plain("min_cutting_radius", "tool_diameter * 0.1"),
                plain(
                    "stay_down_clearance",
                    "Math.max(Math.min(tool_diameter * 0.1; 15mm); 2mm)",
                ),
            ],
            StrategySpec::Chamfer2d { .. } => vec![plain("clearance", "tool_diameter * 0.1")],
            StrategySpec::Face { .. } => vec![
                plain(
                    "passes.stepover",
                    "Math.max((tool_diameter - 2 * tool_cornerRadius) * 0.7; tool_diameter * 0.05)",
                ),
                plain("pass_extension", "tool_diameter / 2 + tolerance"),
            ],
            StrategySpec::Profile { .. } => {
                vec![plain("passes.stepdown", "tool_fluteLength * 0.75")]
            }
            StrategySpec::Bore { .. } | StrategySpec::Circular { .. } => vec![
                plain("passes.stepover", ROUND_STEPOVER),
                plain("linking.leads.straight", ROUND_LEAD),
            ],
            // A thread's own pitch, the tool's where it is a thread mill, and
            // its straight leads; its stepover is a millimetre, as a new
            // operation's is.
            StrategySpec::Thread { .. } => vec![
                plain(
                    "pitch",
                    "tool_type == 'thread mill' ? tool_threadPitch : 1mm",
                ),
                plain("linking.leads.straight", ROUND_LEAD),
            ],
            // A project's curves have no stepover between them.
            StrategySpec::Contour { .. }
            | StrategySpec::Ramp { .. }
            | StrategySpec::Project { .. }
            | StrategySpec::Drill { .. }
            | StrategySpec::Slot { .. }
            | StrategySpec::Trace { .. }
            | StrategySpec::Engrave { .. } => Vec::new(),
        };
        // A drill's feed down is its cutting feed: it has no plunge of its own.
        if !matches!(self, StrategySpec::Drill { .. }) {
            own.push(plain("linking.plunge_feed", "tool_feedCutting / 3"));
        }
        if self.uses().ramp {
            own.push(plain("linking.ramp_feed", "tool_feedPlunge"));
        }
        // Over a slope, 3D adaptive comes back up between its levels no
        // further apart than a full-width cut may go, the material's where
        // no preset says, so what it leaves for a finish is no taller than
        // that.
        if matches!(self, StrategySpec::Adaptive { .. }) {
            own.push((
                "passes.fine_stepdown",
                format!("Math.min(tool_diameter * {full_width}; maximumStepdown / 2)"),
            ));
        }
        own
    }

    /// What a new operation of this strategy starts with that is not worked
    /// out from its tool, where it is not what a job file that leaves the
    /// setting out reads: adaptive, 3D and 2D, lifts a fifth of a millimetre
    /// off the floor between passes; a spiral and a morphed spiral cut both
    /// ways, the spiral climbing and each piece of it the part cuts it into
    /// taken from its nearer end ([decision 0034]); drilling breaks through a
    /// hole through by [`BREAK_THROUGH`] past its point ([decision 0083]).
    ///
    /// [decision 0034]: ../../../../docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md
    /// [decision 0083]: ../../../../docs/decisions/0083-metals.md
    pub fn fresh(mut self) -> Self {
        match &mut self {
            StrategySpec::Adaptive { lift_height, .. }
            | StrategySpec::Adaptive2d { lift_height, .. } => *lift_height = 0.2,
            StrategySpec::Spiral { direction, .. }
            | StrategySpec::MorphedSpiral { direction, .. } => *direction = CutDirection::BothWays,
            StrategySpec::Drill { break_through, .. } => *break_through = Some(BREAK_THROUGH),
            _ => {}
        }
        self
    }

    /// How high a new operation of this strategy goes between cuts, where that
    /// is not what a job file that leaves it out reads: a trace, a 2D chamfer,
    /// an engraving, a thread, a ramp and a project to the retract height.
    pub fn fresh_retraction(&self) -> Retraction {
        if matches!(
            self,
            StrategySpec::Trace { .. }
                | StrategySpec::Chamfer2d { .. }
                | StrategySpec::Engrave { .. }
                | StrategySpec::Thread { .. }
                | StrategySpec::Ramp { .. }
                | StrategySpec::Project { .. }
        ) {
            Retraction::Full
        } else {
            Retraction::default()
        }
    }

    /// How a new operation of this strategy goes down into the material, where
    /// that is not what a job file that leaves it out reads: a 2D profile
    /// straight down onto its lead, and flat finishing straight down onto
    /// each ring ([decision 0034]).
    ///
    /// [decision 0034]: ../../../../docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md
    pub fn fresh_entry(&self) -> Option<Entry> {
        matches!(
            self,
            StrategySpec::Profile { .. } | StrategySpec::Flat { .. }
        )
        .then_some(Entry::Plunge)
    }

    /// The multiple depths this strategy starts with: roughing 2 mm a level;
    /// facing, a 2D profile, a 2D pocket, 2D adaptive, a slot, a trace and an
    /// engraving their bottom in one pass, with multiple depths off.
    /// Ticked, a profile's and a pocket's levels start at the stepdown worked
    /// out from the tool ([`StrategySpec::default_expressions`]). A circular
    /// starts with them on, a millimetre apart.
    pub fn default_stepdown(&self) -> Option<f64> {
        match self.uses().depths {
            Depths::None => None,
            _ if matches!(
                self,
                StrategySpec::Face { .. }
                    | StrategySpec::Profile { .. }
                    | StrategySpec::Pocket { .. }
                    | StrategySpec::Adaptive2d { .. }
                    | StrategySpec::Slot { .. }
                    | StrategySpec::Trace { .. }
                    | StrategySpec::Engrave { .. }
            ) =>
            {
                None
            }
            // A finishing waterline's, a contour's and a ramp's; and a
            // circular's.
            _ if matches!(
                self,
                StrategySpec::Contour { .. }
                    | StrategySpec::Ramp { .. }
                    | StrategySpec::Circular { .. }
            ) =>
            {
                Some(1.0)
            }
            _ => Some(2.0),
        }
    }
}

/// What a new operation's depths are worked out from where no preset says
/// ([`StrategySpec::default_expressions`]), in the stock's material, as
/// shares of the tool's diameter ([decision 0083]). In wood, a board, a
/// plastic or a stock that says nothing, what they always were
/// ([`StandIn::WOOD`]); in a metal, from its table ([`StandIn::of`]).
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandIn {
    /// How deep a full-width cut may go: what 3D adaptive's load and fine
    /// stepdown are worked out from.
    pub full_width: f64,
    /// How deep roughing's levels go at most, beside three quarters of the
    /// flutes.
    pub roughing: f64,
    /// How deep a pocket's levels go, beside three quarters of the flutes.
    pub pocket: f64,
}

impl StandIn {
    /// Wood's, and a board's, a plastic's and a stock's that says nothing: a
    /// full-width cut hardwood's quarter of the tool deep, as the System
    /// library's presets have it; roughing two and a half diameters; a
    /// pocket a tenth of one.
    pub const WOOD: Self = Self {
        full_width: 0.25,
        roughing: 2.5,
        pocket: 0.1,
    };

    /// What stands in for a preset in `metal`, or in wood where it is none: a
    /// full-width cut, and a pocket's level, which starts with one, as deep as
    /// the metal's slot ([`crate::load::metal::slot_depth`]: a diameter in
    /// steel and brass, half of one in aluminium); roughing as deep as its
    /// sources give their chip side cutting at
    /// ([`crate::load::metal::deeper`]: one and a half diameters in steel and
    /// brass, one in aluminium).
    pub fn of(metal: Option<&Metal>) -> Self {
        let Some(metal) = metal else {
            return Self::WOOD;
        };
        let slot = crate::load::metal::slot_depth(metal.kind);
        let roughing = crate::load::metal::deeper(metal.kind)
            .first()
            .map_or(1.0, |(depth, _)| *depth);
        Self {
            full_width: slot,
            roughing,
            pocket: slot,
        }
    }
}

/// Which way a thread winds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThreadHand {
    /// Right hand: it rises anticlockwise, seen from above, as nearly every
    /// thread does.
    #[default]
    Right,
    /// Left hand: it rises clockwise.
    Left,
}

/// Which way facing passes cut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FaceDirection {
    /// Back and forth, one pass each way. The default.
    #[default]
    BothWays,
    /// Every pass climbing.
    Climb,
    /// Every pass conventional.
    Conventional,
}

/// Which way a strategy's passes cut, where it has the choice: scallop, contour,
/// flat, spiral and morphed spiral finishing, and adaptive clearing.
///
/// Each strategy says what its default is: scallop and pencil go both ways,
/// and the rest climb where a job file leaves it out; a new spiral or morphed
/// spiral starts both ways ([`StrategySpec::fresh`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CutDirection {
    /// Both ways. A finishing pass: closed rings climbing, and an open pass
    /// started at whichever end is nearer; a spiral turning to climb, and each
    /// piece the part cuts it into taken from its nearer end. Adaptive
    /// clearing: climbing, and cutting back conventional where a pass ends
    /// beside what is left, rather than going back to climb it.
    #[default]
    BothWays,
    /// Every pass climbing.
    Climb,
    /// Every pass conventional.
    Conventional,
}

/// Which way round passes nested one in another are cut: scallop's, a flat's,
/// a spiral's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PassOrder {
    /// From the boundary in. The default.
    #[default]
    OutsideIn,
    /// Each region's innermost passes first, out to the boundary.
    InsideOut,
}

/// Which order a contour's levels are cut in, or adaptive clearing's, or a
/// trace's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContourOrder {
    /// Each level all the way round before the next down. The default.
    #[default]
    ByDepth,
    /// Each piece of the part all the way down before the next; each curve,
    /// a trace's.
    ByArea,
}

/// Which way radial spokes are cut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RadialDirection {
    /// Out and back in, one after the other. The default.
    #[default]
    BothWays,
    /// Every spoke from the centre out.
    Outward,
    /// Every spoke in to the centre.
    Inward,
}

/// Which way a project's curves run, or a morph's passes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectDirection {
    /// A project's as one way, but an open curve from whichever end is nearer
    /// where the tool is; a morph's each the other way from the one before.
    /// The default.
    #[default]
    BothWays,
    /// A closed curve clockwise seen from above; an open one as picked, from
    /// its first edge's start. A morph's passes as the first curve picked runs.
    OneWay,
    /// The other way round: a closed curve anticlockwise, an open one from
    /// its far end.
    OtherWay,
}

/// Which side of its boundary a profile cuts on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileSide {
    /// Outside it: the tool's side runs along the boundary from beyond, and what
    /// the boundary encloses is kept. Cutting a part out: its holes are cut from
    /// inside them.
    #[default]
    Outside,
    /// Inside it: what the boundary encloses is cut away along its edge. Cutting
    /// a hole out: anything left standing in it is cut round from outside.
    Inside,
    /// The tool's centre on it: a slot or a groove along it.
    On,
}

/// Where a trace's tool goes against the curve it follows: its sideways
/// compensation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Compensation {
    /// Its centre on the curve, its tip at the curve's height. The default.
    #[default]
    Center,
    /// Its centre the tool's radius to the left of the curve as it runs, seen
    /// from above: climbing with a clockwise spindle, the material on its
    /// right.
    Left,
    /// To the right: conventional with a clockwise spindle.
    Right,
}

default_number!(full_turn, is_full_turn = 360.0);

default_number!(
    /// How far above the Top a slot's ramp starts, in millimetres.
    default_ramp_clearance,
    is_default_ramp_clearance = 2.5
);

default_number!(
    /// How far below a chamfer's lower edge the tool's tip goes, in
    /// millimetres.
    default_tip_offset,
    is_default_tip_offset = 1.0
);

default_number!(
    /// The bluntest a convex corner may be, between its edges, in degrees,
    /// and still be run into.
    default_sharp_corner,
    is_default_sharp_corner = 165.0
);

default_number!(
    /// The least angle between where a pencil's tool touches twice, in
    /// degrees.
    default_bitangency,
    is_default_bitangency = 20.0
);

default_number!(
    /// A bore's pitch, in millimetres a turn.
    default_pitch,
    is_default_pitch = 1.0
);

default_number!(
    /// A bore's helix angle, in degrees.
    default_bore_angle,
    is_default_bore_angle = 2.0
);

fn two() -> u32 {
    2
}

fn one() -> u32 {
    1
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_one(n: &u32) -> bool {
    *n == 1
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_two(n: &u32) -> bool {
    *n == 2
}

fn inside_out() -> PassOrder {
    PassOrder::InsideOut
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_inside_out(o: &PassOrder) -> bool {
    *o == PassOrder::InsideOut
}

fn grain_split() -> f64 {
    GRAIN_SPLIT
}

#[allow(clippy::trivially_copy_pass_by_ref, clippy::float_cmp)]
fn is_grain_split(v: &f64) -> bool {
    *v == GRAIN_SPLIT
}

fn climb() -> CutDirection {
    CutDirection::Climb
}

// Serde's `skip_serializing_if` hands the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_climb(d: &CutDirection) -> bool {
    *d == CutDirection::Climb
}

default_number!(
    /// The minimum shallow stepdown, in millimetres.
    default_min_shallow_stepdown,
    is_default_min_shallow_stepdown = 0.5
);

default_number!(
    /// The maximum shallow stepover, in millimetres.
    default_max_shallow_stepover,
    is_default_max_shallow_stepover = 2.0
);

default_number!(
    /// Staying down round what stands between as far as the maximum
    /// stay-down distance allows, in percent.
    default_stay_down_level,
    is_default_stay_down_level = 100.0
);

fn default_min_ring() -> f64 {
    3.0
}
