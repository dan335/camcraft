//! A machine, as the machine library edits it: what it is, what holds its
//! tools, what its spindle does, and how it moves.

topics! {
    NAME: "Name",
        "The machine's name. If you rename it, every job that uses this machine keeps using it.";
    POST: "Post",
        "The controller that runs this machine. camcraft writes its programs in that controller's language. File… loads a machine profile you made.";
    DESCRIPTION: "Description",
        "A note for you about this machine, such as its make, its size and its spindle.";
    SPINDLE: "Takes tools in",
        "The collet or taper your spindle holds tools in, such as ER20 or ISO30. It is for your records, and it picks the holder drawn on the Nose tab.";
    SLOWEST: "Slowest speed",
        "The slowest speed your spindle turns. A job that asks for a slower speed fails its checks. If you leave it empty, it is not checked.";
    FASTEST: "Fastest speed",
        "The fastest speed your spindle turns. A job that asks for a faster speed fails its checks. If you leave it empty, it is not checked.";
    POWER: "Power",
        "Your spindle's power in kW. One horsepower is 0.746 kW. camcraft uses it to warn you when a cut in metal needs more torque than your spindle has.";
    RATED: "Full power from",
        "The speed at which your spindle reaches full power. Its label calls this the rated speed. If you leave it empty, camcraft uses the fastest speed.";
    REVERSES: "Reverses",
        "Whether your spindle can also turn counter-clockwise. A tool that turns that way on a spindle that cannot fails the checks. Not sure means it is not checked.";
    COOLANT: "Coolant",
        "The coolant your machine has. A tool that wants coolant your machine does not have gets a note. If you leave it empty, it is not checked.";
    CONVENTIONAL: "Rough conventional",
        "Turn this on if your machine's screws have play. Climb cutting pulls the cutter into that play. New clearing operations in metal then cut conventional.";
    FASTEST_FEED: "Fastest feed",
        "The fastest feed camcraft uses while cutting. It is often below the top speeds, as a machine is less stiff when it cuts. Adaptive and metal presets use it.";
    TOOL_NUMBER: "Number",
        "The T number this tool is loaded under in this machine. If another tool has the number you type, the two tools swap numbers.";
    HOLDERS: "Tools in holders",
        "Turn this on for a tool changer, where each tool sits in its own holder. The nose is then checked above each holder. Off, the bit sits in the nose's collet.";
    NOSE_SECTION: "Nose section",
        "One piece of the nose, counted from the bottom up. Enter its diameter (Ø) at the bottom and at the top, and its length (L). A ruler is accurate enough.";
    MOTION: "Motion",
        "How fast your machine really moves, so run times come out close to real. Choose Start from… with the machine most like yours, then enter your own numbers.";
    TOP_SPEED: "Top speed",
        "The fastest each axis moves, and the speed of rapid moves. Your controller's settings call it max rate or max velocity. If it is too high, times come out short.";
    ACCELERATION: "Acceleration",
        "How quickly each axis speeds up and slows down. Your controller's settings list it for each axis. If it is too high, run times come out too short.";
    JUNCTION: "Junction deviation",
        "How far your machine may cut inside a corner to keep its speed. More takes corners faster. GRBL calls it $11, and other controllers call it corner tolerance.";
}
