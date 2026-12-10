//! A machine, as the machine library edits it: what it is, what holds its
//! tools, what its spindle does, and how it moves.

topics! {
    NAME: "Name",
        "What the machine is called. Every job it is chosen for follows it, whatever it is called here later.";
    POST: "Post",
        "The controller that drives it, which its programs are written for. File… loads a machine profile of your own, kept best beside the library.";
    DESCRIPTION: "Description",
        "What the machine is, for you: its make, its size, its spindle.";
    SPINDLE: "Takes tools in",
        "What the spindle takes a tool in, such as ER20 or ISO30. For your records.";
    SLOWEST: "Slowest speed",
        "The slowest the spindle turns, from its nameplate or manual. A program asking slower fails its checks. Not said, not checked.";
    FASTEST: "Fastest speed",
        "The fastest the spindle turns, from its nameplate or manual. A program asking faster fails its checks. Not said, not checked.";
    POWER: "Power",
        "The spindle's power from its nameplate, in kW (1 hp is 0.746 kW). With the speed it has all of it from, it gives the spindle's torque.";
    RATED: "Full power from",
        "The speed from which the spindle has all its power: its nameplate's rated speed. Below it, its torque stays the same. Not said, its fastest.";
    REVERSES: "Reverses",
        "Whether the spindle can turn counter-clockwise too. A tool turning that way on one that cannot fails the checks. Not said, not checked.";
    COOLANT: "Coolant",
        "The coolant the machine has. A tool asking for coolant it does not have is noted. Not said, not checked.";
    CONVENTIONAL: "Rough conventional",
        "On for a machine whose screws have play, which climbing pulls into the cutter. A new clearing operation in a metal on it cuts conventional.";
    FASTEST_FEED: "Fastest feed",
        "The fastest feed asked outside rapids, where the machine is less rigid than its top speeds. Adaptive clearing and a preset worked out for a metal read it.";
    HOLDERS: "Tools in holders",
        "On for a tool changer whose tools sit in holders of their own: a tool's own holder is checked, and the nose only for a tool with none.";
    NOSE_SEGMENT: "Nose segment",
        "One step of what reaches down around the bit, from the nut's face up: its diameter (Ø) at the bottom and top, and its length (L). A ruler is close enough.";
    MOTION: "Motion",
        "How the machine moves, so a run's times are its own; not said, they are its length over its feeds. Start from the kind most like it, then put in its own.";
    TOP_SPEED: "Top speed",
        "The fastest each axis goes, X, Y and Z. Rapids go at it. Copy your controller's maximum rates; a timed run of the machine fits them better.";
    ACCELERATION: "Acceleration",
        "How quickly each axis speeds up and slows down, X, Y and Z. Copy your controller's settings; a timed run of the machine fits them better.";
    JUNCTION: "Junction deviation",
        "How far the machine may stray from a corner going round it: more takes corners faster. GRBL's $11; others call it a corner or path tolerance.";
}
