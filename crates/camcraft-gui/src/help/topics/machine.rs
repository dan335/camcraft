//! A machine, as the machine library edits it: what it is, what holds its
//! tools, and how it moves.

topics! {
    NAME: "Name",
        "What the machine is called. Every job it is chosen for follows it, whatever it is called here later.";
    POST: "Post",
        "The controller that drives it, which its programs are written for. File… loads a machine profile of your own, kept best beside the library.";
    DESCRIPTION: "Description",
        "What the machine is, for you: its make, its size, its spindle.";
    SPINDLE: "Spindle",
        "What the spindle takes a tool in, such as ER20 or ISO30. For your records.";
    HOLDERS: "Tools in holders",
        "On for a tool changer whose tools sit in holders of their own: a tool's own holder is checked, and the nose only for a tool with none.";
    NOSE_SEGMENT: "Nose segment",
        "One step of what reaches down around the bit, from the nut's face up: its diameter (Ø) at the bottom and top, and its length (L). A ruler is close enough.";
    MOTION: "Motion",
        "How the machine moves, so a run's times are its own. Start from the kind most like your machine, then put in its own figures from its controller.";
    TOP_SPEED: "Top speed",
        "The fastest each axis goes, X, Y and Z. Rapids go at it. Copy your controller's maximum rates; a timed run of the machine fits them better.";
    ACCELERATION: "Acceleration",
        "How quickly each axis speeds up and slows down, X, Y and Z. Copy your controller's settings; a timed run of the machine fits them better.";
    JUNCTION: "Junction deviation",
        "How far the machine may stray from a corner going round it: more takes corners faster. GRBL's $11; others call it a corner or path tolerance.";
}
