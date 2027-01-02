//! Small parts made for the tests of whole jobs: each is made here in code,
//! runs in seconds, and has the few features a job's operations are to
//! disagree about. They are not simpler than a real part where it matters:
//! what they hold is off centre, of unequal sizes, turned, and at odds with
//! any grid, so that a mistake does not cancel itself out.
//!
//! A part is named, and so is a point on each face a job picks
//! ([`nook`]): a face is found by the point, as in a job file.

// An index past `u32` would need a part of four thousand million corners, and
// every index here is of a loop walked round its own length.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use glam::{DVec2, DVec3, dvec2};

use crate::mesh::TriMesh;

/// One flat piece of a part seen from above, solid from `floor` up to `top`:
/// everything inside `outline` but its `holes`, each loop counter-clockwise.
/// Where two pieces meet they share their corners, each having every corner
/// the other has along the line between them.
#[derive(Debug, Clone)]
pub struct Piece {
    /// Round the outside.
    pub outline: Vec<DVec2>,
    /// What is left out: each another piece's outline, or nothing's.
    pub holes: Vec<Vec<DVec2>>,
    /// Its underside.
    pub floor: f64,
    /// Its top.
    pub top: f64,
}

impl Piece {
    /// Its volume.
    pub fn volume(&self) -> f64 {
        let holes: f64 = self.holes.iter().map(|h| area(h)).sum();
        (area(&self.outline) - holes) * (self.top - self.floor)
    }
}

/// The area inside `ring`, more than nought where it runs counter-clockwise.
fn area(ring: &[DVec2]) -> f64 {
    let turned = ring.iter().cycle().skip(1);
    ring.iter()
        .zip(turned)
        .map(|(a, b)| a.perp_dot(*b))
        .sum::<f64>()
        / 2.0
}

/// A corner by the bits of its place: pieces that share one were given the
/// very same numbers.
type Corner = (u64, u64);

fn corner(p: DVec2) -> Corner {
    (p.x.to_bits(), p.y.to_bits())
}

/// `pieces` as one closed mesh, wound outward: a flat top and underside for
/// each, and a wall wherever one stands past what is beside it.
pub fn solid(pieces: &[Piece]) -> TriMesh {
    // Every height a corner is at, so that a wall beside a lower one meets it
    // corner to corner.
    let mut heights: BTreeMap<Corner, BTreeSet<u64>> = BTreeMap::new();
    let mut beside: BTreeMap<(Corner, Corner), (f64, f64)> = BTreeMap::new();
    let mut edges = Vec::new();
    for piece in pieces {
        let holes = piece
            .holes
            .iter()
            .map(|h| h.iter().rev().copied().collect());
        for ring in std::iter::once(piece.outline.clone()).chain(holes) {
            for (i, &a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                let at = heights.entry(corner(a)).or_default();
                // No height is below nought, so their bits are in their order.
                at.extend([piece.floor.to_bits(), piece.top.to_bits()]);
                beside.insert((corner(a), corner(b)), (piece.floor, piece.top));
                edges.push((a, b, piece.floor, piece.top));
            }
        }
    }
    let mut mesh = Building::default();
    for piece in pieces {
        for [a, b, c] in flat(piece) {
            mesh.add([
                a.extend(piece.top),
                b.extend(piece.top),
                c.extend(piece.top),
            ]);
            mesh.add([
                a.extend(piece.floor),
                c.extend(piece.floor),
                b.extend(piece.floor),
            ]);
        }
    }
    for (a, b, floor, top) in edges {
        let shown = match beside.get(&(corner(b), corner(a))) {
            Some(&(low, high)) => vec![(floor, top.min(low)), (floor.max(high), top)],
            None => vec![(floor, top)],
        };
        for (low, high) in shown.into_iter().filter(|(low, high)| low < high) {
            let up = |p: DVec2| -> Vec<DVec3> {
                heights[&corner(p)]
                    .iter()
                    .map(|&z| f64::from_bits(z))
                    .filter(|z| (low..=high).contains(z))
                    .map(|z| p.extend(z))
                    .collect()
            };
            // Up both sides at once, always the one that is behind.
            let (left, right) = (up(a), up(b));
            let (mut i, mut j) = (0, 0);
            while i + 1 < left.len() || j + 1 < right.len() {
                let climbs = match (left.get(i + 1), right.get(j + 1)) {
                    (Some(l), Some(r)) => l.z < r.z,
                    (l, _) => l.is_some(),
                };
                if climbs {
                    mesh.add([left[i], right[j], left[i + 1]]);
                    i += 1;
                } else {
                    mesh.add([left[i], right[j], right[j + 1]]);
                    j += 1;
                }
            }
        }
    }
    TriMesh::new(mesh.vertices, mesh.triangles).unwrap_or_default()
}

/// A mesh as it is made, each corner there once.
#[derive(Default)]
struct Building {
    vertices: Vec<DVec3>,
    triangles: Vec<[u32; 3]>,
    at: BTreeMap<[u64; 3], u32>,
}

impl Building {
    fn add(&mut self, triangle: [DVec3; 3]) {
        let t = triangle.map(|p| {
            *self
                .at
                .entry(p.to_array().map(f64::to_bits))
                .or_insert_with(|| {
                    self.vertices.push(p);
                    self.vertices.len() as u32 - 1
                })
        });
        self.triangles.push(t);
    }
}

/// `piece` seen from above, cut into triangles: its holes joined to its
/// outline by a cut each, then a corner taken off at a time.
fn flat(piece: &Piece) -> Vec<[DVec2; 3]> {
    let mut ring = piece.outline.clone();
    let mut holes = piece.holes.clone();
    // From the right: each hole's cut goes to what is already joined.
    let right = |h: &[DVec2]| h.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for h in 0..holes.len() {
        let hole = holes[h].clone();
        let crosses = |a: DVec2, b: DVec2| {
            std::iter::once(&ring)
                .chain(&holes[h..])
                .any(|r| (0..r.len()).any(|k| cross(a, b, r[k], r[(k + 1) % r.len()])))
        };
        let mut cuts: Vec<(usize, usize)> = (0..ring.len())
            .flat_map(|i| (0..hole.len()).map(move |k| (i, k)))
            .collect();
        cuts.sort_by(|a, b| {
            let long = |&(i, k): &(usize, usize)| ring[i].distance_squared(hole[k]);
            long(a).total_cmp(&long(b))
        });
        let Some(&(i, k)) = cuts.iter().find(|&&(i, k)| !crosses(ring[i], hole[k])) else {
            return Vec::new();
        };
        // Round the hole clockwise, and back along the cut.
        let mut round: Vec<DVec2> = (0..=hole.len())
            .map(|n| hole[(k + hole.len() - n % hole.len()) % hole.len()])
            .collect();
        round.push(ring[i]);
        ring.splice(i + 1..i + 1, round);
    }
    let mut made = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        // Of the corners that can come off, the least sharp, so that no
        // sliver is left.
        let best = (0..n)
            .filter_map(|i| {
                let t = [ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]];
                let clear = ring.iter().all(|p| t.contains(p) || !inside(t, *p));
                (turn(t) > 1e-9 && clear).then_some((i, t))
            })
            .max_by(|(_, a), (_, b)| round(*a).total_cmp(&round(*b)));
        let Some((i, t)) = best else {
            return Vec::new();
        };
        made.push(t);
        ring.remove(i);
    }
    made.extend(<[DVec2; 3]>::try_from(ring));
    made
}

/// Twice the area of `t`, more than nought where it turns left.
fn turn([a, b, c]: [DVec2; 3]) -> f64 {
    (b - a).perp_dot(c - a)
}

/// How near `t` is to having three sides alike.
fn round(t: [DVec2; 3]) -> f64 {
    let sides =
        t[0].distance_squared(t[1]) + t[1].distance_squared(t[2]) + t[2].distance_squared(t[0]);
    turn(t) / sides
}

/// Whether `p` is in `t` or on its edge.
fn inside([a, b, c]: [DVec2; 3], p: DVec2) -> bool {
    turn([a, b, p]) >= 0.0 && turn([b, c, p]) >= 0.0 && turn([c, a, p]) >= 0.0
}

/// Whether the line from `a` to `b` meets the one from `c` to `d` anywhere but
/// at an end they share.
fn cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    if a == c || a == d || b == c || b == d {
        return false;
    }
    turn([a, b, c]) * turn([a, b, d]) <= 0.0 && turn([c, d, a]) * turn([c, d, b]) <= 0.0
}

/// How many flat sides a full circle is made of.
const SIDES: u32 = 48;

/// A circle about `middle`, its corners on it.
fn circle(middle: DVec2, radius: f64) -> Vec<DVec2> {
    (0..SIDES)
        .map(|i| middle + radius * DVec2::from_angle(TAU * f64::from(i) / f64::from(SIDES)))
        .collect()
}

/// A rectangle `size` across about `middle`, turned by `angle` radians, each
/// corner rounded by its own radius, or sharp at nought: the lower left, the
/// lower right, the upper right and the upper left.
fn rounded(middle: DVec2, size: DVec2, angle: f64, radii: [f64; 4]) -> Vec<DVec2> {
    let turned = DVec2::from_angle(angle);
    let signs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let mut ring = Vec::new();
    for (k, ((sx, sy), r)) in signs.into_iter().zip(radii).enumerate() {
        let from = dvec2(sx * (size.x / 2.0 - r), sy * (size.y / 2.0 - r));
        let steps = if r > 0.0 { SIDES / 4 } else { 0 };
        for i in 0..=steps {
            let along = f64::from(i) / f64::from(steps.max(1));
            let out = DVec2::from_angle(TAU / 4.0 * (k as f64 + 2.0 + along));
            ring.push(middle + turned.rotate(from + r * out));
        }
    }
    ring
}

/// A block 46 x 32 x 11 mm, its lower corner at (2.3, 1.7, 0), with a closed
/// pocket, turned 7°, 6 mm deep, one corner of it sharp; a round island in
/// the pocket, off its middle, 2 mm short of the block's top, which a 6 mm
/// tool passes on one side and not on the other; a notch open at its side,
/// 4 mm deep; and a hole through it.
pub mod nook {
    use super::{Piece, circle, rounded, solid};
    use crate::mesh::TriMesh;
    use glam::{DVec2, DVec3, dvec2, dvec3};

    /// On the block's top.
    pub const TOP: DVec3 = dvec3(35.0, 24.0, 11.0);
    /// On the pocket's floor.
    pub const POCKET_FLOOR: DVec3 = dvec3(10.0, 15.0, 5.0);
    /// On the island's top.
    pub const ISLAND_TOP: DVec3 = dvec3(20.2, 18.1, 9.0);
    /// On the notch's floor.
    pub const NOTCH_FLOOR: DVec3 = dvec3(43.0, 10.0, 7.0);
    /// The middle of the hole, at the block's top.
    pub const HOLE: DVec3 = dvec3(39.6, 27.0, 11.0);
    /// Across the hole.
    pub const HOLE_DIAMETER: f64 = 4.2;

    /// What it is made of.
    pub fn pieces() -> Vec<Piece> {
        let at = |x: f64, y: f64| dvec2(x, y);
        let (low, high) = (at(2.3, 1.7), at(48.3, 33.7));
        let notch = [at(48.3, 5.3), at(48.3, 15.3), at(38.1, 15.3), at(38.1, 5.3)];
        let angle = 7.0_f64.to_radians();
        let middle = at(18.3, 17.0);
        let pocket = rounded(middle, at(25.0, 16.0), angle, [3.5, 3.3, 2.6, 0.0]);
        // 4.6 mm from the pocket's upper wall and 6.4 from its lower.
        let island = circle(middle + DVec2::from_angle(angle).rotate(at(2.0, 0.9)), 2.5);
        let hole = circle(HOLE.truncate(), HOLE_DIAMETER / 2.0);
        vec![
            Piece {
                outline: vec![
                    low,
                    at(high.x, low.y),
                    notch[0],
                    notch[3],
                    notch[2],
                    notch[1],
                    high,
                    at(low.x, high.y),
                ],
                holes: vec![pocket.clone(), hole],
                floor: 0.0,
                top: TOP.z,
            },
            Piece {
                outline: pocket,
                holes: vec![island.clone()],
                floor: 0.0,
                top: POCKET_FLOOR.z,
            },
            Piece {
                outline: island,
                holes: Vec::new(),
                floor: 0.0,
                top: ISLAND_TOP.z,
            },
            Piece {
                outline: notch.to_vec(),
                holes: Vec::new(),
                floor: 0.0,
                top: NOTCH_FLOOR.z,
            },
        ]
    }

    /// The part.
    pub fn mesh() -> TriMesh {
        solid(&pieces())
    }
}

/// A plate 44 x 28 x 9 mm about the origin, with a round hole through it off
/// its middle, and a ledge cut 3 mm deep into its underside all along one
/// side, its edge turned 4° from the plate's.
pub mod plate {
    use super::{Piece, circle, solid};
    use crate::mesh::TriMesh;
    use glam::{DVec3, dvec2, dvec3};

    /// On the plate's top.
    pub const TOP: DVec3 = dvec3(15.0, -6.0, 9.0);
    /// On the hole's wall, halfway down: the middle of one of its flats.
    pub const HOLE_WALL: DVec3 = dvec3(-0.325665416, -4.808421423, 4.5);
    /// On the ledge, which faces down.
    pub const LEDGE: DVec3 = dvec3(3.0, 9.0, 3.0);

    /// What it is made of.
    pub fn pieces() -> Vec<Piece> {
        let (x, y) = (22.0, 14.0);
        let slant = x * 4.0_f64.to_radians().tan();
        let (left, right) = (dvec2(-x, 3.0 - slant), dvec2(x, 3.0 + slant));
        let main = vec![dvec2(-x, -y), dvec2(x, -y), right, left];
        let ledge = vec![left, right, dvec2(x, y), dvec2(-x, y)];
        vec![
            Piece {
                outline: main,
                holes: vec![circle(dvec2(-6.3, -5.2), 6.0)],
                floor: 0.0,
                top: TOP.z,
            },
            Piece {
                outline: ledge,
                holes: Vec::new(),
                floor: LEDGE.z,
                top: TOP.z,
            },
        ]
    }

    /// The part.
    pub fn mesh() -> TriMesh {
        solid(&pieces())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
