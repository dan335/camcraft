//! An operation's Linking tab: how it moves between cuts.

use crate::help::Figure;
use crate::help::figures::{Helix, Lead};

topics! {
    RETRACT_FEED: "Retract feed",
        "How fast the tool feeds up out of a cut before it rapids away.";
    RETRACTION: "Retraction",
        "How high the tool lifts between cuts: just clear of the material, or to the Retract height. From one part to another, always the Retract height.",
        Figure::Retraction;
    SAFE_DISTANCE: "Safe distance",
        "How far above the material the tool changes from rapid to feed on the way down, and back on the way out.",
        Figure::SafeDistance;
    STAY_DOWN: "Stay down",
        "Links this long or shorter stay down; adaptive also stays down where lifting would go further. 0 always lifts. Left empty, the strategy's own.",
        Figure::StayDown;
    STAY_DOWN_LEVEL: "Stay-down level",
        "How far a link may go round what is in its way and still stay down. None goes only straight; most goes as far round as staying down allows.";
    STAY_DOWN_CLEARANCE: "Stay-down clearance",
        "How far a link that stays down keeps off the material, but where it leaves one pass and comes to the next.",
        Figure::StayDownClearance;
    LIFT_HEIGHT: "Lift height",
        "How far a link that stays down lifts off the floor, so it does not rub. No higher than the level above.",
        Figure::LiftHeight;
    LEAD_RADIUS: "Lead radius",
        "The vertical arcs the tool rolls into and out of each pass on. 0 for none. Left empty, a tenth of the tool.",
        Figure::LeadRadius;
    RAMP_ANGLE: "Ramp angle",
        "How steeply the tool goes down into material. Lower is gentler on the tool but takes longer.",
        Figure::RampAngle;
    RAMP_FEED: "Ramp feed",
        "How fast the tool feeds along a ramp or helix. Left empty, 60% of the cutting feed.";
    MOST_PER_LAP: "Most per lap",
        "The most a helix, or a ramp round a ring, goes down in one lap. Left empty, the stepdown, else the tool's diameter; down adaptive's slot, a third of the tool.",
        Figure::Helix(Helix::PerLap);
    ENTRY: "Entry",
        "How the tool goes into material to start each ring: a helix, a plunge or a ramp along the ring. Left empty, the strategy's first; a new flat finish plunges.",
        Figure::Entry;
    HELIX_DIAMETER: "Helix diameter",
        "The circle the tool's centre follows down the helix. Left empty, the strategy's own for the tool. Make it smaller where the waste has no room.",
        Figure::Helix(Helix::Diameter);
    LEADS: "Leads",
        "Arcs the tool comes onto each ring and leaves it along, in the waste, so the wall shows no mark.",
        Figure::Lead(Lead::All);
    LEAD_VERTICAL: "Vertical radius",
        "The arc down onto the lead and up off it. 0 for none. Left empty, a tenth of the tool.",
        Figure::Lead(Lead::Vertical);
    LEAD_STRAIGHT: "Straight",
        "A straight run before the level arc in, and after the arc out. 0 for none. Left empty, a tenth of the tool.",
        Figure::Lead(Lead::Straight);
    LEAD_ARC: "Arc radius",
        "The level arc onto the ring. Left empty, a tenth of the tool. Make it smaller where the waste has no room.",
        Figure::Lead(Lead::Arc);
    LEAD_SWEEP: "Arc sweep",
        "How far round the level arc turns.",
        Figure::Lead(Lead::Sweep);
    LEAD_TO_CENTER: "Lead to center",
        "Leads onto each pass from the hole's centre and back to it, a half turn each way: safer in a small hole.";
    THREAD_TO_CENTER: "Lead to center",
        "Comes down the hole's centre, along a straight to the lead's arc, and back after. Unticked, it comes down beside the arc, the straight's length before it.";
    HELICAL_LEADS: "Helical leads",
        "The leads rise with the thread, at its pitch, so start a little below its bottom: in a blind hole, into the floor. Unticked, they are level.";
    REORDER: "Reorder passes",
        "Cuts the nearest pass next, to keep the travel between passes short. Unticked, passes go in the order laid out, outside in or inside out.";
    REVERSE: "Reverse passes",
        "Lets reordering cut a pass backwards, turning climb into conventional, so off unless asked. A pass that cuts both ways starts at its nearer end anyway.";
    KEEP_TOOL_DOWN: "Keep tool down",
        "Goes from one pass to the next without lifting where it is no further than the stay-down distance.",
        Figure::StayDown;
    LEAD_IN: "Lead-in",
        "Comes down onto each pass along a vertical arc of the lead radius, rather than straight down.",
        Figure::LeadRadius;
    LEAD_OUT: "Lead-out",
        "Goes up off each pass along a vertical arc of the lead radius, rather than straight up.",
        Figure::LeadRadius;
    MOST_PER_LEG: "Maximum ramp stepdown",
        "The most the ramp goes down there and back along a slot; each leg half. Left empty, the stepdown, else a tenth of the tool or 0.75 of its flutes if less.",
        Figure::RampAngle;
    RAMP_CLEARANCE: "Ramp clearance height",
        "How far above the Top the ramp down along each slot starts.";
}
