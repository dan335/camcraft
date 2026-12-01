//! Where and how the tool touches the part: the point of a triangle it
//! touches, which of the triangle's face, edges and corners that is, whether
//! the tool rests on it or only meets it with its upright side, and the
//! normal of the surface the tool's tip moves on there.
//!
//! # The normal
//!
//! The tool at tip `p` meets a triangle `T` exactly where `p` is in
//! `T ⊕ (−K)`, a convex set: the places the tip can be with the tool touching.
//! The normal of a contact is that set's outward normal at `p`, a unit vector
//! pointing away from the part: the plane the tool and the part both lie
//! against there. Where either is smooth at the point of contact, that plane
//! is unique:
//!
//! - on a triangle's face, the face's own normal;
//! - where the tool's surface is smooth, the tool's own normal at the contact:
//!   with `h` its profile, the height of its surface at `d` from its axis, and
//!   `u` the way from its axis to the contact seen from above,
//!   `(−h′(d) u, 1)` made a unit, and `(−u, 0)` where the profile stands
//!   upright.
//!
//! Where both are sharp, the plane is the one **nearest level** of those both
//! lie against, the least slope of the set's normals there, and so a limit of
//! the smooth cases round it:
//!
//! - a crease circle of the tool (a flat mill's rim, a cone's tip circle or
//!   the top of its flank) on an edge: the set there is a circle swept along a
//!   line, which is smooth, so the normal is square to both, the edge's
//!   direction crossed with the circle's; where those are one direction, a
//!   level edge tangent to the circle, the slope of the tool's face just
//!   inside the crease, the side where it goes on touching;
//! - a crease circle on a corner: the slope of the tool's face just inside it,
//!   as above;
//! - a sharp cone's tip on an edge: up, made square to the edge; on a corner,
//!   straight up.
//!
//! A flat mill's rim on a level edge tangent to it is so level, as the tool
//! rests on the edge by its flat face just inside.

use glam::{DVec2, DVec3, dvec3};

use crate::cutter::dropcutter::DropTest;

/// Which part of a triangle is touched: its face, an edge, from corner `k`
/// to the next, or corner `k`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// Inside the triangle.
    Facet,
    /// On the edge from corner `k` to corner `k + 1` (mod 3), between them.
    Edge(u8),
    /// At corner `k`.
    Corner(u8),
}

/// How the tool touches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// It rests on the part by its profile, the part holding it up: what a
    /// drop finds.
    Rests,
    /// Its upright side meets the part, which only stops it going sideways:
    /// where it comes against the part from the side, at its full radius.
    /// Against an upright face that is along a line, not at a point: the
    /// contact is the low end of the line, and it runs up to `up_to`.
    Side {
        /// The top of the line of contact, where it is one; the contact's
        /// own height where it is a point.
        up_to: f64,
    },
}

/// How a tool touches one triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// The height of the tool's tip.
    pub z: f64,
    /// The point of the triangle touched.
    pub at: DVec3,
    /// Which part of the triangle that is.
    pub feature: Feature,
    /// Whether the tool rests on it or meets it with its side.
    pub kind: Kind,
    /// The normal of the surface the tip moves on there, a unit vector
    /// pointing away from the part (the module's docs).
    pub normal: DVec3,
}

/// A triangle touched, and how.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Holder {
    /// The group of the part's faces it is in: the first, on a whole part.
    pub group: usize,
    /// Whether that group is machined.
    pub machined: bool,
    /// The triangle, by its index in its group's mesh.
    pub triangle: u32,
    /// How it is touched.
    pub contact: Contact,
}

/// Where a tool dropped onto the part comes to rest, and what holds it there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resting {
    /// The height of the tool's tip.
    pub z: f64,
    /// A triangle that holds it there.
    pub by: Holder,
    /// Another that holds it there to rounding, touched somewhere else: the
    /// tool held twice, in a crease. `None` where every triangle that holds it
    /// touches it at one place.
    pub crease: Option<Holder>,
}

/// How far apart two contacts must be to be two places, in millimetres.
pub const APART: f64 = 1e-7;

/// The normal of a contact where `tool`, its axis at `c`, rests on `tri`
/// at `at`, by `feature` (the module's docs).
pub(crate) fn resting_normal(
    tool: &(impl DropTest + ?Sized),
    c: DVec2,
    at: DVec3,
    feature: Feature,
    tri: &[DVec3; 3],
) -> DVec3 {
    let [a, b, cc] = *tri;
    if feature == Feature::Facet
        && let Some(n) = (b - a).cross(cc - a).try_normalize()
    {
        return if n.z < 0.0 { -n } else { n };
    }
    let edge = match feature {
        Feature::Edge(k) => {
            let (p, q) = match k {
                0 => (a, b),
                1 => (b, cc),
                _ => (cc, a),
            };
            (q - p).try_normalize()
        }
        _ => None,
    };
    let off = at.truncate() - c;
    let d = off.length();
    let (inside, outside) = tool.slopes(d);
    if d <= 1e-12 * (1.0 + tool.max_radius()) {
        // Under the axis: a flat end is level there; a sharp tip is up,
        // made square to an edge it is on.
        if outside == 0.0 {
            return DVec3::Z;
        }
        return edge
            .and_then(|e| (DVec3::Z - e * e.z).try_normalize())
            .unwrap_or(DVec3::Z);
    }
    let u = off / d;
    let lean = |g: f64| {
        if g.is_finite() {
            (-u * g).extend(1.0).normalize()
        } else {
            (-u).extend(0.0)
        }
    };
    // Equal, or both upright.
    let smooth = inside.total_cmp(&outside).is_eq()
        || (outside - inside).abs() <= 1e-12 * (1.0 + inside.abs());
    if smooth {
        return lean(inside);
    }
    // A crease circle of the tool, on an edge: square to both.
    if let Some(e) = edge
        && let Some(n) = e.cross(dvec3(-u.y, u.x, 0.0)).try_normalize()
    {
        let n = if n.z < 0.0 || (n.z == 0.0 && n.truncate().dot(u) > 0.0) {
            -n
        } else {
            n
        };
        // Its slope, which a true contact keeps between the tool's two.
        let slope = if n.z > 0.0 {
            -n.truncate().dot(u) / n.z
        } else {
            f64::INFINITY
        };
        if slope >= inside - 1e-9 && slope <= outside + 1e-9 {
            return n;
        }
        return lean(slope.clamp(inside, outside));
    }
    lean(inside)
}

/// How `tool`, its axis at `c` and its tip at `z`, meets `tri` from the side,
/// come against it at its full radius ([`Kind::Side`]): the point of the
/// triangle nearest its axis seen from above, as low as the tool's upright
/// side reaches on it; the normal level, from there towards the axis.
pub(crate) fn side_contact(
    tool: &(impl DropTest + ?Sized),
    c: DVec2,
    z: f64,
    tri: &[DVec3; 3],
) -> Contact {
    let [a, b, cc] = *tri;
    let corners = [a, b, cc];
    let edges = [(a, b), (b, cc), (cc, a)];
    // The nearest point seen from above.
    let q = edges
        .iter()
        .map(|&(p, r)| nearest_on(c, (p.truncate(), r.truncate())))
        .min_by(|x, y| x.distance(c).total_cmp(&y.distance(c)))
        .unwrap_or(c);
    // The triangle over it: a point, or on an upright face a line.
    let near = 1e-9 * (1.0 + q.length());
    let mut heights: Vec<f64> = Vec::with_capacity(4);
    for &(p, r) in &edges {
        let e = (r - p).truncate();
        let len2 = e.length_squared();
        if len2 <= near * near {
            if p.truncate().distance(q) <= near {
                heights.extend([p.z, r.z]);
            }
            continue;
        }
        let s = (q - p.truncate()).dot(e) / len2;
        if (-1e-12..=1.0 + 1e-12).contains(&s) && (p.truncate() + e * s).distance(q) <= near {
            heights.push(p.z + (r.z - p.z) * s.clamp(0.0, 1.0));
        }
    }
    if heights.is_empty() {
        let nearest = corners
            .iter()
            .min_by(|x, y| {
                x.truncate()
                    .distance(q)
                    .total_cmp(&y.truncate().distance(q))
            })
            .map_or(z, |v| v.z);
        heights.push(nearest);
    }
    let lo = heights.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Where the tool's upright side starts: its profile at its full radius.
    let side = z - tool.above_contact() + tool.height_at(tool.max_radius()).unwrap_or(0.0);
    let at = q.extend(side.clamp(lo, hi));
    Contact {
        z,
        at,
        feature: feature_of(at, tri),
        kind: Kind::Side { up_to: hi },
        normal: (c - q).try_normalize().map_or(DVec3::Z, |n| n.extend(0.0)),
    }
}

/// The point of the segment from `p` to `r` nearest `c`.
fn nearest_on(c: DVec2, (p, r): (DVec2, DVec2)) -> DVec2 {
    let e = r - p;
    let len2 = e.length_squared();
    if len2 <= 0.0 {
        return p;
    }
    p + e * ((c - p).dot(e) / len2).clamp(0.0, 1.0)
}

/// Which part of `tri` the point `at` of it is, to rounding at the
/// triangle's scale.
pub(crate) fn feature_of(at: DVec3, tri: &[DVec3; 3]) -> Feature {
    let [a, b, c] = *tri;
    let size = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let near = 1e-9 * (1.0 + at.length() + size);
    for (k, v) in tri.iter().enumerate() {
        if at.distance(*v) <= near {
            return Feature::Corner(u8::try_from(k).unwrap_or(0));
        }
    }
    for (k, (p, r)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
        let e = r - p;
        let len2 = e.length_squared();
        if len2 > 0.0 {
            let s = ((at - p).dot(e) / len2).clamp(0.0, 1.0);
            if (p + e * s).distance(at) <= near {
                return Feature::Edge(u8::try_from(k).unwrap_or(0));
            }
        }
    }
    Feature::Facet
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
