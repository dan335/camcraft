//! What a pass is, as the strategy that laid it knew: the index of passes a
//! [`Toolpath`](super::Toolpath) keeps beside its moves.
//!
//! A strategy knows a great deal about each pass as it writes it: whether it
//! is a closed ring, the level it is cut at, which side the material is on,
//! which picked area or hole it belongs to. A flat list of moves keeps none of
//! that, and every later stage would have to guess it back from the geometry.
//! So a path keeps, beside its moves and without changing them, a span for
//! each pass: the moves that get the tool to it, its own moves, how it got
//! there, and what it is ([decision 0046]).
//!
//! Every fact is optional. `None` means "not told", and whatever reads it then
//! works it out from the moves as it always has: a path that says nothing is
//! read exactly as before, which is what lets the facts be filled in stage by
//! stage.
//!
//! [decision 0046]: ../../../../docs/decisions/0046-passes-that-know-what-they-are.md

use std::ops::Range;

use super::Move;

/// How the tool gets to a pass.
///
/// Today a path holds only [`Join::Head`] and [`Join::Open`]. The others are
/// declared so the type says what a join can be; strategies and the linker
/// fill them in later stages ([decision 0046]).
///
/// [decision 0046]: ../../../../docs/decisions/0046-passes-that-know-what-they-are.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// None: the moves before the path's first link, wherever the tool is.
    Head,
    /// A [`MoveRole::Link`](super::MoveRole::Link), "get here, somehow", for
    /// the linker to resolve.
    Open,
    /// A connection the strategy made itself. Not made yet.
    Made(Made),
    /// What the linker made of an open join. Not made yet.
    Linked(Linked),
}

/// A connection a strategy makes itself between two of its passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// Down onto the pass along it, as a contour goes down the wall to its
    /// next level.
    RampOnto,
    /// Across at the level, staying down, as adaptive clearing links.
    StayAtLevel,
    /// A step over to the next pass beside it.
    StepOver,
    /// Round the same pass again, as a repeated last pass is.
    Again,
}

/// What the linker made of an open join.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    /// A smooth half turn between passes side by side.
    Turn,
    /// Straight across, over the part, at the cutting feed.
    OverPart,
    /// Across beside a wall, below where the tool would rest from above.
    BesidePart,
    /// Straight and level, as pocket clearing and the 2D strategies go.
    Level,
    /// Off along the lead, across at that height and down onto the next.
    AcrossAndDown,
    /// Lifted clear, across, and down into the pass by `Entry`.
    Lifted(Entry),
}

/// How a lifted link goes back down into the pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// Straight down.
    Plunge,
    /// Down a lead onto the pass.
    Lead,
    /// Down a helix.
    Helix,
    /// Down a ramp along the pass.
    Ramp,
}

/// How a pass lies on the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lay {
    /// Over the part, where the tool rests on it seen from above: a parallel
    /// pass, a scallop's ring, a spiral.
    OverPart,
    /// Round the part at one height, in millimetres: a contour's ring, a
    /// profile's at one depth.
    AtLevel(f64),
    /// Neither, as a hole drilled or a trace along an edge.
    Other,
}

/// Which side of a pass the material it cuts is on, seen from above, as it is
/// cut.
///
/// Not "the side of the part": a pocket's ring has the material on the one
/// side and a profile round the outside on the other, and a pass cut backwards
/// has it on the other side from the one laid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    /// On the left.
    Left,
    /// On the right.
    Right,
}

impl Hand {
    /// The other side: the same pass cut the other way.
    pub fn flipped(self) -> Self {
        match self {
            Hand::Left => Hand::Right,
            Hand::Right => Hand::Left,
        }
    }
}

/// What a pass is, each fact as its strategy told it, or `None`, not told.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Facts {
    /// Whether its cutting part ends where it starts.
    pub closed: Option<bool>,
    /// How it lies on the part.
    pub lay: Option<Lay>,
    /// Which side the material it cuts is on.
    pub hand: Option<Hand>,
    /// Which of the operation's picked areas or holes it is in, by its index
    /// among them.
    pub target: Option<u32>,
    /// Whether it starts clear of the part: its first point is a gap over
    /// the part its strategy set, as a hole's R plane is over its rim, and
    /// it cuts nothing until it goes on from there. So the way onto it has
    /// no cut of its own to feed onto, and comes down at the feed only as
    /// far as the material under it asks.
    pub starts_clear: Option<bool>,
    /// Whether it is held to the way its operation asks it to cut, climbing
    /// or conventional. `Some(false)` where its strategy lays it whichever
    /// way the pass before it left the tool, as lines cut back and forth
    /// are; not told, it is read as held, as every pass of an operation
    /// asked one way is laid to be.
    pub held_to_way: Option<bool>,
    /// Whether the way onto it goes over the stock rather than along the
    /// part's surface: across above it and down where that cuts nothing, or
    /// lifted clear. So it is onto a
    /// stretch of a pass cut backwards against the grain and onto the rest
    /// of the pass after it, or a pass whose start, or the end of the one
    /// before it, moved so ([`crate::path::grain::ways`]): along the surface
    /// at the feed, the way there would cut the stock still to finish the
    /// way the stretch was turned from, or graze the surface just finished
    /// the wrong way. Not told, the linker stays down where it may.
    pub hop_onto: Option<bool>,
}

impl Facts {
    /// Told nothing.
    pub fn none() -> Self {
        Self::default()
    }
}

/// One pass of a path, by where its moves are among the path's.
///
/// The spans of a path are contiguous and in order: the first starts at the
/// first move, each starts where the one before ends, and the last ends at the
/// last move ([`Toolpath::check`](super::Toolpath::check)).
#[derive(Debug, Clone, PartialEq)]
pub struct PassSpan {
    /// The moves that get the tool to the pass: none for [`Join::Head`], the
    /// one link for [`Join::Open`].
    pub join: Range<usize>,
    /// The pass's own moves, from where `join` ends.
    pub body: Range<usize>,
    /// How the tool got there.
    pub way_in: Join,
    /// What the pass is.
    pub facts: Facts,
}

impl PassSpan {
    /// The same span `by` moves further on, as when its path is appended to
    /// another that many moves long.
    pub(super) fn shifted(&self, by: usize) -> Self {
        Self {
            join: self.join.start + by..self.join.end + by,
            body: self.body.start + by..self.body.end + by,
            ..self.clone()
        }
    }
}

/// One pass of a path, its moves borrowed: how the tool got there, the moves
/// that got it there, its own moves and what it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassRef<'a, F = f64> {
    /// How the tool got there.
    pub way_in: Join,
    /// The moves that got it there: none for [`Join::Head`], the one link
    /// for [`Join::Open`].
    pub join_moves: &'a [Move<F>],
    /// The pass's own moves.
    pub body: &'a [Move<F>],
    /// What the pass is.
    pub facts: Facts,
}
