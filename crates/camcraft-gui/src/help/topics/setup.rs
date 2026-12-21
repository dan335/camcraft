//! A setup's panel: its places, each a layout one way up somewhere on the
//! bed, where its material starts, and its work zero.

topics! {
    PLACE: "Place",
        "A spot on the machine's bed where this setup cuts a layout, one way up. Add places to cut one layout several times, or several layouts, in one program.";
    LAYOUT: "Layout",
        "The layout this setup cuts: its stocks and the models on them. To cut it more than once, or to cut another layout beside it, add places under Position.";
    PLACE_POSITION: "Position",
        "How far this place's stocks are moved on the bed along X, Y and Z. Two places' stocks may not overlap seen from above. Leave room for clamps.";
    HELD_FROM_BELOW: "Held from below",
        "Turn this on when a vacuum table, tape, glue or screws hold the stock down from below. A part cut loose is then noted (CC121), not failed.";
    STARTS_FROM: "Starts from",
        "A fresh block, or what another setup left of it. Simulation, checks and playback start from there, and this setup is generated after that one.";
    GROUP_BY_TOOL: "Group by tool",
        "Cut tool by tool where the order does not matter, to change tools fewer times. An operation stays after any whose stock it reads or that cuts where it cuts.";
    LOCATE_BY: "Locate by",
        "How the turned block is lined up. Edges: touch off as usual. Dowel pins: two holes bored first take two pins, and X and Y follow them.";
    PIN: "Pin",
        "The diameter of the dowel pins, from the common millimetre and inch sizes. The holes are bored wider than the pin by Fit.";
    FIT: "Fit",
        "How much wider than the pin the holes are, so the pin goes in by hand. 0.1 mm suits most wood; more if the pins bind.";
    INTO_SPOILBOARD: "Into the spoilboard",
        "How far the holes go below the stock into the spoilboard, so the pins stand there while the block is turned over.";
    UP_Z: "Up (Z)",
        "Which face of the layout is on top, towards the spindle: Z+ as drawn, Z- upside down, or a side.";
    ALONG_X: "Along X",
        "With that face on top, which way round the layout is turned: the direction of the layout that runs along the machine's X.";
    WORK_ZERO_ON: "On",
        "What the work zero is measured from: the stock, the models' box, or the model's zero in its file.";
    WORK_ZERO_POINT: "Work zero",
        "Where X0 Y0 is, seen from above. Touch off at the same place on the machine.";
    WORK_ZERO_HEIGHT: "Height",
        "The height of Z0: the box's top, middle or bottom. Touch off there. A program zeroed on the top but touched off on the bed cuts a stock's thickness too deep.";
    WORK_ZERO_OFFSET: "Offset",
        "Moves the work zero from the chosen point by this much along each axis.";
}
