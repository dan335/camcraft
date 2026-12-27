//! What the exact questions answer, as types only they can make.
//!
//! Three questions read the part's triangles: how low a tool can go at a
//! place (the drop, [`Seat`](super::surfaces::Seat)), where a tool moved
//! straight first meets the part (the level move,
//! [`Sweep`](super::keep_out::Sweep)), and whether a move keeps out of it
//! (the check, [`KeepOut`](super::keep_out::KeepOut)). A [`Placed`] is a
//! point one of the first two put the tool's tip at, and a [`Cleared`] a
//! move the third passed. Neither can be made anywhere but here in
//! `cutter`, so code handed one knows where it came from: a point worked
//! out on a grid or by a field is not a `Placed` until an exact question
//! has placed it ([decision 0127]).
//!
//! The laying code hands its samples on as these ([`camcraft_core::strategy::lay`]);
//! the paths made from them are still plain points.
//!
//! [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use glam::DVec3;

/// Where an exact question put the tool's tip: at rest on the part where it
/// was dropped, or clear of it and a hair from going in where a straight
/// move found it, or over a drop at a height no lower than it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed(DVec3);

impl Placed {
    /// The tip at `at`, as an exact question of this module's parent placed
    /// it.
    pub(in crate::cutter) fn by_a_question(at: DVec3) -> Self {
        Self(at)
    }

    /// Where the tip is.
    #[inline]
    pub fn at(self) -> DVec3 {
        self.0
    }
}

/// A straight move between two places that the check passed: the tool along
/// it shown to keep out of the part, to the check's slack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cleared {
    from: Placed,
    to: Placed,
}

impl Cleared {
    /// The move from `from` to `to`, as the check passed it.
    pub(in crate::cutter) fn by_the_check(from: Placed, to: Placed) -> Self {
        Self { from, to }
    }

    /// Where it starts.
    pub fn from(self) -> Placed {
        self.from
    }

    /// Where it ends.
    pub fn to(self) -> Placed {
        self.to
    }
}
