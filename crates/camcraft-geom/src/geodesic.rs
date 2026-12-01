//! Distance along a lifted surface, from seeds: fast marching on a [`TriSurface`].
//!
//! # Why fast marching
//!
//! Dijkstra over a grid measures along its edges, so the distance from a point
//! grows as a polygon, not a circle: with sixteen neighbours, a sixteen-sided one.
//! Lines of equal distance then have kinks at its corners, and are spaced closer
//! across some directions than others. Fast marching updates a node from the
//! front crossing a whole triangle (Kimmel and Sethian, 1998), so a plane front
//! is carried exactly and a curved one to first order in the pitch.
//!
//! # Obtuse corners
//!
//! The update across a triangle holds where it is causal ([`causal`]): the
//! front comes to the corner from within the triangle, and no sooner than it
//! passed either corner it is carried from. That is one test at any corner,
//! acute, right or obtuse. Where it fails, the corner is given the way along
//! the nearer edge. At an obtuse corner it fails where the front reaches the
//! corner before the further of the other two, as it can: where many corners
//! are a little over a right angle, the distance would then drift toward
//! distance along the edges. Kimmel and Sethian split such a corner by a
//! virtual edge, to supply an update where the triangle's own is not causal,
//! and so does the march: before it starts, each obtuse corner's
//! triangle is unfolded flat into the plane, and the triangles beyond it after
//! it, across whichever edge the line halving the corner's angle leaves by,
//! until a corner is reached from which the line to the obtuse one makes no
//! obtuse angle with either of its edges. That line is a way along the surface,
//! straight across the triangles unfolded, and splits the corner into two
//! virtual triangles, each updated as a real one is. A corner whose unfolding
//! reaches the surface's edge, or goes on past [`UNFOLD_LIMIT`] triangles, is
//! left as it was, and [`Unfolding`] counts each.
//!
//! # Deterministic
//!
//! Nodes are settled in order of distance, ties by node number, and the
//! virtual triangles are found in order of triangle and corner, so the same
//! input gives the same field on any machine.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{DVec2, DVec3, dvec2};

use crate::trigrid::TriSurface;

/// How many triangles are unfolded from an obtuse corner, at most, in looking
/// for the corner that splits it. A corner a little over a right angle is split
/// by the first or second; one so obtuse that its triangles run out first is
/// left as it was.
pub const UNFOLD_LIMIT: u32 = 32;

/// What became of the obtuse corners of a march's triangles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unfolding {
    /// The corners whose angle is obtuse.
    pub obtuse: u32,
    /// Of them, those split by a virtual edge.
    pub split: u32,
    /// Those whose unfolding reached the surface's edge, a node with no place
    /// or an edge more than two triangles share.
    pub at_edge: u32,
    /// Those whose unfolding went on past [`UNFOLD_LIMIT`] triangles.
    pub at_limit: u32,
    /// Those whose unfolding met a triangle its lengths cannot make, or came
    /// back round to the corner's own triangle.
    pub flat: u32,
}

/// A node whose distance is known to start with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seed {
    /// Which node.
    pub node: u32,
    /// Its distance, in millimetres; not negative.
    pub distance: f64,
}

/// The distance of every defined node of `grid` from `seeds`, one a node,
/// infinite where none was reached, measured across its triangles with each
/// node at `position`.
///
/// `position` is where a node is in 3D: the grid's own lifted point, or somewhere
/// else the surface is measured at. A seed may be lowered by the march, if a
/// shorter way to it is found.
pub fn march(
    grid: &impl TriSurface,
    seeds: &[Seed],
    position: impl Fn(u32) -> Option<DVec3>,
) -> Vec<f64> {
    Unfolded::new(grid, &position).march(grid, seeds, &position)
}

/// What unfolding found on one surface, its nodes at `position`: its obtuse
/// corners split, once, to march from any seeds any number of times. Each
/// march is given the same surface and positions it was made with, and its
/// field is the same as [`march`]'s, bit for bit.
#[derive(Debug, Clone)]
pub struct Unfolded {
    virtuals: Vec<Virtual>,
    by_source: Sources,
    unfolding: Unfolding,
}

impl Unfolded {
    /// The obtuse corners of `grid`'s triangles split, as the module's
    /// documentation says.
    pub fn new(grid: &impl TriSurface, position: impl Fn(u32) -> Option<DVec3>) -> Self {
        let (virtuals, unfolding) = split_obtuse(grid, &edge_by(&position));
        let by_source = Sources::new(&virtuals);
        Self {
            virtuals,
            by_source,
            unfolding,
        }
    }

    /// What became of the obtuse corners: how many were split, and why the
    /// rest were not.
    pub fn unfolding(&self) -> Unfolding {
        self.unfolding
    }

    /// The distance of every defined node of `grid` from `seeds`, as
    /// [`march`]: `grid` and `position` those it was made with.
    pub fn march(
        &self,
        grid: &impl TriSurface,
        seeds: &[Seed],
        position: impl Fn(u32) -> Option<DVec3>,
    ) -> Vec<f64> {
        march_split(grid, seeds, position, &self.virtuals, &self.by_source)
    }
}

/// The march across `grid`'s triangles and the `virtuals` that split its
/// obtuse corners, indexed `by_source`.
fn march_split(
    grid: &impl TriSurface,
    seeds: &[Seed],
    position: impl Fn(u32) -> Option<DVec3>,
    virtuals: &[Virtual],
    by_source: &Sources,
) -> Vec<f64> {
    let count = usize::try_from(grid.nodes()).unwrap_or(0);
    let mut d = vec![f64::INFINITY; count];
    let mut known = vec![false; count];
    let mut heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();

    for s in seeds {
        if !(s.distance.is_finite() && s.distance >= 0.0) || !grid.defined(s.node) {
            continue;
        }
        if let Some(slot) = usize::try_from(s.node).ok().and_then(|n| d.get_mut(n))
            && s.distance < *slot
        {
            *slot = s.distance;
            // Not negative, so the bits order as the values do.
            heap.push(Reverse((s.distance.to_bits(), s.node)));
        }
    }

    let value = |d: &[f64], n: u32| {
        usize::try_from(n)
            .ok()
            .and_then(|i| d.get(i))
            .copied()
            .unwrap_or(f64::INFINITY)
    };
    let is_known = |known: &[bool], n: u32| {
        usize::try_from(n)
            .ok()
            .and_then(|i| known.get(i))
            .copied()
            .unwrap_or(true)
    };

    while let Some(Reverse((bits, node))) = heap.pop() {
        if is_known(&known, node) || value(&d, node).to_bits() != bits {
            continue;
        }
        if let Some(k) = usize::try_from(node).ok().and_then(|i| known.get_mut(i)) {
            *k = true;
        }
        let t_node = value(&d, node);
        // The virtual triangles it is a source corner of, each updating the
        // obtuse corner it splits as a real triangle updates its own.
        for v in by_source.of(node).filter_map(|v| virtuals.get(v)) {
            let c = v.target;
            if is_known(&known, c) {
                continue;
            }
            let ([f0, f1], [l0, l1]) = (v.from, v.to_target);
            let (to_c, o, other_to_c) = if f0 == node {
                (l0, f1, l1)
            } else {
                (l1, f0, l0)
            };
            let candidate = if is_known(&known, o) {
                update_lengths((t_node, to_c), (value(&d, o), other_to_c), v.between)
            } else {
                t_node + to_c
            };
            if let Some(slot) = usize::try_from(c).ok().and_then(|i| d.get_mut(i))
                && candidate < *slot
            {
                *slot = candidate;
                heap.push(Reverse((candidate.to_bits(), c)));
            }
        }
        let Some(p) = position(node) else { continue };
        for (_, nodes) in grid.triangles_at(node) {
            for &c in &nodes {
                if c == node || is_known(&known, c) {
                    continue;
                }
                let Some(pc) = position(c) else { continue };
                let other = nodes.iter().copied().find(|&m| m != node && m != c);
                let edge = t_node + p.distance(pc);
                let candidate = match other.filter(|&o| is_known(&known, o)) {
                    Some(o) => match position(o) {
                        Some(po) => update((p, t_node), (po, value(&d, o)), pc),
                        None => edge,
                    },
                    None => edge,
                };
                if let Some(slot) = usize::try_from(c).ok().and_then(|i| d.get_mut(i))
                    && candidate < *slot
                {
                    *slot = candidate;
                    heap.push(Reverse((candidate.to_bits(), c)));
                }
            }
        }
    }

    d
}

/// Half of an obtuse corner split by a virtual edge: a triangle that is not
/// one of the surface's, given by its three lengths, that updates `target`
/// from its two other corners.
#[derive(Debug, Clone, Copy)]
struct Virtual {
    /// The obtuse corner.
    target: u32,
    /// The corners it is updated from: one of the obtuse triangle's own and
    /// the corner found by unfolding.
    from: [u32; 2],
    /// How far each of `from` is from `target`.
    to_target: [f64; 2],
    /// How far the two of `from` are apart.
    between: f64,
}

/// The virtual triangles each node is a source corner of: a node's are those
/// of the obtuse corners on its far side, which are not its neighbours.
#[derive(Debug, Clone)]
struct Sources {
    /// Each source node with a virtual triangle of it, by node and then
    /// triangle.
    pairs: Vec<(u32, usize)>,
}

impl Sources {
    fn new(virtuals: &[Virtual]) -> Self {
        let mut pairs: Vec<(u32, usize)> = virtuals
            .iter()
            .enumerate()
            .flat_map(|(k, v)| v.from.map(|n| (n, k)))
            .collect();
        // Each pair once, so the order is the same however it is sorted.
        pairs.sort_unstable();
        Self { pairs }
    }

    /// The virtual triangles node `n` is a source corner of.
    fn of(&self, n: u32) -> impl Iterator<Item = usize> + '_ {
        let from = self.pairs.partition_point(|&(m, _)| m < n);
        self.pairs
            .get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(move |&&(m, _)| m == n)
            .map(|&(_, k)| k)
    }
}

/// An edge's length: the straight line between the nodes' positions.
fn edge_by(position: &impl Fn(u32) -> Option<DVec3>) -> impl Fn(u32, u32) -> Option<f64> {
    move |a, b| Some(position(a)?.distance(position(b)?))
}

/// Every obtuse corner of `grid`'s triangles that unfolding splits, as two
/// virtual triangles each, in order of triangle and corner; and what became
/// of them all. `edge(a, b)` is how far apart nodes `a` and `b` are along the
/// surface.
fn split_obtuse(
    grid: &impl TriSurface,
    edge: &impl Fn(u32, u32) -> Option<f64>,
) -> (Vec<Virtual>, Unfolding) {
    let mut virtuals = Vec::new();
    let mut unfolding = Unfolding::default();
    for (t, [n0, n1, n2]) in grid.triangles() {
        let (Some(e01), Some(e12), Some(e20)) = (edge(n0, n1), edge(n1, n2), edge(n2, n0)) else {
            continue;
        };
        // Each corner C with the other two, A and B, after it in turn, and
        // the lengths CA, AB and BC.
        let corners = [
            ([n0, n1, n2], [e01, e12, e20]),
            ([n1, n2, n0], [e12, e20, e01]),
            ([n2, n0, n1], [e20, e01, e12]),
        ];
        for ([c, a, b], [ca, ab, cb]) in corners {
            if !(ca > 0.0 && cb > 0.0) {
                continue;
            }
            let cos = (ca * ca + cb * cb - ab * ab) / (2.0 * ca * cb);
            // Obtuse as `across` takes it.
            if cos.is_nan() || cos > -RIGHT {
                continue;
            }
            unfolding.obtuse += 1;
            match unfold(grid, edge, t, [c, a, b], [ca, cb], cos.max(-1.0)) {
                Ok((w, at_w)) => {
                    unfolding.split += 1;
                    let [cw, aw, bw] = at_w;
                    virtuals.push(Virtual {
                        target: c,
                        from: [a, w],
                        to_target: [ca, cw],
                        between: aw,
                    });
                    virtuals.push(Virtual {
                        target: c,
                        from: [w, b],
                        to_target: [cw, cb],
                        between: bw,
                    });
                }
                Err(Stop::Edge) => unfolding.at_edge += 1,
                Err(Stop::Limit) => unfolding.at_limit += 1,
                Err(Stop::Flat) => unfolding.flat += 1,
            }
        }
    }
    (virtuals, unfolding)
}

/// The cosine within which of zero an angle is taken as a right angle.
const RIGHT: f64 = 1e-12;

/// Why an obtuse corner was not split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Edge,
    Limit,
    Flat,
}

/// The corner W that splits corner C of triangle `t`, `[C, A, B]`, its angle
/// obtuse with cosine `cos`, `ca` from C to A and `cb` to B; and how far W is
/// from C, from A and from B, across the triangles unfolded.
///
/// C is at the origin of the plane they are unfolded into and A along X. The
/// directions from C that split its angle into two neither obtuse lie within a
/// right angle of CA and of CB; the line halving the angle is among them, and
/// the triangles it crosses are unfolded one after another, each across the
/// edge the line left the last by, laid flat by its three lengths.
fn unfold(
    grid: &impl TriSurface,
    edge: &impl Fn(u32, u32) -> Option<f64>,
    t: u32,
    [c, a, b]: [u32; 3],
    [ca, cb]: [f64; 2],
    cos: f64,
) -> Result<(u32, [f64; 3]), Stop> {
    let sin = (1.0 - cos * cos).max(0.0).sqrt();
    let pa = dvec2(ca, 0.0);
    let pb = dvec2(cb * cos, cb * sin);
    let (ua, ub) = (pa / ca, pb / cb);
    let ray = (ua + ub).normalize_or_zero();
    if ray == DVec2::ZERO {
        return Err(Stop::Flat);
    }
    let splits = |w: DVec2| w.dot(ua) >= 0.0 && w.dot(ub) >= 0.0 && w != DVec2::ZERO;
    // The edge the line leaves the last triangle by, its corner right of the
    // line first.
    let (mut right, mut left) = if ray.perp_dot(pa) < 0.0 {
        ((a, pa), (b, pb))
    } else {
        ((b, pb), (a, pa))
    };
    let mut from = t;
    for _ in 0..UNFOLD_LIMIT {
        let (next, nodes) = grid.beyond(from, right.0, left.0).ok_or(Stop::Edge)?;
        let w = nodes
            .iter()
            .copied()
            .find(|&n| n != right.0 && n != left.0)
            .ok_or(Stop::Flat)?;
        // Come back round to where it started, as round a peak.
        if [c, a, b].contains(&w) || next == t {
            return Err(Stop::Flat);
        }
        let to_right = edge(right.0, w).ok_or(Stop::Edge)?;
        let to_left = edge(left.0, w).ok_or(Stop::Edge)?;
        let pw = beyond_edge(right.1, left.1, to_right, to_left, ray).ok_or(Stop::Flat)?;
        if splits(pw) {
            return Ok((w, [pw.length(), pw.distance(pa), pw.distance(pb)]));
        }
        if ray.perp_dot(pw) > 0.0 {
            left = (w, pw);
        } else {
            right = (w, pw);
        }
        from = next;
    }
    Err(Stop::Limit)
}

/// Where the corner of a triangle is in the plane, `to_p` from `p` and `to_q`
/// from `q`, its other two corners, on the side of the line through them that
/// `ahead` points to. `None` where no triangle has those lengths.
fn beyond_edge(p: DVec2, q: DVec2, to_p: f64, to_q: f64, ahead: DVec2) -> Option<DVec2> {
    let pq = q - p;
    let base = pq.length();
    let along = pq.try_normalize()?;
    let x = (to_p * to_p - to_q * to_q + base * base) / (2.0 * base);
    let h2 = to_p * to_p - x * x;
    let side = if along.perp().dot(ahead) >= 0.0 {
        along.perp()
    } else {
        -along.perp()
    };
    (h2 > 0.0).then(|| p + along * x + side * h2.sqrt())
}

/// The distance at `c` from a front known at `a` and `b`, the other corners of a
/// triangle: across the triangle where the front comes through it, else along the
/// nearer edge.
fn update(a: (DVec3, f64), b: (DVec3, f64), c: DVec3) -> f64 {
    // A the nearer to the front.
    let ((pa, ta), (pb, tb)) = if a.1 <= b.1 { (a, b) } else { (b, a) };
    let (ca, cb) = (pa - c, pb - c);
    let (edge_b, edge_a) = (ca.length(), cb.length());
    if edge_a <= 0.0 || edge_b <= 0.0 {
        return (ta + edge_b).min(tb + edge_a);
    }
    let cos = (ca.dot(cb) / (edge_a * edge_b)).clamp(-1.0, 1.0);
    across((ta, edge_b), (tb, edge_a), cos)
}

/// As [`update`], for a triangle given by the lengths of its sides: from A,
/// known at `a.0` and `a.1` from C, and B likewise, the two `ab` apart.
fn update_lengths(a: (f64, f64), b: (f64, f64), ab: f64) -> f64 {
    let ((ta, edge_b), (tb, edge_a)) = if a.0 <= b.0 { (a, b) } else { (b, a) };
    if edge_a <= 0.0 || edge_b <= 0.0 {
        return (ta + edge_b).min(tb + edge_a);
    }
    // The angle at C, by the law of cosines: the triangle unfolded flat.
    let cos =
        ((edge_a * edge_a + edge_b * edge_b - ab * ab) / (2.0 * edge_a * edge_b)).clamp(-1.0, 1.0);
    across((ta, edge_b), (tb, edge_a), cos)
}

/// The distance at C from a front known at A, `ta`, `edge_b` from C, and at
/// B, `tb` no sooner, `edge_a` from C, the angle at C having cosine `cos`.
fn across((ta, edge_b): (f64, f64), (tb, edge_a): (f64, f64), cos: f64) -> f64 {
    let along_edges = (ta + edge_b).min(tb + edge_a);
    let u = tb - ta;
    let sin2 = 1.0 - cos * cos;
    // Kimmel and Sethian's quadratic in t, the time past A the front reaches C.
    let qa = edge_a * edge_a + edge_b * edge_b - 2.0 * edge_a * edge_b * cos;
    let qb = 2.0 * edge_b * u * (edge_a * cos - edge_b);
    let qc = edge_b * edge_b * (u * u - edge_a * edge_a * sin2);
    let disc = qb * qb - 4.0 * qa * qc;
    // A discriminant a rounding below nought is a front running along the far
    // edge, A to B: its double root, not no root. Whether that front comes to
    // C through the triangle is then for `causal` to say.
    let disc = if disc < 0.0 && disc >= -ROUNDING * qb * qb {
        0.0
    } else {
        disc
    };
    if qa <= 0.0 || disc < 0.0 {
        return along_edges;
    }
    let t = (-qb + disc.sqrt()) / (2.0 * qa);
    if causal(t, u, (edge_a, edge_b), cos) {
        (ta + t).min(along_edges)
    } else {
        along_edges
    }
}

/// How far below nought, as a share of the square of the quadratic's middle
/// term, a discriminant is taken for nought: rounding, not a front that
/// misses.
const ROUNDING: f64 = 1e-9;

/// Whether the front that reaches C `t` after it passed A, and passed B `u`
/// after A, is causal across the triangle: it comes to C from within the
/// triangle, and no sooner than it passed either A or B. Only then does the
/// value at C follow from the values at A and B, and come after both in the
/// order the march settles nodes.
///
/// Laid flat with C at the origin, A `edge_b` from it and B `edge_a`, the
/// angle at C of cosine `cos`, the way back along the front from C is some of
/// the way to A and some of the way to B; it lies within the corner where
/// neither share is negative. B's share is not negative where `ratio`, how far
/// along CA the front's line through B meets it, is no less than
/// `edge_a * cos`; A's where `ratio` is no more than `edge_a / cos` at an acute
/// corner, and at a right or obtuse corner, where `cos` is not above nought, it
/// holds of itself. No sooner than either: `t` past `u`, and past nought.
fn causal(t: f64, u: f64, (edge_a, edge_b): (f64, f64), cos: f64) -> bool {
    if !(t > u && t > 0.0) {
        return false;
    }
    let ratio = edge_b * (t - u) / t;
    edge_a * cos < ratio && (cos <= RIGHT || ratio < edge_a / cos)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;
    use crate::trigrid::TriGrid;
    use glam::{DVec2, dvec2};

    /// The march across `grid` from `seeds`, and what became of its obtuse
    /// corners.
    fn march_counting(
        grid: &impl TriSurface,
        seeds: &[Seed],
        position: impl Fn(u32) -> Option<DVec3> + Copy,
    ) -> (Vec<f64>, Unfolding) {
        let unfolded = Unfolded::new(grid, position);
        (unfolded.march(grid, seeds, position), unfolded.unfolding())
    }

    /// Node `n`'s distance in `d`, if it was reached.
    fn at(d: &[f64], n: u32) -> Option<f64> {
        d.get(n as usize).copied().filter(|v| v.is_finite())
    }

    /// A grid of `n × n` nodes `pitch` apart with heights from `height`.
    fn grid(n: u32, pitch: f64, height: impl Fn(DVec2) -> f64) -> TriGrid {
        let mut z = Vec::new();
        for iy in 0..n {
            for ix in 0..n {
                z.push(height(dvec2(f64::from(ix), f64::from(iy)) * pitch) as f32);
            }
        }
        TriGrid::new(DVec2::ZERO, pitch, n, n, z).unwrap()
    }

    /// A plane front, on a flat grid and a sloping one, at an angle to the grid:
    /// each node's distance is exact, whatever the diagonals. On a plane the
    /// distance along the surface from a line on it is the straight 3D distance.
    #[test]
    fn a_plane_wave_is_carried_exactly() {
        let angle = 17f64.to_radians();
        let normal = dvec2(angle.cos(), angle.sin());
        let along = normal.perp();
        for (sx, sy) in [(0.0, 0.0), (0.5, 0.3)] {
            let g = grid(41, 0.25, |p| sx * p.x + sy * p.y);
            // The front: the line through the middle along `along`, on the plane.
            let centre = dvec2(5.0, 5.0);
            let origin = glam::dvec3(centre.x, centre.y, sx * centre.x + sy * centre.y);
            let dir = glam::dvec3(along.x, along.y, sx * along.x + sy * along.y).normalize();
            let side = |n: u32| (g.xy(n).unwrap() - centre).dot(normal);
            // Signed, and shifted so every seed is positive: the whole side behind
            // the front is seeded, so nothing reaches ahead of it but the front.
            let exact = |n: u32| {
                let p = g.point(n).unwrap() - origin;
                (p - p.dot(dir) * dir).length().copysign(side(n)) + 20.0
            };
            let seeds: Vec<Seed> = (0..g.nodes())
                .filter(|&n| side(n) < 0.6)
                .map(|n| Seed {
                    node: n,
                    distance: exact(n),
                })
                .collect();
            let field = march(&g, &seeds, |n| g.point(n));
            assert!((0..g.nodes()).all(|n| at(&field, n).is_some()));
            // Only where the way back to the front stays well inside the grid: a node
            // on its edge is reached from outside it, which no triangle carries, and
            // what it gets wrong is carried a row or two in.
            let inland = |n: u32| {
                let foot = g.xy(n).unwrap() - side(n) * normal;
                foot.cmpge(DVec2::splat(1.5)).all() && foot.cmple(DVec2::splat(8.5)).all()
            };
            let worst = (0..g.nodes())
                .filter(|&n| side(n) >= 1.0 && inland(n))
                .map(|n| (at(&field, n).unwrap() - exact(n)).abs())
                .fold(0.0, f64::max);
            // Exact but for what the grid's edges carry in, which dies away fast:
            // nanometres.
            assert!(worst < 1e-5, "slope ({sx}, {sy}): {worst}");
        }
    }

    /// Distance from a point grows as a circle, to first order in the pitch, and
    /// the error falls as the pitch does. A point is the hardest case: the front
    /// is most curved where it starts.
    #[test]
    fn a_point_source_is_first_order() {
        let error = |pitch: f64| {
            let n = (10.0 / pitch) as u32 + 1;
            let g = grid(n, pitch, |_| 0.0);
            let centre = dvec2(5.0, 5.0);
            // A seeded disc two pitches wide, exactly.
            let seeds: Vec<Seed> = (0..g.nodes())
                .filter(|&m| g.xy(m).unwrap().distance(centre) <= 2.0 * pitch + 1e-9)
                .map(|m| Seed {
                    node: m,
                    distance: g.xy(m).unwrap().distance(centre),
                })
                .collect();
            let field = march(&g, &seeds, |m| g.point(m));
            (0..g.nodes())
                .filter(|&m| {
                    let r = g.xy(m).unwrap().distance(centre);
                    (3.0..4.5).contains(&r)
                })
                .map(|m| (at(&field, m).unwrap() - g.xy(m).unwrap().distance(centre)).abs())
                .fold(0.0, f64::max)
        };
        let coarse = error(0.1);
        let fine = error(0.05);
        // First order: within about a pitch and a half, and falling with it.
        assert!(coarse < 0.15, "coarse {coarse}");
        assert!(fine < coarse * 0.75, "fine {fine}, coarse {coarse}");
    }

    /// Down a step, the distance grows by the step's height: the front walks the
    /// wall.
    #[test]
    fn the_front_walks_down_a_wall() {
        let g = grid(41, 0.25, |p| if p.x < 5.0 { 3.0 } else { 0.0 });
        let seeds: Vec<Seed> = (0..g.nodes())
            .filter(|&n| g.xy(n).unwrap().x < 1e-9)
            .map(|n| Seed {
                node: n,
                distance: 0.0,
            })
            .collect();
        let field = march(&g, &seeds, |n| g.point(n));
        let n = g.node(32, 20).unwrap();
        let x = g.xy(n).unwrap().x;
        let expected = x + 3.0 - 0.25;
        assert!(
            (at(&field, n).unwrap() - expected).abs() < 0.25 + 1e-9,
            "{} vs {expected}",
            at(&field, n).unwrap()
        );
    }

    #[test]
    fn nodes_no_front_reaches_have_no_distance() {
        let g = grid(5, 1.0, |_| 0.0);
        let field = march(&g, &[], |n| g.point(n));
        assert!((0..g.nodes()).all(|n| at(&field, n).is_none()));
    }

    /// A surface of points and triangles given outright.
    struct Mesh {
        points: Vec<DVec3>,
        tris: Vec<[u32; 3]>,
        round: Vec<Vec<u32>>,
    }

    impl Mesh {
        fn new(points: Vec<DVec3>, tris: Vec<[u32; 3]>) -> Self {
            let mut round = vec![Vec::new(); points.len()];
            for (t, nodes) in tris.iter().enumerate() {
                for &n in nodes {
                    round[n as usize].push(t as u32);
                }
            }
            Self {
                points,
                tris,
                round,
            }
        }

        fn xy(&self, n: u32) -> DVec2 {
            self.points[n as usize].truncate()
        }
    }

    impl TriSurface for Mesh {
        fn nodes(&self) -> u32 {
            self.points.len() as u32
        }

        fn point(&self, n: u32) -> Option<DVec3> {
            self.points.get(n as usize).copied()
        }

        fn triangle(&self, t: u32) -> Option<[u32; 3]> {
            self.tris.get(t as usize).copied()
        }

        fn triangles(&self) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
            (0u32..).zip(self.tris.iter().copied())
        }

        fn triangles_at(&self, n: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
            self.round[n as usize]
                .iter()
                .map(|&t| (t, self.tris[t as usize]))
        }
    }

    /// `nx × ny` cells `w` wide and `h` tall, flat, each row moved along by
    /// `h · tan(shear)` from the one below, every cell split on the diagonal
    /// between its two acute corners: each of its triangles has a corner of a
    /// right angle and `shear`. Node `(ix, iy)` is `iy · (nx + 1) + ix`.
    fn sheared(nx: u32, ny: u32, w: f64, h: f64, shear: f64) -> Mesh {
        let lean = shear.to_radians().tan();
        let mut points = Vec::new();
        for iy in 0..=ny {
            for ix in 0..=nx {
                let y = f64::from(iy) * h;
                points.push(glam::dvec3(f64::from(ix) * w + y * lean, y, 0.0));
            }
        }
        let mut tris = Vec::new();
        for iy in 0..ny {
            for ix in 0..nx {
                let a = iy * (nx + 1) + ix;
                let (b, c, d) = (a + 1, a + nx + 2, a + nx + 1);
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            }
        }
        Mesh::new(points, tris)
    }

    /// A flat grid of `n × n` cells `pitch` apart, each node moved by up to
    /// `jitter` of a pitch each way, and each cell split on its rising
    /// diagonal.
    fn jittered(n: u32, pitch: f64, jitter: f64) -> Mesh {
        // Not random: the same nodes every run.
        let shake = |i: u64| {
            let mut z = i.wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            (z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        let mut points = Vec::new();
        for iy in 0..=n {
            for ix in 0..=n {
                let k = u64::from(iy * (n + 1) + ix);
                let (dx, dy) = (shake(2 * k), shake(2 * k + 1));
                points.push(glam::dvec3(
                    (f64::from(ix) + jitter * dx) * pitch,
                    (f64::from(iy) + jitter * dy) * pitch,
                    0.0,
                ));
            }
        }
        let mut tris = Vec::new();
        for iy in 0..n {
            for ix in 0..n {
                let a = iy * (n + 1) + ix;
                let (b, c, d) = (a + 1, a + n + 2, a + n + 1);
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            }
        }
        Mesh::new(points, tris)
    }

    /// A plane front moving along each of `degrees` across flat `mesh`,
    /// seeded exactly behind the line through `centre` across it and
    /// everywhere not `inside`: the worst error at a node not seeded, for
    /// each direction its own, and how many nodes that was over.
    ///
    /// Seeded outside, so that nothing the surface's edge gets wrong is
    /// carried in: a node on the edge is reached from outside the surface,
    /// which no triangle carries, nor any unfolding.
    fn plane_fronts(
        mesh: &Mesh,
        centre: DVec2,
        inside: impl Fn(DVec2) -> bool,
        degrees: &[f64],
    ) -> Vec<(f64, f64, usize)> {
        degrees
            .iter()
            .map(|&deg| {
                let normal = heading(deg);
                // Shifted so every distance is positive.
                let exact = |n: u32| mesh.xy(n).dot(normal) + 100.0;
                let seeded =
                    |n: u32| (mesh.xy(n) - centre).dot(normal) < 0.0 || !inside(mesh.xy(n));
                let seeds: Vec<Seed> = (0..mesh.nodes())
                    .filter(|&n| seeded(n))
                    .map(|n| Seed {
                        node: n,
                        distance: exact(n),
                    })
                    .collect();
                let field = march(mesh, &seeds, |n| mesh.point(n));
                let errors: Vec<f64> = (0..mesh.nodes())
                    .filter(|&n| !seeded(n))
                    .map(|n| (at(&field, n).unwrap() - exact(n)).abs())
                    .collect();
                (
                    deg,
                    errors.iter().copied().fold(0.0, f64::max),
                    errors.len(),
                )
            })
            .collect()
    }

    /// The direction `degrees` from X.
    fn heading(degrees: f64) -> DVec2 {
        let a = degrees.to_radians();
        dvec2(a.cos(), a.sin())
    }

    /// Every front of `fronts` exact to rounding, over enough nodes to say so.
    fn all_exact(fronts: &[(f64, f64, usize)], enough: usize) {
        assert!(
            fronts
                .iter()
                .all(|&(_, worst, count)| worst < 1e-9 && count >= enough),
            "(direction, worst, nodes): {fronts:?}"
        );
    }

    /// Cells three times as tall as wide, sheared so that every triangle has
    /// a corner of 95°: a plane front is carried exactly whichever way it
    /// goes, through the obtuse corners as through the others.
    #[test]
    fn a_plane_front_is_carried_exactly_across_sheared_cells() {
        let (w, h, shear) = (0.1, 0.3, 5.0);
        let mesh = sheared(100, 34, w, h, shear);
        let lean = f64::to_radians(shear).tan();
        // Inside the parallelogram the cells make.
        let inside = move |p: DVec2| {
            let u = p.x - p.y * lean;
            (0.5..=9.5).contains(&u) && (0.5..=9.7).contains(&p.y)
        };
        let centre = dvec2(5.0 + 5.1 * lean, 5.1);
        let degrees = [0.0, 17.0, 60.0, 95.0, 150.0, 200.0, 263.0, 300.0];
        all_exact(&plane_fronts(&mesh, centre, inside, &degrees), 1000);
    }

    /// A ladder of cells a hundredth as wide as tall, sheared 2°: the corner
    /// that splits an obtuse one is several cells along, and a front coming
    /// across the ladder through the obtuse corners is still carried exactly.
    /// Seeded along one rail and checked along the other, each node's way back
    /// crossing the ladder to the seeded rail.
    #[test]
    fn a_plane_front_is_carried_exactly_across_a_ladder() {
        let (w, h, shear) = (0.01, 1.0, 2.0);
        let cells = 600;
        let mesh = sheared(cells, 1, w, h, shear);
        let length = f64::from(cells) * w;
        // Each rail's obtuse corners, along the bottom where the front comes
        // from the top's left, along the top where it comes from the bottom's
        // right.
        for (degrees, rail) in [
            (-20.0, 0.0),
            (-45.0, 0.0),
            (-70.0, 0.0),
            (110.0, h),
            (160.0, h),
        ] {
            let inside =
                move |p: DVec2| (p.y - rail).abs() < 1e-9 && (1.0..=length - 1.0).contains(&p.x);
            // Nothing behind the front but what is outside.
            let behind = -1000.0 * heading(degrees);
            all_exact(&plane_fronts(&mesh, behind, inside, &[degrees]), 300);
        }
    }

    /// Nodes moved at random, some corners obtuse and some not: a plane front
    /// is carried exactly.
    #[test]
    fn a_plane_front_is_carried_exactly_across_jittered_nodes() {
        let mesh = jittered(60, 0.1, 0.3);
        let inside = |p: DVec2| (0.5..=5.5).contains(&p.x) && (0.5..=5.5).contains(&p.y);
        let obtuse = Unfolded::new(&mesh, |n| mesh.point(n)).unfolding();
        assert!(obtuse.obtuse > 500, "{obtuse:?}");
        let degrees = [10.0, 45.0, 100.0, 190.0, 250.0, 333.0];
        all_exact(&plane_fronts(&mesh, dvec2(3.0, 3.0), inside, &degrees), 500);
    }

    /// From a point, on the sheared cells, the error is first order: it falls
    /// as the cells shrink.
    #[test]
    fn a_point_source_is_first_order_across_sheared_cells() {
        let shear = 5.0f64;
        let lean = shear.to_radians().tan();
        let error = |w: f64| {
            let h = 3.0 * w;
            let mesh = sheared((12.0 / w) as u32, (10.5 / h) as u32, w, h, shear);
            let centre = dvec2(6.0 + 5.25 * lean, 5.25);
            let r = |n: u32| mesh.xy(n).distance(centre);
            // A seeded disc two cells tall across, exactly.
            let seeds: Vec<Seed> = (0..mesh.nodes())
                .filter(|&n| r(n) <= 2.0 * h + 1e-9)
                .map(|n| Seed {
                    node: n,
                    distance: r(n),
                })
                .collect();
            let field = march(&mesh, &seeds, |n| mesh.point(n));
            (0..mesh.nodes())
                .filter(|&n| (3.0..4.5).contains(&r(n)))
                .map(|n| (at(&field, n).unwrap() - r(n)).abs())
                .fold(0.0, f64::max)
        };
        let coarse = error(0.1);
        let fine = error(0.05);
        // First order: within about a cell's height, and falling with it.
        assert!(coarse < 0.3, "coarse {coarse}");
        assert!(fine < coarse * 0.75, "fine {fine}, coarse {coarse}");
    }

    /// The value at `c` of the plane front at unit speed that has `ta` at `a`
    /// and `tb` at `b`, coming to `c` from across the line through them.
    fn plane_front_at(a: (DVec2, f64), b: (DVec2, f64), c: DVec2) -> f64 {
        let ((pa, ta), (pb, tb)) = (a, b);
        let ab = pb - pa;
        let len2 = ab.length_squared();
        let along = (tb - ta) / len2;
        let across = (1.0 - (tb - ta) * (tb - ta) / len2).sqrt() / len2.sqrt();
        // The way the front goes: its share along AB, and the rest square to
        // it, toward the side `c` is on.
        let side = if ab.perp_dot(c - pa) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let n = ab * along + ab.perp() * (side * across);
        ta + n.dot(c - pa)
    }

    /// An obtuse corner at the surface's edge, with nothing across from it to
    /// unfold, whose own update is causal: the front, laid flat across the
    /// triangle from its two other corners, comes to it from within the
    /// triangle and after both. It is taken, below the way along either edge.
    #[test]
    fn an_obtuse_corner_at_the_edge_takes_its_causal_update() {
        let mesh = Mesh::new(
            vec![
                glam::dvec3(0.0, 0.0, 0.0),
                glam::dvec3(1.0, 0.0, 0.0),
                glam::dvec3(-0.3, 1.0, 0.0),
            ],
            vec![[0, 1, 2]],
        );
        let seeds = [
            Seed {
                node: 1,
                distance: 0.5,
            },
            Seed {
                node: 2,
                distance: 0.2,
            },
        ];
        let (field, unfolding) = march_counting(&mesh, &seeds, |n| mesh.point(n));
        let edge = |n: u32| mesh.xy(0).distance(mesh.xy(n));
        let nearer = (0.5 + edge(1)).min(0.2 + edge(2));
        let front = plane_front_at((mesh.xy(1), 0.5), (mesh.xy(2), 0.2), mesh.xy(0));
        let got = at(&field, 0).unwrap();
        assert!((got - front).abs() < 1e-9, "{got} {front}");
        assert!(got < nearer - 0.2 && got > 0.5, "{got} {nearer}");
        assert_eq!(
            unfolding,
            Unfolding {
                obtuse: 1,
                at_edge: 1,
                ..Unfolding::default()
            }
        );
    }

    /// The same corner where the front, coming from A, reaches it before it
    /// reaches B: its own update is not causal, and with nothing to unfold it
    /// keeps the way along the nearer edge. The limit of the march.
    #[test]
    fn an_obtuse_corner_at_the_edge_whose_update_is_not_causal_keeps_the_edge() {
        let mesh = Mesh::new(
            vec![
                glam::dvec3(0.0, 0.0, 0.0),
                glam::dvec3(1.0, 0.0, 0.0),
                glam::dvec3(-0.3, 1.0, 0.0),
            ],
            vec![[0, 1, 2]],
        );
        // A front from A heading 16 degrees off the way to C: it passes C,
        // then B, both before A's edge would reach C, so B is known first.
        let way = glam::dvec2(
            -(16.0_f64.to_radians().cos()),
            -(16.0_f64.to_radians().sin()),
        );
        let front = |n: u32| way.dot(mesh.xy(n) - mesh.xy(1));
        assert!(front(0) < front(2) && front(2) < 1.0);
        let seeds = [
            Seed {
                node: 1,
                distance: 0.0,
            },
            Seed {
                node: 2,
                distance: front(2),
            },
        ];
        let (field, unfolding) = march_counting(&mesh, &seeds, |n| mesh.point(n));
        let edge = |n: u32| mesh.xy(0).distance(mesh.xy(n));
        let nearer = edge(1).min(front(2) + edge(2));
        assert_eq!(at(&field, 0), Some(nearer));
        assert_eq!(unfolding.at_edge, 1);
    }

    /// A node lying almost on the line between two others, its only triangle
    /// with them, a corner of 165 or of 177.5 degrees, nothing beyond the far
    /// edge to unfold: a front coming square across that edge reaches it a
    /// hair after, as laying the triangle flat says, not along an edge.
    #[test]
    fn a_node_almost_on_the_line_between_two_takes_the_front_across() {
        for degrees in [165.0_f64, 177.5] {
            let off = (0.5 * (180.0 - degrees)).to_radians().tan();
            let mesh = Mesh::new(
                vec![
                    glam::dvec3(off, 0.0, 0.0),
                    glam::dvec3(0.0, -1.0, 0.0),
                    glam::dvec3(0.0, 1.0, 0.0),
                ],
                vec![[0, 1, 2]],
            );
            let seeds = [
                Seed {
                    node: 1,
                    distance: 0.0,
                },
                Seed {
                    node: 2,
                    distance: 0.0,
                },
            ];
            let (field, unfolding) = march_counting(&mesh, &seeds, |n| mesh.point(n));
            let got = at(&field, 0).unwrap();
            assert!((got - off).abs() < 1e-9, "{degrees}: {got} {off}");
            assert_eq!(unfolding.at_edge, 1, "{degrees}");
        }
    }

    /// An obtuse corner whose own update is not causal, the front coming to
    /// it before the further of its two other corners, is split as before:
    /// across the virtual edge to the corner beyond, the plane front is
    /// carried to it exactly.
    #[test]
    fn an_obtuse_corner_whose_update_is_not_causal_is_split() {
        let s3 = 3.0_f64.sqrt() / 2.0;
        let points = vec![
            glam::dvec3(0.0, 0.0, 0.0),
            glam::dvec3(-s3, 0.5, 0.0),
            glam::dvec3(s3, 0.5, 0.0),
            glam::dvec3(0.0, 1.5, 0.0),
        ];
        let mesh = Mesh::new(points.clone(), vec![[0, 1, 2], [1, 3, 2]]);
        let way = glam::dvec2(50.0_f64.to_radians().sin(), -50.0_f64.to_radians().cos());
        let front = |n: usize| 2.0 + way.dot(points[n].truncate());
        let seeds: Vec<Seed> = (1..4)
            .map(|n| Seed {
                node: n as u32,
                distance: front(n),
            })
            .collect();
        // The triangle's own update is not causal: along the edge.
        let own = update((points[1], front(1)), (points[2], front(2)), points[0]);
        let edges = (front(1) + 1.0).min(front(2) + 1.0);
        assert!(
            (own - edges).abs() < 1e-12 && own > front(0) + 0.01,
            "{own} {edges}"
        );
        let (field, unfolding) = march_counting(&mesh, &seeds, |n| mesh.point(n));
        let got = at(&field, 0).unwrap();
        assert!((got - front(0)).abs() < 1e-9, "{got} {}", front(0));
        assert_eq!(
            unfolding,
            Unfolding {
                obtuse: 1,
                split: 1,
                ..Unfolding::default()
            }
        );
    }

    /// A corner so obtuse that the corner splitting it is further than
    /// [`UNFOLD_LIMIT`] triangles away is left as it was, and counted.
    #[test]
    fn a_corner_past_the_limit_is_counted() {
        let mesh = sheared(300, 1, 0.01, 1.0, 30.0);
        let counts = Unfolded::new(&mesh, |n| mesh.point(n)).unfolding();
        assert!(counts.at_limit > 200, "{counts:?}");
        assert_eq!(
            counts.obtuse,
            counts.split + counts.at_edge + counts.at_limit + counts.flat
        );
    }

    /// Unfolded once and marched again and again, from one set of seeds and
    /// then another and back, each field is the one march gives, bit for bit:
    /// on jittered nodes.
    #[test]
    fn a_surface_unfolded_once_marches_as_each_march_would() {
        let mesh = jittered(30, 0.1, 0.3);
        let position = |n: u32| mesh.point(n);
        let from = |nodes: &[u32]| -> Vec<Seed> {
            nodes
                .iter()
                .map(|&node| Seed {
                    node,
                    distance: 0.0,
                })
                .collect()
        };
        let (one, two) = (from(&[0, 1, 2]), from(&[480, 481]));
        let unfolded = Unfolded::new(&mesh, position);
        let counts = unfolded.unfolding();
        assert!(counts.split > 50, "{counts:?}");
        for seeds in [&one, &two, &one] {
            let again = unfolded.march(&mesh, seeds, position);
            let fresh = march(&mesh, seeds, position);
            assert_eq!(again.len(), fresh.len());
            assert!(
                again
                    .iter()
                    .zip(&fresh)
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
    }
}
