//! A setup's fixtures: the clamps, screws and vises on the table, and each
//! one's shape, place, height and clearance.

topics! {
    FIXTURES: "Fixtures",
        "Clamps, screws, fences and vises on the table in this setup. Moves between cuts go over them, the clearings go round them, the other operations leave out what of their passes would come within a clearance and the holes they cannot reach, and CC249 says what each left; a move within one's clearance fails CC117.";
    NAME: "Name",
        "What the fixture is called, its own among this setup's.";
    SIZE: "Size",
        "How long the box is along X and how wide along Y, seen from above, before it is turned.";
    ANGLE: "Angle",
        "How far the box is turned about its middle, anticlockwise seen from above.";
    DIAMETER: "Diameter",
        "How far across the round post is.";
    MODEL: "Model",
        "Which of the job's models it is, standing where its own place puts it. A model this setup cuts or cuts from is not offered.";
    WHERE_X: "X",
        "Where its middle is along X: from the stock's left or right side, at the stock's middle, or at a coordinate from the work zero.";
    WHERE_Y: "Y",
        "Where its middle is along Y: from the stock's front or back side, at the stock's middle, or at a coordinate from the work zero.";
    OFFSET: "Offset",
        "How far its middle is beyond the stock's side; less than zero is over the stock.";
    COORDINATE: "Coordinate",
        "Where its middle is from the work zero, as the controller reads it.";
    PICK: "Pick on the stock",
        "Click on the stock, or the table beside it, to put the fixture's middle there, kept from the nearer side.";
    TOP: "Top",
        "How high it stands. It stands on the table, at the stock's bottom, and reaches up to this.";
    CLEARANCE: "Clearance",
        "How near any move is to come to it, sideways and above. The outline round it in the view shows how far.";
}
