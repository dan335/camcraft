//! Turning a part so that one of its faces is up: the rotation that brings
//! the face's outward normal to +Z, as a part's [`Transform`] holds it, and
//! where the part then goes so that it stays where it was.
//!
//! A part's rotation is about its layout's X, then Y, then Z, about its
//! file's origin. The normal is brought into the XZ plane by a turn about X,
//! then up by a turn about Y, and no turn about Z is made: one is never
//! needed. A direction along an axis comes out in whole quarter turns,
//! exactly.
//!
//! The rotation is about the file's origin, so a part far from it would swing
//! away: the part is moved so that the centre of its box keeps its X and Y,
//! and its lowest point its height.

use glam::{DAffine3, DVec3};

use super::Transform;

/// A part of a unit direction this small is none: a normal along an axis read
/// from a file or fitted to triangles is that far off it, and turns that far
/// would leave a model a hair off square.
const NONE: f64 = 1e-9;

/// An angle this close to a whole number of degrees, in degrees, is that
/// number: what is left of one worked out through sines.
const WHOLE: f64 = 1e-9;

/// The rotation, in degrees about the layout's X, then Y, then Z, as
/// [`Transform::rotation`] holds it, that turns direction `normal` straight
/// up; its turn about Z is none. `None` for a direction of no length, or not
/// finite.
pub fn rotation_up(normal: DVec3) -> Option<[f64; 3]> {
    let n = normal.try_normalize()?;
    let n = DVec3::from_array(n.to_array().map(|c| if c.abs() < NONE { 0.0 } else { c }))
        .try_normalize()?;
    let x = n.y.atan2(n.z);
    let y = (-n.x).atan2(n.y.hypot(n.z));
    Some([tidy(x.to_degrees()), tidy(y.to_degrees()), 0.0])
}

/// `degrees` as a person would write it: a whole number where it is within
/// [`WHOLE`] of one, never `-0`, and a half turn as `180`, not `-180`.
fn tidy(degrees: f64) -> f64 {
    let whole = degrees.round();
    let d = if (degrees - whole).abs() < WHOLE {
        whole
    } else {
        degrees
    };
    // An angle from `atan2` is a half turn at least, and a half turn either
    // way is the same; adding nought makes `-0` nought.
    if d <= -180.0 { 180.0 } else { d + 0.0 }
}

/// Transform `t` turned so that direction `normal`, in the model's file's
/// coordinates, points up, scaled as `t` scales it; `None` where `normal` is
/// no direction. Where `placed`, the part has a position of its own, and is
/// moved so that it stays where it was: the centre of the box round `points`,
/// the file's points, keeps its X and Y, and the lowest of them its height. On
/// a sheet, which places its parts, it is not moved.
pub fn turned_up(
    t: &Transform,
    normal: DVec3,
    points: &[DVec3],
    placed: bool,
) -> Option<Transform> {
    // A normal goes as the inverse of a scale goes: a face of a box stretched
    // along X leans less towards X.
    let n = normal / DVec3::from_array(t.scale);
    let rotation = rotation_up(n)?;
    let mut out = Transform { rotation, ..*t };
    if placed {
        let (lo, hi) = bounds(t.matrix(), points)?;
        let unmoved = Transform {
            position: [0.0; 3],
            ..out
        };
        let (new_lo, new_hi) = bounds(unmoved.matrix(), points)?;
        let centre = |lo: DVec3, hi: DVec3| (lo + hi) / 2.0;
        let (was, now) = (centre(lo, hi), centre(new_lo, new_hi));
        out.position = [was.x - now.x, was.y - now.y, lo.z - new_lo.z].map(nanometres);
    }
    Some(out)
}

/// `mm` to the nearest millionth of a millimetre: what is left of a sum of
/// coordinates moved and moved back is not a distance.
fn nanometres(mm: f64) -> f64 {
    let n = (mm * 1e6).round() / 1e6;
    if n == 0.0 { 0.0 } else { n }
}

/// The box round `points` moved by `m`; `None` for no points.
fn bounds(m: DAffine3, points: &[DVec3]) -> Option<(DVec3, DVec3)> {
    let mut placed = points.iter().map(|&p| m.transform_point3(p));
    let first = placed.next()?;
    Some(placed.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
