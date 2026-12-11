//! An operation's Passes tab, and the preset fields that mean the same.

use crate::help::Figure;
use crate::help::figures::{Facing, LeaveOn, Tab};

topics! {
    PASS_ANGLE: "Pass angle",
        "The direction passes run, seen from above. 0° runs along X, 90° along Y.",
        Figure::PassAngle;
    SHORTEST_RING: "Shortest ring",
        "Rings shorter than this are skipped, because they are too small to be worth going into.";
    MIN_CUTTING_RADIUS: "Minimum cutting radius",
        "The tightest the tool turns in an inside corner. Sharper corners are rounded off, leaving stock for a smaller tool. If it is empty, none: into every corner.",
        Figure::MinCuttingRadius;
    MACHINE_CAVITIES: "Machine cavities",
        "Goes down a helix into pockets it can't reach from the side. When it is not ticked, it cuts only from the outside in and leaves those pockets.",
        Figure::Cavities;
    ADAPTIVE_ORDER: "Order",
        "By depth cuts each level everywhere before the next one down. By area clears each pocket or area all the way down first.";
    DIRECTION_ADAPTIVE: "Direction",
        "Climb gives the better finish and tool life. Both ways turns at the end of a pass and cuts back conventional, instead of linking round to climb.",
        Figure::BothWays;
    DIRECTION_2D: "Direction",
        "Climb gives the better finish on most machines. Conventional can suit a flexible machine.",
        Figure::Climb;
    DIRECTION_FACE: "Direction",
        "Both ways goes back and forth, turning off the stock no further out than the pass extension. Climb or conventional cut every pass one way and lift back between.";
    DIRECTION_SCALLOP: "Direction",
        "Climb puts the wall each ring cuts on the climbing side, round a hollow or a boss. Both ways cuts each ring toward the part still to finish, for fewer links.",
        Figure::Climb;
    SCALLOP_ORDER: "Order",
        "Outside in cuts from the boundary inward. Inside out starts along a hole or an avoided face, or else in each area's middle, and grows out to the boundary.";
    SLOPES: "Slopes",
        "Finishes only where the surface is between these angles from level, both included. 0° is flat, and 90° is a wall.";
    CONTOUR_ORDER: "Order",
        "By depth cuts each level all the way round before the next one down. By area cuts each piece of the part all the way down first.";
    DIRECTION_SPIRAL: "Direction",
        "Climb gives the better finish, and conventional can suit a flexible machine. Both ways climbs, and cuts each piece the part breaks it into from its nearer end.",
        Figure::Climb;
    SPIRAL_ORDER: "Order",
        "Outside in ends at the centre. Inside out starts at the centre and ends on the outside.";
    MAXIMUM_STEPOVER: "Maximum stepover",
        "No two neighbouring turns are farther apart than this. Where two edges come close together, for example at a long floor's sides, the turns are closer.",
        Figure::MaximumStepover;
    DIRECTION_SPIRAL_3D: "Direction",
        "The spiral's direction, seen from above. With a clockwise spindle, counter-clockwise climbs the walls round a hollow and cuts walls round a boss conventional.";
    SPIRAL_3D_ORDER: "Order",
        "Middle out starts with a small oval in the middle of the floor and ends with one turn round the edge at the Bottom. Outside in is the same, from the edge in.";
    GRAIN_SPLIT: "Split",
        "Ground gentler than this slope is cut back and forth in lines along the stock's grain. Steeper ground is cut in turns going round it, like a 3D spiral.";
    CENTRE: "Centre",
        "The point the pattern turns about, measured from the work zero. If it is empty, the boundary's middle is used.";
    MORPH_CENTRE: "Centre",
        "The point the spiral turns into, measured from the work zero. If it is empty, the point furthest inside the boundary is used.";
    INNER_RADIUS: "Inner radius",
        "Nothing is cut nearer the centre than this. Spokes crowd together there, so a small radius saves cutting the middle again and again.";
    OUTER_RADIUS: "Outer radius",
        "Nothing is cut further out than this. If it is empty, the pattern reaches all of the boundary.";
    RADIAL_ANGLES: "Angles",
        "Spokes go from the first angle round to the second, anticlockwise from X. 0° to 360° goes all the way round.";
    RADIAL_DIRECTION: "Direction",
        "Both ways cuts out along one spoke and back in along the next. Outward or inward cuts every spoke one way.";
    FLAT_AREAS: "Flat areas",
        "Adds a level at each flat face and at each peak, where the part stops rising. Floors and tops are then left with just the stock to leave, not a stepdown's step.",
        Figure::FlatAreas;
    RAMP_FLAT_AREAS: "Flat areas",
        "Adds a level at each flat face. A wall that rises from one is cut down to it and once round there, not left with a stepdown's step above it.",
        Figure::FlatAreas;
    DIRECTION_PENCIL: "Direction",
        "Both ways starts each line at its nearer end. One way keeps the wall on the tool's right, which climbs with a clockwise spindle. Other way keeps it on the left.",
        Figure::Climb;
    BITANGENCY_ANGLE: "Bitangency angle",
        "Where the tool touches the part in two places whose faces turn at least this far from each other, it runs along. Larger finds only the sharper corners.";
    OVERTHICKNESS: "Overthickness",
        "Finds the corners that a tool this much larger all round would touch twice, and runs this tool along them. Corners a little wider than the tool are cut too.";
    PENCIL_STEPOVERS: "Number of stepovers",
        "Passes on each side of each line, a stepover apart along the surface, cut before the line. None runs along the lines alone.";
    DIRECTION_PROJECT: "Direction",
        "One way runs a closed curve clockwise from above, and an open one as picked. Other way is the reverse. Both ways starts an open curve at its nearer end.";
    PROJECT_AXIAL_OFFSET: "Axial offset",
        "Moves every pass up from where the tool rests on the part, or down into it when it is negative.";
    DIRECTION_MORPH: "Direction",
        "One way runs each pass as the first picked curve runs, closed ones clockwise. Other way is the reverse. Both ways turns each pass the other way from the last.";
    MIN_FLAT_STEPDOWN: "Minimum stepdown",
        "A flat or peak less than this below the level above gets no level, so that much is left on it. If it is empty, none.";
    MIN_AXIAL_ENGAGEMENT: "Minimum axial engagement",
        "Fine and shallow levels that cut less depth than this are left out, so the flutes never just skim. If it is empty, none.";
    SHALLOW_AREAS: "Shallow areas",
        "Adds levels between the stepdowns where the slope is shallow and their terraces wide, cutting only there.",
        Figure::ShallowAreas;
    MIN_SHALLOW_STEPDOWN: "Minimum shallow stepdown",
        "The closest an added level comes to another. It wins over the maximum shallow stepover.",
        Figure::ShallowAreas;
    MAX_SHALLOW_STEPOVER: "Maximum shallow stepover",
        "Where a terrace between two levels is wider than this, a level is added halfway, then again, until none is.",
        Figure::ShallowAreas;
    HOLDER_MODE: "Shaft and holder",
        "What happens where the shank, holder or nose would hit the part or stock. Off shows it in the checks, Pull away lifts the pass, Trim cuts it out, Fail stops.";
    SHANK_CLEARANCE: "Shaft clearance",
        "How close the neck and shank may come to the part and stock.";
    HOLDER_CLEARANCE: "Holder clearance",
        "How close the holder or spindle nose may come to the part and stock.";
    SMOOTHING: "Smoothing",
        "Replaces runs of short moves with arcs and longer lines. The program is smaller, the controller keeps up with it, and the cut is smoother.",
        Figure::Smoothing;
    SMOOTHING_TOLERANCE: "Smoothing tolerance",
        "How far the new moves may stray from the passes, either way. If it is empty, the job's tolerance is used.",
        Figure::Smoothing;
    FEED_OPTIMIZATION: "Feed optimization",
        "Slows the cuts into and out of sharp corners and round tight arcs, where the tool is wrapped in more stock than along the walls on either side.",
        Figure::FeedOptimization;
    MAX_DIRECTIONAL_CHANGE: "Maximum directional change",
        "The most a cut may turn into the next without slowing. A sharper turn is a corner.",
        Figure::FeedOptimization;
    REDUCED_FEED_RADIUS: "Reduced feed radius",
        "An arc tighter than this is cut slower. If it is empty, a twentieth of the tool's diameter is used.",
        Figure::FeedOptimization;
    REDUCED_FEED_DISTANCE: "Reduced feed distance",
        "How far before a corner the cut slows, and how far after it the cut speeds up again. If it is empty, a fifth of the tool's diameter is used.",
        Figure::FeedOptimization;
    REDUCED_FEED: "Reduced feedrate",
        "The feed at corners. A cut that is already slower keeps its feed. If it is empty, half the cutting feed is used.",
        Figure::FeedOptimization;
    ONLY_INNER_CORNERS: "Only inner corners",
        "Slows only the corners that turn into the stock, as a pocket's do, not a boss's. Where the passes cut both ways, every corner is slowed.",
        Figure::FeedOptimization;
    USE_GRAIN: "Use grain direction",
        "Cuts slower where the surface is cut against the stock's grain, most where tear-out is worst. Around walls, it also starts each pass along the grain and cuts first the corners that would break out. It takes longer.";
    AGAINST_GRAIN_FEED: "Feed against the grain",
        "The feed at the worst stretch, as a share of the feed. Milder stretches slow less. It never slows so far that the chip rubs, where flutes and speed are known.";
    SLOT_CLEARING: "Slot clearing",
        "Cuts a slot down each closed area's middle, a lap deeper at a time, then clears out from it. It is a heavier, full-width cut, so try it on scrap first.",
        Figure::SlotClearing;
    PASS_EXTENSION: "Pass extension",
        "How far the tool's centre runs past the faced area. Half the tool plus the tolerance just clears it. If it is empty, the tool's radius is used.",
        Figure::Facing(Facing::PassExtension);
    PECK: "Peck",
        "How deep to drill before backing out to clear chips. If it is empty, in one go; pecking by depth, one diameter of the tool.",
        Figure::Peck;
    DWELL: "Dwell",
        "Seconds to pause at the bottom of each hole, to clean up its floor. If it is empty, there is no pause.";
    PECK_BY_DEPTH: "Pecks by depth",
        "Drills each hole as its depth needs. In one go to 3 diameters deep, backing off to break the chip to 5, and coming out of the hole to clear it past that.",
        Figure::Peck;
    PECK_DEPTH: "Peck",
        "How deep each peck goes, where a hole is pecked. If it is empty, one tool diameter is used.",
        Figure::Peck;
    BREAK_THROUGH: "Break through",
        "A hole through the part is drilled past its far face by the drill's point plus this much, so the full diameter comes out. If it is empty, it stops at the face.";
    SPOT: "Spot",
        "Only spots each hole until the point is this wide, so a drill starts true. A spot wider than the hole chamfers it. If it is empty, holes are drilled.";
    STEPOVER: "Stepover",
        "The distance between side-by-side passes. Smaller leaves a smoother finish but takes longer.",
        Figure::Stepover;
    OPTIMAL_LOAD: "Optimal load",
        "The width of cut each pass keeps to, so the tool never cuts a full slot. A new one is worked out from the stepdown and the stock, at most 0.4 of the diameter.",
        Figure::OptimalLoad;
    LARGEST_DROP: "Largest drop while cutting",
        "The farthest the tool may drop almost straight down while cutting. Where a pass would drop further, it ends there, and the tool lifts and comes back in below.",
        Figure::LargestDrop;
    MULTIPLE_DEPTHS: "Multiple depths",
        "Cuts down in several levels. When it is not ticked, the whole depth is cut in one pass.",
        Figure::Stepdown;
    STEPDOWN: "Stepdown",
        "The deepest each level may be. Levels are spaced evenly down to the Bottom.",
        Figure::Stepdown;
    FINE_STEPDOWN: "Fine stepdown",
        "Adds levels this far apart between the stepdowns, each cutting only what was left. A slope's steps are then no taller than this.",
        Figure::FineStepdown;
    STOCK_TO_LEAVE: "Stock to leave",
        "Leaves a thin skin of stock for a finishing pass to clean up.",
        Figure::Leave(LeaveOn::Both);
    WALLS: "Walls",
        "Stock left on walls for a finishing pass. A negative value cuts past them.",
        Figure::Leave(LeaveOn::Walls);
    FLOORS: "Floors",
        "Stock left on floors. It is the same as on the walls until you give it a value. A negative value cuts below them.",
        Figure::Leave(LeaveOn::Floors);
    TABS: "Tabs",
        "Leaves small bridges across the deepest cut, so a part cut free stays held in the sheet.",
        Figure::Tab(Tab::All);
    TAB_SHAPE: "Shape",
        "Rectangular tabs are square-sided. Triangular ones are ramped over, so the tool never plunges.",
        Figure::Tab(Tab::Shape);
    TAB_WIDTH: "Width",
        "How long each tab is along the cut, at its top.",
        Figure::Tab(Tab::Width);
    TAB_HEIGHT: "Height",
        "How high each tab's top is above the bottom of the cut.",
        Figure::Tab(Tab::Height);
    TAB_SPACING: "Spacing",
        "About how far apart tabs are round each loop. There are always at least two to a loop.",
        Figure::Tab(Tab::Spacing);
    FINISHING: "Finishing passes",
        "Passes along the walls with the side of the tool at each level, each a stepover nearer, the last at the wall. Clearing stops short to leave room for them.";
    FINISHING_PASSES: "Passes",
        "How many finishing passes, each a stepover nearer the wall, the last at it. If it is empty, there is one.";
    FINISHING_STEPOVER: "Stepover",
        "The distance between finishing passes, and the most the last one takes off the wall. If it is empty, a tenth of the tool's diameter is used.";
    FINISHING_FEED: "Finishing feed",
        "How fast the last finishing pass goes. If it is empty, the cutting feed is used.";
    FINISHING_REPEAT: "Repeat",
        "Cuts the last finishing pass twice, for a tool that springs away from the wall.";
    PITCH: "Pitch",
        "How far the helix goes down in each turn round the hole. Smaller is a lighter cut and a smoother wall.";
    USE_RAMP_ANGLE: "Use ramp angle",
        "Sets the helix by its angle from level, so every circle goes down as steeply. When it is not ticked, the helix is set by its pitch.";
    BORE_RAMP_ANGLE: "Angle",
        "How steeply the helix goes down, from level, round the circle the tool's outer edge sweeps.";
    MULTIPLE_PASSES: "Multiple passes",
        "Cuts out to the wall in several passes, a stepover apart, the last at the wall. When it is not ticked, only the wall pass is cut.";
    DIRECTION_ROUND: "Direction",
        "With a clockwise spindle, climb goes anticlockwise in a hole and clockwise round a boss. Conventional goes the other way.",
        Figure::Climb;
    STEPOVERS: "Number of stepovers",
        "How many passes out to the wall, the last at it. A pass past a hole's middle is left out. Too few passes leave a core.";
    REPEAT_PASS: "Repeat passes",
        "Cuts the last pass at the wall twice, for a tool that springs away from it.";
    EVEN_STEPDOWNS: "Even stepdowns",
        "Spaces the levels evenly. When it is not ticked, each level is a whole stepdown and the last takes what is left.";
    BACKOFF: "Backoff distance",
        "How far the tool backs off the wall at the end of each slot before it lifts, so it does not drag up the wall.";
    SLOT_REPEAT: "Repeat finishing pass",
        "Goes along the floor a second time at the end of each slot, for a tool that springs away from the walls.";
    PRESERVE_ORDER: "Preserve order",
        "Cuts in the order you picked. When it is not ticked, it cuts the first picked, then always the nearest next.";
    COMPENSATION: "Sideways compensation",
        "Where the tool's centre goes: on the curve, or its radius to the left or right as the curve runs. Left climbs.",
        Figure::Climb;
    AXIAL_OFFSET: "Axial offset",
        "Moves every pass up from the curve, or down below it when it is negative.";
    TRACE_EXTENSION: "Pass extension",
        "How far an open curve's passes run on past each of its ends, straight along it.";
    MAX_ANGLE: "Maximum angle",
        "The steepest a pass may go, from level. Any part of a curve that is steeper is left out. 90° follows all of it.";
    STEPDOWNS: "Number of stepdowns",
        "How many passes above the curve, a stepdown apart, before the pass on it.",
        Figure::Stepdown;
    TRACE_ORDER: "Order",
        "By depth cuts every curve at a level before the next one down. By area cuts each curve all the way down first.";
    BOTH_WAYS: "Both ways",
        "An open curve's levels go back and forth, each in the other direction from the one above.";
    TRACE_REPEAT: "Repeat passes",
        "Cuts the last pass of each curve twice, for a tool that springs away.";
    CHAMFER_WIDTH: "Chamfer width",
        "How wide a chamfer to cut on a sharp edge. On a chamfer the model already has, how far past it to cut. Zero follows a modelled chamfer.";
    CHAMFER_TIP_OFFSET: "Chamfer tip offset",
        "How far below the chamfer the tip goes, with its side still on the chamfer, so the side of the tool cuts and not its point.";
    CHAMFER_CLEARANCE: "Chamfer clearance",
        "How far the tool keeps off the part's other faces. Where it would come closer, it is lifted and the chamfer is narrower.";
    FINISHING_OVERLAP: "Finishing overlap",
        "How far past the start of a closed edge's pass the tool goes on before it leads off.";
    THREAD_PITCH: "Pitch",
        "How far the thread rises in each turn round the hole. A new thread starts with the thread mill's pitch, because its tooth is ground for it.";
    PITCH_DIAMETER_OFFSET: "Pitch diameter offset",
        "How much wider than the hole the thread is cut. The tooth goes half of this into the wall. With none, it only touches the wall.";
    THREAD_HAND: "Threading hand",
        "Which way the thread winds. A right-hand thread rises anticlockwise seen from above, as nearly every thread does.";
    DIRECTION_THREAD: "Direction",
        "With a clockwise spindle, climb goes anticlockwise round a hole: a right-hand thread bottom up, a left-hand one top down. Conventional goes the other way.",
        Figure::Climb;
    THREAD_PASSES: "Multiple passes",
        "Cuts the thread in several passes, each a stepover further in than the one before, the last at the thread. When it is not ticked, only the thread pass is cut.";
    THREAD_STEPOVERS: "Number of stepovers",
        "How many passes out to the thread, the last at it. Each is a whole pass from the centre and back.";
    ENGRAVE_DEPTH: "Depth",
        "The deepest the V goes below each shape's top, where the shape is wide. If it is empty, 0.95 of how deep its flank reaches.";
    SHARP_CORNER_ANGLE: "Sharp corner angle",
        "Corners whose edges meet at less than this angle are cut right into, up to the corner at the surface. Blunter corners are cut round.";
}
