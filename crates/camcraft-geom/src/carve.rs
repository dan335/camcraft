//! A mesh with convex pieces of space carved out of it: what of its surface
//! lies outside every piece.
//!
//! A piece is the inside of a few planes, open above or not, with the box seen
//! from above that holds it. Each triangle the box of a piece reaches is cut
//! by that piece's planes, one at a time: what lies outside a plane is kept,
//! and what lies inside goes on to the next, so what is inside them all, the
//! piece's inside, is all that goes. Nothing is added where a piece takes the
//! surface away: the mesh carved has an opening there, bounded by what is
//! left standing round it.
//!
//! Triangles are cut in parallel, each on its own, and put back in order, so
//! the result does not depend on how many threads there are.

use glam::{DVec2, DVec3};
use rayon::prelude::*;

use crate::mesh::{MeshError, TriMesh};

/// How near a plane a corner counts as on it, in millimetres: on both sides.
const ON_PLANE: f64 = 1e-9;

/// The least area a piece of a triangle keeps to be kept, in square
/// millimetres: a sliver left by cutting on a plane through its corner.
const SLIVER: f64 = 1e-14;

/// A convex piece of space: where every plane has the point on its inside.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Each plane, `(n, d)`: the inside is where `n · p < d`.
    planes: Vec<(DVec3, f64)>,
    /// What holds it, seen from above: its lower and upper corners.
    within: (DVec2, DVec2),
}

impl Piece {
    /// The inside of `planes`, each `(n, d)` with the inside where
    /// `n · p < d`, held seen from above in `within`, its lower and upper
    /// corners. `within` is the caller's promise: no point outside it is
    /// inside the piece, and a triangle wholly outside it is not looked at.
    pub fn new(planes: Vec<(DVec3, f64)>, within: (DVec2, DVec2)) -> Self {
        Self { planes, within }
    }

    /// Whether `p` is inside it, by more than a hair.
    pub fn holds(&self, p: DVec3) -> bool {
        self.planes.iter().all(|&(n, d)| n.dot(p) < d - ON_PLANE)
    }

    /// Whether the box `lo` to `hi` seen from above meets what holds it.
    fn reaches(&self, lo: DVec2, hi: DVec2) -> bool {
        let (a, b) = self.within;
        lo.x <= b.x && hi.x >= a.x && lo.y <= b.y && hi.y >= a.y
    }
}

/// What of `mesh`'s surface lies outside every one of `pieces`, as a mesh.
/// A triangle no piece reaches is kept as it is; one cut is kept as the
/// triangles of what is left of it, each wound as it was.
pub fn carved(mesh: &TriMesh, pieces: &[Piece]) -> Result<TriMesh, MeshError> {
    if pieces.is_empty() {
        return Ok(mesh.clone());
    }
    let all = pieces.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(p.within.0), hi.max(p.within.1)),
    );
    let kept: Vec<Vec<[DVec3; 3]>> = (0..mesh.len())
        .into_par_iter()
        .map(|i| {
            let Some(t) = mesh.triangle(i) else {
                return Vec::new();
            };
            let lo = t[0].truncate().min(t[1].truncate()).min(t[2].truncate());
            let hi = t[0].truncate().max(t[1].truncate()).max(t[2].truncate());
            let outside_all = lo.x > all.1.x || hi.x < all.0.x || lo.y > all.1.y || hi.y < all.0.y;
            if outside_all {
                return vec![t];
            }
            let mut left: Vec<Vec<DVec3>> = vec![t.to_vec()];
            for piece in pieces.iter().filter(|p| p.reaches(lo, hi)) {
                left = left
                    .into_iter()
                    .flat_map(|polygon| outside(polygon, piece))
                    .collect();
                if left.is_empty() {
                    break;
                }
            }
            left.iter().flat_map(|p| fan(p)).collect()
        })
        .collect();
    let triangles: Vec<[DVec3; 3]> = kept.into_iter().flatten().collect();
    let mut vertices = Vec::with_capacity(triangles.len() * 3);
    let mut indices = Vec::with_capacity(triangles.len());
    for t in &triangles {
        let at = u32::try_from(vertices.len()).map_err(|_| MeshError::TooLarge {
            vertices: vertices.len(),
        })?;
        vertices.extend_from_slice(t);
        indices.push([at, at + 1, at + 2]);
    }
    TriMesh::new(vertices, indices)
}

/// What of the convex `polygon` lies outside `piece`, as convex polygons.
fn outside(polygon: Vec<DVec3>, piece: &Piece) -> Vec<Vec<DVec3>> {
    let mut out = Vec::new();
    let mut rest = polygon;
    for &(n, d) in &piece.planes {
        let (beyond, within) = split(&rest, n, d);
        if beyond.len() >= 3 && area(&beyond) > SLIVER {
            out.push(beyond);
        }
        rest = within;
        if rest.len() < 3 {
            return out;
        }
    }
    // What is left is inside every plane: inside the piece, and gone.
    out
}

/// `polygon` split by the plane `n · p = d`: what lies where `n · p >= d`,
/// and what where `n · p <= d`, a corner on the plane in both.
fn split(polygon: &[DVec3], n: DVec3, d: f64) -> (Vec<DVec3>, Vec<DVec3>) {
    let (mut beyond, mut within) = (Vec::new(), Vec::new());
    let count = polygon.len();
    for (i, &a) in polygon.iter().enumerate() {
        let Some(&b) = polygon.get((i + 1) % count) else {
            continue;
        };
        let (sa, sb) = (n.dot(a) - d, n.dot(b) - d);
        if sa >= -ON_PLANE {
            beyond.push(a);
        }
        if sa <= ON_PLANE {
            within.push(a);
        }
        // Crossing the plane strictly between them: the point it crosses at,
        // on both sides.
        if (sa > ON_PLANE && sb < -ON_PLANE) || (sa < -ON_PLANE && sb > ON_PLANE) {
            let p = a + (b - a) * (sa / (sa - sb));
            beyond.push(p);
            within.push(p);
        }
    }
    (beyond, within)
}

/// The area of the convex `polygon`.
fn area(polygon: &[DVec3]) -> f64 {
    let Some(&first) = polygon.first() else {
        return 0.0;
    };
    polygon
        .windows(2)
        .skip(1)
        .map(|w| match w {
            [b, c] => (*b - first).cross(*c - first).length() * 0.5,
            _ => 0.0,
        })
        .sum()
}

/// The convex `polygon` as triangles fanned from its first corner, each wound
/// as it is.
fn fan(polygon: &[DVec3]) -> Vec<[DVec3; 3]> {
    let Some(&first) = polygon.first() else {
        return Vec::new();
    };
    polygon
        .windows(2)
        .skip(1)
        .filter_map(|w| match w {
            [b, c] if (*b - first).cross(*c - first).length_squared() > 4.0 * SLIVER * SLIVER => {
                Some([first, *b, *c])
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
