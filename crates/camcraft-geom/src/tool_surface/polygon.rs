//! A prism's polygon, and how it is cut into triangles along its own
//! sides.

use glam::DVec3;

use super::Faces;

/// A polygon's vertices with those repeated one after another left out, and
/// its last where it is its first.
pub(super) fn one_ring(mut ring: Vec<u32>) -> Vec<u32> {
    ring.dedup();
    while ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// A polygon's loops: its vertices as [`one_ring`] leaves them, cut in two
/// wherever it comes back to a vertex it has been at, where two of its
/// crossings not one after the other are one place and pinch it; each loop
/// of three or more, as a loop of two encloses nothing.
pub(super) fn loops(ring: Vec<u32>) -> Vec<Vec<u32>> {
    let mut out = Vec::new();
    let mut todo = vec![ring];
    while let Some(ring) = todo.pop() {
        let ring = one_ring(ring);
        let again = (1..ring.len()).find_map(|j| {
            let v = ring.get(j)?;
            let i = ring.get(..j)?.iter().position(|u| u == v)?;
            Some((i, j))
        });
        match again {
            Some((i, j)) => {
                let mut outer = ring.get(..i).unwrap_or_default().to_vec();
                outer.extend(ring.get(j..).unwrap_or_default());
                todo.push(ring.get(i..j).unwrap_or_default().to_vec());
                todo.push(outer);
            }
            None if ring.len() >= 3 => out.push(ring),
            None => {}
        }
    }
    out
}

/// A prism's polygon: the lattice triangle it is over, its vertices in order,
/// facing from its blocked corners to its clear ones, and the faces of the
/// prism each lies in.
#[derive(Debug, Clone)]
pub(super) struct Polygon {
    pub(super) slot: u32,
    pub(super) ring: Vec<u32>,
    pub(super) faces: Vec<Faces>,
    /// Which of the surface's triangles it was cut into: from the first to
    /// before the second.
    pub(super) cut: (u32, u32),
}

impl Polygon {
    /// The faces vertex `n` of it lies in, none where it is not its vertex.
    pub(super) fn faces_at(&self, n: u32) -> Faces {
        self.ring
            .iter()
            .zip(&self.faces)
            .filter(|&(&m, _)| m == n)
            .fold(0, |s, (_, &f)| s | f)
    }
}

/// The smallest corner of the triangle with corners `p`, in radians, in
/// space; nought where it has no area.
pub(super) fn smallest_corner(p: [DVec3; 3]) -> f64 {
    (0..3)
        .filter_map(|i| {
            let (a, b, c) = (p.get(i)?, p.get((i + 1) % 3)?, p.get((i + 2) % 3)?);
            let (u, v) = (*b - *a, *c - *a);
            let angle = u.cross(v).length().atan2(u.dot(v));
            Some(if angle.is_nan() { 0.0 } else { angle })
        })
        .fold(f64::INFINITY, f64::min)
}

/// How well a way of cutting a polygon is shaped: how many of its triangles
/// lie in one face of the prism, and each triangle's smallest corner, least
/// first.
#[derive(Debug, Clone, PartialEq)]
struct Shape {
    in_face: u32,
    corners: Vec<f64>,
}

impl Shape {
    /// Whether it is better than `other`, a cut of as many triangles: fewer
    /// in a face, else at the first smallest corner where the two differ, a
    /// larger one.
    fn better(&self, other: &Shape) -> bool {
        if self.in_face != other.in_face {
            return self.in_face < other.in_face;
        }
        self.corners
            .iter()
            .zip(&other.corners)
            .map(|(a, b)| a.total_cmp(b))
            .find(|o| o.is_ne())
            .is_some_and(std::cmp::Ordering::is_gt)
    }
}

/// The feet of a polygon, by place round it, each joined to the next where
/// they are not neighbours already: the crease at a wall's foot, where the
/// floor turns up into the wall, crossing the cell from one upright face to
/// another. Each is kept as an edge.
pub(super) fn creases(ring: &[u32], foot: impl Fn(u32) -> bool) -> Vec<(usize, usize)> {
    let n = ring.len();
    let feet: Vec<usize> = (0..n)
        .filter(|&i| ring.get(i).is_some_and(|&v| foot(v)))
        .collect();
    let mut out: Vec<(usize, usize)> = Vec::new();
    if feet.len() < 2 {
        return out;
    }
    for (j, &a) in feet.iter().enumerate() {
        let b = feet.get((j + 1) % feet.len()).copied().unwrap_or(a);
        let (a, b) = (a.min(b), a.max(b));
        if b - a > 1 && b - a < n - 1 && !out.contains(&(a, b)) {
            out.push((a, b));
        }
    }
    out
}

/// A polygon cut into triangles along its own sides: first, a crease the
/// cell knows of is kept, the side from each of its feet to the next
/// ([`creases`]), as the floor and the wall are different pieces of the
/// surface and a triangle with corners on both is a way through the corner
/// shorter than the surface; then, of every way to cut it so, the one with
/// the fewest triangles whose three vertices lie in one face of its prism
/// (`faces`), then the one whose smallest corner, its vertices at
/// `place`, is largest, the next smallest deciding where those are equal, and
/// so on; where all that is equal, the first found from its least vertex, so
/// the same polygon is always cut the same way. Each way is a triangle on
/// the polygon's first and last vertex and one between them, and the ways to
/// cut the two polygons either side of it, so the best is found span by
/// span: a polygon has few vertices.
pub(super) fn cut(
    ring: &[u32],
    faces: impl Fn(u32) -> Faces,
    foot: impl Fn(u32) -> bool,
    place: impl Fn(u32) -> DVec3,
) -> Vec<[u32; 3]> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let least = ring
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| **v)
        .map_or(0, |(i, _)| i);
    let mut ring = ring.to_vec();
    ring.rotate_left(least);
    let vertex = |i: usize| ring.get(i).copied().unwrap_or(u32::MAX);
    let triangle = |i: usize, k: usize, j: usize| [vertex(i), vertex(k), vertex(j)];
    // A side from `p` to `q` crossing a crease is never cut.
    let kept = creases(&ring, foot);
    let crosses = |p: usize, q: usize| {
        kept.iter()
            .any(|&(a, b)| (p < a && a < q && q < b) || (a < p && p < b && b < q))
    };
    // The best cut of the polygon of vertices `i` to `j` at `i * n + j`, and
    // the vertex its triangle on `i` and `j` has between them.
    let mut best: Vec<Option<(Shape, usize)>> = vec![None; n * n];
    for span in 2..n {
        for i in 0..n - span {
            let j = i + span;
            for k in i + 1..j {
                if crosses(i, k) || crosses(k, j) {
                    continue;
                }
                let t = triangle(i, k, j);
                let mut shape = Shape {
                    in_face: u32::from(t.iter().fold(Faces::MAX, |m, &v| m & faces(v)) != 0),
                    corners: vec![smallest_corner(t.map(&place))],
                };
                let mut whole = true;
                for (p, q) in [(i, k), (k, j)] {
                    match best.get(p * n + q) {
                        Some(Some((part, _))) => {
                            shape.in_face += part.in_face;
                            shape.corners.extend(&part.corners);
                        }
                        _ => whole &= q < p + 2,
                    }
                }
                if !whole {
                    continue;
                }
                shape.corners.sort_by(f64::total_cmp);
                let Some(at) = best.get_mut(i * n + j) else {
                    continue;
                };
                if at.as_ref().is_none_or(|(b, _)| shape.better(b)) {
                    *at = Some((shape, k));
                }
            }
        }
    }
    let mut triangles = Vec::with_capacity(n - 2);
    let mut todo = vec![(0, n - 1)];
    while let Some((i, j)) = todo.pop() {
        if let Some(Some((_, k))) = best.get(i * n + j) {
            triangles.push(triangle(i, *k, j));
            todo.push((*k, j));
            todo.push((i, *k));
        }
    }
    triangles
}

/// The sides of a polygon, each from a vertex to the next.
pub(super) fn sides_of(ring: &[u32]) -> impl Iterator<Item = (u32, u32)> + '_ {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(&a, &b)| (a, b))
}

/// The pieces of a polygon where `is_ground` holds: each run of ground
/// corners in order, after the crossing on the side it is entered by and
/// before the one on the side it is left by (`crossing`), so each piece
/// faces as the polygon does.
pub(super) fn cut_ring(
    ring: &[u32],
    is_ground: impl Fn(u32) -> bool,
    crossing: impl Fn(u32, u32) -> Option<u32>,
) -> Vec<Vec<u32>> {
    let n = ring.len();
    let at = |i: usize| ring.get(i % n).copied().unwrap_or(u32::MAX);
    // Start just after a corner not of the ground, so no run wraps round.
    let Some(off) = (0..n).find(|&i| !is_ground(at(i))) else {
        return vec![ring.to_vec()];
    };
    let mut pieces = Vec::new();
    let mut piece: Vec<u32> = Vec::new();
    for k in 1..=n {
        let (prev, here) = (at(off + k - 1), at(off + k));
        match (is_ground(prev), is_ground(here)) {
            (false, true) => {
                piece = crossing(prev, here).into_iter().collect();
                piece.push(here);
            }
            (true, true) => piece.push(here),
            (true, false) => {
                piece.extend(crossing(prev, here));
                pieces.push(std::mem::take(&mut piece));
            }
            (false, false) => {}
        }
    }
    pieces
}

/// Where each vertex's triangles start in the list of them, one more than
/// the vertices, and the list: the triangles round each vertex.
pub(super) fn rounds(vertices: usize, corners: &[[u32; 3]]) -> (Vec<u32>, Vec<u32>) {
    let mut count = vec![0u32; vertices + 1];
    for c in corners {
        for &n in c {
            if let Some(s) = count.get_mut(n as usize + 1) {
                *s += 1;
            }
        }
    }
    for i in 1..count.len() {
        let before = count.get(i - 1).copied().unwrap_or(0);
        if let Some(s) = count.get_mut(i) {
            *s += before;
        }
    }
    let mut fill = count.clone();
    let mut round = vec![0u32; corners.len() * 3];
    for (t, c) in (0u32..).zip(corners) {
        for &n in c {
            if let Some(at) = fill.get_mut(n as usize) {
                if let Some(s) = round.get_mut(*at as usize) {
                    *s = t;
                }
                *at += 1;
            }
        }
    }
    (count, round)
}
