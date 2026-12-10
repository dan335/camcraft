//! A setup's panel: the layout it holds, where its material starts, which
//! way the part sits, and its work zero.

topics! {
    LAYOUT: "Layout",
        "The layout the setup holds: its parts where it places them, and its stocks. The setup machines its parts and cuts its stocks.";
    STARTS_FROM: "Starts from",
        "A fresh block, or what another setup left of it. Its simulation, checks and playback begin from there, and it is generated after that setup.";
    UP_Z: "Up (Z)",
        "Which of the model's directions points up, towards the spindle.";
    ALONG_X: "Along X",
        "Which of the model's directions runs along the machine's X.";
    WORK_ZERO_ON: "On",
        "What the work zero is measured from: the stock, the models' box, or the model's own zero.";
    WORK_ZERO_POINT: "Work zero",
        "Where X0 Y0 sits, seen from above. Touch off at the same place on the machine.";
    WORK_ZERO_HEIGHT: "Height",
        "Where Z0 sits: the box's top, middle or bottom. Touch off at the same height on the machine.";
    WORK_ZERO_OFFSET: "Offset",
        "Moves the work zero from the chosen point by this much along each axis.";
}
