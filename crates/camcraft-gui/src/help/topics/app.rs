//! Help beyond the panels' own: names, the job, settings and playback.

topics! {
    JOB: "Job",
        "The job itself, with its unit beside it. Select it to see the unit lengths are in, its file, its tolerance and its tools. Right-click it to save it.";
    NAME: "Name",
        "Its name in the tree. Two things of the same kind can't have the same name.";
    TOLERANCE: "Tolerance",
        "How closely toolpaths follow the part. Smaller is more accurate but slower to work out.";
    UNITS: "Units for new jobs",
        "The unit a new job starts in, and the unit the libraries show. Each job has its own unit, beside its Job row. Files and programs stay in millimetres.";
    DECIMALS: "Decimals shown",
        "The most decimal places a length shows, in millimetres and in inches. Zeros at the end are left off. While you type in a field, it shows its whole value.";
    DRAG: "Drag to change",
        "Drag a number field left or right to change it, once the pointer has clearly moved. When this is off, you change a field only by typing and with the arrow keys.";
    THEME: "Theme",
        "The window's colours: your desktop's theme, camcraft's theme, one that Omarchy ships, or a colors.toml palette you made, in the themes folder.";
    GENERATE: "Generate",
        "Works out each setup's toolpaths by itself once an edit settles, and keeps the toolpaths the edit did not change. When it is off, you generate a setup yourself.";
    GENERATING: "Generating",
        "How far generating has got: one bar for all, then one for each setup, split into its operations in equal shares. A toolpath kept from the last run is full.";
    SHARED_FOLDER: "Shared folder",
        "Your tools, machines, themes and these settings, the same on every computer that uses this folder. camcraft never writes over what another computer changed.";
    STOP_AT_PROBLEMS: "Stop at problems",
        "Pauses playback when it reaches a failed check, a warning or a steep descent.";
    STOP_AT_OPERATION_END: "Stop at each operation's end",
        "Pauses playback as each operation finishes.";
    SPEED: "Speed",
        "How much machining time plays in each second. The [ and ] keys change it.";
    RUN_ON: "As run on",
        "Which machine's run of the setup is shown, when its NC programs write it for more than one machine. Each machine may cut it differently.";
    CAPTION: "What the view shows",
        "The name of what the view shows. Selecting the job or a group leaves the view as it is. Click the name to select it again.";
    SIMULATE: "Simulate",
        "Shows the setup cut up to its playhead, with the cutter and the timeline. It works once the setup is generated, for the whole job. M switches it; Space plays.";
    DISPLAY: "Display",
        "What the view draws and how. When the panel is closed, a legend stays while the toolpaths or the cut stock are coloured by something you can read.";
    SHOW_STOCKS: "Stocks' outline",
        "Shows the edges of the layout's stocks.";
    SHOW_ZERO: "Zero",
        "Shows a small grey cross at the zero. In a layout, the models' positions are measured from it. For a model shown alone, it is the zero in the model's file.";
    SHOW_PART: "Part",
        "Shows the part being machined.";
    SHOW_STOCK: "Stock outline",
        "Shows the edges of the stock block.";
    SHOW_WORK_ZERO: "Work zero",
        "Shows where the setup's X0 Y0 Z0 is.";
    SHOW_FIXTURES: "Fixtures",
        "Shows the setup's clamps, screws and vises, each with an outline round it as far out as its clearance.";
    SHOW_TABS: "Tabs",
        "Shows the layout's tabs, where the run will leave them.";
    SHOW_CUTTER: "Cutter",
        "Shows the tool at the playhead.";
    SHOW_TOOLPATHS: "Toolpaths",
        "Shows the toolpaths, coloured by what each move does.";
    COLOR_BY: "Colour by",
        "Colours each move by its kind, chip, speed reached or depth, or by how a finish meets the grain. Moves in air are faint, and what to look at first is wide.";
    FINDINGS_ON_PATH: "Findings on the path",
        "A mark on the path where the checks found something at a move. Click a mark to go there.";
    READ_MOVE: "Move",
        "The kind of move under the playhead, in the colour its kind is drawn in.";
    READ_SPEED: "Speed",
        "The fastest the machine reaches on this move, against the set feed, when the NC program's machine has its motion set. Otherwise, the set feed.";
    READ_CHIP: "Chip",
        "The thickest chip a tooth takes on this move, against the range its bit wants. The gauge shows where most of its cutting time falls.";
    READ_CUT: "Depth and width",
        "How deep the stock it cuts was above the tip, and what share of the bit's width cuts. A share w has an arc of its side in the stock whose cosine is 1 - 2w.";
    READ_REMOVAL: "Removal",
        "How much stock the simulation removes per minute here. It is measured over at least a quarter of a second of cutting, because a single short move can't show it.";
    READ_OPERATION: "Operation",
        "The operation the playhead is in.";
    READ_MATERIAL: "Material",
        "What the stock is made of, which sets the chip range. Hardwood is used when the stock's material is not set. You set it on the stock.";
    READ_POWER: "Power",
        "In a metal, the most power and torque this move needs from the spindle, and its share of the torque the spindle has at its speed, if its power is set.";
    READ_BEND: "Bend",
        "In a metal, how far this move bends the tool at its tip, from the mean force at its edge and its stickout. Going straight down bends nothing.";
    READ_TOOL: "Tool",
        "The operation's tool, by its name in the job, and how wide it is.";
    READ_POSITION: "Tool at",
        "Where the tool's tip is at the playhead.";
    READ_FOUND: "Found",
        "What the checks found at this move, if anything. It matches the marks on the path and the flags.";
    READ_TIME: "Time",
        "Where the playhead is in the program, out of the whole run time. The time uses the NC program's machine motion when it is set, or else the set feeds.";
    ANALYZE: "Analyze",
        "What the tool does in the operations read: numbers, graphs under the timeline, the cutting time by chip thickness, and what the checks found.";
    AN_OPERATIONS: "Operations",
        "Which operations are read, end to end in machine order. An operation selected in the tree is read alone. Anything else selected reads the whole setup.";
    AN_TIME: "Time",
        "How long the operations read take. It uses the NC program's machine motion when it is set, and shows the time at the set feeds too.";
    AN_FED: "Fed",
        "How far the tool moves at a feed, cutting and in air. Rapid moves are left out.";
    AN_MATERIAL: "Cutting",
        "How much of the time the tool is cutting and how much it is in air, as the run found it.";
    AN_CHIPS: "Chips",
        "How the cutting time splits between chips thinner than the bit's range, in it and thicker, each bit against its own range. Then the largest chip.";
    AN_POWER: "Power",
        "In a metal: the most power and torque the cut needs from the spindle, its share of what the spindle has, how long it needs more, and how far the tool bends.";
    AN_DEEPEST: "Deepest",
        "The deepest the stock the tool cuts was above its tip, and how far it cuts at full width, where chips can escape only by the flutes.";
    AN_ENTRIES: "Entries",
        "How the tool goes down into the stock: down a helix, a ramp or straight down. A lift is each time it retracts.";
    AN_REMOVED: "Removed",
        "How much stock the simulation removed.";
    AN_GRAIN: "Grain",
        "Each finish's length against the stock's grain, where fibres can tear, and how much of that is conventional and how much climb. Then its length with the grain.";
    GRAPH_CHIP: "Chip per tooth",
        "The thickest chip a tooth takes, with its bit's range shaded. Each pixel's bar runs from the least to the most of the moves in it.";
    GRAPH_SPEED: "Speed",
        "The fastest the machine reaches on each move at a feed, solid, and the set feed, dashed. Rapid moves are left out.";
    GRAPH_DEPTH: "Depth of cut",
        "How deep the stock the tool cuts was above its tip. The dashed line is half the bit. A full-width cut deeper than it is flagged.";
    GRAPH_WIDTH: "Width of cut",
        "What share of the bit's width its side cuts. In a slot, it is all of it.";
    GRAPH_POWER: "Power",
        "In a metal, the power each move needs from the spindle. Dashed, what the spindle has at the operation's speed, when the machine's power is set.";
    GRAPH_REMOVAL: "Removal",
        "How much stock the simulation removes per minute, measured over at least a quarter of a second of cutting, because a single short move can't show it.";
    GRAPH_HEIGHT: "Height",
        "The height of the tool's tip, rapid moves included.";
    CHIP_BARS: "Time by chip",
        "How the cutting time splits by chip thickness, against the ranges its bits want.";
    SENSE: "Does the path make sense",
        "Things in the path worth a look, found from what the tool met. Past a limit the job sets, the checks note them. A note never fails a job.";
    SN_ENTRIES: "Entries",
        "Each helix or ramp entry's cut, against the tool's own body sunk as deep. An entry makes room for the tool, so one that cuts less found little stock there.";
    SN_AIR: "Fed in air",
        "How long and how far each kind of move is fed through air, at its feed instead of at rapid speed.";
    SN_ABOVE: "Above",
        "How long entries are fed down before they meet the stock, and the highest start, against the safe distance the job feeds from.";
    SN_LIFTS: "Lifts",
        "Lifts out and back down, and those that could have stayed down because a straight move across at the higher end would have cut nothing.";
    SN_SIDES: "Side",
        "The cutting time spent climbing, conventional, or on both sides, as in a slot. A clockwise spindle climbs with the stock on the tool's right.";
    SN_TURNS: "Turning",
        "How often one cutting move turns back from the last by more than a right angle, and how long the machine spends slowing while it cuts.";
    SN_FINISH: "Finish",
        "How far a finishing operation cuts deeper than half its bit, and deeper than all of it. That is roughing work done by a finishing pass.";
    SN_ENTRY_FEED: "Entry feeds",
        "The share of the cutting time fed at the ramp or plunge feed. Past half, the slow feed is doing most of the work.";
    AN_KEEP: "Keep to compare",
        "Keeps this reading, so you can compare a later one with it, for example after you change settings. It is never saved, and it goes when the job closes.";
    AN_SIDE_BY_SIDE: "Added up or side by side",
        "With two operations read: their numbers added up, or the first against the second, a column each, with the difference.";
    AN_DIFFERENCE: "Difference",
        "The second minus the first, and, where it is a quantity, that as a share of the first. It is a number with its sign, not a judgement.";
    FLAGS: "Flags",
        "What the checks found in the operations read. Show me takes the playhead to the move a finding is at.";
    STEEP: "Steep descents",
        "Cutting moves in the operations read that drop further than the run allows while barely moving across, deepest first.";
}
