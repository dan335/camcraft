//! The separate parts of a setup, seen from above, so a crossing from one to
//! another is known for what it is.
//!
//! Why a crossing between parts lifts to the retract height is in
//! `docs/decisions/0006-2d-linking-and-arcs.md`.

use camcraft_geom::contour::Region;
use camcraft_geom::mesh::distance_to_segment;
use glam::{DVec2, DVec3};

use super::Clearance;
use crate::path::toolpath::{FeedKind, Move};

/// The separate parts of a setup: the connected pieces of its part's shadow
/// from above. Copies of a model on a sheet, two models side by side, or one
/// model of several solids apart are each a part; a part with pockets, holes
/// or bosses is one. Every place belongs to the part nearest it, seen from
/// above, the first of two as near: over a part, that part; between two, the
/// nearer.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    /// Each part's shadow, and the box round it.
    pieces: Vec<(Region, (DVec2, DVec2))>,
}

impl Parts {
    /// The parts whose shadows from above are `area`'s connected pieces.
    pub fn of(area: &Region) -> Self {
        let pieces = area
            .pieces()
            .into_iter()
            .filter_map(|piece| {
                let bounds = piece.bounds()?;
                Some((piece, bounds))
            })
            .collect();
        Self { pieces }
    }

    /// The parts that are `pieces`, each as it is, whether or not they meet:
    /// the groups of a setup's blocks apart, each the box round its blocks.
    pub fn of_pieces(pieces: Vec<Region>) -> Self {
        let pieces = pieces
            .into_iter()
            .filter_map(|piece| {
                let bounds = piece.bounds()?;
                Some((piece, bounds))
            })
            .collect();
        Self { pieces }
    }

    /// How many parts there are.
    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// The part `p` belongs to, by its place among them: the one nearest it,
    /// seen from above, the first of two as near; none where there are none.
    pub fn nearest(&self, p: DVec2) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (k, (region, (lo, hi))) in self.pieces.iter().enumerate() {
            // No nearer than its box: one farther than the nearest yet is
            // not looked at.
            let outside = (*lo - p).max(p - *hi).max(DVec2::ZERO);
            if best.is_some_and(|(_, d)| outside.length() >= d) {
                continue;
            }
            let d = if region.contains(p) {
                0.0
            } else {
                region
                    .rings()
                    .iter()
                    .flat_map(|r| r.edges())
                    .map(|(a, b)| distance_to_segment(p, a, b))
                    .fold(f64::INFINITY, f64::min)
            };
            if best.is_none_or(|(_, nearest)| d < nearest) {
                best = Some((k, d));
            }
        }
        best.map(|(k, _)| k)
    }

    /// Whether going from `from` to `to` goes from one part to another.
    pub fn apart(&self, from: DVec2, to: DVec2) -> bool {
        self.pieces.len() > 1 && self.nearest(from) != self.nearest(to)
    }
}

/// A clearance that crosses from one part of the setup to another no lower
/// than the retract height, and says such a crossing is between parts, so it
/// is never made staying down ([`Clearance::apart`]); within one part, as
/// `inner` says.
#[derive(Debug, Clone, Copy)]
pub struct BetweenParts<'a, C> {
    /// How high to cross within one part.
    pub inner: &'a C,
    /// The setup's parts.
    pub parts: &'a Parts,
    /// The retract height, the least a crossing between parts goes at.
    pub retract: f64,
}

impl<C: Clearance> Clearance for BetweenParts<'_, C> {
    fn safe_z(&self, from: DVec2, to: DVec2, tool_radius: f64) -> f64 {
        let z = self.inner.safe_z(from, to, tool_radius);
        if self.parts.apart(from, to) {
            z.max(self.retract)
        } else {
            z
        }
    }

    fn keeps_clear(&self, from: DVec3, way: &[DVec3]) -> bool {
        self.inner.keeps_clear(from, way)
    }

    fn keeps_off<F: FeedKind>(&self, from: DVec3, moves: &[Move<F>]) -> bool {
        self.inner.keeps_off(from, moves)
    }

    fn apart(&self, from: DVec2, to: DVec2) -> bool {
        self.parts.apart(from, to) || self.inner.apart(from, to)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::path::linker::ClearancePlane;
    use glam::dvec2;

    /// Two squares 10 across, 30 apart from centre to centre, and a third
    /// far off: three parts.
    fn three() -> Parts {
        let square = |c: DVec2| Region::rectangle(c - DVec2::splat(5.0), c + DVec2::splat(5.0));
        let rings: Vec<_> = [dvec2(0.0, 0.0), dvec2(30.0, 0.0), dvec2(0.0, 100.0)]
            .into_iter()
            .flat_map(|c| square(c).rings().to_vec())
            .collect();
        Parts::of(&Region::new(rings))
    }

    #[test]
    fn each_place_is_the_nearest_parts() {
        let parts = three();
        assert_eq!(parts.len(), 3);
        // Over each, and beside each, the nearest.
        let at = |x: f64, y: f64| parts.nearest(dvec2(x, y)).unwrap();
        let (a, b, c) = (at(0.0, 0.0), at(30.0, 0.0), at(0.0, 100.0));
        assert!(a != b && b != c && a != c);
        assert_eq!(at(31.0, 2.0), b);
        assert_eq!(at(14.0, 0.0), a);
        assert_eq!(at(16.0, 0.0), b);
        assert_eq!(at(-3.0, 90.0), c);
        // Halfway, the first of the two.
        assert_eq!(at(15.0, 0.0), a.min(b));
        assert!(parts.apart(dvec2(4.0, 0.0), dvec2(26.0, 0.0)));
        assert!(!parts.apart(dvec2(-8.0, -8.0), dvec2(8.0, 8.0)));
    }

    #[test]
    fn one_part_is_never_apart_from_itself() {
        let one = Parts::of(&Region::rectangle(dvec2(0.0, 0.0), dvec2(10.0, 10.0)));
        assert_eq!(one.len(), 1);
        assert!(!one.apart(dvec2(-50.0, 0.0), dvec2(60.0, 60.0)));
        assert!(!Parts::default().apart(dvec2(0.0, 0.0), dvec2(1.0, 0.0)));
    }

    #[test]
    fn between_parts_it_crosses_no_lower_than_the_retract_height() {
        let parts = three();
        let low = ClearancePlane::new(2.0).unwrap();
        let c = BetweenParts {
            inner: &low,
            parts: &parts,
            retract: 20.0,
        };
        assert_eq!(c.safe_z(dvec2(-4.0, 0.0), dvec2(4.0, 0.0), 1.0), 2.0);
        assert!(!c.apart(dvec2(-4.0, 0.0), dvec2(4.0, 0.0)));
        assert_eq!(c.safe_z(dvec2(4.0, 0.0), dvec2(26.0, 0.0), 1.0), 20.0);
        assert!(c.apart(dvec2(4.0, 0.0), dvec2(26.0, 0.0)));
    }
}
