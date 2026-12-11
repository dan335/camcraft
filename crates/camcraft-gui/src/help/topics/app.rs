//! Help beyond the panels' own: names, the job, settings and playback.

topics! {
    JOB: "Job",
        "The job itself, its unit beside it. Chosen, its panel shows the unit lengths are in, its file, tolerance and tools. Right-click to save it.";
    NAME: "Name",
        "What it is called in the tree. No two of the same kind may share a name.";
    TOLERANCE: "Tolerance",
        "How closely toolpaths follow the part. Smaller is more accurate but slower to work out.";
    UNITS: "Units for new jobs",
        "The unit a new job starts in and the libraries show. A job shows its own, beside its Job row and chosen on its panel. Files and programs stay in millimetres.";
    DECIMALS: "Decimals shown",
        "The most places a length shows, in millimetres and in inches. Zeros after the last that counts are left off; typed into, a field shows all of its value.";
    DRAG: "Drag to change",
        "Dragging a number field left or right changes it, once the pointer has plainly moved. Off, a field is changed only by typing and the arrow keys.";
    THEME: "Theme",
        "The window's colours: the desktop's theme, camcraft's own, one Omarchy ships, or a colors.toml palette of your own in the themes folder.";
    GENERATE: "Generate",
        "Works out each setup's toolpaths by itself as soon as an edit settles, keeping what still stands. Off, a setup is generated only when asked.";
    GENERATING: "Generating",
        "How far it has got: a bar for all, then each setup's, split into its operations, each an equal share. One kept from the last run is full.";
    SHARED_FOLDER: "Shared folder",
        "Your tools, machines, themes and these settings, the same on every computer that uses this folder. Nothing another computer changed is written over.";
    STOP_AT_PROBLEMS: "Stop at problems",
        "Pauses playback on reaching a failed check, a warning or a steep descent.";
    STOP_AT_OPERATION_END: "Stop at each operation's end",
        "Pauses playback as each operation finishes.";
    SPEED: "Speed",
        "How much machining time plays each second. [ and ] change it.";
    RUN_ON: "As run on",
        "Which machine's run of the setup is shown, where its NC programs write it for more than one. Each machine may cut it otherwise.";
    CAPTION: "What the view shows",
        "What the view shows, named. Selecting the job or a group leaves the view on it. Click to select it again.";
    SIMULATE: "Simulate",
        "Shows each setup cut as far as its playhead, with the cutter, and the timeline in the dock. For the whole job. M switches; Space plays.";
    DISPLAY: "Display",
        "What is drawn in the view and how, for what it shows. Shut, a legend stays while the toolpaths or the cut stock are coloured by something to read.";
    SHOW_BLOCKS: "Blocks' outline",
        "Shows the edges of the layout's blocks.";
    SHOW_AXES: "Axes",
        "Shows the models' own X0 Y0 Z0, where the layout or the model is drawn from.";
    SHOW_PART: "Part",
        "Shows the part being machined.";
    SHOW_STOCK: "Stock outline",
        "Shows the edges of the stock block.";
    SHOW_WORK_ZERO: "Work zero",
        "Shows where the setup's X0 Y0 Z0 is.";
    SHOW_FIXTURES: "Fixtures",
        "Shows the setup's clamps, screws and vises, each with an outline round it as far out as its clearance.";
    SHOW_CUTTER: "Cutter",
        "Shows the tool at the playhead.";
    SHOW_TOOLPATHS: "Toolpaths",
        "Shows the toolpaths, coloured by what each move does.";
    COLOR_BY: "Colour by",
        "Colours each move by its kind, its chip, the speed reached or its depth; where the stock gives a grain, by how a finishing move meets it: with it, neither, or against it, climbing or conventional. Moves in air are faint; the class to look at first is drawn wide.";
    FINDINGS_ON_PATH: "Findings on the path",
        "Where the checks found something at a move, a mark on the path. Click one to go there.";
    READ_MOVE: "Move",
        "The kind of move under the playhead, in the colour its kind is drawn in.";
    READ_SPEED: "Speed",
        "The fastest the machine gets to on this move, of the feed asked, where the NC program's machine says how it moves; otherwise the feed asked.";
    READ_CHIP: "Chip",
        "The thickest chip a tooth takes on this move, against the window its bit wants. The gauge shows where most of its time in material falls.";
    READ_CUT: "Depth and width",
        "How deep the material it cuts stood over the tip, and how wide a share of the bit cut: a share w has an arc of its side in material whose cosine is 1 - 2w.";
    READ_REMOVAL: "Removal",
        "How much material the simulation takes a minute here: over a quarter of a second of cutting at least, as one move of a moment cannot say it.";
    READ_OPERATION: "Operation",
        "The operation the playhead is in.";
    READ_MATERIAL: "Material",
        "What the stock is made of, whose window the chip is held to; hardwood where the stock does not say. Set on the stock.";
    READ_POWER: "Power",
        "In a metal, the most power this move asks of the spindle, its torque, and its share of the torque the spindle has at its speed, where the machine says.";
    READ_BEND: "Bend",
        "In a metal, how far this move bends the tool at its tip, pushed by the mean force at its edge and held at its stick-out. Straight down bends nothing.";
    READ_TOOL: "Tool",
        "The operation's tool, by its name in the job, and how wide it is.";
    READ_POSITION: "Tool at",
        "Where the tool's tip is at the playhead.";
    READ_FOUND: "Found",
        "What the checks found at this move, if anything; the same as the marks on the path and the flags.";
    READ_TIME: "Time",
        "Where the playhead is in the program, of how long it all takes: on the NC program's machine where it says how it moves, else at the feeds asked.";
    ANALYZE: "Analyze",
        "What the tool does over the operations read: figures, graphs under the timeline on its time, the time cutting by chip thickness, and what the checks found.";
    AN_OPERATIONS: "Operations",
        "Which operations are read, end to end in machine order. An operation selected in the tree is read alone; anything else, the whole setup.";
    AN_TIME: "Time",
        "How long the operations read take: on the NC program's machine where it says how it moves, with the time at the feeds asked; else at the feeds asked.";
    AN_FED: "Fed",
        "How far the tool goes at a feed, in material and in air. Rapids are left out.";
    AN_MATERIAL: "In material",
        "How much of the time the tool is in material and how much in air, as the run read what it met.";
    AN_CHIPS: "Chips",
        "How the time cutting splits between a chip thinner than its bit's window, in it and thicker, each bit against its own; and the largest chip.";
    AN_POWER: "Power",
        "In a metal, the most power asked of the spindle, its torque and its share of the spindle's; how long it asks more; and the most a tool bends, against its limit.";
    AN_DEEPEST: "Deepest",
        "The deepest the material the tool cuts stood over its tip, and how far it cuts its full width, where chips have only the flutes to leave by.";
    AN_ENTRIES: "Entries",
        "How the tool goes down into material: down a helix, a ramp or straight down. A lift is each time it retracts.";
    AN_REMOVED: "Removed",
        "How much material the simulation took.";
    AN_GRAIN: "Grain",
        "For each finishing operation, how far it makes a surface against the stock's grain, where fibres rise out of it ahead of the edge and can tear, and of that how far conventional, the edge lifting them, and how far climbing; then how far with the grain, of all it cuts in material. A note only: it never fails a job.";
    GRAPH_CHIP: "Chip per tooth",
        "The thickest chip a tooth takes, against its bit's window, shaded. A pixel's bar runs from the least to the most of the moves in it.";
    GRAPH_SPEED: "Speed",
        "The fastest the machine gets to on each move at a feed, solid, and the feed asked, dashed. Rapids are left out.";
    GRAPH_DEPTH: "Depth of cut",
        "How deep the material the tool cuts stood over its tip. The dashed line is half the bit: a full-width cut past it is flagged.";
    GRAPH_WIDTH: "Width of cut",
        "How wide a share of the bit its side cuts: all of it in a slot.";
    GRAPH_POWER: "Power",
        "In a metal, the power each move asks of the spindle. Dashed, what the spindle has at the operation's speed, where the machine says its power.";
    GRAPH_REMOVAL: "Removal",
        "How much material the simulation takes a minute, over a quarter of a second of cutting at least, as one move of a moment cannot say it.";
    GRAPH_HEIGHT: "Height",
        "Where the tool's tip is, up and down, rapids and all.";
    CHIP_BARS: "Time by chip",
        "How the time cutting splits by the thickness of the chip, against the windows its bits want.";
    SENSE: "Does the path make sense",
        "What the path does that is worth asking about, read from what the tool met. Past a limit the job sets, the checks note it; a note never fails a job.";
    SN_ENTRIES: "Entries",
        "Each helix or ramp entry's take, against the tool's own body sunk as deep: an entry opens room for the tool, and one taking less found little there.";
    SN_AIR: "Fed in air",
        "How long and how far each kind of move is fed through air, at its feed rather than a rapid's speed.";
    SN_ABOVE: "Above",
        "How long entries are fed down before they meet material, and the highest start, against the safe distance the job feeds from.";
    SN_LIFTS: "Lifts",
        "Lifts out and back down, and those that could have stayed down: straight across at the higher end would have cut nothing in the stock then.";
    SN_SIDES: "Side",
        "The time in material with the material on the tool's right, climb with a clockwise spindle, its left, conventional, or both, as in a slot.";
    SN_TURNS: "Turning",
        "How often consecutive moves in material turn back by more than a right angle, and how long the machine slowing in material takes.";
    SN_FINISH: "Finish",
        "How far a finishing operation cuts deeper than half its bit, and than all of it: roughing work done with a finishing pass.";
    SN_ENTRY_FEED: "Entry feeds",
        "The share of the time in material fed at the ramp or plunge feed. Past half, the slow feed is doing most of the work.";
    AN_KEEP: "Keep to compare",
        "Holds this reading, to set what is read later against it: after a change of settings, say. It is never saved, and goes when the job closes.";
    AN_SIDE_BY_SIDE: "Added up or side by side",
        "With two operations read: their figures added up, or the first against the second, a column each with the difference.";
    AN_DIFFERENCE: "Difference",
        "The second less the first, and where a figure is a quantity, that as a share of the first. A number with its sign, not a judgement.";
    FLAGS: "Flags",
        "What the checks found in the operations read. Show me takes the playhead to the move a finding is at.";
    STEEP: "Steep descents",
        "Cutting moves in the operations read that drop further than the run allows while barely moving across, deepest first.";
}
