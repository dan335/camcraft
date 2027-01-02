//! Which of the settings every operation has its strategy uses.

use super::{Compensation, Entry, HeightRef, HolderMode, Operation, ProfileSide, StrategySpec};

impl StrategySpec {
    /// Which of the settings every operation has this strategy uses.
    pub fn uses(&self) -> Uses {
        // Tabs go only where every ring is beside what is kept: a profile's.
        // Put on a pocket's or a roughing level's clearing rings, they would
        // leave pillars standing in the waste.
        let cuts_loops = Uses {
            boundary: true,
            surfaces: false,
            outline: false,
            holes: None,
            curves: None,
            stepover: true,
            load: false,
            feed: true,
            stock_to_leave: Leave::Both,
            depths: Depths::Optional,
            fine_stepdown: false,
            finishing: false,
            links: Links::Level,
            stay_down: true,
            cut_step: true,
            reach: Reach::Tools(5),
            helix: HelixSize::Tool,
            lead_radius: false,
            ramp: true,
            entries: &[],
            leads: false,
            // Only the finishes laid over the part, as a pattern, are in no
            // order of their own.
            reorder: false,
            nearer_ends: false,
            top: Some(HeightRef::StockTop),
            bottom: Some(HeightRef::ModelBottom),
            rest: false,
            smoothing: true,
            tangent_arcs: false,
            feed_optimization: true,
            clears: false,
            grain: true,
            // Cut out where it would come within a clearance, unless it says
            // otherwise: what it lays is laid where the part says.
            fixtures: KeepsClear::Trimmed,
            feed_from_cut: false,
            along_grain: false,
            turns_by_grain: false,
            from_start: false,
            area: false,
            // Unless it says otherwise, its paths are changed for the rest
            // of the tool only by stopping, where it is asked to.
            held: HeldClear::Failing,
            // Unless it says otherwise, its own paths read none of these:
            // they first reach its links.
            paths_read: PathsRead::NONE,
        };
        match *self {
            // Down the surface in one pass: it follows the part all the way
            // down, but for what of it is below its Bottom, as given or its
            // own, the models' bottom, and above a Top given it, which is
            // trimmed away (`path::trim`, decision 0104). Without a Top, it is
            // kept all the way up: the part's top is only where the fields
            // start from.
            // With no ramp: into each pass it comes straight down at the
            // plunge feed, onto its vertical lead where the lead's top is
            // clear of the material, and onto the pass itself where it is not
            // (decision 0034). Its passes are cut the nearest next, each from
            // whichever end is nearer, as they alternate already.
            StrategySpec::Parallel { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::AsAsked,
                depths: Depths::None,
                links: Links::OverPart,
                reach: Reach::Mm(50),
                lead_radius: true,
                ramp: false,
                reorder: true,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Its passes are laid on the faces as each group of them is
                // met, and cut out where they rest only on one avoided.
                surfaces: true,
                ..cuts_loops
            },
            // As parallel, entered with no ramp; but in the field's own
            // order, ring by ring from the edge it is measured from, each
            // piece a height or a face avoided cuts a ring into taken from
            // its nearer end where it cuts both ways (decision 0035). The
            // nearest next would take a later ring's piece before an earlier
            // one's wherever it starts nearer.
            StrategySpec::Scallop { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::AsAsked,
                depths: Depths::None,
                links: Links::OverPart,
                // Scallop's rings are closer than a pattern's laps.
                reach: Reach::Tools(2),
                lead_radius: true,
                ramp: false,
                nearer_ends: true,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Laid on the faces as parallel's passes are, and cut out
                // where they rest only on one avoided.
                surfaces: true,
                ..cuts_loops
            },
            // One pass over the part, entered as scallop's with no ramp, never
            // turned round nor put in another order: it goes the way its
            // direction asks, from the middle out or the outside in. Where the
            // check of a move breaks it, its pieces are linked as scallop's
            // rings are. It takes no faces to machine or avoid yet. Smoothed,
            // its arcs join tangentially, so the one smooth pass it is runs
            // on through every join. Its corners are not slowed: its one pass
            // has its material on one side round a wall round a hollow and
            // on the other round a boss, and corner feeds take one side for
            // the whole operation, so round a boss they would let be the
            // corners that turn into the material.
            // The grain finish is lines laid as parallel' passes and 3D
            // spirals, each linked over the part as theirs are.
            StrategySpec::Spiral3d { .. } | StrategySpec::GrainFinish { .. } => Uses {
                along_grain: matches!(self, StrategySpec::GrainFinish { .. }),
                area: true,
                held: HeldClear::AsAsked,
                depths: Depths::None,
                feed_optimization: false,
                links: Links::OverPart,
                reach: Reach::Tools(2),
                lead_radius: true,
                ramp: false,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                tangent_arcs: true,
                ..cuts_loops
            },
            // As parallel: entered with no ramp, and its passes the nearest
            // next, each the way its direction asks. Asked not to reorder,
            // they are cut in the order laid out, outside in or inside out.
            StrategySpec::Spiral { .. }
            | StrategySpec::Radial { .. }
            | StrategySpec::MorphedSpiral { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::AsAsked,
                depths: Depths::None,
                links: Links::OverPart,
                reach: Reach::Tools(5),
                lead_radius: true,
                ramp: false,
                reorder: true,
                // Trimmed to them as parallel is.
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Laid on the faces as parallel's passes are, and cut out
                // where they rest only on one avoided.
                surfaces: true,
                ..cuts_loops
            },
            // As scallop, its lines in its own order, the nearest next, each
            // the way it is asked to cut, staying down within five tools; but
            // with no ramp: into each line it comes straight down at the
            // plunge feed onto its vertical lead.
            StrategySpec::Pencil { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::AsAsked,
                depths: Depths::None,
                links: Links::OverPart,
                reach: Reach::Tools(5),
                lead_radius: true,
                ramp: false,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Its lines are where the tool touches twice as each group
                // of faces meets it, a face avoided by its clearance; cut
                // out where both are avoided.
                surfaces: true,
                ..cuts_loops
            },
            // Its picks are edges, open or closed, as a trace's, but each
            // dropped onto the part within its boundary, as a pattern is: no
            // stepover, no levels, its curves in the order picked. Between
            // curves it lifts, and comes straight down onto each along its
            // vertical lead.
            StrategySpec::Project { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::AsAsked,
                curves: Some(Curves::Traced),
                stepover: false,
                depths: Depths::None,
                links: Links::OverPart,
                stay_down: false,
                reach: Reach::Tools(5),
                lead_radius: true,
                ramp: false,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Dropped onto the faces as a pattern is.
                surfaces: true,
                ..cuts_loops
            },
            // Its picks are two curves, as a project's are edges, and its
            // passes between them are dropped onto the part within its
            // boundary, in its own order: its stepover how far apart they
            // are. Linked as parallel is, staying down within 50 mm; but with
            // no ramp: into each pass it comes straight down at the plunge
            // feed onto its vertical lead.
            StrategySpec::Morph { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::AsAsked,
                curves: Some(Curves::Traced),
                depths: Depths::None,
                links: Links::OverPart,
                reach: Reach::Mm(50),
                lead_radius: true,
                ramp: false,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Dropped onto the faces as a pattern is.
                surfaces: true,
                ..cuts_loops
            },
            // A level each stepdown is what it is, going round, not over: it
            // has no stepover. Its order is its own. Its levels are the
            // part's, from its top, and each runs round the part beside its
            // walls, below where a tool from above would rest: linked at the
            // level, never over the part, whose way up from a wall's foot is
            // through the wall. Its ramp is its own, down the wall from level
            // to level (`waterline`); it comes down onto each level's lead
            // beside the wall, as before.
            StrategySpec::Contour { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::Trimmed,
                stepover: false,
                depths: Depths::Required,
                links: Links::Level,
                reach: Reach::Mm(50),
                helix: HelixSize::Flat,
                lead_radius: true,
                ramp: true,
                top: Some(HeightRef::ModelTop),
                // Its rings are where the tool meets each group of faces as
                // it grows it, and cut out where they touch only one avoided:
                // a ring at a wall's foot, touching a floor machined, stays.
                surfaces: true,
                // Passes a stepover apart off each wall, the last at it.
                finishing: true,
                fixtures: KeepsClear::Planned,
                paths_read: PathsRead {
                    leads: false,
                    entry: true,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Contour's rings, gone down wall by wall: no stepover, its
            // stepdown how far down each time round, its order and its way
            // down its own (`strategy::ramp`). Each wall starts above where
            // the last ended; it lifts between every two, to the retract
            // height, and comes down onto each along a vertical arc. Its
            // levels start from the stock's top.
            StrategySpec::Ramp { .. } => Uses {
                turns_by_grain: self.cuts_both_ways(),
                area: true,
                held: HeldClear::Trimmed,
                stepover: false,
                depths: Depths::Required,
                links: Links::Level,
                stay_down: false,
                reach: Reach::Mm(50),
                helix: HelixSize::Flat,
                lead_radius: true,
                ramp: true,
                // Contour's rings, and the way down a wall cut out where it
                // touches only faces avoided, as a contour's rings are.
                surfaces: true,
                fixtures: KeepsClear::Planned,
                paths_read: PathsRead {
                    leads: false,
                    entry: true,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Each flat at its own height, once: rings in from its edges, in
            // their own order, as a pocket clearing level's are. Only the
            // part's flats, from its top. Into material along its ring, as a
            // job file that does not say has it, or straight down, as a new
            // one starts (`StrategySpec::fresh_entry`).
            StrategySpec::Flat { .. } => Uses {
                area: true,
                held: HeldClear::Trimmed,
                depths: Depths::None,
                reach: Reach::Tools(2),
                entries: &[Entry::Ramp, Entry::Plunge],
                top: Some(HeightRef::ModelTop),
                // Only the flats it machines, each raised by its group's
                // axial offset, kept clear of the faces it avoids.
                surfaces: true,
                fixtures: KeepsClear::Planned,
                ..cuts_loops
            },
            // Slice by slice is what it is. Its order is its own, each level's
            // rings from the middle out, and each the way it cuts. Into
            // material it goes down a helix by default, or ramps along its
            // ring, or plunges.
            // It clears what the operations before it left, ring by ring
            // round it, so it waits for them to be cut.
            StrategySpec::PocketClearing { .. } => Uses {
                area: true,
                held: HeldClear::Planned,
                clears: true,
                grain: false,
                rest: true,
                depths: Depths::Required,
                entries: &[Entry::Helix, Entry::Ramp, Entry::Plunge],
                helix: HelixSize::Flat,
                fixtures: KeepsClear::Planned,
                paths_read: PathsRead {
                    leads: false,
                    entry: false,
                    holder: true,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Its stepover is its optimal load. It goes down a helix, or
            // straight, into what it cannot reach from the side: it has no
            // ring to ramp along. Its passes are in the order it steers them,
            // linked at the level where it has cleared the way.
            // Every pass of its stays on its level, so it has no drop of its own
            // to cut down: its links and the check have the default deepest
            // step cut ([`Operation::max_cut_step`](super::Operation::max_cut_step)).
            // With rest machining, it clears what the operations before it
            // left, so it waits for them to be cut.
            StrategySpec::Adaptive {
                rest_machining,
                feed_from_cut,
                ..
            } => Uses {
                feed_from_cut,
                from_start: true,
                area: true,
                held: HeldClear::Planned,
                clears: true,
                grain: false,
                load: true,
                cut_step: false,
                rest: rest_machining,
                depths: Depths::Required,
                // Finer levels between its own.
                fine_stepdown: true,
                links: Links::Own,
                helix: HelixSize::Flat,
                entries: &[Entry::Helix, Entry::Plunge],
                // It holds the load at every step, round its tight loops too:
                // a corner of its never loads the tool more than its walls,
                // so slowing there would only lose time.
                feed_optimization: false,
                fixtures: KeepsClear::Planned,
                paths_read: PathsRead {
                    leads: false,
                    entry: true,
                    holder: true,
                    smoothing: true,
                },
                ..cuts_loops
            },
            // A 2D operation's order is its own: what is inside before what frees
            // it, a pocket's middle before its walls.
            StrategySpec::Pocket { .. } => Uses {
                area: true,
                clears: true,
                grain: false,
                boundary: false,
                outline: true,
                finishing: true,
                entries: &[Entry::Helix, Entry::Ramp, Entry::Plunge],
                // Its helix is sized as the 3D strategies' are.
                helix: HelixSize::Flat,
                fixtures: KeepsClear::Planned,
                paths_read: PathsRead {
                    leads: true,
                    entry: false,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            StrategySpec::Profile { side, .. } => Uses {
                area: true,
                boundary: false,
                outline: true,
                stepover: false,
                // On the line, it has no side to leave anything beside.
                stock_to_leave: if side == ProfileSide::On {
                    Leave::Axial
                } else {
                    Leave::Both
                },
                leads: true,
                entries: &[Entry::Helix, Entry::Plunge, Entry::Ramp],
                // Passes a stepover apart off its wall, the last at it; on
                // the line it has no wall to finish.
                finishing: side != ProfileSide::On,
                paths_read: PathsRead {
                    leads: true,
                    entry: true,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Straight passes across the stock, in its own order, with only the
            // floor to leave anything on, down to the part's top.
            StrategySpec::Face { .. } => Uses {
                clears: true,
                grain: false,
                boundary: false,
                stock_to_leave: Leave::Axial,
                bottom: Some(HeightRef::ModelTop),
                ..cuts_loops
            },
            // Its picks are the holes: no area to keep to or cut round.
            StrategySpec::Drill { .. } => Uses {
                feed_from_cut: false,
                along_grain: false,
                turns_by_grain: false,
                from_start: false,
                area: false,
                held: HeldClear::Skipped,
                boundary: false,
                surfaces: false,
                outline: false,
                holes: Some(Holes::Rims),
                curves: None,
                stepover: false,
                load: false,
                // Each hole is fed down at the plunge feed.
                feed: false,
                stock_to_leave: Leave::None,
                // Its pecks are its own.
                depths: Depths::None,
                fine_stepdown: false,
                finishing: false,
                // Up out of each hole, and across to the next.
                links: Links::Own,
                stay_down: false,
                // Each hole is fed straight down: it has no drop of its own to
                // cut down, and the check has the default deepest step cut.
                cut_step: false,
                reach: Reach::Tools(0),
                helix: HelixSize::Tool,
                lead_radius: false,
                ramp: false,
                entries: &[],
                leads: false,
                // Holes are drilled in the order found, nearest first.
                reorder: false,
                nearer_ends: false,
                // Each from its rim to its own bottom, its bottom edge, or the
                // Bottom where one is set; the part's bottom where no wall is found.
                top: None,
                bottom: Some(HeightRef::ModelBottom),
                rest: false,
                // A hole is straight down and up.
                smoothing: false,
                tangent_arcs: false,
                feed_optimization: false,
                clears: false,
                grain: false,
                // A hole whole or not at all.
                fixtures: KeepsClear::Whole,
                paths_read: PathsRead::NONE,
            },
            // Its picks are round walls, each hole or boss cut round its own
            // circle from its own top to its own bottom: no area, no levels,
            // its helix its own. In and out level along its leads, down and
            // up the vertical arcs the linker makes; lifted between passes,
            // each of which starts at the top.
            StrategySpec::Bore { .. } => Uses {
                boundary: false,
                holes: Some(Holes::Walls),
                depths: Depths::None,
                finishing: true,
                links: Links::Level,
                stay_down: false,
                cut_step: false,
                reach: Reach::Tools(0),
                ramp: false,
                leads: true,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                // Its moves are arcs already, and every one goes round the
                // same circle.
                smoothing: false,
                feed_optimization: false,
                fixtures: KeepsClear::Whole,
                paths_read: PathsRead {
                    leads: true,
                    entry: false,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // As a bore, but level by level: every pass at every level comes
            // down its vertical lead, into the material where the level is
            // still there, and lifts out after, never ramping and never
            // staying down.
            StrategySpec::Circular { .. } => Uses {
                boundary: false,
                holes: Some(Holes::Walls),
                stay_down: false,
                cut_step: false,
                reach: Reach::Tools(0),
                ramp: false,
                leads: true,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                smoothing: false,
                feed_optimization: false,
                fixtures: KeepsClear::Whole,
                paths_read: PathsRead {
                    leads: true,
                    entry: false,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Its picks are round walls, as a bore's, each hole threaded from
            // its own bottom to its own top, or top to bottom: no levels, no
            // stock to leave. Its stepover is between its passes out to the
            // thread. Each pass starts at the hole's centre, down at the
            // bottom: the linker comes down there and lifts out after, to the
            // retract height between holes.
            StrategySpec::Thread { .. } => Uses {
                held: HeldClear::Never,
                boundary: false,
                holes: Some(Holes::Walls),
                stock_to_leave: Leave::None,
                depths: Depths::None,
                stay_down: false,
                cut_step: false,
                reach: Reach::Tools(0),
                ramp: false,
                leads: true,
                top: Some(HeightRef::ModelTop),
                bottom: Some(HeightRef::ModelBottom),
                smoothing: false,
                feed_optimization: false,
                // It makes no surface along the grain to ease.
                grain: false,
                fixtures: KeepsClear::Whole,
                paths_read: PathsRead {
                    leads: true,
                    entry: false,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Its picks are the edges round each slot's floor, each slot cut
            // along its middle from the stock's top down to its own floor:
            // no area, no stepover, only its floor to leave anything on. Its
            // ramp is its own, back and forth along the slot: each slot is one
            // pass. Between slots it stays down within twice the tool.
            StrategySpec::Slot { .. } => Uses {
                held: HeldClear::Never,
                boundary: false,
                curves: Some(Curves::Slots),
                stepover: false,
                stock_to_leave: Leave::Axial,
                cut_step: false,
                reach: Reach::Tools(2),
                top: Some(HeightRef::StockTop),
                bottom: Some(HeightRef::Selection),
                // It makes no surface along the grain to ease.
                grain: false,
                fixtures: KeepsClear::Whole,
                paths_read: PathsRead {
                    leads: false,
                    entry: true,
                    holder: false,
                    smoothing: false,
                },
                ..cuts_loops
            },
            // Its picks are edges, open or closed, each followed at its own
            // height: no area, no stepover, its levels above the curve, no
            // ramp: it plunges. Entered and left along vertical arcs where
            // asked; between passes it lifts, unless it keeps the tool down,
            // over the part as a finishing pass does.
            // Its stock to leave is beside it only with compensation.
            StrategySpec::Trace { compensation, .. } => Uses {
                held: HeldClear::Never,
                boundary: false,
                curves: Some(Curves::Traced),
                stepover: false,
                stock_to_leave: if compensation == Compensation::Center {
                    Leave::Axial
                } else {
                    Leave::Both
                },
                links: Links::OverPart,
                cut_step: false,
                reach: Reach::Mm(50),
                lead_radius: true,
                ramp: false,
                top: None,
                bottom: None,
                ..cuts_loops
            },
            // Its picks are the edges it chamfers, or the faces whose edges
            // it chamfers, each at its own height: no area, no stepover, no
            // levels, nothing to leave. Onto each pass along a straight from
            // the waste and off it so, its lead; between them it lifts, over
            // the part as a finishing pass does.
            StrategySpec::Chamfer2d { .. } => Uses {
                held: HeldClear::AsAsked,
                boundary: false,
                curves: Some(Curves::Chamfered),
                stepover: false,
                stock_to_leave: Leave::None,
                depths: Depths::None,
                links: Links::OverPart,
                stay_down: false,
                cut_step: false,
                reach: Reach::Mm(0),
                ramp: false,
                top: None,
                bottom: None,
                fixtures: KeepsClear::WholeRoundHoles,
                ..cuts_loops
            },
            // Its picks are the shapes it engraves, by the edges round each or
            // its floor: no area to keep to, no stepover, nothing to leave;
            // each shape from its own top down to its own depth, its levels a
            // stepdown apart where asked. Each walk starts at a corner at the
            // surface and goes round without lifting, down through its levels;
            // between walks it lifts: staying down from one shape to the next
            // would drag the point across the surface between them.
            StrategySpec::Engrave { .. } => Uses {
                held: HeldClear::Never,
                boundary: false,
                curves: Some(Curves::Engraved),
                stepover: false,
                stock_to_leave: Leave::None,
                stay_down: false,
                cut_step: false,
                ramp: false,
                top: None,
                bottom: None,
                feed_optimization: false,
                // It makes no surface along the grain to ease.
                grain: false,
                fixtures: KeepsClear::Whole,
                ..cuts_loops
            },
            // A 2D pocket's areas and levels, each level cleared as adaptive
            // clearing clears one: its stepover is its optimal load, it goes
            // down a helix or straight into a closed pocket and from outside
            // into an open one, and its passes are in the order it steers
            // them, linked at the level where it has cleared the way. Its
            // levels are a 2D pocket's, down to each floor in one unless
            // asked; it has no flats to find and no fine stepdown.
            StrategySpec::Adaptive2d { feed_from_cut, .. } => Uses {
                feed_from_cut,
                from_start: true,
                area: true,
                held: HeldClear::Never,
                clears: true,
                grain: false,
                boundary: false,
                outline: true,
                load: true,
                cut_step: false,
                links: Links::Own,
                helix: HelixSize::Flat,
                entries: &[Entry::Helix, Entry::Plunge],
                // It holds the load round its corners, as adaptive does.
                feed_optimization: false,
                fixtures: KeepsClear::Planned,
                paths_read: PathsRead {
                    leads: false,
                    entry: true,
                    holder: false,
                    smoothing: true,
                },
                ..cuts_loops
            },
        }
    }
}

/// What a strategy that runs along what is picked, rather than over an area,
/// has picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curves {
    /// Slots, by the edges round their floors, or their floors: a slot's
    /// middle is what it runs along.
    Slots,
    /// Edges, open or closed, the tool follows, as a trace and a project have
    /// them, or a morph's passes are laid between.
    Traced,
    /// Edges to chamfer, or faces whose edges to chamfer: chains of edges, or
    /// the contours of faces.
    Chamfered,
    /// Shapes to engrave, by the edges round each, whole loops, or by each
    /// one's floor, whose outline it is.
    Engraved,
}

/// How a strategy that cuts holes has them picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holes {
    /// By their rims, the round edges at their tops, as drilling has them.
    Rims,
    /// By their round walls, faces, as a bore, a circular and a thread have
    /// them: a hole's or a boss's.
    Walls,
}

/// Which of the settings every operation has (its boundary or outline,
/// [`Passes`](super::Passes), [`Linking`](super::Linking)) its strategy uses,
/// as [`StrategySpec::uses`] says.
///
/// Every operation has them all, so switching strategy keeps what was set; one
/// its strategy does not use is not shown, not checked and not read. Anything
/// that asks whether a strategy has a setting asks this, so the panel, the
/// checks and the run always agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uses {
    /// A machining boundary that keeps the tool in: a 3D strategy's.
    pub boundary: bool,
    /// Faces it machines and faces it keeps clear of
    /// ([`Surfaces`](super::Surfaces)): a 3D finish's, dropping its tool onto
    /// the part or going round it at levels.
    pub surfaces: bool,
    /// An outline it cuts round or clears: a 2D strategy's.
    pub outline: bool,
    /// Holes: its picks are the holes it cuts, not an area, and no height is
    /// measured from them, since each hole goes to its own bottom. How they
    /// are picked, where it has them.
    pub holes: Option<Holes>,
    /// Curves: its picks are what it runs along, slots or edges, not an area,
    /// nor a boundary where it has one too, as a project does. Which, where it
    /// has them.
    pub curves: Option<Curves>,
    /// The distance between passes.
    pub stepover: bool,
    /// Its stepover is the tool's load, the width of cut it holds, rather than
    /// the distance between passes: adaptive clearing's.
    pub load: bool,
    /// A cutting feed. Without one it cuts at the plunge feed, as a drill does.
    pub feed: bool,
    /// Which stock to leave it cuts with.
    pub stock_to_leave: Leave,
    /// Whether it cuts in levels a stepdown apart.
    pub depths: Depths,
    /// Finer levels between those, where they leave terraces: a fine stepdown
    /// ([`Passes::fine_stepdown`](super::Passes::fine_stepdown)).
    pub fine_stepdown: bool,
    /// Finishing passes along the walls, a stepover apart, the last at them,
    /// and a spring pass: a 2D pocket's, a 2D profile's beside its outline,
    /// and contour finishing's round each level ([`Passes::finishing`](super::Passes::finishing)).
    pub finishing: bool,
    /// How the links it leaves to the linker are made.
    pub links: Links,
    /// Links made without lifting.
    pub stay_down: bool,
    /// A deepest step cut of its own
    /// ([`Passes::max_cut_step`](super::Passes::max_cut_step)): the tallest
    /// near-vertical drop it cuts down at the cutting feed. Without one, the
    /// default ([`Operation::max_cut_step`](super::Operation::max_cut_step)).
    pub cut_step: bool,
    /// The longest of them when not given, for the strategy.
    pub reach: Reach,
    /// How wide its helical entries are when not given.
    pub helix: HelixSize,
    /// Vertical arcs into and out of each pass.
    pub lead_radius: bool,
    /// Ramping into material.
    pub ramp: bool,
    /// The ways it offers to enter each pass, the one taken when none is given
    /// first: a helix, a plunge or a ramp. None when it has no choice.
    pub entries: &'static [Entry],
    /// Level arcs into and out of each ring.
    pub leads: bool,
    /// Passes reordered, the nearest next, to shorten travel; each turned
    /// round where that is nearer and its operation cuts both ways or is
    /// asked to ([`Operation::reverses`](super::Operation::reverses)).
    pub reorder: bool,
    /// Its passes kept in the order it lays them, each open one taken from
    /// its nearer end where its operation cuts both ways: its order is its
    /// own, and the pieces a height or a face avoided cuts a pass into go
    /// back and forth as cut pieces should.
    pub nearer_ends: bool,
    /// A Top it cuts down from, and where that is without one. A strategy
    /// linked over the part ([`Links::OverPart`]) has it only when given: its
    /// passes are trimmed to it, and without one nothing is.
    pub top: Option<HeightRef>,
    /// A Bottom it cuts down to, and where that is without one. A strategy
    /// linked over the part has its passes trimmed to it, as given or this,
    /// and its leads kept above it (decision 0104): a tool dropped beside a
    /// foot standing on nothing would otherwise go as far below the foot as
    /// its radius.
    pub bottom: Option<HeightRef>,
    /// Its passes are worked out from the material the operations before it
    /// left, so they wait for those to be cut; every other strategy's are
    /// worked out from the part alone, at once with the others'. Linking and
    /// cutting are always in order.
    pub rest: bool,
    /// Its passes may be smoothed, fitted with arcs and longer lines
    /// ([`Passes::smoothing`](super::Passes::smoothing)).
    pub smoothing: bool,
    /// Its smoothing joins every arc and line to the next tangentially, seen
    /// from above, but at the path's corners
    /// (`fit_tangent_arcs`); every
    /// other strategy's fits each on its own.
    pub tangent_arcs: bool,
    /// Its cuts may be slowed at their corners
    /// ([`Operation::feed_optimization`](super::Operation::feed_optimization)).
    pub feed_optimization: bool,
    /// It clears material, an area or a layer of the stock, as roughing and
    /// facing do, rather than finishing a surface or a wall: its chips are
    /// held to a chart for cutting into the stock, and a pass that takes too
    /// thin a one is noted (CC238, [decision 0054]). A finish takes a thin
    /// chip by design, so it is not.
    ///
    /// [decision 0054]: ../../../docs/decisions/0054-the-chip-a-tooth-takes.md
    pub clears: bool,
    /// Its feeds may be eased through the stretches it cuts against the
    /// stock's grain (*Use grain direction*, [decision 0097]): a finish's, the
    /// surface it makes being the part's. Not a roughing's, whose surfaces are
    /// cut again, nor a drill's, a thread's, an engraving's or a slot's,
    /// which make no surface along the grain to ease.
    ///
    /// [decision 0097]: ../../../docs/decisions/0097-cut-by-the-grain.md
    pub grain: bool,
    /// How it keeps the tool clear of a setup's fixtures.
    pub fixtures: KeepsClear,
    /// It sets its feed by what the tool meets, on the machine it is
    /// generated for: adaptive clearing asked for its feed from the cut. The
    /// machine can then change its moves
    /// ([`machine_shapes`](crate::machine_shapes)).
    pub feed_from_cut: bool,
    /// It lays its lines along the stock's grain: a grain finish
    /// ([decision 0067]). The grain can then change its moves
    /// (`grain_shapes`), as it can those of one
    /// whose feeds are eased against it ([`Uses::grain`]).
    ///
    /// [decision 0067]: ../../../docs/decisions/0067-grain-finish.md
    pub along_grain: bool,
    /// It turns the stretches it cuts conventional against the grain to
    /// climb, where it asks to *Use grain direction* ([decision 0107]): a
    /// finish that cuts both ways, as [`StrategySpec::cuts_both_ways`] says,
    /// laid back and forth or asked both ways. Not the flat finish, whose
    /// rings' way is its own question; nor the 3D spiral, nor the grain
    /// finish, whose turns are 3D spirals: which way one goes round a boss
    /// is its own question too, and the grain finish's lines run along the
    /// grain, where nothing is against it.
    ///
    /// [decision 0107]: ../../../docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md
    pub turns_by_grain: bool,
    /// The material a setup starts from, where it starts from what other
    /// setups left, shapes its passes whether or not it clears what the
    /// operations before it left ([`Uses::rest`]): adaptive clearing, 3D or
    /// 2D, clears only where that material stands
    /// (`start_shapes`).
    pub from_start: bool,
    /// It clears or finishes over an area, rather than facing, or cutting
    /// along its picks or at holes in an order of its own: what is cut group
    /// by group where blocks stand apart.
    pub area: bool,
    /// How the rest of its tool, the shank and the holder, is kept clear of
    /// the material.
    pub held: HeldClear,
    /// Which of the settings most strategies first read when their passes
    /// are linked its own paths read too: what decides the stage of its
    /// work each first reaches ([`WorkStage`](super::WorkStage)).
    pub paths_read: PathsRead,
}

/// Which of the settings that most strategies first read after their paths
/// are made a strategy's own paths read ([`Uses::paths_read`]). One its
/// paths read reaches the key of its paths, so changing it makes them
/// again; one they do not first reaches its passes, as smoothing does, or
/// its links, as the others do, so changing it makes those again and
/// leaves its paths
/// ([`Operation::seen_by`](super::Operation::seen_by)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathsRead {
    /// Its leads: the vertical arcs' radius and the level leads
    /// ([`Linking::lead_radius`](super::Linking::lead_radius),
    /// [`Linking::leads`](super::Linking::leads)). A 2D profile's and
    /// pocket's, a bore's, a circular's and a thread's, whose leads are
    /// part of their passes.
    pub leads: bool,
    /// How it goes into material and how big: the entry, the helix's
    /// diameter, the ramp's angle and how far down a ramp goes at most
    /// ([`Linking::entry`](super::Linking::entry),
    /// [`Linking::helix_diameter`](super::Linking::helix_diameter),
    /// [`Linking::ramp_angle`](super::Linking::ramp_angle),
    /// [`Linking::ramp_stepdown`](super::Linking::ramp_stepdown)). Those
    /// that go down their own helixes or ramps: adaptive clearing, 3D and
    /// 2D, a profile's spiral, contour's, a ramp's and a slot's ramps.
    pub entry: bool,
    /// How the rest of its tool is kept clear of the material
    /// ([`Passes::holder`](super::Passes::holder)): a strategy that plans
    /// each level within the region the whole tool reaches
    /// ([`HeldClear::Planned`]); every other keeps clear what is linked.
    /// Whether the holder is kept clear at all can reach any strategy's
    /// paths by another way: the machine's nose is then part of the tool
    /// kept off the fixtures, and the keys hold the machine
    /// ([`machine_shapes`](crate::machine_shapes)).
    pub holder: bool,
    /// Whether its passes are smoothed and how far from them that may go
    /// ([`Passes::smoothing`](super::Passes::smoothing),
    /// [`Passes::smoothing_tolerance`](super::Passes::smoothing_tolerance)).
    /// The adaptive clearings': they go down and travel only where the stock
    /// is clear by as much as smoothing may move a pass, so where they do
    /// is laid out with it.
    pub smoothing: bool,
}

impl PathsRead {
    /// None of them.
    pub const NONE: PathsRead = PathsRead {
        leads: false,
        entry: false,
        holder: false,
        smoothing: false,
    };
}

/// How a strategy's paths keep the rest of its tool, the shank and the
/// holder, clear of the material as it stands before the operation, where
/// the operation asks for it ([`HolderMode`](super::HolderMode)). Whichever
/// way, asked to fail it stops where they would first meet; and the checks
/// sweep the whole tool along every program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldClear {
    /// It has no shank and holder settings: its paths are never changed for
    /// them.
    Never,
    /// Only by stopping, where it is asked to fail: lifted or trimmed, it
    /// would not be the cut it is.
    Failing,
    /// As it is asked: lifted clear, or what would meet left out. One linked
    /// over the part, a finishing pass.
    AsAsked,
    /// What would meet is left out, whichever it is asked: one at levels, a
    /// fixed height being all it has.
    Trimmed,
    /// It plans each level within the region the whole tool reaches, and
    /// what would still meet, where the levels above left material over it,
    /// is left out: the clearings.
    Planned,
    /// A hole the whole tool cannot reach is not drilled.
    Skipped,
}

impl HeldClear {
    /// Whether the strategy's passes are kept clear as `mode` asks, off
    /// asking nothing. Where they are not, only the links between them are,
    /// which are lifted by the whole tool whatever the strategy.
    pub fn takes(self, mode: HolderMode) -> bool {
        match (self, mode) {
            (_, HolderMode::Off) => true,
            (HeldClear::Never, _) => false,
            (HeldClear::Failing, _) => mode == HolderMode::Fail,
            _ => true,
        }
    }
}

/// How a strategy keeps the tool clear of a setup's fixtures
/// ([decision 0080], "Stage 5, as built"). Whichever way, the check of a
/// program (CC117) holds every move to every clearance.
///
/// [decision 0080]: ../../../docs/decisions/0080-fixtures.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepsClear {
    /// It plans its levels round them, as it plans round the part.
    Planned,
    /// What of its laid passes would come within a clearance is cut out.
    Trimmed,
    /// Each feature it cuts, a hole, a round wall, a slot or a shape
    /// engraved, is cut whole or, where a fixture is in the way of it, not
    /// at all.
    Whole,
    /// A feature round a hole whole or not at all, and the rest trimmed: a
    /// 2D chamfer's edges.
    WholeRoundHoles,
}

impl Uses {
    /// Whether it plans round a setup's tabs, as it plans round its
    /// fixtures, rather than having its passes lifted over them: what clears
    /// by levels, so that its load is as it planned it and it never cuts
    /// across a tab with the whole of the tool ([decision 0120]). A layout's
    /// tabs then shape its own paths; any other's they reach only once its
    /// paths are made ([`WorkStage`](super::WorkStage)).
    ///
    /// [decision 0120]: ../../../docs/decisions/0120-tabs-on-the-layout.md
    pub fn rounds_tabs(self) -> bool {
        self.clears && self.fixtures == KeepsClear::Planned
    }
}

impl KeepsClear {
    /// Whether what of its laid passes would come within a clearance is cut
    /// out.
    pub fn trims(self) -> bool {
        matches!(self, KeepsClear::Trimmed | KeepsClear::WholeRoundHoles)
    }

    /// Whether a feature it cuts is cut whole or not at all.
    pub fn whole_features(self) -> bool {
        matches!(self, KeepsClear::Whole | KeepsClear::WholeRoundHoles)
    }
}

/// How a strategy's passes are linked, where the linker links them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    /// Staying down over the part: its passes follow the part down, as 3D
    /// finishing's do, and are entered and left along vertical arcs.
    OverPart,
    /// At the level, ramping into material: it cuts level by level.
    Level,
    /// Its own way: it makes the links it stays down for itself, adaptive
    /// clearing's at the level and a drill's up out of each hole, and any the
    /// linker makes are lifted for and go straight down.
    Own,
}

/// The longest link a strategy makes without lifting when none is given: so
/// many millimetres, or so many of the tool's diameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Millimetres.
    Mm(u32),
    /// The tool's diameters.
    Tools(u32),
}

impl Reach {
    /// In millimetres, with a tool `diameter` across.
    pub fn of(self, diameter: f64) -> f64 {
        match self {
            Reach::Mm(mm) => f64::from(mm),
            Reach::Tools(k) => f64::from(k) * diameter,
        }
    }

    /// In words, as a panel says it beside what it comes to: none where it is
    /// a length, which says itself.
    pub fn words(self) -> Option<String> {
        match self {
            Reach::Mm(_) => None,
            Reach::Tools(k) => Some(format!("up to {k} × the tool")),
        }
    }
}

/// How wide a strategy's helical entries are when not given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelixSize {
    /// 0.9 × the tool's diameter, for a 2D strategy, down to a quarter of that
    /// where it has no room.
    Tool,
    /// The 3D strategies' helix: 0.95 × the tool's diameter less its corners,
    /// no less than a quarter of the tool; down to half the tool less its
    /// corners, no less than a quarter of the tool, where it has no room.
    Flat,
}

impl HelixSize {
    /// The helix's diameter, as the tool's centre goes, for a tool `diameter`
    /// across with corners of radius `corner`.
    pub fn diameter(self, diameter: f64, corner: f64) -> f64 {
        match self {
            HelixSize::Tool => 0.9 * diameter,
            HelixSize::Flat => (0.95 * (diameter - 2.0 * corner)).max(0.25 * diameter),
        }
    }

    /// [`HelixSize::diameter`] in words, as a panel says it beside what it
    /// comes to.
    pub fn words(self) -> &'static str {
        match self {
            HelixSize::Tool => "0.9 × the tool",
            HelixSize::Flat => "0.95 × the tool less its corners",
        }
    }

    /// The smallest a helix of `largest` across may be made where there is no
    /// room for it, for the same tool.
    pub fn least(self, largest: f64, diameter: f64, corner: f64) -> f64 {
        match self {
            HelixSize::Tool => 0.25 * largest,
            HelixSize::Flat => (0.5 * (diameter - 2.0 * corner))
                .max(0.25 * diameter)
                .min(largest),
        }
    }
}

/// Which of the stock to leave a strategy cuts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// None: it cuts to size.
    None,
    /// Only down, at the floor.
    Axial,
    /// Both beside, at the walls, and down, at the floor.
    Both,
}

/// Whether a strategy cuts in levels a stepdown apart: multiple depths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depths {
    /// Never: it has no levels, or its own way down.
    None,
    /// When asked: otherwise straight to the bottom in one.
    Optional,
    /// Always: it has no way down without.
    Required,
}

/// Whether the machine an operation is generated for can change its moves,
/// and not only what is read of them: where its Shaft and Holder settings
/// keep the rest of the tool clear of the material, a machine's spindle nose
/// being the rest of a tool with no holder of its own; or where adaptive clearing feeds from the cut, as far as the machine's top
/// speeds let it (decision 0070). Anywhere else its passes and paths are the
/// same whatever machine it is cut on, and a run for another machine takes
/// them as they are and reads them anew: the rest of the tool against the
/// material, the times on it, the chips.
///
/// A run gives an operation's moves the machine only where this holds: a new
/// use of the machine in making them is said here, or does nothing.
pub fn machine_shapes(op: &Operation) -> bool {
    op.passes.holder.mode != HolderMode::Off || op.strategy.uses().feed_from_cut
}
