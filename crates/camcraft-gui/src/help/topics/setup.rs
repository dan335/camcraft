//! A setup's panel: its places, each a layout one way up somewhere on the
//! bed, where its material starts, and its work zero.

topics! {
    PLACE: "Place",
        "A spot on the machine's bed where this setup cuts a layout, one way up. Add places to cut one layout several times, or several layouts, in one program.";
    LAYOUT: "Layout",
        "The layout this setup cuts: its stocks and the models on them. To cut it more than once, or another layout beside it, add places under Position.";
    PLACE_POSITION: "Position",
        "How far this place's stocks are moved on the bed along X, Y and Z. Two places' stocks may not overlap seen from above: leave room for clamps.";
    STARTS_FROM: "Starts from",
        "A fresh block, or what another setup left of it. Its simulation, checks and playback begin from there, and it is generated after that setup.";
    UP_Z: "Up (Z)",
        "Which face of the layout is on top, towards the spindle: Z+ as drawn, Z- upside down, or a side.";
    ALONG_X: "Along X",
        "With that face on top, which way round it lies: the layout's direction that runs along the machine's X.";
    WORK_ZERO_ON: "On",
        "What the work zero is measured from: the stock, the models' box, or the model's own zero.";
    WORK_ZERO_POINT: "Work zero",
        "Where X0 Y0 sits, seen from above. Touch off at the same place on the machine.";
    WORK_ZERO_HEIGHT: "Height",
        "Where Z0 sits: the box's top, middle or bottom. Touch the tool off at that height on the machine. A new setup has it on the stock's bottom, the bed the stock stands on. A program zeroed on the bottom but touched off on the stock's top cuts in the air, a stock's thickness too high; one zeroed on the top but touched off on the bed cuts a stock's thickness too deep, into the stock and the bed.";
    WORK_ZERO_OFFSET: "Offset",
        "Moves the work zero from the chosen point by this much along each axis.";
}
