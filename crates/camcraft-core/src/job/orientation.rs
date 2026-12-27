//! Which way up a setup holds a part: the model direction that points up the
//! spindle, and the one along the machine's X.
//!
//! Orientations are limited to the 24 that map axes onto axes, the ways a block
//! can sit square on a 3-axis table. So a box stays a box, exactly, and turning a
//! point only swaps and negates its coordinates: no rounding, and the identity
//! orientation changes nothing bit for bit.

use glam::DVec3;
use serde::{Deserialize, Serialize};

/// A model axis, either way along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis {
    /// +X.
    #[serde(rename = "+x")]
    PosX,
    /// −X.
    #[serde(rename = "-x")]
    NegX,
    /// +Y.
    #[serde(rename = "+y")]
    PosY,
    /// −Y.
    #[serde(rename = "-y")]
    NegY,
    /// +Z.
    #[serde(rename = "+z")]
    PosZ,
    /// −Z.
    #[serde(rename = "-z")]
    NegZ,
}

impl Axis {
    /// Every axis, in the order the app lists them.
    pub const ALL: [Axis; 6] = [
        Axis::PosX,
        Axis::NegX,
        Axis::PosY,
        Axis::NegY,
        Axis::PosZ,
        Axis::NegZ,
    ];

    /// Which coordinate (0, 1 or 2) and which way.
    pub(crate) fn parts(self) -> (usize, f64) {
        match self {
            Axis::PosX => (0, 1.0),
            Axis::NegX => (0, -1.0),
            Axis::PosY => (1, 1.0),
            Axis::NegY => (1, -1.0),
            Axis::PosZ => (2, 1.0),
            Axis::NegZ => (2, -1.0),
        }
    }

    fn from_parts(i: usize, sign: f64) -> Axis {
        match (i, sign > 0.0) {
            (0, true) => Axis::PosX,
            (0, false) => Axis::NegX,
            (1, true) => Axis::PosY,
            (1, false) => Axis::NegY,
            (2, true) => Axis::PosZ,
            _ => Axis::NegZ,
        }
    }

    /// The unit vector.
    pub fn vector(self) -> DVec3 {
        let (i, s) = self.parts();
        let mut v = [0.0; 3];
        if let Some(slot) = v.get_mut(i) {
            *slot = s;
        }
        DVec3::from_array(v)
    }

    /// The same axis, the other way.
    pub fn flipped(self) -> Axis {
        let (i, s) = self.parts();
        Axis::from_parts(i, -s)
    }

    /// How the app names it.
    pub fn label(self) -> &'static str {
        match self {
            Axis::PosX => "+X",
            Axis::NegX => "−X",
            Axis::PosY => "+Y",
            Axis::NegY => "−Y",
            Axis::PosZ => "+Z",
            Axis::NegZ => "−Z",
        }
    }
}

/// The two setup axes given as model directions: `z` points up the spindle, away
/// from the table, and `x` along the machine's X. Y follows, as `z × x`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Orientation {
    /// The model direction that becomes the setup's +Z.
    pub z: Axis,
    /// The model direction that becomes the setup's +X.
    pub x: Axis,
}

impl Default for Orientation {
    /// As modelled.
    fn default() -> Self {
        Self {
            z: Axis::PosZ,
            x: Axis::PosX,
        }
    }
}

/// An orientation whose two axes are not square to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the X axis ({x:?}) must be square to the Z axis ({z:?})")]
pub struct BadOrientation {
    /// The Z axis given.
    pub z: Axis,
    /// The X axis given.
    pub x: Axis,
}

impl Orientation {
    /// The part turned over about X, for machining its underside.
    pub fn flipped(self) -> Self {
        Self {
            z: self.z.flipped(),
            x: self.x,
        }
    }

    /// Whether the axes are square, as every orientation must be.
    pub fn check(self) -> Result<(), BadOrientation> {
        if self.z.parts().0 == self.x.parts().0 {
            Err(BadOrientation {
                z: self.z,
                x: self.x,
            })
        } else {
            Ok(())
        }
    }

    /// The setup's Y, as a model direction.
    pub fn y(self) -> Axis {
        let y = self.z.vector().cross(self.x.vector());
        let (i, s) = if y.x != 0.0 {
            (0, y.x)
        } else if y.y != 0.0 {
            (1, y.y)
        } else {
            (2, y.z)
        };
        Axis::from_parts(i, s)
    }

    /// A model point in the orientation's axes. Only swaps and negates, so it is
    /// exact. Meaningless unless [`check`](Self::check) passes.
    pub fn apply(self, p: DVec3) -> DVec3 {
        let pick = |a: Axis| {
            let (i, s) = a.parts();
            let v = match i {
                0 => p.x,
                1 => p.y,
                _ => p.z,
            };
            if s > 0.0 { v } else { -v }
        };
        DVec3::new(pick(self.x), pick(self.y()), pick(self.z))
    }

    /// Undo [`apply`](Self::apply).
    pub fn inverse(self, q: DVec3) -> DVec3 {
        let mut p = [0.0; 3];
        for (a, v) in [(self.x, q.x), (self.y(), q.y), (self.z, q.z)] {
            let (i, s) = a.parts();
            if let Some(slot) = p.get_mut(i) {
                *slot = if s > 0.0 { v } else { -v };
            }
        }
        DVec3::from_array(p)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use glam::dvec3;

    #[test]
    fn flipped_puts_the_underside_up() {
        let o = Orientation::default().flipped();
        assert!(o.check().is_ok());
        let q = o.apply(dvec3(1.0, 2.0, 3.0));
        assert_eq!(q, dvec3(1.0, -2.0, -3.0));
    }

    #[test]
    fn orientations_read_and_write_as_signed_axes() {
        let o = Orientation {
            z: Axis::NegZ,
            x: Axis::PosY,
        };
        let text = toml::to_string(&o).unwrap();
        assert_eq!(text, "z = \"-z\"\nx = \"+y\"\n");
        assert_eq!(toml::from_str::<Orientation>(&text).unwrap(), o);
    }
}
