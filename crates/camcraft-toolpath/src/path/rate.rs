//! What a strategy says of a move's feed, and the one place it is made a
//! number ([decision 0130]).
//!
//! A strategy's own paths hold no feed in mm/min. Each move holds a
//! [`Rate`]: which of the operation's feeds it goes at, and what the
//! strategy found about the move that raises or lowers it. So a feed
//! changed leaves those paths as they are, and they are handed back. The
//! numbers are written once, by [`mm_per_min`], as the first thing done with
//! the paths ([`Toolpath::written`]); everything after, from the trims to
//! the program, reads and writes numbers.
//!
//! The compiler holds the two apart: a strategy's path is a
//! `Toolpath<Rate>`, which nothing that wants a feed in mm/min takes.
//!
//! [decision 0130]: ../../../../docs/decisions/0130-feeds-written-after-the-paths.md

use glam::{DVec2, DVec3};

use super::toolpath::{FeedKind, Toolpath, ToolpathError};

/// Which of an operation's feeds a move goes at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedOf {
    /// The cutting feed.
    Cut,
    /// The finishing feed: a last pass's along a wall.
    Finishing,
    /// The plunge feed.
    Plunge,
    /// The retract feed.
    Retract,
    /// The ramp feed.
    Ramp,
}

/// What a strategy found about a move at the cutting feed that says how much
/// faster or slower it goes. Adaptive clearing finds these.
///
/// A path may end a rounding, a billionth of a millimetre, short of where a
/// move was found to start: a move held to the machine's fastest keeps where
/// it was found from, as the way it is held along is from there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Found {
    /// Fed from the cut, but what it cuts was not read: as set.
    Unread,
    /// Fed from the cut, and nothing found ahead of the tool, though the move
    /// is not vouched to be in air: as set.
    NothingAhead,
    /// Fed from the cut: the most of the chip load a tooth takes along it,
    /// `lead`, where a pass at the load takes `load`.
    Chip {
        /// What a pass at the load takes, as a share of the chip load.
        load: f64,
        /// What this move takes, as a share of it.
        lead: f64,
        /// Where it was found to start, seen from above, at the height it
        /// ends at.
        from: DVec2,
    },
    /// Vouched to be in air: as fast as the machine may be asked to go.
    Air {
        /// Where it was found to start, seen from above, at the height it
        /// ends at.
        from: DVec2,
    },
    /// Wider along itself than the load: as much slower.
    Wide {
        /// The width a pass at the load takes, in millimetres.
        load: f64,
        /// The width this move takes, in millimetres.
        width: f64,
    },
    /// Down a slot: no faster than takes it down at the plunge feed.
    Down,
}

/// How a move is fed, as its strategy says it: no number, but all that a
/// number is worked out from beside the operation's settings and the machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rate {
    /// Which of the operation's feeds it goes at.
    pub of: FeedOf,
    /// What was found about the move, where anything was.
    pub found: Option<Found>,
}

impl Rate {
    /// At the cutting feed.
    pub const CUT: Rate = Rate::of(FeedOf::Cut);
    /// At the finishing feed.
    pub const FINISHING: Rate = Rate::of(FeedOf::Finishing);
    /// At the plunge feed.
    pub const PLUNGE: Rate = Rate::of(FeedOf::Plunge);
    /// At the retract feed.
    pub const RETRACT: Rate = Rate::of(FeedOf::Retract);
    /// At the ramp feed.
    pub const RAMP: Rate = Rate::of(FeedOf::Ramp);

    const fn of(of: FeedOf) -> Self {
        Self { of, found: None }
    }

    /// At the cutting feed, but for what was found.
    pub const fn found(found: Found) -> Self {
        Self {
            of: FeedOf::Cut,
            found: Some(found),
        }
    }
}

impl FeedKind for Rate {
    fn refused(self) -> Option<f64> {
        None
    }
}

/// How fast the machine it is generated for may be asked to go, as its job
/// says: each axis's top speed, X, Y and Z, in mm/min, and the fastest feed a
/// program may ask for outside rapids, the machine's own where it gives one,
/// else the slower of its X and Y top speeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speeds {
    /// Each axis's top speed, in mm/min.
    pub top: [f64; 3],
    /// The fastest feed asked for, in mm/min.
    pub limit: f64,
}

impl Speeds {
    /// The fastest a move along `d` may be fed: the limit, and no axis's share
    /// of it over that axis's top speed. The limit where `d` is nothing.
    pub fn along(&self, d: DVec3) -> f64 {
        let Some(d) = d.try_normalize() else {
            return self.limit;
        };
        d.to_array()
            .iter()
            .zip(self.top)
            .filter(|(c, _)| c.abs() > 1e-12)
            .map(|(c, top)| top / c.abs())
            .fold(self.limit, f64::min)
    }
}

/// The numbers a [`Rate`] is made a feed with: the operation's feeds, in
/// mm/min, and how fast its machine may be asked to go, where it says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedNumbers {
    /// The cutting feed.
    pub cut: f64,
    /// The finishing feed.
    pub finishing: f64,
    /// The plunge feed.
    pub plunge: f64,
    /// The retract feed.
    pub retract: f64,
    /// The ramp feed.
    pub ramp: f64,
    /// How fast the machine may be asked to go: none where it does not say,
    /// and then nothing goes faster than set.
    pub speeds: Option<Speeds>,
}

impl FeedNumbers {
    /// Every feed `feed`, on a machine that does not say how it moves: for a
    /// path no operation gives feeds for.
    pub fn all(feed: f64) -> Self {
        Self {
            cut: feed,
            finishing: feed,
            plunge: feed,
            retract: feed,
            ramp: feed,
            speeds: None,
        }
    }

    /// The operation's feed `of`.
    fn set(&self, of: FeedOf) -> f64 {
        match of {
            FeedOf::Cut => self.cut,
            FeedOf::Finishing => self.finishing,
            FeedOf::Plunge => self.plunge,
            FeedOf::Retract => self.retract,
            FeedOf::Ramp => self.ramp,
        }
    }

    /// The same on a machine that may be asked to go at any speed: what a
    /// move would be fed at, were it held to none.
    pub fn unheld(&self) -> Self {
        Self {
            speeds: Some(Speeds {
                top: [f64::INFINITY; 3],
                limit: f64::INFINITY,
            }),
            ..*self
        }
    }

    /// The fastest the machine may be asked to go from `from` to `to`.
    pub fn fastest(&self, (from, to): (DVec3, DVec3)) -> Option<f64> {
        self.speeds.map(|s| s.along(to - from))
    }
}

/// The feed, in mm/min, of a move fed as `rate` says, from `from` to `to`:
/// the only place a [`Rate`] is made a number.
pub fn mm_per_min(rate: Rate, (from, to): (DVec3, DVec3), numbers: &FeedNumbers) -> f64 {
    let set = numbers.set(rate.of);
    // No faster than the machine may be asked to go; and never slower than
    // set, for a machine no faster than that.
    let raised = |to_feed: f64, from: DVec3| match numbers.fastest((from, to)) {
        Some(top) => to_feed.min(top).max(set),
        None => set,
    };
    match rate.found {
        None | Some(Found::Unread | Found::NothingAhead) => set,
        Some(Found::Chip { load, lead, from }) => {
            raised(feed_from_cut(set, load, lead), from.extend(to.z))
        }
        Some(Found::Air { from }) => {
            let from = from.extend(to.z);
            if from.distance(to) <= 1e-9 {
                set
            } else {
                raised(f64::INFINITY, from)
            }
        }
        Some(Found::Wide { load, width }) => set * load / width,
        Some(Found::Down) => {
            let run = from.distance(to);
            let down = (from.z - to.z).max(0.0);
            if down <= 1e-12 || run <= 1e-12 {
                set
            } else {
                set.min(numbers.plunge * run / down)
            }
        }
    }
}

/// The feed for a side-cutting move whose largest chip is `lead` of the chip
/// load, where a pass at the load takes `load` of it and the feed set is
/// `set`: raised by `load / lead` where `lead` is less, and as set where it is
/// as much or more, or nothing (air).
pub fn feed_from_cut(set: f64, load: f64, lead: f64) -> f64 {
    if lead > 0.0 && lead < load {
        set * load / lead
    } else {
        set
    }
}

/// A path as its strategy makes it, its feeds not yet written.
pub type RatedPath = Toolpath<Rate>;

impl RatedPath {
    /// The path with its feeds written, in mm/min, from `numbers`: the same
    /// moves and the same passes. The first move, which starts wherever the
    /// tool is, is fed as if it went nowhere. Refused where a feed comes to one no
    /// machine can be told ([`ToolpathError::BadFeed`]).
    pub fn written(&self, numbers: &FeedNumbers) -> Result<Toolpath, ToolpathError> {
        self.fed_as(|_, rate, ends| mm_per_min(rate, ends, numbers))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
