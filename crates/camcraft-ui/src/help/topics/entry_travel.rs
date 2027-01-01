//! An operation's Entry & travel tab: how the tool goes into the stock, onto
//! and off its passes, and between them.

use crate::help::Figure;
use crate::help::figures::{Helix, Lead};

topics! {
    RETRACTION: "Lift to",
        "How high the tool lifts between cuts: just clear of the stock, or to the Retract height. Between two parts it always lifts to the Retract height.",
        Figure::Retraction;
    SAFE_DISTANCE: "Rapid clearance",
        "How far above the stock the tool changes from rapid to feed on the way down, and back to rapid on the way out.",
        Figure::SafeDistance;
    STAY_DOWN: "Stay-down distance",
        "Links this long or shorter stay down. Adaptive also stays down where lifting would go further. 0 always lifts. If it is empty, the strategy's own.",
        Figure::StayDown;
    STAY_DOWN_LEVEL: "Stay-down detour",
        "How far a link may go round what is in its way and still stay down. None goes only straight. Most goes as far round as staying down allows.";
    STAY_DOWN_CLEARANCE: "Stay-down clearance",
        "How far a link that stays down keeps off the stock, except where it leaves one pass and comes to the next.",
        Figure::StayDownClearance;
    LIFT_HEIGHT: "Stay-down lift",
        "How far a link that stays down lifts off the floor, so it does not rub. No higher than the level above.",
        Figure::LiftHeight;
    LEAD_RADIUS: "Vertical lead radius",
        "The upright arcs the tool rolls into and out of each pass on. Enter 0 for none. If it is empty, a tenth of the tool's diameter is used.",
        Figure::LeadRadius;
    RAMP_ANGLE: "Ramp angle",
        "How steeply the tool goes down into the stock. Lower is gentler on the tool but takes longer.",
        Figure::RampAngle;
    MOST_PER_LAP: "Maximum depth per lap",
        "The most a helix, or a ramp round a ring, goes down in one lap. If it is empty, the stepdown, else the tool's diameter.",
        Figure::Helix(Helix::PerLap);
    ENTRY: "Entry",
        "How the tool goes into the stock to start each ring: a helix, a plunge or a ramp along it. If it is empty, the strategy's first. A new flat finish plunges.",
        Figure::Entry;
    HELIX_DIAMETER: "Helix diameter",
        "The circle the tool's center follows down the helix. If it is empty, the strategy's own for the tool. Make it smaller where the waste has no room.",
        Figure::Helix(Helix::Diameter);
    LEADS: "Leads",
        "Arcs the tool comes onto each ring and leaves it along, in the waste, so the wall shows no mark.",
        Figure::Lead(Lead::All);
    LEAD_VERTICAL: "Vertical radius",
        "The arc down onto the lead and up off it. Enter 0 for none. If it is empty, a tenth of the tool's diameter is used.",
        Figure::Lead(Lead::Vertical);
    LEAD_STRAIGHT: "Straight length",
        "A straight run before the level arc in, and after the arc out. Enter 0 for none. If it is empty, a tenth of the tool's diameter is used.",
        Figure::Lead(Lead::Straight);
    LEAD_ARC: "Arc radius",
        "The level arc onto the ring. If it is empty, a tenth of the tool's diameter is used. Make it smaller where the waste has no room.",
        Figure::Lead(Lead::Arc);
    LEAD_SWEEP: "Arc sweep",
        "How far round the level arc turns.",
        Figure::Lead(Lead::Sweep);
    LEAD_TO_CENTER: "Lead to center",
        "Leads onto each pass from the hole's center and back to it, a half turn each way. It is safer in a small hole.";
    THREAD_TO_CENTER: "Lead to center",
        "Comes down the hole's center, along a straight to the lead's arc, and back after. When it is not ticked, the tool comes down beside the arc.";
    HELICAL_LEADS: "Helical leads",
        "The leads rise with the thread, at its pitch, so start a little below its bottom, into a blind hole's floor. When it is not ticked, they are level.";
    KEEP_TOOL_DOWN: "Keep tool down",
        "Goes from one pass to the next without lifting where it is no further than the stay-down distance.",
        Figure::StayDown;
    LEAD_IN: "Lead-in",
        "Comes down onto each pass along an upright arc of the vertical lead radius, instead of straight down.",
        Figure::LeadRadius;
    LEAD_OUT: "Lead-out",
        "Goes up off each pass along an upright arc of the vertical lead radius, instead of straight up.",
        Figure::LeadRadius;
    MOST_PER_LEG: "Maximum ramp depth",
        "The most the ramp goes down along a slot, half on each leg. If it is empty, the stepdown, else a tenth of the tool or 0.75 of its flutes if less.",
        Figure::RampAngle;
    RAMP_CLEARANCE: "Ramp starts above Top",
        "How far above the Top the ramp down along each slot starts.";
    MACHINE_CAVITIES: "Enter closed pockets",
        "Goes down a helix into pockets it can't reach from the side. When it is not ticked, it cuts only from the outside in and leaves those pockets.",
        Figure::Cavities;
    SLOT_CLEARING: "Slot clearing",
        "Cuts a slot down each closed area's middle, a lap deeper at a time, then clears out from it. It is a heavier, full-width cut, so try it on scrap first.",
        Figure::SlotClearing;
}
