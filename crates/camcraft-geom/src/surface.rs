//! A surface held as a mesh of its own: nodes with their places and classes,
//! triangles, and the triangles round each node, asked nothing of how it is
//! seen from above.
//!
//! # Made of pieces
//!
//! [`SurfaceMesh::of_pieces`] takes the nodes a surface is made of and its
//! triangles, each over a lattice triangle seen from above. The mesh knows
//! which lattice node each sampled node was sampled at, which band each node
//! and triangle is of, the edges round each band, and which triangles were
//! kept whole. Seen over its lattice ([`SurfaceMesh::overhead`]) it says what
//! is under a place seen from above ([`FromAbove`]).
//!
//! # Pieces and how many holes
//!
//! [`pieces`] finds the pieces a set of nodes falls into, joined through the
//! triangles they share, on any surface; [`euler_numbers`] counts each piece's
//! `V − E + F`, pieces less holes, nought for a piece running round one hole.

use glam::DVec3;
use rayon::prelude::*;

use crate::cut::{Chain, NO_BAND};
use crate::trigrid::{FromAbove, TriSurface};

/// No triangle: a slot of the grid whose triangle does not exist.
const NONE: u32 = u32::MAX;

/// Where a node of a [`SurfaceMesh`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Sampled at this node of the grid it was built from.
    Sampled(u32),
    /// Made where the class changes along an edge of the grid: on a band's
    /// border.
    Border,
    /// Made where a lattice edge crosses a level, up a wall or a steep slope
    /// ([`crate::tool_surface`]).
    Level,
}

/// What a mesh is made of, piece by piece ([`SurfaceMesh::of_pieces`]).
#[derive(Debug, Clone)]
pub struct Pieces {
    /// Each node's place.
    pub places: Vec<DVec3>,
    /// Where each node came from.
    pub origin: Vec<Origin>,
    /// Each node's class; a border node's is what lies past it.
    pub class: Vec<u32>,
    /// Each triangle's corners, facing out of the ground.
    pub corners: Vec<[u32; 3]>,
    /// Whether each triangle is a lattice triangle left whole.
    pub whole: Vec<bool>,
    /// The lattice triangle each triangle lies over, seen from above.
    pub slots: Vec<u32>,
    /// The spacing it was laid out at.
    pub spacing: f64,
}

/// A surface as nodes, triangles and the triangles round each node.
#[derive(Debug, Clone)]
pub struct SurfaceMesh {
    /// Each node's place; its height NaN where it has none.
    places: Vec<DVec3>,
    origin: Vec<Origin>,
    /// Each node's class; a border node's is what lies past it.
    class: Vec<u32>,
    /// Each node's band; a border node's is the band it borders.
    band: Vec<u32>,
    /// Each triangle's corners, by id; [`NONE`] where it does not exist.
    corners: Vec<[u32; 3]>,
    /// Whether each triangle was kept whole, not a piece of a cut cell.
    whole: Vec<bool>,
    /// Where each node's triangles start in `round`: one more than the nodes.
    round_start: Vec<u32>,
    round: Vec<u32>,
    /// The edges round each band.
    edges: Vec<Vec<Chain>>,
    spacing: f64,
    /// Each lattice node's node, `NONE` where it has none: for a mesh made
    /// of pieces.
    of_sampled: Vec<u32>,
    /// Where each lattice triangle's triangles start in `over`, one more
    /// than the lattice's triangles, and the list: for a mesh made of
    /// pieces, what lies over a place seen from above.
    over_start: Vec<u32>,
    over: Vec<u32>,
}

impl SurfaceMesh {
    /// A mesh made of `pieces` over a lattice of `lattice_nodes` nodes: its
    /// bands the pieces of its triangles joined across the edges they share,
    /// numbered by their least triangle; a node's band its triangles'; the
    /// edges round each band its sides of one triangle between two border
    /// nodes, in order with the band on their left, as each triangle faces.
    pub fn of_pieces(pieces: Pieces, lattice_nodes: usize) -> Self {
        let Pieces {
            places,
            origin,
            class,
            corners,
            whole,
            slots,
            spacing,
        } = pieces;
        let count = places.len();
        // The triangles round each node.
        let mut round_start = vec![0u32; count + 1];
        for c in &corners {
            for &n in c {
                if let Some(s) = round_start.get_mut(n as usize + 1) {
                    *s += 1;
                }
            }
        }
        for i in 1..round_start.len() {
            let before = round_start.get(i - 1).copied().unwrap_or(0);
            if let Some(s) = round_start.get_mut(i) {
                *s += before;
            }
        }
        let mut fill = round_start.clone();
        let mut round = vec![0u32; corners.len() * 3];
        for (t, c) in (0u32..).zip(&corners) {
            for &n in c {
                if let Some(at) = fill.get_mut(n as usize) {
                    if let Some(s) = round.get_mut(*at as usize) {
                        *s = t;
                    }
                    *at += 1;
                }
            }
        }
        // Each side, by its ends lower first, and the triangles it is of.
        // Sorted by their ends, then by triangle, so each side's triangles
        // lie together in order; and for each triangle's side, where they
        // lie: one sort and no table of lists, which on a large surface took
        // longer than all the rest.
        let mut sides: Vec<(u32, u32, u32)> = (0u32..)
            .zip(&corners)
            .flat_map(|(t, c)| {
                [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])]
                    .into_iter()
                    .zip(0u32..)
                    .map(move |((a, b), k)| (a.min(b), a.max(b), 3 * t + k))
            })
            .collect();
        sides.par_sort_unstable();
        let mut shared = vec![(0u32, 0u32); sides.len()];
        let mut from = 0;
        while from < sides.len() {
            let ends = sides.get(from).map(|s| (s.0, s.1));
            let mut to = from + 1;
            while to < sides.len() && sides.get(to).map(|s| (s.0, s.1)) == ends {
                to += 1;
            }
            let range = (
                u32::try_from(from).unwrap_or(u32::MAX),
                u32::try_from(to).unwrap_or(u32::MAX),
            );
            for s in sides.get(from..to).into_iter().flatten() {
                if let Some(r) = shared.get_mut(s.2 as usize) {
                    *r = range;
                }
            }
            from = to;
        }
        // The triangles of side `k` of triangle `t`, in order.
        let of_side = |t: usize, k: usize| {
            let (from, to) = shared.get(3 * t + k).copied().unwrap_or((0, 0));
            sides
                .get(from as usize..to as usize)
                .into_iter()
                .flatten()
                .map(|s| s.2 / 3)
        };
        // The bands: triangles joined across the sides they share.
        let mut tri_band = vec![NONE; corners.len()];
        let mut bands = 0u32;
        for start in 0..corners.len() {
            if tri_band.get(start) != Some(&NONE) {
                continue;
            }
            let mut stack = vec![start];
            if let Some(s) = tri_band.get_mut(start) {
                *s = bands;
            }
            while let Some(t) = stack.pop() {
                for k in 0..3 {
                    for u in of_side(t, k) {
                        if let Some(s) = tri_band.get_mut(u as usize)
                            && *s == NONE
                        {
                            *s = bands;
                            stack.push(u as usize);
                        }
                    }
                }
            }
            bands += 1;
        }
        let mut band = vec![NO_BAND; count];
        for (t, c) in corners.iter().enumerate() {
            let b = tri_band.get(t).copied().unwrap_or(NO_BAND);
            for &n in c {
                if let Some(s) = band.get_mut(n as usize)
                    && *s == NO_BAND
                {
                    *s = b;
                }
            }
        }
        // The edges round each band: each side of one triangle between two
        // border nodes, the way the triangle runs round it, so the band is
        // on its left.
        let border = |n: u32| origin.get(n as usize) == Some(&Origin::Border);
        let mut onward: std::collections::BTreeMap<u32, Vec<(u32, u32)>> =
            std::collections::BTreeMap::new();
        let mut into = vec![0u32; count];
        for (t, c) in (0u32..).zip(&corners) {
            for (k, (a, b)) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])]
                .into_iter()
                .enumerate()
            {
                let one = of_side(t as usize, k).count() == 1;
                if one && border(a) && border(b) {
                    onward.entry(a).or_default().push((b, t));
                    if let Some(s) = into.get_mut(b as usize) {
                        *s += 1;
                    }
                }
            }
        }
        let mut edges: Vec<Vec<Chain>> = (0..bands).map(|_| Vec::new()).collect();
        let take = |a: u32, onward: &mut std::collections::BTreeMap<u32, Vec<(u32, u32)>>| {
            onward
                .get_mut(&a)
                .filter(|next| !next.is_empty())
                .map(|next| next.remove(0))
        };
        // Open pieces first, from where nothing runs in; then closed ones.
        let starts: Vec<u32> = onward
            .keys()
            .copied()
            .filter(|&a| into.get(a as usize) == Some(&0))
            .chain(onward.keys().copied())
            .collect();
        for first in starts {
            while let Some((mut b, mut t)) = take(first, &mut onward) {
                let mut cuts = vec![first];
                let mut through = vec![t];
                let closed = loop {
                    if b == first {
                        break true;
                    }
                    cuts.push(b);
                    match take(b, &mut onward) {
                        Some((c, u)) => {
                            through.push(u);
                            (b, t) = (c, u);
                        }
                        None => {
                            // The end: the triangle it came along.
                            through.push(t);
                            break false;
                        }
                    }
                };
                let b = tri_band.get(*through.first().unwrap_or(&0) as usize);
                if let Some(own) = b.and_then(|&b| edges.get_mut(b as usize)) {
                    own.push(Chain {
                        cuts,
                        through,
                        closed,
                    });
                }
            }
        }
        // What lies over each lattice triangle, and each lattice node's
        // node.
        let lattice_tris = slots.iter().map(|&s| s as usize + 1).max().unwrap_or(0);
        let mut over_start = vec![0u32; lattice_tris + 1];
        for &s in &slots {
            if let Some(c) = over_start.get_mut(s as usize + 1) {
                *c += 1;
            }
        }
        for i in 1..over_start.len() {
            let before = over_start.get(i - 1).copied().unwrap_or(0);
            if let Some(s) = over_start.get_mut(i) {
                *s += before;
            }
        }
        let mut fill = over_start.clone();
        let mut over = vec![0u32; slots.len()];
        for (t, &s) in (0u32..).zip(&slots) {
            if let Some(at) = fill.get_mut(s as usize) {
                if let Some(o) = over.get_mut(*at as usize) {
                    *o = t;
                }
                *at += 1;
            }
        }
        let mut of_sampled = vec![NONE; lattice_nodes];
        for (n, o) in (0u32..).zip(&origin) {
            if let Origin::Sampled(m) = *o
                && let Some(s) = of_sampled.get_mut(m as usize)
            {
                *s = n;
            }
        }
        Self {
            places,
            origin,
            class,
            band,
            corners,
            whole,
            round_start,
            round,
            edges,
            spacing,
            of_sampled,
            over_start,
            over,
        }
    }

    /// The node sampled at lattice node `n`, where there is one.
    pub fn sampled_at(&self, n: u32) -> Option<u32> {
        self.of_sampled
            .get(n as usize)
            .copied()
            .filter(|&v| v != NONE)
    }

    /// The triangles over lattice triangle `slot`, seen from above, of a mesh
    /// made of pieces.
    pub fn over(&self, slot: u32) -> &[u32] {
        let at = |i: usize| self.over_start.get(i).map_or(0, |&s| s as usize);
        let i = slot as usize;
        if i + 1 >= self.over_start.len() {
            return &[];
        }
        self.over.get(at(i)..at(i + 1)).unwrap_or_default()
    }

    /// It seen from above over `grid`, the lattice its pieces were made on:
    /// at a place, the highest of its triangles there.
    pub fn overhead<'a>(&'a self, grid: &'a crate::trigrid::TriGrid) -> Overhead<'a> {
        Overhead { mesh: self, grid }
    }

    /// Node `n`'s place, its height NaN where it has none: as found, where
    /// [`point`](TriSurface::point) is only a defined node's.
    pub fn place(&self, n: u32) -> Option<DVec3> {
        self.places.get(usize::try_from(n).ok()?).copied()
    }

    /// Where node `n` came from.
    pub fn origin(&self, n: u32) -> Option<Origin> {
        self.origin.get(usize::try_from(n).ok()?).copied()
    }

    /// Every node's class made what `to` makes of it.
    pub fn map_classes(&mut self, to: impl Fn(u32) -> u32) {
        for class in &mut self.class {
            *class = to(*class);
        }
    }

    /// Node `n`'s class; a border node's is what lies past it.
    pub fn class(&self, n: u32) -> Option<u32> {
        self.class.get(usize::try_from(n).ok()?).copied()
    }

    /// Node `n`'s band, or [`NO_BAND`]; a border node's is the band it
    /// borders.
    pub fn band(&self, n: u32) -> u32 {
        usize::try_from(n)
            .ok()
            .and_then(|i| self.band.get(i))
            .copied()
            .unwrap_or(NO_BAND)
    }

    /// How many bands there are.
    pub fn bands(&self) -> u32 {
        u32::try_from(self.edges.len()).unwrap_or(0)
    }

    /// The edges round band `b`, each its border nodes in order with the
    /// band on its left and the band's triangle each piece of it runs along.
    pub fn edges(&self, b: u32) -> &[Chain] {
        usize::try_from(b)
            .ok()
            .and_then(|i| self.edges.get(i))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether triangle `t` exists and is a lattice triangle kept whole, not
    /// a piece of a cell cut where the class changes or by a level: one whose
    /// plane says something of the ground across it, where a cut cell's
    /// pieces may be slivers.
    pub fn whole(&self, t: u32) -> bool {
        usize::try_from(t)
            .ok()
            .and_then(|i| self.whole.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// The spacing the mesh was laid out at, in millimetres: about how long
    /// its edges are.
    pub fn spacing(&self) -> f64 {
        self.spacing
    }
}

impl TriSurface for SurfaceMesh {
    fn nodes(&self) -> u32 {
        u32::try_from(self.places.len()).unwrap_or(0)
    }

    fn point(&self, n: u32) -> Option<DVec3> {
        let p = *self.places.get(usize::try_from(n).ok()?)?;
        p.z.is_finite().then_some(p)
    }

    fn triangle(&self, t: u32) -> Option<[u32; 3]> {
        let c = *self.corners.get(usize::try_from(t).ok()?)?;
        (c[0] != NONE).then_some(c)
    }

    fn triangles(&self) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        (0u32..)
            .zip(&self.corners)
            .filter(|(_, c)| c[0] != NONE)
            .map(|(t, &c)| (t, c))
    }

    fn triangles_at(&self, n: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        let at = |i: usize| {
            self.round_start
                .get(i)
                .and_then(|&s| usize::try_from(s).ok())
                .unwrap_or(0)
        };
        let i = usize::try_from(n).unwrap_or(usize::MAX);
        let (from, to) = if i < self.places.len() {
            (at(i), at(i + 1))
        } else {
            (0, 0)
        };
        self.round
            .get(from..to)
            .unwrap_or_default()
            .iter()
            .filter_map(|&t| self.triangle(t).map(|c| (t, c)))
    }
}

/// A mesh made of pieces seen from above over the lattice it was made on
/// ([`SurfaceMesh::overhead`]): what is under a place is the highest of the
/// triangles over the lattice triangle there that hold the place seen from
/// above, so over a wall, the top's.
#[derive(Debug, Clone, Copy)]
pub struct Overhead<'a> {
    mesh: &'a SurfaceMesh,
    grid: &'a crate::trigrid::TriGrid,
}

impl TriSurface for Overhead<'_> {
    fn nodes(&self) -> u32 {
        self.mesh.nodes()
    }

    fn point(&self, n: u32) -> Option<DVec3> {
        self.mesh.point(n)
    }

    fn triangle(&self, t: u32) -> Option<[u32; 3]> {
        self.mesh.triangle(t)
    }

    fn triangles(&self) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        self.mesh.triangles()
    }

    fn triangles_at(&self, n: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        self.mesh.triangles_at(n)
    }
}

impl FromAbove for Overhead<'_> {
    fn xy(&self, n: u32) -> Option<glam::DVec2> {
        self.mesh.place(n).map(DVec3::truncate)
    }

    fn locate(&self, p: glam::DVec2) -> Option<u32> {
        let slot = self.grid.locate(p)?;
        let mut best: Option<(u32, f64)> = None;
        for &t in self.mesh.over(slot) {
            let Some([a, b, c]) = self.mesh.triangle(t) else {
                continue;
            };
            let (Some(pa), Some(pb), Some(pc)) =
                (self.mesh.point(a), self.mesh.point(b), self.mesh.point(c))
            else {
                continue;
            };
            let (ab, ac, ap) = (
                (pb - pa).truncate(),
                (pc - pa).truncate(),
                p - pa.truncate(),
            );
            let det = ab.perp_dot(ac);
            if det.abs() <= 1e-18 {
                continue;
            }
            let v = ap.perp_dot(ac) / det;
            let w = ab.perp_dot(ap) / det;
            let slack = -1e-9;
            if v < slack || w < slack || v + w > 1.0 - slack {
                continue;
            }
            let z = pa.z + v * (pb.z - pa.z) + w * (pc.z - pa.z);
            if best.is_none_or(|(_, h)| z > h) {
                best = Some((t, z));
            }
        }
        best.map(|(t, _)| t)
    }

    fn pitch(&self) -> f64 {
        self.grid.pitch()
    }
}

/// Which piece each node of `surface` that `member` says is of falls into,
/// joined to another through a triangle they are both corners of, or
/// `u32::MAX`; and how many pieces there are. Pieces are numbered in the
/// order of their lowest node.
pub fn pieces(surface: &impl TriSurface, member: impl Fn(u32) -> bool) -> (Vec<u32>, u32) {
    let count = surface.nodes();
    let mut piece = vec![u32::MAX; usize::try_from(count).unwrap_or(0)];
    let mut pieces = 0u32;
    let slot = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
    for start in 0..count {
        if !member(start) || piece.get(slot(start)) != Some(&u32::MAX) {
            continue;
        }
        if let Some(p) = piece.get_mut(slot(start)) {
            *p = pieces;
        }
        let mut stack = vec![start];
        while let Some(n) = stack.pop() {
            for (_, corners) in surface.triangles_at(n) {
                for m in corners {
                    if member(m)
                        && let Some(p) = piece.get_mut(slot(m))
                        && *p == u32::MAX
                    {
                        *p = pieces;
                        stack.push(m);
                    }
                }
            }
        }
        pieces += 1;
    }
    (piece, pieces)
}

/// Each of the `count` pieces' `V − E + F` on `surface`, `piece` each node's
/// ([`pieces`]): its nodes, less the edges between two of them, and the
/// triangles of three. Pieces less holes: nought for one piece round one
/// hole.
pub fn euler_numbers(surface: &impl TriSurface, piece: &[u32], count: u32) -> Vec<i64> {
    let of = |n: u32| {
        usize::try_from(n)
            .ok()
            .and_then(|i| piece.get(i))
            .copied()
            .filter(|&p| p < count)
    };
    let mut euler = vec![0i64; usize::try_from(count).unwrap_or(0)];
    let mut add = |p: u32, by: i64| {
        if let Some(e) = usize::try_from(p).ok().and_then(|i| euler.get_mut(i)) {
            *e += by;
        }
    };
    for n in 0..surface.nodes() {
        if let Some(p) = of(n) {
            add(p, 1);
        }
    }
    // Each edge once: both its ends in one piece.
    let mut edges: Vec<(u32, u32, u32)> = Vec::new();
    for (_, [a, b, c]) in surface.triangles() {
        let (pa, pb, pc) = (of(a), of(b), of(c));
        for ((u, pu), (v, pv)) in [((a, pa), (b, pb)), ((b, pb), (c, pc)), ((c, pc), (a, pa))] {
            if let (Some(p), Some(q)) = (pu, pv)
                && p == q
            {
                edges.push((p, u.min(v), u.max(v)));
            }
        }
        if let (Some(p), Some(q), Some(r)) = (pa, pb, pc)
            && p == q
            && q == r
        {
            add(p, 1);
        }
    }
    edges.sort_unstable();
    edges.dedup();
    for (p, ..) in edges {
        add(p, -1);
    }
    euler
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;
    use crate::trigrid::TriGrid;
    use glam::{DVec2, dvec2};

    fn grid(n: u32, z: impl Fn(DVec2) -> f32) -> TriGrid {
        let flat = TriGrid::new(DVec2::ZERO, 0.5, n, n, vec![0.0; (n * n) as usize]).unwrap();
        let heights = (0..flat.nodes()).map(|m| z(flat.xy(m).unwrap())).collect();
        TriGrid::new(DVec2::ZERO, 0.5, n, n, heights).unwrap()
    }

    /// A ring of nodes is one piece round one hole, its Euler number nought;
    /// a disc is one.
    #[test]
    fn a_ring_has_euler_number_nought() {
        let g = grid(31, |_| 0.0);
        let centre = dvec2(7.5, 7.5);
        let ring = |n: u32| {
            let r = g.xy(n).unwrap().distance(centre);
            (3.0..5.0).contains(&r)
        };
        let (piece, count) = pieces(&g, ring);
        assert_eq!(count, 1);
        assert_eq!(euler_numbers(&g, &piece, count), vec![0]);
        let disc = |n: u32| g.xy(n).unwrap().distance(centre) < 4.0;
        let (piece, count) = pieces(&g, disc);
        assert_eq!(euler_numbers(&g, &piece, count), vec![1]);
    }
}
