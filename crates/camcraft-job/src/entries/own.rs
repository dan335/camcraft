//! Each strategy's own settings, written beside the strategy's name in a job
//! file, strategy by strategy. A name two strategies share is one entry
//! where it means the same to both, and an entry for each where it does not.

use super::{End, Entry, Range, Tab, Value, entries};
use crate::quantity::Quantity::{Angle, Count, Length, Percent, Time};
use crate::{GRAIN_FINISH, Operation, StrategySpec, resolve};

/// Which way each pass cuts.
const CUT_DIRECTION: &[&str] = &["both-ways", "climb", "conventional"];

/// Both ways, or one way only, either way along the passes.
const BOTH_WAYS_OR_ONE: &[&str] = &["both-ways", "one-way", "other-way"];

/// From the boundary in, or the middle out.
const OUTSIDE_IN_OR_OUT: &[&str] = &["outside-in", "inside-out"];

/// Level by level, or each piece all the way down.
const BY_DEPTH_OR_AREA: &[&str] = &["by-depth", "by-area"];

/// The strategies that keep to a range of slopes.
const SLOPED: &[&str] = &[
    "scallop",
    "contour",
    "ramp",
    "project",
    "morph",
    "spiral",
    "radial",
    "morphed-spiral",
];

/// Adaptive clearing, 3D and 2D, whose settings of the same name mean the
/// same.
const ADAPTIVE: &[&str] = &["adaptive", "adaptive-2d"];

/// How many passes or levels a count of them may ask for.
const MOST_STEPOVERS: Range = Range {
    least: End::At(1.0),
    most: End::At(1000.0),
    words: "from 1 to 1000",
};

/// A drilling's peck left out, as its panel says it for `op`: one diameter
/// of the tool, pecking by depth; otherwise none, each hole drilled at once.
fn peck_said(op: &Operation) -> String {
    match op.strategy {
        StrategySpec::Drill {
            peck_by_depth: true,
            ..
        } => "one diameter",
        _ => "all the way at once",
    }
    .into()
}

entries! {
    // Shared by several.
    /// The direction its passes run.
    ANGLE = Entry::number("angle", Angle, Range::FINITE)
        .only(&["face"])
        .label("Pass angle", "passes::PASS_ANGLE", Tab::Passes);
    /// Only where the surface is at least this steep.
    SLOPE_FROM = Entry::number(
        "slope_from",
        Angle,
        Range {
            least: End::At(0.0),
            most: End::Past(90.0),
            words: "at least 0 and less than 90 degrees",
        },
    )
    .only(SLOPED)
    .label("Slopes", "geometry::SLOPES", Tab::Geometry);
    /// And at most this steep: above `slope_from`, which the check of the
    /// two holds by hand.
    SLOPE_TO = Entry::number(
        "slope_to",
        Angle,
        Range {
            least: End::Past(0.0),
            most: End::At(90.0),
            words: "greater than slope_from and at most 90 degrees",
        },
    )
    .at(90.0)
    .only(SLOPED)
    .label("Slopes", "geometry::SLOPES", Tab::Geometry);

    // Adaptive clearing.
    /// Which way its passes cut.
    ADAPTIVE_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(ADAPTIVE)
        .label("Direction", "passes::DIRECTION_ADAPTIVE", Tab::Passes);
    /// A level on each flat face.
    FLAT_AREAS = Entry::switch("flat_areas")
        .is(Value::Switch(true))
        .only(&["adaptive", "pocket-clearing"])
        .label("Levels at flats", "passes::FLAT_AREAS", Tab::Passes);
    /// Down into what cannot be reached from the side.
    MACHINE_CAVITIES = Entry::switch("machine_cavities")
        .is(Value::Switch(true))
        .only(&["adaptive"])
        .label("Enter closed pockets", "entry_travel::MACHINE_CAVITIES", Tab::EntryTravel);
    /// The tightest it turns in an inside corner.
    MIN_CUTTING_RADIUS = Entry::number("min_cutting_radius", Length, Range::AT_LEAST_ZERO)
        .stands(Value::Number(0.0), "none: into every corner")
        .only(ADAPTIVE)
        .label("Minimum corner radius", "passes::MIN_CUTTING_RADIUS", Tab::Passes);
    /// Level by level, or each area all the way down.
    ADAPTIVE_ORDER = Entry::choice("order", BY_DEPTH_OR_AREA)
        .named("by-depth")
        .only(ADAPTIVE)
        .label("Order", "passes::ADAPTIVE_ORDER", Tab::Passes);
    /// Only what the operations before it left: a box heading the Geometry
    /// tab's rest of the stock, not a row of its own.
    REST_MACHINING = Entry::switch("rest_machining")
        .only(&["adaptive"])
        .on(Tab::Geometry);
    /// Material left thinner than this is let be.
    IGNORE_STOCK_LESS_THAN = Entry::number("ignore_stock_less_than", Length, Range::AT_LEAST_ZERO)
        .only(&["adaptive"])
        .label("Ignore stock less than", "geometry::IGNORE_LESS_THAN", Tab::Geometry);
    /// A flat's level left out where it is less than this below the one above.
    MIN_FLAT_STEPDOWN = Entry::number("min_flat_stepdown", Length, Range::AT_LEAST_ZERO)
        .stands(Value::Number(0.0), "none")
        .only(&["adaptive"])
        .label("Smallest step to a flat", "passes::MIN_FLAT_STEPDOWN", Tab::Passes);
    /// A level cutting less deep than this left out.
    MIN_AXIAL_ENGAGEMENT = Entry::number("min_axial_engagement", Length, Range::AT_LEAST_ZERO)
        .stands(Value::Number(0.0), "none")
        .only(&["adaptive"])
        .label("Minimum depth of cut", "passes::MIN_AXIAL_ENGAGEMENT", Tab::Passes);
    /// Levels added where the terraces are wide.
    SHALLOW_AREAS = Entry::switch("shallow_areas")
        .only(&["adaptive"])
        .label("Extra levels on shallow slopes", "passes::SHALLOW_AREAS", Tab::Passes);
    /// The closest an added level comes to another.
    MIN_SHALLOW_STEPDOWN = Entry::number("min_shallow_stepdown", Length, Range::POSITIVE)
        .at(0.5)
        .only(&["adaptive"])
        .label("Closest extra levels", "passes::MIN_SHALLOW_STEPDOWN", Tab::Passes);
    /// The widest a terrace may be before a level is added.
    MAX_SHALLOW_STEPOVER = Entry::number("max_shallow_stepover", Length, Range::POSITIVE)
        .at(2.0)
        .only(&["adaptive"])
        .label("Widest terrace", "passes::MAX_SHALLOW_STEPOVER", Tab::Passes);
    /// Down a slot along a closed area's middle.
    SLOT_CLEARING = Entry::switch("slot_clearing")
        .only(ADAPTIVE)
        .label("Slot clearing", "entry_travel::SLOT_CLEARING", Tab::EntryTravel);
    /// How wide the slot was: read and kept, used by nothing.
    SLOT_WIDTH = Entry::any("slot_width", Length)
        .stands(Value::Number(0.0), "the tool's width")
        .only(ADAPTIVE);
    /// How hard a link tries to stay down.
    ADAPTIVE_STAY_DOWN_LEVEL = Entry::number(
        "stay_down_level",
        Percent,
        Range {
            least: End::At(0.0),
            most: End::At(100.0),
            words: "a percentage from 0 to 100",
        },
    )
    .at(100.0)
    .only(&["adaptive"])
    .label("Stay-down detour", "entry_travel::STAY_DOWN_LEVEL", Tab::EntryTravel);
    /// How hard a 2D adaptive's link tries to stay down: least, unless asked.
    ADAPTIVE_2D_STAY_DOWN_LEVEL = Entry::number(
        "stay_down_level",
        Percent,
        Range {
            least: End::At(0.0),
            most: End::At(100.0),
            words: "a percentage from 0 to 100",
        },
    )
    .only(&["adaptive-2d"])
    .label("Stay-down detour", "entry_travel::STAY_DOWN_LEVEL", Tab::EntryTravel);
    /// How far a link it stays down for keeps off the material.
    STAY_DOWN_CLEARANCE = Entry::number("stay_down_clearance", Length, Range::AT_LEAST_ZERO)
        .only(ADAPTIVE)
        .label("Stay-down clearance", "entry_travel::STAY_DOWN_CLEARANCE", Tab::EntryTravel);
    /// How far it rises for a link it stays down for.
    LIFT_HEIGHT = Entry::number("lift_height", Length, Range::AT_LEAST_ZERO)
        .only(ADAPTIVE)
        .label("Stay-down lift", "entry_travel::LIFT_HEIGHT", Tab::EntryTravel);
    /// Narrower cuts fed faster.
    FEED_FROM_CUT = Entry::switch("feed_from_cut").only(ADAPTIVE);

    // The 3D spiral and the grain finish.
    /// Which way round its turns go.
    SPIRAL_3D_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(&["3d-spiral", GRAIN_FINISH])
        .label("Direction", "passes::DIRECTION_SPIRAL_3D", Tab::Passes);
    /// From the middle out, or the outside in.
    SPIRAL_3D_ORDER = Entry::choice("order", OUTSIDE_IN_OR_OUT)
        .named("inside-out")
        .only(&["3d-spiral"])
        .label("Order", "passes::SPIRAL_3D_ORDER", Tab::Passes);
    /// The slope between the lines along the grain and the turns round.
    SPLIT = Entry::number(
        "split",
        Angle,
        Range {
            least: End::Past(0.0),
            most: End::Past(90.0),
            words: "between 0 and 90 degrees",
        },
    )
    .at(crate::GRAIN_SPLIT)
    .only(&[GRAIN_FINISH])
    .label("Lines on slopes under", "passes::GRAIN_SPLIT", Tab::Passes);

    // Contour.
    /// Which way each pass cuts.
    CONTOUR_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(&["contour"])
        .label("Direction", "passes::DIRECTION_SCALLOP", Tab::Passes);
    /// Level by level, or each piece all the way down.
    CONTOUR_ORDER = Entry::choice("order", BY_DEPTH_OR_AREA)
        .named("by-depth")
        .only(&["contour"])
        .label("Order", "passes::CONTOUR_ORDER", Tab::Passes);

    // Facing.
    /// Which way its passes cut.
    FACE_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("both-ways")
        .only(&["face"])
        .label("Direction", "passes::DIRECTION_FACE", Tab::Passes);
    /// How far past the faced area each pass's tool centre runs.
    FACE_PASS_EXTENSION = Entry::number("pass_extension", Length, Range::AT_LEAST_ZERO)
        .by("Operation::resolve, Own::Face (PASS_EXTENSION)", resolve::PASS_EXTENSION)
        .only(&["face"])
        .label("Pass extension", "passes::PASS_EXTENSION", Tab::Passes);
    /// How far past the stock's footprint is faced.
    STOCK_OFFSET = Entry::number("stock_offset", Length, Range::FINITE)
        .only(&["face"])
        .label("Stock offset", "geometry::STOCK_OFFSET", Tab::Geometry);
    /// How much further past its left side.
    PADDING_LEFT = Entry::number("padding_left", Length, Range::FINITE)
        .only(&["face"])
        .label("Left padding", "geometry::PADDING_LEFT", Tab::Geometry);
    /// Its right side.
    PADDING_RIGHT = Entry::number("padding_right", Length, Range::FINITE)
        .only(&["face"])
        .label("Right padding", "geometry::PADDING_RIGHT", Tab::Geometry);
    /// Its front.
    PADDING_FRONT = Entry::number("padding_front", Length, Range::FINITE)
        .only(&["face"])
        .label("Front padding", "geometry::PADDING_FRONT", Tab::Geometry);
    /// Its back.
    PADDING_BACK = Entry::number("padding_back", Length, Range::FINITE)
        .only(&["face"])
        .label("Back padding", "geometry::PADDING_BACK", Tab::Geometry);

    // Parallel.
    /// The direction its lines run: not held to a range, as it never was.
    PARALLEL_ANGLE = Entry::any("angle", Angle)
        .only(&["parallel"])
        .label("Pass angle", "passes::PASS_ANGLE", Tab::Passes);

    // Scallop and flat.
    /// Which way each pass cuts.
    SCALLOP_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(&["scallop"])
        .label("Direction", "passes::DIRECTION_SCALLOP", Tab::Passes);
    /// From the boundary in, or the middle out.
    SCALLOP_ORDER = Entry::choice("order", OUTSIDE_IN_OR_OUT)
        .named("outside-in")
        .only(&["scallop", "flat"])
        .label("Order", "passes::SCALLOP_ORDER", Tab::Passes);
    /// Which way a flat's rings cut.
    FLAT_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(&["flat", "ramp"])
        .label("Direction", "passes::DIRECTION_2D", Tab::Passes);

    // Ramp.
    /// A level on each flat face.
    RAMP_FLAT_AREAS = Entry::switch("flat_areas")
        .is(Value::Switch(true))
        .only(&["ramp"])
        .label("Levels at flats", "passes::RAMP_FLAT_AREAS", Tab::Passes);

    // Pencil.
    /// Which way each pass cuts.
    PENCIL_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("both-ways")
        .only(&["pencil"])
        .label("Direction", "passes::DIRECTION_PENCIL", Tab::Passes);
    /// How sharp a hollow must be to have a line along it.
    BITANGENCY_ANGLE = Entry::number(
        "bitangency_angle",
        Angle,
        Range {
            least: End::Past(0.0),
            most: End::Past(180.0),
            words: "greater than 0 and less than 180 degrees",
        },
    )
    .at(20.0)
    .only(&["pencil"])
    .label("Bitangency angle", "passes::BITANGENCY_ANGLE", Tab::Passes);
    /// The tool taken as this much larger in finding the hollows.
    OVERTHICKNESS = Entry::number("overthickness", Length, Range::AT_LEAST_ZERO)
        .only(&["pencil"])
        .label("Overthickness", "passes::OVERTHICKNESS", Tab::Passes);
    /// Passes either side of each line: not held to a range, as it never was.
    PENCIL_STEPOVERS = Entry::any("stepovers", Count)
        .is(Value::Whole(0))
        .only(&["pencil"])
        .label("Passes each side", "passes::PENCIL_STEPOVERS", Tab::Passes);

    // Project.
    /// Which way each pass cuts, or one way only.
    PROJECT_DIRECTION = Entry::choice("direction", BOTH_WAYS_OR_ONE)
        .named("both-ways")
        .only(&["project"])
        .label("Direction", "passes::DIRECTION_PROJECT", Tab::Passes);
    /// How far above the part the passes are kept.
    PROJECT_AXIAL_OFFSET = Entry::number("axial_offset", Length, Range::FINITE)
        .only(&["project"])
        .label("Axial offset", "passes::PROJECT_AXIAL_OFFSET", Tab::Passes);

    // Morph.
    /// Which way each pass cuts.
    MORPH_DIRECTION = Entry::choice("direction", BOTH_WAYS_OR_ONE)
        .named("both-ways")
        .only(&["morph"])
        .label("Direction", "passes::DIRECTION_MORPH", Tab::Passes);

    // Spiral, radial and morphed spiral.
    /// Where the pattern turns about.
    CENTRE = Entry::number("centre", Length, Range::FINITE)
        .off("the boundary's middle")
        .only(&["spiral", "radial"])
        .label("Center", "passes::CENTRE", Tab::Passes);
    /// Where a morphed spiral turns into.
    MORPH_CENTRE = Entry::number("centre", Length, Range::FINITE)
        .off("the point furthest inside")
        .only(&["morphed-spiral"])
        .label("Center", "passes::MORPH_CENTRE", Tab::Passes);
    /// Nothing cut nearer the centre.
    INNER_RADIUS = Entry::number("inner_radius", Length, Range::AT_LEAST_ZERO)
        .only(&["spiral", "radial"])
        .label("Inner radius", "passes::INNER_RADIUS", Tab::Passes);
    /// Nothing cut further out: beyond `inner_radius`, which the check of
    /// the two holds by hand.
    OUTER_RADIUS = Entry::number(
        "outer_radius",
        Length,
        Range {
            least: End::At(0.0),
            most: End::Free,
            words: "zero, or finite and greater than inner_radius",
        },
    )
    .stands(Value::Number(0.0), "all of the boundary")
    .only(&["spiral", "radial"])
    .label("Outer radius", "passes::OUTER_RADIUS", Tab::Passes);
    /// Which way round a spiral goes.
    SPIRAL_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(&["spiral", "morphed-spiral"])
        .label("Direction", "passes::DIRECTION_SPIRAL", Tab::Passes);
    /// From the outside in, or the middle out.
    SPIRAL_ORDER = Entry::choice("order", OUTSIDE_IN_OR_OUT)
        .named("outside-in")
        .only(&["spiral", "morphed-spiral"])
        .label("Order", "passes::SPIRAL_ORDER", Tab::Passes);
    /// Where a radial's spokes start.
    ANGLE_FROM = Entry::number("angle_from", Angle, Range::FINITE)
        .only(&["radial"])
        .label("Angles", "passes::RADIAL_ANGLES", Tab::Passes);
    /// And where they end: past `angle_from`, by no more than a turn, which
    /// the check of the two holds by hand.
    ANGLE_TO = Entry::number(
        "angle_to",
        Angle,
        Range {
            least: End::Free,
            most: End::Free,
            words: "greater than angle_from and at most a turn past it",
        },
    )
    .at(360.0)
    .only(&["radial"])
    .label("Angles", "passes::RADIAL_ANGLES", Tab::Passes);
    /// Out along each spoke, in, or both.
    RADIAL_DIRECTION = Entry::choice("direction", &["both-ways", "outward", "inward"])
        .named("both-ways")
        .only(&["radial"])
        .label("Direction", "passes::RADIAL_DIRECTION", Tab::Passes);

    // Pocket clearing, profile and pocket.
    /// Rings shorter than this skipped.
    MIN_RING_LENGTH = Entry::number("min_ring_length", Length, Range::AT_LEAST_ZERO)
        .at(3.0)
        .only(&["pocket-clearing"])
        .label("Shortest ring", "passes::SHORTEST_RING", Tab::Passes);
    /// Climbing, or conventional.
    CONVENTIONAL = Entry::switch("conventional")
        .only(&["pocket-clearing", "profile", "pocket"])
        .label("Direction", "passes::DIRECTION_2D", Tab::Passes);
    /// Outside the outline, inside it, or on it.
    SIDE = Entry::choice("side", &["outside", "inside", "on"])
        .named("outside")
        .only(&["profile"])
        .label("Cut", "geometry::SIDE", Tab::Geometry);

    // Drilling.
    /// How deep each peck goes.
    PECK = Entry::number("peck", Length, Range::POSITIVE)
        .by_said(
            "Operation::resolve, Own::Drill (PECK_DIAMETERS)",
            "in one go; pecking by depth, one diameter of the tool",
            peck_said,
        )
        .only(&["drill"])
        .label("Peck", "passes::PECK", Tab::Passes)
        .also("Peck", "passes::PECK_DEPTH");
    /// A pause at each hole's bottom.
    DWELL = Entry::number("dwell", Time, Range::AT_LEAST_ZERO)
        .off("none")
        .only(&["drill"])
        .label("Dwell", "passes::DWELL", Tab::Passes);
    /// Each hole pecked as its depth needs.
    PECK_BY_DEPTH = Entry::switch("peck_by_depth")
        .only(&["drill"])
        .label("Pecks by depth", "passes::PECK_BY_DEPTH", Tab::Passes);
    /// How far past a through hole's far face, beyond the point.
    BREAK_THROUGH = Entry::number("break_through", Length, Range::AT_LEAST_ZERO)
        .off("to the far face")
        .only(&["drill"])
        .read_where(Operation::breaks_through)
        .label("Break through", "passes::BREAK_THROUGH", Tab::Passes);
    /// Only a spot this wide.
    SPOT = Entry::number("spot", Length, Range::POSITIVE)
        .off("drilled, not spotted")
        .only(&["drill"])
        .label("Spot", "passes::SPOT", Tab::Passes);

    // Bore, circular and thread.
    /// Down by an angle, or by a pitch.
    USE_RAMP_ANGLE = Entry::switch("use_ramp_angle")
        .is(Value::Switch(true))
        .only(&["bore"])
        .label("Use ramp angle", "passes::USE_RAMP_ANGLE", Tab::Passes);
    /// The angle its helix goes down at.
    BORE_RAMP_ANGLE = Entry::number("ramp_angle", Angle, crate::limits::RAMP_ANGLE)
    .at(2.0)
    .only(&["bore"])
    .label("Angle", "passes::BORE_RAMP_ANGLE", Tab::Passes);
    /// How far its helix goes down a turn.
    BORE_PITCH = Entry::number("pitch", Length, Range::POSITIVE)
        .at(1.0)
        .only(&["bore"])
        .label("Pitch", "passes::PITCH", Tab::Passes);
    /// Several passes out to the wall.
    MULTIPLE_PASSES = Entry::switch("multiple_passes")
        .only(&["bore", "circular"])
        .label("Multiple passes", "passes::MULTIPLE_PASSES", Tab::Passes);
    /// How many.
    STEPOVERS = Entry::number("stepovers", Count, MOST_STEPOVERS)
        .is(Value::Whole(2))
        .only(&["bore", "circular"])
        .label("Number of passes", "passes::STEPOVERS", Tab::Passes);
    /// Climbing, or conventional.
    ROUND_CONVENTIONAL = Entry::switch("conventional")
        .only(&["bore", "circular"])
        .label("Direction", "passes::DIRECTION_ROUND", Tab::Passes);
    /// The last pass cut twice.
    ROUND_REPEAT = Entry::switch("repeat")
        .only(&["bore", "circular"])
        .label("Repeat last pass", "passes::REPEAT_PASS", Tab::Passes);
    /// Onto each pass from the hole's centre.
    LEAD_TO_CENTER = Entry::switch("lead_to_center")
        .only(&["bore", "circular"])
        .label("Lead to center", "entry_travel::LEAD_TO_CENTER", Tab::EntryTravel);
    /// Its levels all as deep.
    EVEN_STEPDOWNS = Entry::switch("even_stepdowns")
        .only(&["circular", "adaptive-2d"])
        .label("Even stepdowns", "passes::EVEN_STEPDOWNS", Tab::Passes);
    /// How far the thread goes down a turn.
    THREAD_PITCH = Entry::number("pitch", Length, Range::POSITIVE)
        .at(1.0)
        .only(&["thread"])
        .label("Pitch", "passes::THREAD_PITCH", Tab::Passes);
    /// Further out, or in, than the thread's own diameter.
    PITCH_DIAMETER_OFFSET = Entry::number("pitch_diameter_offset", Length, Range::FINITE)
        .only(&["thread"])
        .label("Pitch diameter offset", "passes::PITCH_DIAMETER_OFFSET", Tab::Passes);
    /// A right-hand thread, or a left.
    HAND = Entry::choice("hand", &["right", "left"])
        .named("right")
        .only(&["thread"])
        .label("Threading hand", "passes::THREAD_HAND", Tab::Passes);
    /// Climbing, or conventional.
    THREAD_CONVENTIONAL = Entry::switch("conventional")
        .only(&["thread"])
        .label("Direction", "passes::DIRECTION_THREAD", Tab::Passes);
    /// Several passes out to the thread's depth.
    THREAD_MULTIPLE_PASSES = Entry::switch("multiple_passes")
        .only(&["thread"])
        .label("Multiple passes", "passes::THREAD_PASSES", Tab::Passes);
    /// How many.
    THREAD_STEPOVERS = Entry::number("stepovers", Count, MOST_STEPOVERS)
        .is(Value::Whole(2))
        .only(&["thread"])
        .label("Number of passes", "passes::THREAD_STEPOVERS", Tab::Passes);
    /// Leads rising as the helix does.
    HELICAL_LEADS = Entry::switch("helical_leads")
        .is(Value::Switch(true))
        .only(&["thread"])
        .label("Helical leads", "entry_travel::HELICAL_LEADS", Tab::EntryTravel);
    /// Down the hole's centre and along to the lead.
    THREAD_TO_CENTER = Entry::switch("lead_to_center")
        .is(Value::Switch(true))
        .only(&["thread"])
        .label("Lead to center", "entry_travel::THREAD_TO_CENTER", Tab::EntryTravel);

    // Slot.
    /// How far back along the slot it starts its finishing pass.
    BACKOFF_DISTANCE = Entry::number("backoff_distance", Length, Range::AT_LEAST_ZERO)
        .only(&["slot"])
        .label("Backoff distance", "passes::BACKOFF", Tab::Passes);
    /// How high over the slot its ramp starts.
    RAMP_CLEARANCE_HEIGHT = Entry::number("ramp_clearance_height", Length, Range::AT_LEAST_ZERO)
        .at(2.5)
        .only(&["slot"])
        .label("Ramp starts above Top", "entry_travel::RAMP_CLEARANCE", Tab::EntryTravel);
    /// The finishing pass cut twice.
    SLOT_REPEAT = Entry::switch("repeat")
        .only(&["slot"])
        .label("Repeat last pass", "passes::SLOT_REPEAT", Tab::Passes);
    /// The curves cut in the order picked.
    PRESERVE_ORDER = Entry::switch("preserve_order")
        .only(&["slot", "trace", "chamfer-2d"])
        .label("Preserve order", "passes::PRESERVE_ORDER", Tab::Passes);

    // Trace.
    /// The tool's centre on the curve, or beside it.
    COMPENSATION = Entry::choice("compensation", &["center", "left", "right"])
        .named("center")
        .only(&["trace"])
        .label("Sideways compensation", "geometry::COMPENSATION", Tab::Geometry);
    /// How far below the curve.
    TRACE_AXIAL_OFFSET = Entry::number("axial_offset", Length, Range::FINITE)
        .only(&["trace"])
        .label("Axial offset", "passes::AXIAL_OFFSET", Tab::Passes);
    /// How far past an open curve's ends.
    TRACE_PASS_EXTENSION = Entry::number("pass_extension", Length, Range::AT_LEAST_ZERO)
        .only(&["trace"])
        .label("Pass extension", "passes::TRACE_EXTENSION", Tab::Passes);
    /// The steepest it follows a curve down.
    MAX_ANGLE = Entry::number(
        "max_angle",
        Angle,
        Range {
            least: End::Past(0.0),
            most: End::At(90.0),
            words: "greater than 0 and at most 90 degrees",
        },
    )
    .at(90.0)
    .only(&["trace"])
    .label("Maximum angle", "passes::MAX_ANGLE", Tab::Passes);
    /// How many levels, with a stepdown.
    STEPDOWNS = Entry::number("stepdowns", Count, MOST_STEPOVERS)
        .is(Value::Whole(1))
        .only(&["trace"])
        .label("Number of stepdowns", "passes::STEPDOWNS", Tab::Passes);
    /// Level by level, or each curve all the way down.
    TRACE_ORDER = Entry::choice("order", BY_DEPTH_OR_AREA)
        .named("by-depth")
        .only(&["trace"])
        .label("Order", "passes::TRACE_ORDER", Tab::Passes);
    /// Each level back the way it came.
    BOTH_WAYS = Entry::switch("both_ways")
        .only(&["trace"])
        .label("Both ways", "passes::BOTH_WAYS", Tab::Passes);
    /// Each pass cut twice.
    TRACE_REPEAT = Entry::switch("repeat")
        .only(&["trace"])
        .label("Repeat last pass", "passes::TRACE_REPEAT", Tab::Passes);
    /// Down between passes that are near.
    KEEP_TOOL_DOWN = Entry::switch("keep_tool_down")
        .only(&["trace"])
        .label("Keep tool down", "entry_travel::KEEP_TOOL_DOWN", Tab::EntryTravel);
    /// Down onto each pass along an arc.
    LEAD_IN = Entry::switch("lead_in")
        .only(&["trace"])
        .label("Lead-in", "entry_travel::LEAD_IN", Tab::EntryTravel);
    /// Up off each pass along an arc.
    LEAD_OUT = Entry::switch("lead_out")
        .only(&["trace"])
        .label("Lead-out", "entry_travel::LEAD_OUT", Tab::EntryTravel);

    // 2D chamfer.
    /// How wide the chamfer is.
    CHAMFER_WIDTH = Entry::number("width", Length, Range::AT_LEAST_ZERO)
        .only(&["chamfer-2d"])
        .label("Chamfer width", "passes::CHAMFER_WIDTH", Tab::Passes);
    /// How far below the chamfer's foot the tip goes.
    TIP_OFFSET = Entry::number("tip_offset", Length, Range::AT_LEAST_ZERO)
        .at(1.0)
        .only(&["chamfer-2d"])
        .label("Chamfer tip offset", "passes::CHAMFER_TIP_OFFSET", Tab::Passes);
    /// How far the tool keeps from the walls it does not chamfer.
    CHAMFER_CLEARANCE = Entry::number("clearance", Length, Range::AT_LEAST_ZERO)
        .only(&["chamfer-2d"])
        .label("Chamfer clearance", "passes::CHAMFER_CLEARANCE", Tab::Passes);
    /// How far each closed ring's end runs past its start.
    FINISHING_OVERLAP = Entry::number("finishing_overlap", Length, Range::AT_LEAST_ZERO)
        .only(&["chamfer-2d"])
        .label("Finishing overlap", "passes::FINISHING_OVERLAP", Tab::Passes);

    // Engrave.
    /// The deepest the V goes.
    DEPTH = Entry::number("depth", Length, Range::POSITIVE)
        .by("Operation::resolve, Own::Engrave (ENGRAVE_DEPTH)", resolve::ENGRAVE_DEPTH.words)
        .only(&["engrave"])
        .label("Depth", "passes::ENGRAVE_DEPTH", Tab::Passes);
    /// A corner sharper than this is cut into its point.
    SHARP_CORNER_ANGLE = Entry::number(
        "sharp_corner_angle",
        Angle,
        Range {
            least: End::At(0.0),
            most: End::At(180.0),
            words: "from 0 to 180 degrees",
        },
    )
    .at(165.0)
    .only(&["engrave"])
    .label("Sharp corner angle", "passes::SHARP_CORNER_ANGLE", Tab::Passes);
}
