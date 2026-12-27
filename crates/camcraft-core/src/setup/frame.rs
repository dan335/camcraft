//! How a setup holds the part: its orientation on the table, and where its work
//! zero is.
//!
//! Models are drawn in their own (design) coordinates. A setup turns them so that
//! a chosen model direction points up the spindle ([`Orientation`]), then
//! measures everything from its work zero. Everything past that point (strategies, the linker, the post)
//! works in the setup frame and never sees a rotation.
//!
//! A model laid on a sheet stands once for each copy of it: its body is turned
//! about Z and moved, in model coordinates, before the setup turns it
//! ([`Frame::to_setup_as`]). A model off a sheet stands once, where it is, and
//! its stand does nothing at all.

use camcraft_geom::axis_turn::AxisTurn;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_job::stand::Stand;
use glam::{DMat4, DVec2, DVec3, DVec4};

/// A setup's frame: model coordinates turned by `orientation`, then measured from
/// `origin` (a point in the turned coordinates).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// How the part sits.
    pub orientation: Orientation,
    /// The work zero, in turned model coordinates.
    pub origin: DVec3,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            orientation: Orientation::default(),
            origin: DVec3::ZERO,
        }
    }
}

impl Frame {
    /// A model point in the setup frame.
    pub fn to_setup(&self, p: DVec3) -> DVec3 {
        self.orientation.apply(p) - self.origin
    }

    /// A setup point in model coordinates.
    pub fn to_model(&self, q: DVec3) -> DVec3 {
        self.orientation.inverse(q + self.origin)
    }

    /// A point of a model's body in the setup frame, where the copy standing
    /// at `stand` has it: the stand first, then [`to_setup`](Self::to_setup).
    /// For a copy standing where it is, exactly [`to_setup`](Self::to_setup).
    pub fn to_setup_as(&self, stand: &Stand, p: DVec3) -> DVec3 {
        self.to_setup(stand.point(p))
    }

    /// A direction `v` in the model's XY, a unit vector, as it lies in the
    /// setup's level: turned as the setup turns the part, where the setup
    /// looks down on the model's XY from above or below; none where it looks
    /// at a side, and the direction stands upright.
    pub fn level(&self, v: DVec2) -> Option<DVec2> {
        matches!(self.orientation.z, Axis::PosZ | Axis::NegZ)
            .then(|| self.orientation.apply(v.extend(0.0)).truncate())
    }

    /// A direction of a model's body in the setup frame, as the copy standing
    /// at `stand` has it: turned, never moved.
    pub fn direction_to_setup_as(&self, stand: &Stand, v: DVec3) -> DVec3 {
        self.orientation.apply(stand.direction(v))
    }

    /// The point of a model's body that the copy standing at `stand` has at
    /// setup point `q`: [`to_setup_as`](Self::to_setup_as) undone.
    pub fn to_model_as(&self, stand: &Stand, q: DVec3) -> DVec3 {
        stand.undo_point(self.to_model(q))
    }

    /// [`to_setup`](Self::to_setup) as a matrix, for drawing.
    pub fn matrix(&self) -> DMat4 {
        let o = self.orientation;
        let row = |a: Axis| a.vector();
        let (x, y, z) = (row(o.x), row(o.y()), row(o.z));
        // Rows are the setup axes; columns are what glam stores.
        DMat4::from_cols(
            DVec4::new(x.x, y.x, z.x, 0.0),
            DVec4::new(x.y, y.y, z.y, 0.0),
            DVec4::new(x.z, y.z, z.z, 0.0),
            (-self.origin).extend(1.0),
        )
    }
}

/// The turn and shift that take a point of the setup whose frame is `from`
/// into the frame of the setup `to`, as `to.to_setup(from.to_model(p))`
/// does: for the material one setup carries into the next
/// (`camcraft_sim::stock::Stock::carried`). Each later coordinate is an
/// earlier one, swapped and perhaps negated, and one add.
pub fn between(from: &Frame, to: &Frame) -> AxisTurn {
    let (f, t) = (from.orientation, to.orientation);
    let earlier = [f.x, f.y(), f.z].map(Axis::parts);
    let mut axis = [0, 1, 2];
    let mut sign = [1.0; 3];
    for (k, later) in [t.x, t.y(), t.z].into_iter().enumerate() {
        // The later coordinate `k` is `s` times model coordinate `m`, which
        // is the earlier coordinate `j` times its own sign.
        let (m, s) = later.parts();
        let Some((j, sj)) = (0..3)
            .zip(earlier)
            .find_map(|(j, (i, sj))| (i == m).then_some((j, sj)))
        else {
            continue;
        };
        if let (Some(a), Some(g)) = (axis.get_mut(k), sign.get_mut(k)) {
            *a = j;
            *g = s * sj;
        }
    }
    let o = from.origin.to_array();
    let shift = DVec3::from_array(std::array::from_fn(|k| {
        let (a, g) = (
            axis.get(k).copied().unwrap_or(k),
            sign.get(k).copied().unwrap_or(1.0),
        );
        g * o.get(a).copied().unwrap_or(0.0) - to.origin.to_array().get(k).copied().unwrap_or(0.0)
    }));
    AxisTurn { axis, sign, shift }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use glam::dvec3;

    #[test]
    fn between_two_frames_is_one_frame_then_the_other() {
        let frames = |origin: DVec3| -> Vec<Frame> {
            all()
                .into_iter()
                .map(|orientation| Frame {
                    orientation,
                    origin,
                })
                .collect()
        };
        // In halves and quarters every sum is exact, so the two agree to the
        // bit; otherwise within a rounding.
        for (from_origin, to_origin, p, exact) in [
            (
                dvec3(0.5, -2.0, 4.0),
                dvec3(12.25, -3.125, 7.75),
                dvec3(1.25, -7.5, 3.0625),
                true,
            ),
            (
                dvec3(0.1, 13.7, -2.3),
                dvec3(-41.9, 0.3, 6.6),
                dvec3(17.31, -2.9, 8.07),
                false,
            ),
        ] {
            let mut pairs = 0;
            for from in frames(from_origin) {
                for to in frames(to_origin) {
                    let turn = between(&from, &to);
                    assert!(turn.is_turn(), "{from:?} to {to:?}");
                    let want = to.to_setup(from.to_model(p));
                    let got = turn.apply(p);
                    if exact {
                        assert_eq!(got, want, "{from:?} to {to:?}");
                    } else {
                        assert!(
                            (got - want).abs().max_element() < 1.0e-12,
                            "{from:?} to {to:?}"
                        );
                    }
                    assert_eq!(
                        turn.upright(),
                        from.orientation.z.parts().0 == to.orientation.z.parts().0
                    );
                    pairs += 1;
                }
            }
            assert_eq!(pairs, 24 * 24);
        }
        // A frame into itself moves nothing.
        let f = frames(dvec3(0.1, 13.7, -2.3)).get(5).copied().unwrap();
        assert_eq!(
            between(&f, &f).apply(dvec3(3.3, -1.1, 0.7)),
            dvec3(3.3, -1.1, 0.7)
        );
    }

    fn all() -> Vec<Orientation> {
        let mut out = Vec::new();
        for z in Axis::ALL {
            for x in Axis::ALL {
                let o = Orientation { z, x };
                if o.check().is_ok() {
                    out.push(o);
                }
            }
        }
        out
    }

    #[test]
    fn there_are_24_proper_orientations() {
        let all = all();
        assert_eq!(all.len(), 24);
        for o in all {
            let m = Frame {
                orientation: o,
                origin: DVec3::ZERO,
            }
            .matrix();
            assert_eq!(m.determinant(), 1.0, "{o:?} is not a rotation");
        }
    }

    #[test]
    fn apply_matches_the_matrix_and_inverse_undoes_it() {
        let p = dvec3(1.25, -7.5, 3.0625);
        for o in all() {
            let f = Frame {
                orientation: o,
                origin: dvec3(0.5, -2.0, 4.0),
            };
            let q = f.to_setup(p);
            assert_eq!(f.matrix().transform_point3(p), q, "{o:?}");
            assert_eq!(f.to_model(q), p, "{o:?}");
        }
    }
}
