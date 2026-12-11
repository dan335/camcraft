//! An operation's Tool tab: its tool, preset, speeds and feeds.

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
}
