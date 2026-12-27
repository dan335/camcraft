//! A setup's fixtures: the clamps, screws and vises on the table, and each
//! one's shape, place, height and clearance.

topics! {
    FIXTURES: "Fixtures",
        "Clamps, screws, fences and vises on this setup's table. Operations keep clear of them and leave what they can't reach (CC249). A move too close fails (CC117).";
    NAME: "Name",
        "The fixture's name. Each fixture in a setup needs a different name.";
    SIZE: "Size",
        "How long the box is along X and how wide along Y, seen from above, before it is turned.";
    ANGLE: "Angle",
        "How far the box is turned about its middle, anticlockwise, seen from above.";
    DIAMETER: "Diameter",
        "How wide the round post is.";
    MODEL: "Model",
        "Which of the job's models the fixture is, where its Position puts it. A model this setup cuts, or cuts from, is not offered.";
    WHERE_X: "X",
        "Where its middle is along X: from the stock's left or right side, at the stock's middle, or at a coordinate from the work zero.";
    WHERE_Y: "Y",
        "Where its middle is along Y: from the stock's front or back side, at the stock's middle, or at a coordinate from the work zero.";
    OFFSET: "Offset",
        "How far its middle is beyond the stock's side. Less than zero is over the stock.";
    COORDINATE: "Coordinate",
        "Where its middle is from the work zero, as the controller reads it.";
    PICK: "Pick on the stock",
        "Click on the stock, or the table beside it, to put the fixture's middle there. It is measured from the nearer side.";
    TOP: "Top",
        "How high the fixture is. It sits on the table, at the stock's bottom, and reaches up to this height.";
    CLEARANCE: "Clearance",
        "How close any move may come to it, sideways and above. The outline round it in the view shows how far.";
}
