//! An operation's Passes tab, and the preset fields that mean the same.

use crate::help::Figure;
use crate::help::figures::{Facing, LeaveOn, Tab};

topics! {
    PASS_ANGLE: "Pass angle",
        "The direction passes run, seen from above. 0° runs along X, 90° along Y.",
        Figure::PassAngle;
    SHORTEST_RING: "Shortest ring",
        "Rings shorter than this are skipped: too small to be worth entering.";
    MIN_CUTTING_RADIUS: "Minimum cutting radius",
        "The tightest the tool turns in an inside corner. Sharper corners are blended, leaving material for a smaller tool. Left empty, none: into every corner.",
        Figure::MinCuttingRadius;
    MACHINE_CAVITIES: "Machine cavities",
        "Goes down a helix into pockets it cannot reach from the side. Unticked, it only cuts from the outside in and leaves them.",
        Figure::Cavities;
    ADAPTIVE_ORDER: "Order",
        "By depth cuts each level everywhere before the next down. By area clears each pocket or area all the way down first.";
    DIRECTION_ADAPTIVE: "Direction",
        "Climb gives the better finish and tool life. Both ways turns at the end of a pass and cuts back conventional, rather than linking round to climb.",
        Figure::BothWays;
    DIRECTION_2D: "Direction",
        "Climb gives the better finish on most machines. Conventional can suit a flexible machine.",
        Figure::Climb;
    DIRECTION_FACE: "Direction",
        "Both ways goes back and forth, turning off the stock no further out than the pass extension. Climb or conventional cut every pass one way, lifting back between.";
    DIRECTION_SCALLOP: "Direction",
        "Climb gives the better finish: each ring has the surface it cuts on the climbing side, the wall round a hollow and round a boss alike. Both ways cuts each ring toward the part still to finish and starts each open pass at its nearer end, for fewer links.",
        Figure::Climb;
    SCALLOP_ORDER: "Order",
        "Outside in cuts from the boundary inward. Inside out starts along a hole or a face avoided, or else in each area's middle, and grows out to the boundary.";
    SLOPES: "Slopes",
        "Only finishes where the surface is between these angles from level, both included: 0° is flat, 90° a wall.";
    CONTOUR_ORDER: "Order",
        "By depth cuts each level all the way round before the next down. By area cuts each piece of the part all the way down first.";
    DIRECTION_SPIRAL: "Direction",
        "Climb gives the better finish; conventional can suit a flexible machine. Both ways climbs, cutting each piece the part breaks it into from its nearer end.",
        Figure::Climb;
    SPIRAL_ORDER: "Order",
        "Outside in ends at the centre. Inside out starts at the centre and ends on the outside.";
    MAXIMUM_STEPOVER: "Maximum stepover",
        "No two neighbouring turns are farther apart than this. Where two edges come close together, as at a long floor's sides, the turns are closer.",
        Figure::MaximumStepover;
    DIRECTION_SPIRAL_3D: "Direction",
        "The spiral's way round, seen from above. With a clockwise spindle, counter-clockwise climbs walls round a hollow and cuts walls round a boss conventionally.";
    SPIRAL_3D_ORDER: "Order",
        "Middle out starts with a small oval in the middle of the floor and ends once round the edge at the Bottom. Outside in is the same, from the edge in.";
    GRAIN_SPLIT: "Split",
        "Ground gentler than this slope is cut by lines along the stock's grain, back and forth; steeper ground by turns going round it, as a 3D spiral's.";
    CENTRE: "Centre",
        "Where the pattern turns about, from the work zero. Left empty, the boundary's middle.";
    MORPH_CENTRE: "Centre",
        "Where the spiral turns into, from the work zero. Left empty, the point furthest inside the boundary.";
    INNER_RADIUS: "Inner radius",
        "Nothing is cut nearer the centre than this. Spokes crowd together there, so a little saves recutting the middle.";
    OUTER_RADIUS: "Outer radius",
        "Nothing is cut further out than this. Left empty, the pattern reaches all of the boundary.";
    RADIAL_ANGLES: "Angles",
        "Spokes are laid from the first angle round to the second, anticlockwise from X. 0° to 360° goes all the way round.";
    RADIAL_DIRECTION: "Direction",
        "Both ways cuts out along one spoke and back in along the next. Outward or inward cuts every spoke one way.";
    FLAT_AREAS: "Flat areas",
        "Adds a level at each flat face and at each peak, where the part stops rising, so floors and crowns are left just the stock to leave, not a stepdown's terrace.",
        Figure::FlatAreas;
    RAMP_FLAT_AREAS: "Flat areas",
        "Adds a level at each flat face, so a wall standing on one is gone down to it and once round there, not left a stepdown's terrace above it.",
        Figure::FlatAreas;
    DIRECTION_PENCIL: "Direction",
        "Both ways starts each line at its nearer end. One way has the wall on the tool's right, climbing with a clockwise spindle; other way, on its left.",
        Figure::Climb;
    BITANGENCY_ANGLE: "Bitangency angle",
        "Where the tool touches the part in two places whose faces turn at least this far from each other, it runs along. Larger finds only the sharper corners.";
    OVERTHICKNESS: "Overthickness",
        "Finds the corners a tool this much larger all round would touch twice, and runs this tool along them: corners a little wider than the tool are cut too.";
    PENCIL_STEPOVERS: "Number of stepovers",
        "Passes either side of each line, a stepover apart along the surface, cut before it. None runs along the lines alone.";
    DIRECTION_PROJECT: "Direction",
        "One way runs a closed curve clockwise from above, an open one as picked; other way, the reverse. Both ways starts an open curve at its end nearer the tool.";
    PROJECT_AXIAL_OFFSET: "Axial offset",
        "Moves every pass up from where the tool rests on the part, or down into it when negative.";
    DIRECTION_MORPH: "Direction",
        "One way runs each pass as the first curve picked runs, closed ones clockwise; other way, the reverse. Both ways turns each the other way from the last.";
    MIN_FLAT_STEPDOWN: "Minimum stepdown",
        "A flat or peak less than this below the level above gets no level of its own: that much is left on it. Empty for none.";
    MIN_AXIAL_ENGAGEMENT: "Minimum axial engagement",
        "Fine and shallow levels cutting less depth than this are left out, so the flutes never just skim. Empty for none.";
    SHALLOW_AREAS: "Shallow areas",
        "Adds levels between the stepdowns where the slope is shallow and their terraces wide, cutting only there.",
        Figure::ShallowAreas;
    MIN_SHALLOW_STEPDOWN: "Minimum shallow stepdown",
        "The closest an added level comes to another. It wins over the maximum stepover.",
        Figure::ShallowAreas;
    MAX_SHALLOW_STEPOVER: "Maximum shallow stepover",
        "Where a terrace between two levels is wider than this, a level is added halfway, then again, until none is.",
        Figure::ShallowAreas;
    HOLDER_MODE: "Shaft and holder",
        "Where the shank, holder or spindle nose would hit the part or stock: off, the checks show where; pull away lifts the pass; trim cuts it out; fail stops.";
    SHANK_CLEARANCE: "Shaft clearance",
        "How close the neck and shank may come to the part and stock.";
    HOLDER_CLEARANCE: "Holder clearance",
        "How close the holder or spindle nose may come to the part and stock.";
    SMOOTHING: "Smoothing",
        "Fits runs of short moves with arcs and longer lines: a smaller program the controller keeps up with, for a smoother cut.",
        Figure::Smoothing;
    SMOOTHING_TOLERANCE: "Smoothing tolerance",
        "How far the fitted moves may stray from the passes, either way. Empty, the job's tolerance.",
        Figure::Smoothing;
    FEED_OPTIMIZATION: "Feed optimization",
        "Slows the cuts into and out of sharp corners and round tight arcs, where the tool is wrapped in more material than along the walls either side.",
        Figure::FeedOptimization;
    MAX_DIRECTIONAL_CHANGE: "Maximum directional change",
        "The most a cut may turn into the next without slowing. A sharper turn is a corner.",
        Figure::FeedOptimization;
    REDUCED_FEED_RADIUS: "Reduced feed radius",
        "An arc tighter than this is slowed along. Empty, a twentieth of the tool.",
        Figure::FeedOptimization;
    REDUCED_FEED_DISTANCE: "Reduced feed distance",
        "How far before a corner the cut slows, and after it it speeds up again. Empty, a fifth of the tool.",
        Figure::FeedOptimization;
    REDUCED_FEED: "Reduced feedrate",
        "The feed at corners. A cut already slower keeps its own. Empty, half the cutting feed.",
        Figure::FeedOptimization;
    ONLY_INNER_CORNERS: "Only inner corners",
        "Slows only the corners that turn into the material, as a pocket's do, not a boss's. Where the passes cut both ways, every corner is slowed.",
        Figure::FeedOptimization;
    USE_GRAIN: "Use grain direction",
        "Cuts slower where the surface is cut against the stock's grain, most where tear-out is worst. Nothing else changes.";
    AGAINST_GRAIN_FEED: "Feed against the grain",
        "The feed at the worst stretch, as a share of the feed; milder ones slow less. Never so slow the chip rubs, where flutes and speed are known.";
    SLOT_CLEARING: "Slot clearing",
        "A slot down each closed area's middle, a lap deeper at a time, then cleared from it. A heavier, full-width cut: Most per lap limits it. Try it on scrap first.",
        Figure::SlotClearing;
    PASS_EXTENSION: "Pass extension",
        "How far the tool's centre runs past the faced area. Half the tool and the tolerance just clears it; left empty, the tool's radius.",
        Figure::Facing(Facing::PassExtension);
    PECK: "Peck",
        "How deep to drill before backing out to clear chips. Left empty, in one go; pecking by depth, one diameter of the tool.",
        Figure::Peck;
    DWELL: "Dwell",
        "Seconds to pause at the bottom of each hole, to clean up its floor. Left empty, none.";
    PECK_BY_DEPTH: "Pecks by depth",
        "Each hole as its depth needs: in one go to 3 diameters, backing off to break the chip to 5, out of the hole to clear it past that.",
        Figure::Peck;
    PECK_DEPTH: "Peck",
        "How deep each peck goes, where a hole is pecked. Left empty, one diameter of the tool.",
        Figure::Peck;
    BREAK_THROUGH: "Break through",
        "A hole through the part is drilled past its far face by the drill's point and this much more, so the whole diameter comes out. Left empty, to the far face.";
    SPOT: "Spot",
        "Only spots each hole, down until the point is this wide, to start a drill true; wider than the hole, it chamfers it. Left empty, drilled, not spotted.";
    STEPOVER: "Stepover",
        "The distance between side-by-side passes. Smaller leaves a smoother finish but takes longer.",
        Figure::Stepover;
    OPTIMAL_LOAD: "Optimal load",
        "The width of cut each pass is steered to hold, so the tool never slots. A new one's is worked out from its stepdown and the stock, at most 0.4 of the diameter.",
        Figure::OptimalLoad;
    LARGEST_DROP: "Largest drop while cutting",
        "The farthest the tool may drop almost straight down while cutting. Where a pass would drop further, it ends there; the tool lifts and comes back in below.",
        Figure::LargestDrop;
    MULTIPLE_DEPTHS: "Multiple depths",
        "Cuts down in several levels. Unticked, the whole depth is cut in one pass.",
        Figure::Stepdown;
    STEPDOWN: "Stepdown",
        "The deepest each level may be. Levels are spaced evenly down to the Bottom.",
        Figure::Stepdown;
    FINE_STEPDOWN: "Fine stepdown",
        "Extra levels this far apart between the stepdowns, each cutting only what was left: a slope's terraces come down to steps this tall.",
        Figure::FineStepdown;
    STOCK_TO_LEAVE: "Stock to leave",
        "Leaves a skin of material for a finishing pass to clean up.",
        Figure::Leave(LeaveOn::Both);
    WALLS: "Walls",
        "Material left on walls for a finishing pass. Negative cuts past them.",
        Figure::Leave(LeaveOn::Walls);
    FLOORS: "Floors",
        "Material left on floors. It follows the walls until given its own. Negative cuts below them.",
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
        "How far each tab's top stands above the bottom of the cut.",
        Figure::Tab(Tab::Height);
    TAB_SPACING: "Spacing",
        "About how far apart tabs are round each loop. There are always at least two to a loop.",
        Figure::Tab(Tab::Spacing);
    FINISHING: "Finishing passes",
        "Passes along the walls with the side of the tool at each level, each a stepover nearer, the last at them. A pocket's clearing stops short to leave them room.";
    FINISHING_PASSES: "Passes",
        "How many finishing passes, each a stepover nearer the wall, the last at it. Left empty, one.";
    FINISHING_STEPOVER: "Stepover",
        "The distance between finishing passes, and the most the last takes off the wall. Left empty, a tenth of the tool.";
    FINISHING_FEED: "Finishing feed",
        "How fast the last finishing pass goes. Left empty, the cutting feed.";
    FINISHING_REPEAT: "Repeat",
        "Cuts the last finishing pass twice, for a tool that springs away from the wall.";
    PITCH: "Pitch",
        "How far the helix goes down in each turn round the hole. Smaller is a lighter cut and a smoother wall.";
    USE_RAMP_ANGLE: "Use ramp angle",
        "Sets the helix by its angle from level, so every circle goes down as steeply. Unticked, by its pitch.";
    BORE_RAMP_ANGLE: "Angle",
        "How steeply the helix goes down, from level, round the circle the tool's outer edge sweeps.";
    MULTIPLE_PASSES: "Multiple passes",
        "Cuts out to the wall in several passes, a stepover apart, the last at the wall. Unticked, the wall alone.";
    DIRECTION_ROUND: "Direction",
        "Climb goes anticlockwise in a hole and clockwise round a boss with a clockwise spindle. Conventional, the other way.",
        Figure::Climb;
    STEPOVERS: "Number of stepovers",
        "How many passes out to the wall, the last at it. One past a hole's middle is left out; too few leave a core.";
    REPEAT_PASS: "Repeat passes",
        "Cuts the last pass at the wall twice, for a tool that springs away from it.";
    EVEN_STEPDOWNS: "Even stepdowns",
        "Spaces the levels evenly. Unticked, each is a whole stepdown and the last takes what is left.";
    BACKOFF: "Backoff distance",
        "How far the tool backs off the wall at the end of each slot before it lifts, so it does not drag up the wall.";
    SLOT_REPEAT: "Repeat finishing pass",
        "Goes along the floor a second time at the end of each slot, for a tool that springs away from the walls.";
    PRESERVE_ORDER: "Preserve order",
        "Cuts in the order picked. Unticked, the first picked, then always the nearest next.";
    COMPENSATION: "Sideways compensation",
        "Where the tool's centre goes: on the curve, or its radius to the left or right as the curve runs. Left climbs.",
        Figure::Climb;
    AXIAL_OFFSET: "Axial offset",
        "Moves every pass up from the curve, or down below it when negative.";
    TRACE_EXTENSION: "Pass extension",
        "How far an open curve's passes run on past each of its ends, straight along it.";
    MAX_ANGLE: "Maximum angle",
        "The steepest a pass may go, from level. What of a curve is steeper is left out; 90° follows all of it.";
    STEPDOWNS: "Number of stepdowns",
        "How many passes above the curve, a stepdown apart, before the one on it.",
        Figure::Stepdown;
    TRACE_ORDER: "Order",
        "By depth cuts every curve at a level before the next down. By area cuts each curve all the way down first.";
    BOTH_WAYS: "Both ways",
        "An open curve's levels go back and forth, each the other way from the one above.";
    TRACE_REPEAT: "Repeat passes",
        "Cuts the last pass of each curve twice, for a tool that springs away.";
    CHAMFER_WIDTH: "Chamfer width",
        "How wide a chamfer to cut on a sharp edge. On a chamfer the model has, how far past it to cut. Zero follows a modelled chamfer.";
    CHAMFER_TIP_OFFSET: "Chamfer tip offset",
        "How far below the chamfer the tip goes, its flank still on the chamfer, so the cut is made with the side and not the point.";
    CHAMFER_CLEARANCE: "Chamfer clearance",
        "How far the tool keeps off the part's other faces. Where it would come nearer, it is lifted and the chamfer is narrower.";
    FINISHING_OVERLAP: "Finishing overlap",
        "How far past where a closed edge's pass started the tool goes on before it leads off.";
    THREAD_PITCH: "Pitch",
        "How far the thread rises in each turn round the hole. A new one takes the thread mill's own: its tooth is ground for it.";
    PITCH_DIAMETER_OFFSET: "Pitch diameter offset",
        "How much wider across than the hole the thread is cut. The tooth goes half of it into the wall; with none it only touches it.";
    THREAD_HAND: "Threading hand",
        "Which way the thread winds. A right-hand thread rises anticlockwise seen from above, as nearly every one does.";
    DIRECTION_THREAD: "Direction",
        "Climb goes anticlockwise round a hole with a clockwise spindle: a right-hand thread bottom up, a left-hand one top down. Conventional, the other way.",
        Figure::Climb;
    THREAD_PASSES: "Multiple passes",
        "Cuts the thread in several passes, each a stepover further in than the next, the last at the thread. Unticked, the thread alone.";
    THREAD_STEPOVERS: "Number of stepovers",
        "How many passes out to the thread, the last at it, each a whole pass from the centre and back.";
    ENGRAVE_DEPTH: "Depth",
        "The deepest the V goes below each shape's top, where the shape is wide. Left empty, 0.95 of how deep its flank reaches.";
    SHARP_CORNER_ANGLE: "Sharp corner angle",
        "Corners whose edges meet at less than this are run into, up to the corner at the surface. Blunter ones are gone round.";
}
