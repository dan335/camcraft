//! The tool library: a tool's description, shape, holder, speeds and post.

use crate::help::Figure;
use crate::help::figures::ToolDim;

topics! {
    DESCRIPTION: "Description",
        "The tool's name, shown wherever tools are listed.";
    VENDOR: "Vendor",
        "The company that makes the tool.";
    PRODUCT: "Product",
        "The maker's part number. When you import tools, camcraft uses it to find a tool the library already has.";
    MATERIAL: "Material",
        "What the cutter is made of. A preset worked out for a metal takes its speed from it. If it is empty, camcraft uses carbide.";
    COATING: "Coating",
        "The coating on the tool's edges, for example TiAlN. It is for your records only. camcraft sets no speed or feed from it.";
    CENTRE_CUTTING: "Centre cutting",
        "Whether the tool's end cuts right to the middle, so it can go straight down. If it does not, a run that plunges it into the stock fails.";
    KIND: "Type",
        "The cutter's shape: a flat, ball or bullnose end mill, a V-bit or chamfer mill, or a drill.",
        Figure::ToolKinds;
    DIAMETER: "Diameter",
        "The diameter the tool cuts.",
        Figure::ToolDim(ToolDim::Diameter);
    CORNER: "Corner radius",
        "The rounding at a bullnose's corners.",
        Figure::ToolDim(ToolDim::Corner);
    POINT_ANGLE: "Point angle",
        "The included angle of the drill's point. 118° is the most common.",
        Figure::ToolDim(ToolDim::Angle);
    ANGLE: "Angle",
        "The angle across the V, from one side to the other. A 90° bit cuts a 45° chamfer.",
        Figure::ToolDim(ToolDim::Angle);
    THREAD_PITCH: "Thread pitch",
        "The thread pitch the tooth is ground for. A new thread operation starts with this pitch.";
    PROFILE_ANGLE: "Profile angle",
        "The angle across the thread mill's tooth. It is 60° for metric and unified threads.";
    TIP_DIAMETER: "Tip diameter",
        "The width of the flat at the V's tip. Enter 0 for a sharp point.",
        Figure::ToolDim(ToolDim::Tip);
    FLUTES: "Flutes",
        "How many cutting edges the tool has. camcraft needs it to work out the chip load, which is how thick a chip each edge cuts.";
    FLUTE_LENGTH: "Flute length",
        "How long the cutting part of the tool is, measured from the tip.",
        Figure::ToolDim(ToolDim::Flutes);
    SHOULDER: "Shoulder length",
        "The length from the tip to where the tool reaches its full shank diameter.",
        Figure::ToolDim(ToolDim::Shoulder);
    SHANK: "Shank diameter",
        "The diameter of the plain part the collet holds.",
        Figure::ToolDim(ToolDim::Shank);
    STICKOUT: "Stickout",
        "How far the tool sticks out of the holder. A shorter stickout is stiffer and chatters less.",
        Figure::ToolDim(ToolDim::Stickout);
    OVERALL: "Overall length",
        "The tool's whole length, from its tip to the end of its shank.",
        Figure::ToolDim(ToolDim::Overall);
    HOLDER: "Holder",
        "What holds the tool, for example an ER20 collet chuck. You enter its shape as sections, from the collet up.",
        Figure::ToolDim(ToolDim::Holder);
    HOLDER_SECTION: "Holder section",
        "One piece of the holder, counted from the collet up. Enter its diameter (Ø) at the bottom and at the top, and its length (L).",
        Figure::ToolDim(ToolDim::Holder);
    TOOL_SPINDLE: "Spindle",
        "The spindle speed for this tool. Operations use it unless their preset sets another.";
    NUMBER: "Tool number",
        "The T number the program uses to call this tool. Each tool in a job needs a different number.";
    SPINDLE_TURNS: "Spindle turns",
        "Which way the spindle turns. Almost every cutter turns clockwise (M3). A left-hand cutter turns counter-clockwise (M4).";
    COOLANT: "Coolant",
        "The coolant the program turns on for this tool: none, flood (M8) or mist (M7).";
    PRESET_NAME: "Name",
        "The preset's name, for example Roughing or MDF.";
    NOTE: "Note",
        "Anything to remember about the preset, for example where its numbers came from.";
    PRESET_SPINDLE: "Spindle",
        "The spindle speed for this preset. If it is empty, the tool's spindle speed is used.";
    PRESET_RAMP_FEED: "Ramp feed",
        "How fast the tool moves along a ramp or helix as it goes down into the stock.";
    PRESET_STOCK_TO_LEAVE: "Stock to leave",
        "How much stock this preset leaves on walls and floors for a finishing pass.";
    PRESET_FOR: "For",
        "The stock material this preset is for. A new operation picks the tool's preset that matches its stock's material.";
    PRESET_GRADE: "Grade",
        "The steel this preset is for. If it is empty, it is for mild steel.";
    PRESET_RAMP_ANGLE: "Ramp angle",
        "The steepest angle the tool takes going down a ramp or helix. If it is empty, the operation's ramp angle is used.";
    WORK_OUT: "Work out",
        "Makes a preset for the open job's metal and machine, from the metal, the tool and the spindle. Check its numbers before you cut.";
}
