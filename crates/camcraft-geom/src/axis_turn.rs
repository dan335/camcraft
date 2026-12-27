//! A turn in space that takes each axis onto an axis, and a shift: how one
//! setup's frame stands in another's, where the part is turned over, stood on
//! a side or turned on the table by quarters. Each coordinate is another with
//! its sign and a shift, so nothing is rounded but the shift. A turn about Z
//! by any angle is [`crate::turn::Turn`].

use glam::DVec3;

/// An axis-aligned turn and a shift, from an earlier setup's frame into a later
/// one's: the later coordinate `i` is `sign[i]` times the earlier coordinate
/// `axis[i]`, plus `shift[i]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisTurn {
    /// The earlier axis each later axis is.
    pub axis: [usize; 3],
    /// Which way along it: `1.0` or `-1.0`.
    pub sign: [f64; 3],
    /// Where the earlier origin is in the later frame.
    pub shift: DVec3,
}

impl AxisTurn {
    /// The turn and shift that leave everything where it is.
    pub const NONE: Self = Self {
        axis: [0, 1, 2],
        sign: [1.0; 3],
        shift: DVec3::ZERO,
    };

    /// Every one of the 24 turns that keep a solid as it is (no mirror), with
    /// `shift`.
    pub fn all(shift: DVec3) -> Vec<Self> {
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut out = Vec::new();
        for axis in perms {
            for s in 0..8_u32 {
                let sign = [0, 1, 2].map(|k| if s >> k & 1 == 1 { -1.0 } else { 1.0 });
                let t = Self { axis, sign, shift };
                if t.is_turn() {
                    out.push(t);
                }
            }
        }
        out
    }

    /// Whether it is a turn: the axes each once, each sign one way or the
    /// other, and no mirror.
    pub fn is_turn(&self) -> bool {
        let mut seen = [false; 3];
        for &a in &self.axis {
            match seen.get_mut(a) {
                Some(s) if !*s => *s = true,
                _ => return false,
            }
        }
        if self
            .sign
            .iter()
            .any(|s| s.abs().to_bits() != 1.0_f64.to_bits())
        {
            return false;
        }
        // The permutation's parity times the signs.
        let [a, b, c] = self.axis;
        let inversions = usize::from(a > b) + usize::from(a > c) + usize::from(b > c);
        let parity = if inversions % 2 == 0 { 1.0 } else { -1.0 };
        parity * self.sign.iter().product::<f64>() > 0.0
    }

    /// Whether the later Z is along the earlier Z, either way: a flip, or the
    /// part turned on the table, rather than stood on a side.
    pub fn upright(&self) -> bool {
        self.at(2).0 == 2
    }

    /// Earlier point `p` in the later frame.
    pub fn apply(&self, p: DVec3) -> DVec3 {
        let p = p.to_array();
        DVec3::from_array(
            [0, 1, 2].map(|i| self.forth(i, p.get(self.at(i).0).copied().unwrap_or(0.0))),
        )
    }

    /// Later coordinate `i` at `q`, as the earlier coordinate it is.
    pub fn back(&self, i: usize, q: f64) -> f64 {
        let (_, s) = self.at(i);
        s * (q - self.shift.to_array().get(i).copied().unwrap_or(0.0))
    }

    /// Earlier coordinate `e` along the earlier axis later axis `i` is, in the
    /// later frame.
    pub fn forth(&self, i: usize, e: f64) -> f64 {
        let (_, s) = self.at(i);
        s * e + self.shift.to_array().get(i).copied().unwrap_or(0.0)
    }

    /// The earlier axis later axis `i` is, and which way.
    pub fn at(&self, i: usize) -> (usize, f64) {
        (
            self.axis.get(i).copied().unwrap_or(i),
            self.sign.get(i).copied().unwrap_or(1.0),
        )
    }
}
