//! Where a copy of a model stands on its sheet, and how a sheet's copies are
//! laid out: the corner they are packed from and the way the sheet is used up.

use std::hash::{Hash, Hasher};

use camcraft_geom::contour::Region;
use camcraft_geom::turn::Turn;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Where a copy of a part stands: its part turned about Z by `turn`, about
/// its own origin, then moved by `offset`.
///
/// No stand at all ([`Stand::NONE`], the default) leaves every point as it
/// was, bit for bit, and does no arithmetic. A quarter turn moves each point
/// exactly, by swapping and negating ([`Turn`]).
///
/// Two stands are equal, and hash alike, when their turns are and their
/// offsets have the same bits, so a stand can be part of a key.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stand {
    /// The turn about Z.
    pub turn: Turn,
    /// Where the part's origin goes once turned: across the sheet, and up or
    /// down to seat it.
    pub offset: DVec3,
}

/// What a model no sheet arranges has: one copy, standing where it is.
pub const WHERE_IT_IS: &[Stand] = &[Stand::NONE];

impl Stand {
    /// Standing where it is: no turn and no move.
    pub const NONE: Self = Self {
        turn: Turn::NONE,
        offset: DVec3::ZERO,
    };

    /// Whether it stands where it is.
    pub fn is_none(&self) -> bool {
        self.turn.is_none() && self.offset == DVec3::ZERO
    }

    /// The point `p` of the part, where this copy has it.
    pub fn point(&self, p: DVec3) -> DVec3 {
        if self.is_none() {
            return p;
        }
        self.turn.apply(p.truncate()).extend(p.z) + self.offset
    }

    /// The point of the part that this copy has at `p`: [`point`](Self::point)
    /// undone. No stand gives back `p` itself, bit for bit.
    pub fn undo_point(&self, p: DVec3) -> DVec3 {
        if self.is_none() {
            return p;
        }
        let q = p - self.offset;
        self.turn.undo(q.truncate()).extend(q.z)
    }

    /// The direction `v` of the part, as this copy has it: turned, not moved.
    pub fn direction(&self, v: DVec3) -> DVec3 {
        if self.turn.is_none() {
            return v;
        }
        self.turn.apply(v.truncate()).extend(v.z)
    }

    /// The outline `r` of the part, seen from above, where this copy has it:
    /// its move up or down changes nothing seen from above.
    pub fn region(&self, r: &Region) -> Region {
        r.rotated(self.turn).translated(self.offset.truncate())
    }

    /// The offset's bits, for equality and hashing.
    fn offset_bits(&self) -> [u64; 3] {
        self.offset.to_array().map(f64::to_bits)
    }
}

impl PartialEq for Stand {
    fn eq(&self, other: &Self) -> bool {
        self.turn == other.turn && self.offset_bits() == other.offset_bits()
    }
}

impl Eq for Stand {}

impl Hash for Stand {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.turn.hash(state);
        self.offset_bits().hash(state);
    }
}

/// The corner of the sheet packing starts from, seen from above: the front
/// is towards −Y, the left towards −X. A job file names it `front-left` and
/// so on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    /// −X, −Y.
    #[default]
    FrontLeft,
    /// +X, −Y.
    FrontRight,
    /// −X, +Y.
    BackLeft,
    /// +X, +Y.
    BackRight,
}

impl Corner {
    /// Whether it is on the left, towards −X.
    pub(crate) fn left(self) -> bool {
        matches!(self, Self::FrontLeft | Self::BackLeft)
    }

    /// Whether it is at the front, towards −Y.
    pub(crate) fn front(self) -> bool {
        matches!(self, Self::FrontLeft | Self::FrontRight)
    }
}

/// The axis a sheet is used up along: parts fill across it first, and the
/// length used is measured along it. A job file names it `x` or `y`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    /// Along X: parts stack across Y, and the sheet is used from one end of X.
    #[default]
    X,
    /// Along Y: parts line up across X, and the sheet is used from one end of Y.
    Y,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
