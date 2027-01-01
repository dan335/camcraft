//! An operation's Tool tab: its tool, preset, speeds and feeds, where it slows
//! down, and what is done to keep its shaft and holder clear.

use crate::help::Figure;

topics! {
    TOOL: "Tool",
        "The cutter this operation uses. Choose one from the tool library. A change you make to a tool there applies to every job that uses it.";
    PRESET: "Preset",
        "A set of speeds and feeds saved with the tool. Choosing one copies its values into this operation.";
    SPINDLE: "Spindle",
        "How fast the tool turns. If it is empty, the tool's spindle speed is used.";
    SURFACE_SPEED: "Surface speed",
        "How fast the cutting edge moves through the stock. Tool makers list their cutters' speeds this way. Setting it sets the spindle speed.";
    CUTTING_FEED: "Cutting feed",
        "How fast the tool moves while it cuts.";
    CHIP_LOAD: "Chip load",
        "How thick a chip each flute cuts in one turn. Too thin, and the tool rubs and burns. Setting it sets the cutting feed.",
        Figure::ChipLoad;
    PLUNGE_FEED: "Plunge feed",
        "How fast the tool moves straight down into the stock. It is usually slower than the cutting feed.";
    FEED_PER_REV: "Feed a revolution",
        "How far a drill goes down in each turn, as drill makers list it. Setting it sets the plunge feed.";
    RAMP_FEED: "Ramp feed",
        "How fast the tool moves along a ramp or helix. If it is empty, 60% of the cutting feed is used.";
    RETRACT_FEED: "Retract feed",
        "How fast the tool feeds up out of a cut before it rapids away.";
    FEED_OPTIMIZATION: "Slow down in corners",
        "Slows the cuts into and out of sharp corners and round tight arcs, where the tool is wrapped in more stock than along the walls on either side.",
        Figure::FeedOptimization;
    MAX_DIRECTIONAL_CHANGE: "Slow at turns over",
        "The most a cut may turn into the next without slowing. A sharper turn is a corner.",
        Figure::FeedOptimization;
    REDUCED_FEED_RADIUS: "Slow on arcs under",
        "An arc tighter than this is cut slower. If it is empty, a twentieth of the tool's diameter is used.",
        Figure::FeedOptimization;
    REDUCED_FEED_DISTANCE: "Slow-down distance",
        "How far before a corner the cut slows, and how far after it the cut speeds up again. If it is empty, a fifth of the tool's diameter is used.",
        Figure::FeedOptimization;
    REDUCED_FEED: "Corner feed",
        "The feed at corners. A cut that is already slower keeps its feed. If it is empty, half the cutting feed is used.",
        Figure::FeedOptimization;
    ONLY_INNER_CORNERS: "Only inner corners",
        "Slows only the corners that turn into the stock, as a pocket's do, not a boss's. Where the passes cut both ways, every corner is slowed.",
        Figure::FeedOptimization;
    HOLDER_MODE: "Shaft and holder",
        "What happens where the shank, holder or nose would hit the part or stock. Off shows it in the checks, Pull away lifts the pass, Trim cuts it out, Fail stops.";
    SHANK_CLEARANCE: "Shaft clearance",
        "How close the neck and shank may come to the part and stock.";
    HOLDER_CLEARANCE: "Holder clearance",
        "How close the holder or spindle nose may come to the part and stock.";
}
