//! The settings every operation has, whatever its strategy: what it is,
//! what it cuts and is kept to, its heights, its passes and its linking.

use super::{End, Entry, Kind, LeftOut, Range, Tab, Value, entries};
use crate::quantity::Quantity::{Angle, Count, Feed, Length, Percent, Speed};
use crate::resolve::{self, LEAD_SIZE, SPINDLE_SPEED};
use crate::{Depths, GRAIN_FINISH, HeightRef, HeldClear, Leave, Operation, Outline};

/// The strategies whose stepover is the width of cut they hold.
const LOAD: &[&str] = &["adaptive", "adaptive-2d"];

/// The strategies whose stepover is the most their turns are apart.
const MOST_APART: &[&str] = &["3d-spiral", GRAIN_FINISH];

/// A height measured from the stock's top, the part's, or what is picked.
const HEIGHT_FROM: &[&str] = &[
    "stock-top",
    "stock-bottom",
    "model-top",
    "model-bottom",
    "absolute",
    "selection",
];

/// The stay-down distance left out, as a panel says it for `op`: its
/// strategy's reach, a multiple of the tool, or up to a length the panel
/// says after these words.
fn stay_down_said(op: &Operation) -> String {
    op.strategy
        .uses()
        .reach
        .words()
        .unwrap_or_else(|| "up to".to_string())
}

/// [`STAY_DOWN`]'s rule in words.
const STAY_DOWN_WORDS: &str = "the strategy's own";

/// A top or bottom left out at `from`, in words.
fn height_words(from: HeightRef) -> &'static str {
    match from {
        HeightRef::StockTop => "the stock's top",
        HeightRef::ModelTop => "the part's top",
        HeightRef::Selection => "the picks",
        _ => "the part's bottom",
    }
}

/// Whether `op` goes onto its passes along level leads, all of them or only
/// its finishing passes, as a pocket's.
fn level_leads(op: &Operation) -> bool {
    let uses = op.strategy.uses();
    uses.leads || uses.paths_read.leads
}

/// The top left out, as a panel says it for `op`: each hole's own, or its
/// strategy's.
fn top_said(op: &Operation) -> String {
    let uses = op.strategy.uses();
    if uses.holes.is_some() {
        "each hole's own top".into()
    } else {
        uses.top.map_or("the strategy's own", height_words).into()
    }
}

/// The bottom left out, as a panel says it for `op`: each hole's or slot's
/// own, the picks where a 2D operation cuts round them, or its strategy's.
fn bottom_said(op: &Operation) -> String {
    let uses = op.strategy.uses();
    let picks = !op.selection.is_empty() && uses.outline && op.outline == Outline::Selection;
    if uses.holes.is_some() {
        "each hole's own bottom".into()
    } else if uses.curves.is_some() {
        "each slot's own floor".into()
    } else if picks {
        height_words(HeightRef::Selection).into()
    } else {
        uses.bottom
            .map_or("the strategy's own", height_words)
            .into()
    }
}

/// The helix's diameter left out, as a panel says it for `op`: its
/// strategy's size for the tool.
fn helix_said(op: &Operation) -> String {
    op.strategy.uses().helix.words().to_string()
}

/// The ramp stepdown left out, as a panel says it for `op`: by whether it
/// has a stepdown, and a slot's by its own rule. Down adaptive clearing's
/// slot it is [`crate::SLOT_RAMP_STEPDOWN`], which the panel says after.
fn ramp_stepdown_said(op: &Operation) -> String {
    op.ramp_stepdown_words().to_string()
}

entries! {
    // What it is.
    /// Its name, which every fault names it by.
    NAME = Entry::other("name", Kind::Name, LeftOut::Given);
    /// Its strategy.
    STRATEGY = Entry::choice(
        "strategy",
        &[
            "parallel", "scallop", "3d-spiral", GRAIN_FINISH, "contour", "ramp", "pencil",
            "project", "morph", "flat", "spiral", "radial", "morphed-spiral",
            "pocket-clearing", "adaptive", "profile", "pocket", "face", "drill", "bore",
            "circular", "thread", "slot", "trace", "chamfer-2d", "engrave", "adaptive-2d",
        ],
    );
    /// The tool it cuts with.
    TOOL = Entry::other("tool", Kind::Name, LeftOut::Off("none: it cannot run"))
        .on(Tab::Tool);
    /// The tool's preset its speeds and feeds were last copied from.
    PRESET = Entry::other("preset", Kind::Name, LeftOut::Off("none")).on(Tab::Tool);
    /// Whether it runs.
    ENABLED = Entry::switch("enabled").is(Value::Switch(true));
    /// The setup turned over onto dowel pins whose holes it bores, which
    /// keeps it (decision 0125).
    LOCATES = Entry::other(
        "locates",
        Kind::Name,
        LeftOut::Off("none: it bores no pin holes"),
    );
    /// The formulas kept for its numbers.
    EXPRESSIONS = Entry::other("expressions", Kind::Formulas, LeftOut::Is(Value::Nothing));

    // What it cuts and is kept to.
    /// What is picked.
    SELECTION = Entry::other("selection", Kind::Group, LeftOut::Is(Value::On)).on(Tab::Geometry);
    /// The faces picked.
    FACES = Entry::other("selection.faces", Kind::Picks, LeftOut::Is(Value::Nothing))
        .on(Tab::Geometry);
    /// The edges picked.
    EDGES = Entry::other("selection.edges", Kind::Picks, LeftOut::Is(Value::Nothing))
        .on(Tab::Geometry);
    /// The faces it machines and avoids.
    SURFACES = Entry::other("surfaces", Kind::Group, LeftOut::Is(Value::On)).on(Tab::Geometry)
        .read_where(|op| op.strategy.uses().surfaces);
    /// What is done to every face in no group.
    SURFACES_MODEL = Entry::other("surfaces.model", Kind::Group, LeftOut::Is(Value::On))
        .on(Tab::Geometry)
        .read_where(|op| op.strategy.uses().surfaces);
    /// Machined or avoided.
    SURFACES_MODEL_ACTION = Entry::choice("surfaces.model.action", &["machine", "avoid"])
        .named("machine")
        .label("Model", "geometry::SURFACES_MODEL", Tab::Geometry)
        .read_where(|op| op.strategy.uses().surfaces);
    /// Groups of faces, each machined or avoided with offsets of its own.
    SURFACE_GROUPS = Entry::other("surfaces.group", Kind::List, LeftOut::Is(Value::Nothing))
        .on(Tab::Geometry)
        .read_where(|op| op.strategy.uses().surfaces);
    /// A group's: machined or avoided.
    SURFACE_GROUP_ACTION = Entry::choice("surfaces.group.action", &["machine", "avoid"])
        .label("Action", "geometry::SURFACE_ACTION", Tab::Geometry)
        .read_where(|op| op.strategy.uses().surfaces);
    /// A group's: more left on, or kept from, its faces sideways.
    SURFACE_GROUP_RADIAL = Entry::number("surfaces.group.radial", Length, Range::AT_LEAST_ZERO)
        .label("Extra on walls", "geometry::EXTRA_WALLS", Tab::Geometry)
        .also("Clearance beside", "geometry::CLEARANCE_BESIDE")
        .read_where(|op| op.strategy.uses().surfaces);
    /// A group's: more left on, or kept from, its faces above.
    SURFACE_GROUP_AXIAL = Entry::number("surfaces.group.axial", Length, Range::AT_LEAST_ZERO)
        .label("Extra on floors", "geometry::EXTRA_FLOORS", Tab::Geometry)
        .also("Clearance above", "geometry::CLEARANCE_ABOVE")
        .read_where(|op| op.strategy.uses().surfaces);
    /// A group's faces.
    SURFACE_GROUP_FACES = Entry::other("surfaces.group.faces", Kind::Picks, LeftOut::Is(Value::Nothing))
        .on(Tab::Geometry)
        .read_where(|op| op.strategy.uses().surfaces);
    /// Where the tool may cut, a 3D operation's.
    BOUNDARY = Entry::other("boundary", Kind::Group, LeftOut::Is(Value::On)).on(Tab::Geometry)
        .read_where(|op| op.strategy.uses().boundary);
    /// What the boundary is.
    BOUNDARY_KIND = Entry::choice(
        "boundary.kind",
        &["stock", "bounding-box", "silhouette", "selection"],
    )
    .named("stock")
    .label("Boundary", "geometry::BOUNDARY", Tab::Geometry)
        .read_where(|op| op.strategy.uses().boundary);
    /// Where the tool is against it.
    CONTAINMENT = Entry::choice("boundary.containment", &["center", "inside", "outside"])
        .named("center")
        .label("Tool position", "geometry::CONTAINMENT", Tab::Geometry)
        .read_where(|op| op.strategy.uses().boundary);
    /// How far it is moved out.
    MARGIN = Entry::number("boundary.margin", Length, Range::FINITE)
        .label("Additional offset", "geometry::ADDITIONAL_OFFSET", Tab::Geometry)
        .read_where(|op| op.strategy.uses().boundary);
    /// What a 2D operation cuts.
    OUTLINE = Entry::choice("outline", &["silhouette", "selection"])
        .named("silhouette")
        .label("Contour", "geometry::CONTOUR", Tab::Geometry)
        .also("Pocket", "geometry::POCKET")
        .read_where(|op| op.strategy.uses().outline);

    // Heights.
    /// Its heights.
    HEIGHTS = Entry::other("heights", Kind::Group, LeftOut::Is(Value::On)).on(Tab::Heights);
    /// The height the tool arrives at and leaves from.
    CLEARANCE = Entry::other(
        "heights.clearance",
        Kind::Group,
        LeftOut::Is(Value::Height("stock-top", 10.0)),
    )
    .label("Clearance", "heights::CLEARANCE", Tab::Heights);
    /// What it is measured from.
    CLEARANCE_FROM = Entry::choice("heights.clearance.ref", HEIGHT_FROM)
        .named("stock-top")
        .on(Tab::Heights);
    /// How far above that.
    CLEARANCE_OFFSET = Entry::number("heights.clearance.offset", Length, Range::FINITE)
        .on(Tab::Heights);
    /// The height it lifts to between cuts with a full retraction.
    RETRACT = Entry::other(
        "heights.retract",
        Kind::Group,
        LeftOut::Is(Value::Height("stock-top", 5.0)),
    )
    .label("Retract", "heights::RETRACT", Tab::Heights);
    /// What it is measured from.
    RETRACT_FROM = Entry::choice("heights.retract.ref", HEIGHT_FROM)
        .named("stock-top")
        .on(Tab::Heights);
    /// How far above that.
    RETRACT_OFFSET = Entry::number("heights.retract.offset", Length, Range::FINITE)
        .on(Tab::Heights);
    /// The highest level cut.
    TOP = Entry::other("heights.top", Kind::Group, LeftOut::Is(Value::Nothing))
        .by_said("HeightsUsed::of, from Uses::top", "the strategy's own", top_said)
        .label("Top", "heights::TOP", Tab::Heights)
        .read_where(|op| op.strategy.uses().top.is_some());
    /// What it is measured from.
    TOP_FROM = Entry::choice("heights.top.ref", HEIGHT_FROM)
        .named("stock-top")
        .on(Tab::Heights)
        .read_where(|op| op.strategy.uses().top.is_some());
    /// How far above that.
    TOP_OFFSET = Entry::number("heights.top.offset", Length, Range::FINITE).on(Tab::Heights)
        .read_where(|op| op.strategy.uses().top.is_some());
    /// The lowest level cut.
    BOTTOM = Entry::other("heights.bottom", Kind::Group, LeftOut::Is(Value::Nothing))
        .by_said("HeightsUsed::of, from Uses::bottom", "the strategy's own", bottom_said)
        .label("Bottom", "heights::BOTTOM", Tab::Heights)
        .read_where(|op| op.strategy.uses().bottom.is_some());
    /// What it is measured from.
    BOTTOM_FROM = Entry::choice("heights.bottom.ref", HEIGHT_FROM)
        .named("stock-top")
        .on(Tab::Heights)
        .read_where(|op| op.strategy.uses().bottom.is_some());
    /// How far above that.
    BOTTOM_OFFSET = Entry::number("heights.bottom.offset", Length, Range::FINITE)
        .on(Tab::Heights)
        .read_where(|op| op.strategy.uses().bottom.is_some());

    // Passes.
    /// Its passes.
    PASSES = Entry::other("passes", Kind::Group, LeftOut::Is(Value::On)).on(Tab::Passes);
    /// The distance between passes.
    STEPOVER = Entry::number("passes.stepover", Length, Range::POSITIVE)
        .at(1.0)
        .except(&["adaptive", "adaptive-2d", "3d-spiral", GRAIN_FINISH])
        .label("Stepover", "passes::STEPOVER", Tab::Passes)
        .read_where(|op| op.strategy.uses().stepover);
    /// Adaptive clearing's stepover: the width of cut it holds.
    OPTIMAL_LOAD = Entry::number("passes.stepover", Length, Range::POSITIVE)
        .at(1.0)
        .only(LOAD)
        .label("Width of cut", "passes::OPTIMAL_LOAD", Tab::Passes);
    /// A 3D spiral's stepover: the most its turns are apart.
    MAXIMUM_STEPOVER = Entry::number("passes.stepover", Length, Range::POSITIVE)
        .at(1.0)
        .only(MOST_APART)
        .label("Maximum stepover", "passes::MAXIMUM_STEPOVER", Tab::Passes);
    /// The deepest each level may be.
    STEPDOWN = Entry::number("passes.stepdown", Length, Range::POSITIVE)
        .off("none: the whole depth in one level")
        .label("Stepdown", "passes::STEPDOWN", Tab::Passes)
        .read_where(|op| op.strategy.uses().depths != Depths::None);
    /// Levels between the stepdowns.
    FINE_STEPDOWN = Entry::number("passes.fine_stepdown", Length, Range::POSITIVE)
        .off("none")
        .label("Fine stepdown", "passes::FINE_STEPDOWN", Tab::Passes)
        .read_where(|op| op.strategy.uses().fine_stepdown);
    /// The feed along a cut.
    FEED = Entry::number("passes.feed", Feed, Range::POSITIVE)
        .at(1200.0)
        .label("Cutting feed", "feeds::CUTTING_FEED", Tab::Tool)
        .also("Chip load", "feeds::CHIP_LOAD")
        .read_where(|op| op.strategy.uses().feed);
    /// Material left for a finish.
    STOCK_TO_LEAVE = Entry::other("passes.stock_to_leave", Kind::Group, LeftOut::Is(Value::On))
        .on(Tab::Passes)
        .read_where(|op| op.strategy.uses().stock_to_leave != Leave::None);
    /// On the walls.
    STOCK_TO_LEAVE_RADIAL = Entry::number("passes.stock_to_leave.radial", Length, Range::FINITE)
        .label("Walls", "passes::WALLS", Tab::Passes)
        .read_where(|op| op.strategy.uses().stock_to_leave == Leave::Both);
    /// On the floors.
    STOCK_TO_LEAVE_AXIAL = Entry::number("passes.stock_to_leave.axial", Length, Range::FINITE)
        .label("Floors", "passes::FLOORS", Tab::Passes)
        .read_where(|op| op.strategy.uses().stock_to_leave != Leave::None);
    /// The tallest near-vertical drop cut down at the cutting feed.
    MAX_CUT_STEP = Entry::number("passes.max_cut_step", Length, Range::POSITIVE)
        .at(0.5)
        .label("Largest drop while cutting", "passes::LARGEST_DROP", Tab::Passes)
        .read_where(|op| op.strategy.uses().cut_step);
    /// The spindle's speed.
    RPM = Entry::number(
        "passes.rpm",
        Speed,
        Range {
            least: End::Past(0.0),
            most: End::Free,
            words: "greater than zero",
        },
    )
    .by("Operation::resolve (SPINDLE_SPEED)", SPINDLE_SPEED)
    .label("Spindle", "feeds::SPINDLE", Tab::Tool)
    .also("Surface speed", "feeds::SURFACE_SPEED");
    /// Passes along the walls with the side of the tool.
    FINISHING = Entry::other("passes.finishing", Kind::Group, LeftOut::Off("none"))
        .label("Finishing passes", "passes::FINISHING", Tab::Passes)
        .read_where(|op| op.strategy.uses().finishing);
    /// How many.
    FINISHING_PASSES = Entry::number(
        "passes.finishing.passes",
        Count,
        Range {
            least: End::At(1.0),
            most: End::Free,
            words: "at least one",
        },
    )
    .by("Finishing::sizes (FINISHING_PASSES)", "one")
    .label("Number of passes", "passes::FINISHING_PASSES", Tab::Passes)
        .read_where(|op| op.strategy.uses().finishing);
    /// How far apart.
    FINISHING_STEPOVER = Entry::number("passes.finishing.stepover", Length, Range::POSITIVE)
        .by("Finishing::sizes (FINISHING_STEPOVER)", resolve::FINISHING_STEPOVER.words)
        .label("Stepover", "passes::FINISHING_STEPOVER", Tab::Passes)
        .read_where(|op| op.strategy.uses().finishing);
    /// The last one's feed.
    FINISHING_FEED = Entry::number("passes.finishing.feed", Feed, Range::POSITIVE)
        .by("Finishing::sizes (FINISHING_FEED)", resolve::FINISHING_FEED)
        .label("Finishing feed", "passes::FINISHING_FEED", Tab::Passes)
        .read_where(|op| op.strategy.uses().finishing);
    /// The last one cut twice.
    FINISHING_REPEAT = Entry::switch("passes.finishing.repeat")
        .label("Repeat last pass", "passes::FINISHING_REPEAT", Tab::Passes)
        .read_where(|op| op.strategy.uses().finishing);
    /// Short moves fitted with arcs and longer lines.
    SMOOTHING = Entry::switch("passes.smoothing")
        .label("Smoothing", "passes::SMOOTHING", Tab::Passes)
        .read_where(|op| op.strategy.uses().smoothing);
    /// How far they may stray.
    SMOOTHING_TOLERANCE = Entry::number("passes.smoothing_tolerance", Length, Range::POSITIVE)
        .by("Operation::smoothing", "the job's tolerance")
        .label("Smoothing tolerance", "passes::SMOOTHING_TOLERANCE", Tab::Passes)
        .read_where(|op| op.strategy.uses().smoothing);
    /// Corners and tight arcs slowed.
    FEED_OPTIMIZATION = Entry::other("passes.feed_optimization", Kind::Group, LeftOut::Off("none"))
        .label("Slow down in corners", "feeds::FEED_OPTIMIZATION", Tab::Tool)
        .read_where(|op| op.strategy.uses().feed_optimization);
    /// The most a cut turns without slowing.
    MAX_DIRECTIONAL_CHANGE = Entry::number(
        "passes.feed_optimization.max_directional_change",
        Angle,
        Range {
            least: End::Past(0.0),
            most: End::Past(180.0),
            words: "between 0 and 180 degrees",
        },
    )
    .at(25.0)
    .label("Slow at turns over", "feeds::MAX_DIRECTIONAL_CHANGE", Tab::Tool)
        .read_where(|op| op.strategy.uses().feed_optimization);
    /// An arc tighter than this is slowed along.
    REDUCED_FEED_RADIUS = Entry::number(
        "passes.feed_optimization.reduced_feed_radius",
        Length,
        Range::AT_LEAST_ZERO,
    )
    .by("FeedOptimization::sizes (REDUCED_FEED_RADIUS)", resolve::REDUCED_FEED_RADIUS.words)
    .label("Slow on arcs under", "feeds::REDUCED_FEED_RADIUS", Tab::Tool)
        .read_where(|op| op.strategy.uses().feed_optimization);
    /// How far before and after a corner.
    REDUCED_FEED_DISTANCE = Entry::number(
        "passes.feed_optimization.reduced_feed_distance",
        Length,
        Range::AT_LEAST_ZERO,
    )
    .by("FeedOptimization::sizes (REDUCED_FEED_DISTANCE)", resolve::REDUCED_FEED_DISTANCE.words)
    .label("Slow-down distance", "feeds::REDUCED_FEED_DISTANCE", Tab::Tool)
        .read_where(|op| op.strategy.uses().feed_optimization);
    /// The feed slowed to.
    REDUCED_FEED = Entry::number("passes.feed_optimization.reduced_feed", Feed, Range::POSITIVE)
        .by("FeedOptimization::sizes (REDUCED_FEED)", resolve::REDUCED_FEED.words)
        .label("Corner feed", "feeds::REDUCED_FEED", Tab::Tool)
        .read_where(|op| op.strategy.uses().feed_optimization);
    /// Only the corners that turn into the material.
    ONLY_INNER_CORNERS = Entry::switch("passes.feed_optimization.only_inner_corners")
        .is(Value::Switch(true))
        .label("Only inner corners", "feeds::ONLY_INNER_CORNERS", Tab::Tool)
        .read_where(|op| op.strategy.uses().feed_optimization);
    /// Feeds eased through the stretches cut against the grain.
    USE_GRAIN = Entry::switch("passes.use_grain")
        .label("Use grain direction", "passes::USE_GRAIN", Tab::Passes)
        .read_where(|op| op.strategy.uses().grain);
    /// The feed on the stretch cut most against it.
    AGAINST_GRAIN_FEED = Entry::number(
        "passes.against_grain_feed",
        Percent,
        Range {
            least: End::Past(0.0),
            most: End::At(100.0),
            words: "a percentage above 0, up to 100",
        },
    )
    .at(50.0)
    .label("Feed against the grain", "passes::AGAINST_GRAIN_FEED", Tab::Passes)
        .read_where(|op| op.strategy.uses().grain);
    /// How the shank and holder are kept off the material.
    HOLDER = Entry::other("passes.holder", Kind::Group, LeftOut::Is(Value::On)).on(Tab::Tool)
        .read_where(|op| op.strategy.uses().held != HeldClear::Never);
    /// What is done where they would touch.
    HOLDER_MODE = Entry::choice("passes.holder.mode", &["off", "pull-away", "trim", "fail"])
        .named("off")
        .label("Shaft and holder", "feeds::HOLDER_MODE", Tab::Tool)
        .read_where(|op| op.strategy.uses().held.takes(op.passes.holder.mode));
    /// How close the neck and shank may come.
    SHANK_CLEARANCE = Entry::number("passes.holder.shank_clearance", Length, Range::AT_LEAST_ZERO)
        .at(1.0)
        .label("Shaft clearance", "feeds::SHANK_CLEARANCE", Tab::Tool)
        .read_where(|op| op.strategy.uses().held != HeldClear::Never);
    /// How close the holder may come.
    HOLDER_CLEARANCE = Entry::number("passes.holder.holder_clearance", Length, Range::AT_LEAST_ZERO)
        .at(5.0)
        .label("Holder clearance", "feeds::HOLDER_CLEARANCE", Tab::Tool)
        .read_where(|op| op.strategy.uses().held != HeldClear::Never);

    // Linking.
    /// How it moves between cuts.
    LINKING = Entry::other("linking", Kind::Group, LeftOut::Is(Value::On)).on(Tab::EntryTravel);
    /// The feed up out of a cut.
    RETRACT_FEED = Entry::number("linking.retract_feed", Feed, Range::POSITIVE)
        .at(1500.0)
        .label("Retract feed", "feeds::RETRACT_FEED", Tab::Tool);
    /// The feed down into material.
    PLUNGE_FEED = Entry::number("linking.plunge_feed", Feed, Range::POSITIVE)
        .at(300.0)
        .label("Plunge feed", "feeds::PLUNGE_FEED", Tab::Tool)
        .also("Feed a revolution", "feeds::FEED_PER_REV");
    /// Its passes put in the nearest-next order.
    REORDER = Entry::switch("linking.reorder")
        .is(Value::Switch(true))
        .label("Reorder passes", "passes::REORDER", Tab::Passes)
        .read_where(|op| op.strategy.uses().reorder);
    /// A pass turned round to be nearer.
    ALLOW_REVERSE = Entry::switch("linking.allow_reverse")
        .label("Allow reversing", "passes::REVERSE", Tab::Passes)
        .read_where(|op| {
            let uses = op.strategy.uses();
            uses.reorder || uses.nearer_ends
        });
    /// Where rapid down turns to feed.
    SAFE_DISTANCE = Entry::number("linking.safe_distance", Length, Range::AT_LEAST_ZERO)
        .at(2.0)
        .label("Rapid clearance", "entry_travel::SAFE_DISTANCE", Tab::EntryTravel);
    /// The longest link made staying down.
    STAY_DOWN = Entry::number("linking.stay_down", Length, Range::AT_LEAST_ZERO)
        .by_said("Operation::stay_down (Uses::reach)", STAY_DOWN_WORDS, stay_down_said)
        .label("Stay-down distance", "entry_travel::STAY_DOWN", Tab::EntryTravel)
        .read_where(|op| op.strategy.uses().stay_down);
    /// The vertical arcs onto and off each pass.
    LEAD_RADIUS = Entry::number("linking.lead_radius", Length, Range::AT_LEAST_ZERO)
        .by("Operation::lead_radius (LEAD_SIZE)", LEAD_SIZE.words)
        .label("Vertical lead radius", "entry_travel::LEAD_RADIUS", Tab::EntryTravel)
        .read_where(|op| op.strategy.uses().lead_radius);
    /// How steeply a ramp or helix goes down.
    RAMP_ANGLE = Entry::number("linking.ramp_angle", Angle, crate::limits::RAMP_ANGLE)
    .at(2.0)
    .label("Ramp angle", "entry_travel::RAMP_ANGLE", Tab::EntryTravel)
        .read_where(|op| op.strategy.uses().ramp);
    /// The feed along a ramp or helix.
    RAMP_FEED = Entry::number("linking.ramp_feed", Feed, Range::POSITIVE)
        .by("Operation::ramp_feed (RAMP_FEED)", resolve::RAMP_FEED.words)
        .label("Ramp feed", "feeds::RAMP_FEED", Tab::Tool)
        .read_where(|op| op.strategy.uses().ramp);
    /// A profile's or round wall's level leads.
    LEADS = Entry::other("linking.leads", Kind::Group, LeftOut::Is(Value::On))
        .label("Leads", "entry_travel::LEADS", Tab::EntryTravel)
        .read_where(level_leads);
    /// The level arc's radius.
    LEAD_ARC = Entry::number("linking.leads.radius", Length, Range::POSITIVE)
        .by("Leads::sizes (LEAD_SIZE)", LEAD_SIZE.words)
        .label("Arc radius", "entry_travel::LEAD_ARC", Tab::EntryTravel)
        .read_where(level_leads);
    /// How far round it turns.
    LEAD_SWEEP = Entry::number(
        "linking.leads.sweep",
        Angle,
        Range {
            least: End::Past(0.0),
            most: End::At(180.0),
            words: "greater than 0 and at most 180 degrees",
        },
    )
    .at(90.0)
    .label("Arc sweep", "entry_travel::LEAD_SWEEP", Tab::EntryTravel)
        .read_where(level_leads);
    /// A straight before the arc in and after the arc out.
    LEAD_STRAIGHT = Entry::number("linking.leads.straight", Length, Range::AT_LEAST_ZERO)
        .by("Leads::sizes (LEAD_SIZE)", LEAD_SIZE.words)
        .label("Straight length", "entry_travel::LEAD_STRAIGHT", Tab::EntryTravel)
        .read_where(level_leads);
    /// The arc down onto the lead and up off it.
    LEAD_VERTICAL = Entry::number("linking.leads.vertical", Length, Range::AT_LEAST_ZERO)
        .by("Leads::sizes (LEAD_SIZE)", LEAD_SIZE.words)
        .label("Vertical radius", "entry_travel::LEAD_VERTICAL", Tab::EntryTravel)
        .read_where(|op| op.strategy.uses().leads);
    /// How high it lifts between cuts.
    RETRACTION = Entry::choice("linking.retraction", &["minimum", "full"])
        .named("minimum")
        .label("Lift to", "entry_travel::RETRACTION", Tab::EntryTravel);
    /// How it goes into material.
    ENTRY = Entry::choice("linking.entry", &["helix", "plunge", "ramp"])
        .by("Operation::entry (Uses::entries)", "the strategy's first")
        .label("Entry", "entry_travel::ENTRY", Tab::EntryTravel)
        .read_where(|op| !op.strategy.uses().entries.is_empty());
    /// A helix's circle.
    HELIX_DIAMETER = Entry::number("linking.helix_diameter", Length, Range::POSITIVE)
        .by_said("Operation::helix_diameter (Uses::helix)", "the strategy's own for the tool", helix_said)
        .label("Helix diameter", "entry_travel::HELIX_DIAMETER", Tab::EntryTravel)
        .read_where(|op| op.strategy.uses().entries.contains(&crate::Entry::Helix));
    /// The most a helix or ramp goes down a lap.
    RAMP_STEPDOWN = Entry::number("linking.ramp_stepdown", Length, Range::POSITIVE)
        .except(&["slot"])
        .by_said(
            "Operation::ramp_stepdown, Operation::slot_ramp_stepdown",
            "the stepdown, else the tool's diameter",
            ramp_stepdown_said,
        )
        .label("Maximum depth per lap", "entry_travel::MOST_PER_LAP", Tab::EntryTravel)
        .read_where(|op| op.strategy.uses().ramp);
    /// A slot's: the most its ramp goes down there and back.
    MOST_PER_LEG = Entry::number("linking.ramp_stepdown", Length, Range::POSITIVE)
        .only(&["slot"])
        .by_said(
            "Operation::ramp_stepdown_for",
            "the stepdown, else a tenth of the tool or 0.75 of its flutes if less",
            ramp_stepdown_said,
        )
        .label("Maximum ramp depth", "entry_travel::MOST_PER_LEG", Tab::EntryTravel);
}
