//! What is drawn of a setup's fixtures besides their solid shapes: how near
//! any move may come to each, as an outline round it, and the outline of a
//! box or a cylinder about its middle, for showing where a click would stand
//! it.
//!
//! The clearance is drawn at the fixture's top, round its footprint seen from
//! above grown by its clearance
//! ([`PlacedFixture::clearance_outlines`], which `camcraft picture` draws
//! too): the footprint is the convex hull of each separate piece of its
//! mesh, so a box's and a cylinder's are their own, and each of a model's
//! pieces, a vise's jaw, has the outline that wraps it, which may take in a
//! hollow its true shape leaves open. It is a drawing: what keeps moves
//! clear goes by the mesh itself ([decision 0080]).
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use camcraft_core::fixtures::PlacedFixture;
use camcraft_core::job::{FixtureDef, FixtureShape};
use glam::{DVec2, DVec3};

/// How many sides a cylinder's outline is drawn with, about its middle.
const ROUND: u32 = 48;

/// The lines of each fixture's clearance, a closed outline each, in the
/// setup's frame.
pub fn clearance_lines(fixtures: &[PlacedFixture]) -> Vec<(DVec3, DVec3)> {
    let mut out = Vec::new();
    for (ring, top) in fixtures.iter().flat_map(PlacedFixture::clearance_outlines) {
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

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use camcraft_core::job::{FixturePlace, Height, HeightRef};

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
                transform: Default::default(),
            },
            ..f
        };
        assert_eq!(outline_about_middle(&model), None);
    }
}
