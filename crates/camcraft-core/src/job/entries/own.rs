//! Each strategy's own settings, written beside the strategy's name in a job
//! file, strategy by strategy. A name two strategies share is one entry
//! where it means the same to both, and an entry for each where it does not.

use super::{End, Entry, Range, Tab, Value, entries};
use crate::job::GRAIN_FINISH;
use crate::job::quantity::Quantity::{Angle, Length, Ratio};
use crate::job::resolve;

/// Which way each pass cuts.
const CUT_DIRECTION: &[&str] = &["both-ways", "climb", "conventional"];

/// From the boundary in, or the middle out.
const OUTSIDE_IN_OR_OUT: &[&str] = &["outside-in", "inside-out"];

/// Level by level, or each piece all the way down.
const BY_DEPTH_OR_AREA: &[&str] = &["by-depth", "by-area"];

/// The strategies that keep to a range of slopes.
const SLOPED: &[&str] = &["contour"];

/// The strategies that cut lines at an angle.
const ANGLED: &[&str] = &["face"];

/// The strategies whose own settings have no entry yet: each is declared
/// whole, and taken off this list, in its turn. It only shrinks.
pub const UNDECLARED: &[&str] = &[
    "parallel",
    "scallop",
    "ramp",
    "pencil",
    "project",
    "morph",
    "flat",
    "spiral",
    "radial",
    "morphed-spiral",
    "pocket-clearing",
    "profile",
    "pocket",
    "drill",
    "bore",
    "circular",
    "thread",
    "slot",
    "trace",
    "chamfer-2d",
    "engrave",
    "adaptive-2d",
];

entries! {
    // Shared by several.
    /// The direction its passes run.
    ANGLE = Entry::number("angle", Angle, Range::FINITE)
        .only(ANGLED)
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
    .label("Slopes", "passes::SLOPES", Tab::Passes);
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
    .label("Slopes", "passes::SLOPES", Tab::Passes);

    // Adaptive clearing.
    /// Which way its passes cut.
    ADAPTIVE_DIRECTION = Entry::choice("direction", CUT_DIRECTION)
        .named("climb")
        .only(&["adaptive"])
        .label("Direction", "passes::DIRECTION_ADAPTIVE", Tab::Passes);
    /// A level on each flat face.
    FLAT_AREAS = Entry::switch("flat_areas")
        .is(Value::Switch(true))
        .only(&["adaptive"])
        .label("Flat areas", "passes::FLAT_AREAS", Tab::Passes);
    /// Down into what cannot be reached from the side.
    MACHINE_CAVITIES = Entry::switch("machine_cavities")
        .is(Value::Switch(true))
        .only(&["adaptive"])
        .label("Machine cavities", "passes::MACHINE_CAVITIES", Tab::Passes);
    /// The tightest it turns in an inside corner.
    MIN_CUTTING_RADIUS = Entry::number("min_cutting_radius", Length, Range::AT_LEAST_ZERO)
        .stands(Value::Number(0.0), "none: into every corner")
        .only(&["adaptive"])
        .label("Minimum cutting radius", "passes::MIN_CUTTING_RADIUS", Tab::Passes);
    /// Level by level, or each area all the way down.
    ADAPTIVE_ORDER = Entry::choice("order", BY_DEPTH_OR_AREA)
        .named("by-depth")
        .only(&["adaptive"])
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
        .label("Minimum stepdown", "passes::MIN_FLAT_STEPDOWN", Tab::Passes);
    /// A level cutting less deep than this left out.
    MIN_AXIAL_ENGAGEMENT = Entry::number("min_axial_engagement", Length, Range::AT_LEAST_ZERO)
        .stands(Value::Number(0.0), "none")
        .only(&["adaptive"])
        .label("Minimum axial engagement", "passes::MIN_AXIAL_ENGAGEMENT", Tab::Passes);
    /// Levels added where the terraces are wide.
    SHALLOW_AREAS = Entry::switch("shallow_areas")
        .only(&["adaptive"])
        .label("Shallow areas", "passes::SHALLOW_AREAS", Tab::Passes);
    /// The closest an added level comes to another.
    MIN_SHALLOW_STEPDOWN = Entry::number("min_shallow_stepdown", Length, Range::POSITIVE)
        .at(0.5)
        .only(&["adaptive"])
        .label("Minimum shallow stepdown", "passes::MIN_SHALLOW_STEPDOWN", Tab::Passes);
    /// The widest a terrace may be before a level is added.
    MAX_SHALLOW_STEPOVER = Entry::number("max_shallow_stepover", Length, Range::POSITIVE)
        .at(2.0)
        .only(&["adaptive"])
        .label("Maximum shallow stepover", "passes::MAX_SHALLOW_STEPOVER", Tab::Passes);
    /// Down a slot along a closed area's middle.
    SLOT_CLEARING = Entry::switch("slot_clearing")
        .only(&["adaptive"])
        .label("Slot clearing", "passes::SLOT_CLEARING", Tab::Passes);
    /// How wide the slot was: read and kept, used by nothing.
    SLOT_WIDTH = Entry::any("slot_width", Length)
        .stands(Value::Number(0.0), "the tool's width")
        .only(&["adaptive"]);
    /// How hard a link tries to stay down.
    ADAPTIVE_STAY_DOWN_LEVEL = Entry::number(
        "stay_down_level",
        Ratio,
        Range {
            least: End::At(0.0),
            most: End::At(100.0),
            words: "a percentage from 0 to 100",
        },
    )
    .at(100.0)
    .only(&["adaptive"])
    .label("Stay-down level", "linking::STAY_DOWN_LEVEL", Tab::Linking);
    /// How far a link it stays down for keeps off the material.
    STAY_DOWN_CLEARANCE = Entry::number("stay_down_clearance", Length, Range::AT_LEAST_ZERO)
        .only(&["adaptive"])
        .label("Stay-down clearance", "linking::STAY_DOWN_CLEARANCE", Tab::Linking);
    /// How far it rises for a link it stays down for.
    LIFT_HEIGHT = Entry::number("lift_height", Length, Range::AT_LEAST_ZERO)
        .only(&["adaptive"])
        .label("Lift height", "linking::LIFT_HEIGHT", Tab::Linking);
    /// Narrower cuts fed faster.
    FEED_FROM_CUT = Entry::switch("feed_from_cut").only(&["adaptive"]);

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
    .at(crate::job::GRAIN_SPLIT)
    .only(&[GRAIN_FINISH])
    .label("Split", "passes::GRAIN_SPLIT", Tab::Passes);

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
}
