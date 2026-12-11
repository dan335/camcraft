//! A setup's panel: its places, each a layout one way up somewhere on the
//! bed, where its material starts, and its work zero.

topics! {
    PLACE: "Place",
        "A spot on the bed where the setup stands a layout, one way up. Add places to cut one layout several times, or several layouts, in one program.";
    LAYOUT: "Layout",
        "The layout the setup cuts: its models, where it places them, and its stocks. To cut it more than once, or another layout beside it, add places under Position.";
    PLACE_POSITION: "Position",
        "How far this place's blocks are moved on the bed along X, Y and Z. Blocks of two places may not overlap seen from above: leave room for clamps.";
    STARTS_FROM: "Starts from",
        "A fresh block, or what another setup left of it. Its simulation, checks and playback begin from there, and it is generated after that setup.";
    UP_Z: "Up (Z)",
        "Which face of the layout is on top, towards the spindle: Z+ as drawn, Z- upside down, or a side.";
    ALONG_X: "Along X",
        "With that face on top, which quarter turn it stands at: the layout's direction that runs along the machine's X.";
    WORK_ZERO_ON: "On",
        "What the work zero is measured from: the stock, the models' box, or the model's own zero.";
    WORK_ZERO_POINT: "Work zero",
        "Where X0 Y0 sits, seen from above. Touch off at the same place on the machine.";
    WORK_ZERO_HEIGHT: "Height",
        "Where Z0 sits: the box's top, middle or bottom. Touch off at the same height on the machine.";
    WORK_ZERO_OFFSET: "Offset",
        "Moves the work zero from the chosen point by this much along each axis.";
}
