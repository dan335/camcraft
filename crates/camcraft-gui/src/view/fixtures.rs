//! What is drawn of a setup's fixtures besides their solid shapes: how near
//! any move may come to each, as an outline round it, and the outline of a
//! box or a cylinder about its middle, for showing where a click would stand
//! it.
//!
//! The clearance is drawn at the fixture's top, round its footprint seen from
//! above grown by its clearance: the footprint is the convex hull of its
//! mesh, so a box's and a cylinder's are their own, and a model's is the
//! outline that wraps it, which may take in a hollow its true shape leaves
//! open. It is a drawing: what keeps moves clear goes by the mesh itself
//! ([decision 0080]).
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use camcraft_core::job::{FixtureDef, FixtureShape};
use camcraft_core::setup::PlacedFixture;
use camcraft_geom::mesh::TriMesh;
use glam::{DVec2, DVec3};

/// How far round a corner each straight piece of a grown outline turns, in
/// radians: ten degrees, round enough to read as round.
const STEP: f64 = std::f64::consts::PI / 18.0;

/// How many sides a cylinder's outline is drawn with, about its middle.
const ROUND: u32 = 48;

/// The lines of each fixture's clearance, a closed outline each, in the
/// setup's frame.
pub fn clearance_lines(fixtures: &[PlacedFixture]) -> Vec<(DVec3, DVec3)> {
    let mut out = Vec::new();
    for f in fixtures {
        let Some((hull, top)) = footprint(&f.mesh) else {
            continue;
        };
        let ring = grown(&hull, f.clearance);
        out.extend(closed(&ring, top));
    }
    out
}

/// `ring`, a closed outline seen from above, as lines at height `z`.
pub fn closed(ring: &[DVec2], z: f64) -> impl Iterator<Item = (DVec3, DVec3)> + '_ {
    let next = ring.iter().cycle().skip(1);
    ring.iter()
        .zip(next)
        .take(if ring.len() > 1 { ring.len() } else { 0 })
        .map(move |(a, b)| (a.extend(z), b.extend(z)))
}

/// `mesh` seen from above: the convex hull of its corners, anticlockwise, and
/// how high its top is. `None` for no corners.
pub fn footprint(mesh: &TriMesh) -> Option<(Vec<DVec2>, f64)> {
    let corners = mesh.vertices();
    let top = corners
        .iter()
        .map(|p| p.z)
        .fold(f64::NEG_INFINITY, f64::max);
    if !top.is_finite() {
        return None;
    }
    Some((hull(corners.iter().map(|p| p.truncate()).collect()), top))
}

/// The outline of a box or a cylinder seen from above, about its middle,
/// anticlockwise: a box's four corners, turned by its angle, or a cylinder's
/// circle. `None` for a model, which stands where its own transform puts it.
pub fn outline_about_middle(f: &FixtureDef) -> Option<Vec<DVec2>> {
    match &f.shape {
        FixtureShape::Box { size, angle, .. } => {
            let [sx, sy] = size.map(|s| s * 0.5);
            let turn = DVec2::from_angle(angle.to_radians());
            Some(
                [(-sx, -sy), (sx, -sy), (sx, sy), (-sx, sy)]
                    .map(|(x, y)| turn.rotate(DVec2::new(x, y)))
                    .to_vec(),
            )
        }
        FixtureShape::Cylinder { diameter, .. } => {
            let r = diameter * 0.5;
            Some(
                (0..ROUND)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / f64::from(ROUND);
                        DVec2::from_angle(a) * r
                    })
                    .collect(),
            )
        }
        FixtureShape::Model { .. } => None,
    }
}

/// The convex hull of `points`, anticlockwise from the lowest leftmost,
/// without points on its sides. Fewer than three distinct points, or all in a
/// line, are given back as they lie.
pub fn hull(mut points: Vec<DVec2>) -> Vec<DVec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut lower: Vec<DVec2> = Vec::new();
    for &p in &points {
        while let [.., o, a] = lower[..] {
            if turn(o, a, p) > 0.0 {
                break;
            }
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<DVec2> = Vec::new();
    for &p in points.iter().rev() {
        while let [.., o, a] = upper[..] {
            if turn(o, a, p) > 0.0 {
                break;
            }
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    if lower.len() < 3 { points } else { lower }
}

/// `ring`, a convex outline anticlockwise, grown outward by `by`, round at
/// its corners: every point of it `by` from the ring. As it is for `by` not
/// above zero, or a ring of fewer than three corners.
pub fn grown(ring: &[DVec2], by: f64) -> Vec<DVec2> {
    let n = ring.len();
    if n < 3 || by <= 0.0 || !by.is_finite() {
        return ring.to_vec();
    }
    // The outward normal of the side from `a` to `b`, anticlockwise.
    let out = |a: DVec2, b: DVec2| {
        let d = (b - a).normalize_or_zero();
        DVec2::new(d.y, -d.x)
    };
    let mut grown = Vec::new();
    // Each corner with the one before it and the one after, round the ring.
    let before = ring.iter().cycle().skip(n - 1);
    let after = ring.iter().cycle().skip(1);
    for ((&p, &before), &after) in ring.iter().zip(before).zip(after) {
        let from = out(before, p).to_angle();
        let mut sweep = out(p, after).to_angle() - from;
        if sweep < 0.0 {
            sweep += std::f64::consts::TAU;
        }
        // A whole number of pieces, at least one; the sweep is under a turn.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pieces = (sweep / STEP).ceil().max(1.0) as u32;
        for k in 0..=pieces {
            let a = from + sweep * f64::from(k) / f64::from(pieces);
            grown.push(p + DVec2::from_angle(a) * by);
        }
    }
    grown
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use camcraft_core::job::{FixturePlace, Height, HeightRef};

    /// The hull of a square with a point inside and one on a side is its four
    /// corners, anticlockwise.
    #[test]
    fn a_hull_is_the_corners_round() {
        let h = hull(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(1.0, 0.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(0.0, 2.0),
        ]);
        assert_eq!(
            h,
            [
                DVec2::new(0.0, 0.0),
                DVec2::new(2.0, 0.0),
                DVec2::new(2.0, 2.0),
                DVec2::new(0.0, 2.0)
            ]
        );
    }

    /// Grown, every point of a square's outline is the clearance from the
    /// square, its sides moved out and its corners round.
    #[test]
    fn a_grown_outline_keeps_its_distance() {
        let square = [
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 10.0),
            DVec2::new(0.0, 10.0),
        ];
        let ring = grown(&square, 5.0);
        assert!(ring.len() > 8, "round at the corners");
        for p in &ring {
            let q = p.clamp(DVec2::ZERO, DVec2::splat(10.0));
            assert!((p.distance(q) - 5.0).abs() < 1e-9, "{p}");
        }
        assert_eq!(grown(&square, 0.0), square);
    }

    /// A box's outline about its middle is its size, turned by its angle; a
    /// model has none.
    #[test]
    fn a_box_outline_is_turned_about_its_middle() {
        let place = FixturePlace::Center {};
        let top = Height {
            reference: HeightRef::StockTop,
            offset: 10.0,
        };
        let f = FixtureDef {
            name: "clamp".into(),
            shape: FixtureShape::Box {
                size: [40.0, 20.0],
                angle: 90.0,
                x: place,
                y: place,
                top,
            },
            clearance: 5.0,
        };
        let o = outline_about_middle(&f).unwrap();
        // Turned a quarter, its 40 runs along Y.
        assert!(
            (o[0] - DVec2::new(10.0, -20.0)).length() < 1e-9,
            "{:?}",
            o[0]
        );
        let model = FixtureDef {
            shape: FixtureShape::Model {
                model: "vise".into(),
            },
            ..f
        };
        assert_eq!(outline_about_middle(&model), None);
    }
}
