//! Building the surface from the lattice, phase by phase: the lattice
//! triangles of the domain, each prism's polygon, the vertices placed by
//! their level moves, near ones made one, what each vertex is on, and the
//! polygons cut into triangles.

use std::collections::{HashMap, HashSet};

use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::polygon::{Polygon, creases, cut, loops, one_ring, rounds};
use super::prism::{faces_of, floor_level, level, prism};
use super::{
    Built, Crossing, Faces, Key, Lattice, Mismatch, Placed, ROUNDING, ToolSurface, Vertex,
};
use crate::timer::{Span, Timer};

/// A polygon of a prism over the lattice triangle in a slot, as crossings
/// in order, each with the faces of the prism it lies in.
type Prism = (u32, Vec<(Key, Faces)>);

/// A lattice triangle of the domain: its slot and its nodes.
type Slot = (u32, [u32; 3]);

/// How many triangles of the domain each lattice edge, by its ends, is of.
type EdgeTris = HashMap<(u32, u32), u32>;

/// How wide the cells are that vertices are filed in to be made one: no
/// narrower than the rounding they are made one within, so a place's cell and
/// those beside it hold every vertex that near it, and a thousand times it so
/// that few vertices share a cell; a hundred times and a hundred thousand
/// times post every held program the same.
const MERGE_CELL: f64 = ROUNDING * 1e3;

/// How many lattice triangles, or polygons, a thread takes at a time: fixed,
/// so what each piece of work holds is the same on any number of threads,
/// and the pieces are put together in their order.
const CHUNK: usize = 4096;

/// A vertex as placed: where it is, where it came from, and its class.
type Laid = (DVec3, Vertex, u32);

/// The lattice as the build reads it, and its levels.
struct Nodes<'l, 'a> {
    lattice: &'l Lattice<'a>,
    levels: (f64, f64),
}

impl Nodes<'_, '_> {
    /// Off the part where nothing is under the tool or it is below the
    /// Bottom.
    fn drop(&self, n: u32) -> Option<f64> {
        let bottom = self.lattice.bottom;
        self.lattice
            .drops
            .get(n as usize)
            .copied()
            .filter(|h| h.is_finite() && *h >= bottom)
    }

    /// One a node, as checked: the grid gives no node past them.
    fn class_of(&self, n: u32) -> u32 {
        self.lattice.classes.get(n as usize).copied().unwrap_or(0)
    }

    fn of_domain(&self, n: u32) -> bool {
        self.lattice
            .domain
            .get(n as usize)
            .copied()
            .unwrap_or(false)
    }

    fn xy(&self, n: u32) -> DVec2 {
        self.lattice.grid.xy(n).unwrap_or(DVec2::NAN)
    }

    /// Node `n`'s own vertex, at its drop.
    fn node_at(&self, n: u32) -> Laid {
        (
            self.xy(n).extend(self.drop(n).unwrap_or(f64::NAN)),
            Vertex::Node(n),
            self.class_of(n),
        )
    }

    /// The ends of the lattice edge from `a` to `b`, the one clear at the
    /// level of bits `bits` first, and the level.
    fn ends(&self, a: u32, b: u32, bits: u64) -> (u32, u32, f64) {
        let z = f64::from_bits(bits);
        let blocked_a = self.drop(a).is_some_and(|d| z < d);
        let (clear, blocked) = if blocked_a { (b, a) } else { (a, b) };
        (clear, blocked, z)
    }

    /// A foot of its own: a level vertex at its clear end's own drop.
    fn own_foot(&self, v: &Vertex) -> bool {
        match *v {
            Vertex::Level { clear, z, .. } => self.drop(clear) == Some(z),
            Vertex::Node(_) => false,
        }
    }

    /// The lattice triangles meshed, and how many triangles of the domain
    /// each lattice edge is of.
    fn triangles(&self) -> (Vec<Slot>, EdgeTris) {
        let grid = self.lattice.grid;
        let tris: Vec<Slot> = match self.lattice.triangles {
            Some(given) => given.to_vec(),
            None => (0..grid.triangle_slots())
                .filter_map(|t| grid.slot(t).map(|c| (t, c)))
                .filter(|(_, c)| c.iter().all(|&n| self.of_domain(n)))
                .collect(),
        };
        let mut edge_tris: EdgeTris = HashMap::new();
        for (_, c) in &tris {
            for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                *edge_tris.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        (tris, edge_tris)
    }

    /// Each prism's polygon, as crossings, in order: from the Bottom where
    /// a corner is off the part, else from the prism its lowest drop is
    /// in, a drop at a level being in the prism below it, never below the
    /// Bottom; each crossing with the faces of the prism it lies in.
    fn polygons(&self, tris: &[Slot], built: &mut Built) -> Vec<Prism> {
        let levels = self.levels;
        let plain = self.lattice.plain.filter(|p| p.len() == tris.len());
        let is_plain = |i: usize| plain.is_some_and(|p| p.get(i).copied().unwrap_or(false));
        // The sides of the triangles cut at the levels: a plain triangle has
        // their level vertices on a side it shares with one.
        let mut cut_sides: HashSet<(u32, u32)> = HashSet::new();
        if plain.is_some() {
            for (i, (_, c)) in tris.iter().enumerate() {
                if !is_plain(i) {
                    for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                        cut_sides.insert((a.min(b), a.max(b)));
                    }
                }
            }
        }
        // Each chunk of triangles on a thread of its own, its polygons and
        // its counts put together in the triangles' order.
        let chunks: Vec<(Vec<Prism>, Built)> = tris
            .par_chunks(CHUNK)
            .enumerate()
            .map(|(chunk, tris)| {
                let mut built = Built::default();
                let mut polygons: Vec<Prism> = Vec::new();
                for (i, (slot, c)) in (chunk * CHUNK..).zip(tris) {
                    let h = c.map(|n| self.drop(n));
                    if is_plain(i)
                        && let [Some(h0), Some(h1), Some(h2)] = h
                    {
                        polygons.push((*slot, self.plain_polygon(*c, [h0, h1, h2], &cut_sides)));
                        continue;
                    }
                    let Some(top) = h.iter().flatten().copied().reduce(f64::max) else {
                        continue;
                    };
                    let mut k = 0;
                    if h.iter().all(Option::is_some) {
                        let low = h.iter().flatten().copied().fold(f64::INFINITY, f64::min);
                        k = floor_level(low, levels);
                        if level(k, levels) >= low {
                            k -= 1;
                        }
                        k = k.max(0);
                    }
                    let k_top = floor_level(top, levels) + 1;
                    while k < k_top {
                        let (zb, zt) = (level(k, levels), level(k + 1, levels));
                        k += 1;
                        if let Some(poly) = prism(*c, h, (zb, zt), self.lattice.grid, &mut built) {
                            let poly = poly
                                .into_iter()
                                .map(|k| (k, faces_of(k, *c, (zb, zt))))
                                .collect();
                            polygons.push((*slot, poly));
                        }
                    }
                }
                (polygons, built)
            })
            .collect();
        let mut polygons: Vec<Prism> = Vec::with_capacity(chunks.iter().map(|c| c.0.len()).sum());
        for (found, counted) in chunks {
            polygons.extend(found);
            built.add(&counted);
        }
        polygons
    }

    /// The polygon of the plain triangle of nodes `c`, their drops `h`: its
    /// three nodes' vertices, anticlockwise seen from above, and between two
    /// of them on a side among `cut_sides`, one a triangle cut at the levels
    /// has too, the level vertices that triangle's prisms have there, in
    /// order: the foot at the lower node's own drop, then each level above it
    /// and below the higher one's.
    fn plain_polygon(
        &self,
        c: [u32; 3],
        h: [f64; 3],
        cut_sides: &HashSet<(u32, u32)>,
    ) -> Vec<(Key, Faces)> {
        let xy = c.map(|n| self.xy(n));
        let turn = (xy[1] - xy[0]).perp_dot(xy[2] - xy[0]);
        let (c, h) = if turn < 0.0 {
            ([c[0], c[2], c[1]], [h[0], h[2], h[1]])
        } else {
            (c, h)
        };
        let mut out = Vec::with_capacity(3);
        let ([c0, c1, c2], [h0, h1, h2]) = (c, h);
        let sides = [(c0, c1, h0, h1), (c1, c2, h1, h2), (c2, c0, h2, h0)];
        for (i, (a, b, ha, hb)) in sides.into_iter().enumerate() {
            let face: Faces = 1 << i;
            out.push((Key::Node(a), face | 1 << ((i + 2) % 3)));
            let ends = (a.min(b), a.max(b));
            if ha.to_bits() == hb.to_bits() || !cut_sides.contains(&ends) {
                continue;
            }
            let (lo, hi) = (ha.min(hb), ha.max(hb));
            let key = |z: f64| (Key::Level(ends.0, ends.1, z.to_bits()), face);
            let mut on = vec![key(lo)];
            let mut k = floor_level(lo, self.levels) + 1;
            while level(k, self.levels) < hi {
                on.push(key(level(k, self.levels)));
                k += 1;
            }
            if hb < ha {
                on.reverse();
            }
            out.extend(on);
        }
        out
    }

    /// The vertices, in the order the polygons first name them, each by
    /// its number, the level ones placed by their moves, `cross(from, to)`,
    /// in parallel.
    ///
    /// A level move that starts in leaves its vertex at the clear end, held
    /// as that node is; one that never goes in, at the blocked end, as it.
    /// Wherever it is no further than `close` from the vertex of either end,
    /// a place no different from it to what the caller resolves places to, it
    /// is that end's vertex: kept apart, a level a hair above a node's drop
    /// left a fan of slivers at the node, their corners one place to a
    /// tenth of a micron.
    fn placed(
        &self,
        polygons: &[Prism],
        cross: impl Fn(DVec3, DVec3) -> Crossing + Sync,
        timed: &Span,
    ) -> (HashMap<Key, u32>, Vec<Key>, Vec<Laid>) {
        let mut ids: HashMap<Key, u32> = HashMap::new();
        let mut keys: Vec<Key> = Vec::new();
        for (_, poly) in polygons {
            for (k, _) in poly {
                ids.entry(*k).or_insert_with(|| {
                    keys.push(*k);
                    u32::try_from(keys.len() - 1).unwrap_or(u32::MAX)
                });
            }
        }
        let placed: Vec<Laid> = keys
            .par_iter()
            .map_init(
                || timed.pieces(),
                |pieces, k| match *k {
                    Key::Node(n) => self.node_at(n),
                    Key::Level(a, b, bits) => {
                        let (clear, blocked, z) = self.ends(a, b, bits);
                        let (from, to) = (self.xy(clear).extend(z), self.xy(blocked).extend(z));
                        // A move made judging the lattice is not made again.
                        let made = self
                            .lattice
                            .moves
                            .and_then(|m| m.get(&(a, b, bits)).copied());
                        let crossing = made.unwrap_or_else(|| pieces.time(|| cross(from, to)));
                        let (at, how, class) = match crossing {
                            Crossing::At { t, class } => (from.lerp(to, t), Placed::Entered, class),
                            Crossing::StartsIn => (from, Placed::StartsIn, self.class_of(clear)),
                            Crossing::Never => (to, Placed::Never, self.class_of(blocked)),
                        };
                        if let Some(n) = [clear, blocked]
                            .into_iter()
                            .find(|&n| self.node_at(n).0.distance(at) <= self.lattice.close)
                        {
                            return self.node_at(n);
                        }
                        (
                            at,
                            Vertex::Level {
                                clear,
                                blocked,
                                z,
                                placed: how,
                            },
                            class,
                        )
                    }
                },
            )
            .collect();
        (ids, keys, placed)
    }

    /// The level moves made, `keys` and `placed` each vertex's, counted in
    /// `built`.
    fn count_moves(&self, keys: &[Key], placed: &[Laid], built: &mut Built) {
        for (k, (_, v, _)) in keys.iter().zip(placed) {
            let Key::Level(a, b, bits) = *k else {
                continue;
            };
            built.level_moves += 1;
            let (clear, _, z) = self.ends(a, b, bits);
            let foot = self.drop(clear) == Some(z);
            if foot {
                built.feet += 1;
            }
            match v {
                Vertex::Node(_) if foot => built.feet_at_node += 1,
                Vertex::Node(_) => built.at_node += 1,
                Vertex::Level {
                    placed: Placed::StartsIn,
                    ..
                } => built.starts_in += 1,
                Vertex::Level {
                    placed: Placed::Never,
                    ..
                } => built.never += 1,
                Vertex::Level { .. } => {}
            }
        }
    }

    /// Vertices within rounding made one, the first kept ([`kept`]); a foot of
    /// its own only with the very same place.
    fn merged(&self, placed: &[Laid], built: &mut Built) -> Merged {
        let mut out = Merged {
            to_new: Vec::with_capacity(placed.len()),
            points: Vec::new(),
            vertices: Vec::new(),
            class: Vec::new(),
        };
        let kept = kept(placed, |v| self.own_foot(v));
        for ((old, (p, v, c)), first) in (0u32..).zip(placed).zip(kept) {
            let new = if first == old {
                out.points.push(*p);
                out.vertices.push(*v);
                out.class.push(*c);
                u32::try_from(out.points.len() - 1).unwrap_or(u32::MAX)
            } else {
                built.merged += 1;
                out.to_new.get(first as usize).copied().unwrap_or(u32::MAX)
            };
            out.to_new.push(new);
        }
        out
    }

    /// Whether each of the `count` vertices merged, `placed` and made one
    /// by `to_new`, is on the cut, on the domain's edge (`edge_tris` each
    /// lattice edge's triangles of the domain), and of the flank.
    fn flags(
        &self,
        (placed, to_new): (&[Laid], &[u32]),
        edge_tris: &EdgeTris,
        count: usize,
    ) -> (Vec<bool>, Vec<bool>, Vec<bool>) {
        let bottom = self.lattice.bottom;
        // On the cut: a level vertex at the Bottom, or one made one with it.
        let mut start = vec![false; count];
        for ((_, v, _), &new) in placed.iter().zip(to_new) {
            if let Vertex::Level { z, .. } = *v
                && z.to_bits() == bottom.to_bits()
                && let Some(s) = start.get_mut(new as usize)
            {
                *s = true;
            }
        }
        // On the domain's edge: a node or a lattice edge of one triangle of
        // the domain.
        let mut edge_node = vec![false; self.lattice.grid.nodes() as usize];
        for (&(a, b), &count) in edge_tris {
            if count == 1 {
                for n in [a, b] {
                    if let Some(s) = edge_node.get_mut(n as usize) {
                        *s = true;
                    }
                }
            }
        }
        // A vertex made of several is on the edge where any of them is.
        let mut on_edge = vec![false; count];
        for ((_, v, _), &new) in placed.iter().zip(to_new) {
            let edge = match *v {
                Vertex::Node(n) => edge_node.get(n as usize).copied().unwrap_or(false),
                Vertex::Level { clear, blocked, .. } => {
                    edge_tris.get(&(clear.min(blocked), clear.max(blocked))) == Some(&1)
                }
            };
            if let Some(s) = on_edge.get_mut(new as usize) {
                *s |= edge;
            }
        }

        // Of the flank: a level vertex over a lattice edge from a node off
        // the part to one on it, and only those made one with it.
        let mut flank = vec![true; count];
        for ((_, v, _), &new) in placed.iter().zip(to_new) {
            let of_flank = match *v {
                Vertex::Level { clear, .. } => self.drop(clear).is_none(),
                Vertex::Node(_) => false,
            };
            if let Some(s) = flank.get_mut(new as usize) {
                *s &= of_flank;
            }
        }
        (start, on_edge, flank)
    }
}

/// For each of `placed` in order, the one it is made one with: the first found
/// of those kept before it that lie within rounding of it, a vertex that `own`
/// says is a foot of its own only with the very same place; itself, and it is
/// kept, where there is none.
///
/// Those kept are filed in cells [`MERGE_CELL`] across, looked through by x, y
/// and z. The cells are far wider than the rounding, so all but a few vertices
/// have one cell to look in: a cell beside a vertex's own can hold one within
/// rounding of it only where the vertex moved by that much lies in it. Twice as
/// much is asked, for what is lost working it out.
fn kept(placed: &[Laid], own: impl Fn(&Vertex) -> bool) -> Vec<u32> {
    let cell = |p: DVec3| {
        #[allow(clippy::cast_possible_truncation)]
        let q = |v: f64| (v / MERGE_CELL).floor() as i64;
        (q(p.x), q(p.y), q(p.z))
    };
    let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut out: Vec<u32> = Vec::with_capacity(placed.len());
    for (old, (p, v, _)) in (0u32..).zip(placed) {
        let near = DVec3::splat(2.0 * ROUNDING);
        let (lo, hi) = (cell(*p - near), cell(*p + near));
        let same = (lo.0..=hi.0)
            .flat_map(|x| (lo.1..=hi.1).flat_map(move |y| (lo.2..=hi.2).map(move |z| (x, y, z))))
            .filter_map(|k| cells.get(&k))
            .flatten()
            .copied()
            .find(|&o| {
                placed.get(o as usize).is_some_and(|(q, w, _)| {
                    let reach = if own(v) || own(w) { 0.0 } else { ROUNDING };
                    q.distance(*p) <= reach
                })
            });
        if same.is_none() {
            cells.entry(cell(*p)).or_default().push(old);
        }
        out.push(same.unwrap_or(old));
    }
    out
}

/// The vertices once near ones are made one: each placed vertex's new
/// number, and each new vertex's place, origin and class.
struct Merged {
    to_new: Vec<u32>,
    points: Vec<DVec3>,
    vertices: Vec<Vertex>,
    class: Vec<u32>,
}

/// Each polygon by its vertices, `new_of` each crossing's, near ones made
/// one, a vertex made of several in every face any of them is; each cut
/// into its best-shaped triangles, its vertices at `points` and `is_foot`
/// whether each is a foot of its own. The polygons kept, and the
/// triangles.
fn cut_polygons(
    polygons: &[Prism],
    new_of: impl Fn(&Key) -> u32 + Sync,
    (points, is_foot): (&[DVec3], impl Fn(u32) -> bool + Copy + Sync),
    built: &mut Built,
) -> (Vec<Polygon>, Vec<[u32; 3]>) {
    // Each chunk of polygons on a thread of its own, its triangles numbered
    // from nought; put together in the polygons' order, each chunk's
    // triangles after the ones before.
    let chunks: Vec<(Vec<Polygon>, Vec<[u32; 3]>, Built)> = polygons
        .par_chunks(CHUNK)
        .map(|polygons| {
            let mut built = Built::default();
            let (kept, corners) = cut_chunk(polygons, &new_of, (points, is_foot), &mut built);
            (kept, corners, built)
        })
        .collect();
    let mut kept = Vec::with_capacity(polygons.len());
    let mut corners = Vec::with_capacity(chunks.iter().map(|c| c.1.len()).sum());
    for (mut found, cut, counted) in chunks {
        let before = u32::try_from(corners.len()).unwrap_or(u32::MAX);
        for polygon in &mut found {
            polygon.cut = (polygon.cut.0 + before, polygon.cut.1 + before);
        }
        kept.extend(found);
        corners.extend(cut);
        built.add(&counted);
    }
    (kept, corners)
}

/// [`cut_polygons`] for one chunk of them, its triangles numbered from
/// nought.
fn cut_chunk(
    polygons: &[Prism],
    new_of: impl Fn(&Key) -> u32,
    (points, is_foot): (&[DVec3], impl Fn(u32) -> bool + Copy),
    built: &mut Built,
) -> (Vec<Polygon>, Vec<[u32; 3]>) {
    let mut kept = Vec::with_capacity(polygons.len());
    let mut corners = Vec::new();
    for (slot, poly) in polygons {
        let of: Vec<(u32, Faces)> = poly.iter().map(|(k, f)| (new_of(k), *f)).collect();
        let faces = |n: u32| {
            of.iter()
                .filter(|&&(m, _)| m == n)
                .fold(0, |s, &(_, f)| s | f)
        };
        let ring = one_ring(of.iter().map(|&(n, _)| n).collect());
        let size = ring.len();
        let rings = loops(ring);
        if rings.is_empty() {
            built.collapsed += 1;
        } else if rings.iter().map(Vec::len).sum::<usize>() < size {
            built.pinched += 1;
        }
        for ring in rings {
            let place = |n: u32| points.get(n as usize).copied().unwrap_or(DVec3::NAN);
            match ring.iter().filter(|&&n| is_foot(n)).count() {
                0 => {}
                1 => built.one_foot += 1,
                2 if !creases(&ring, is_foot).is_empty() => built.creases += 1,
                2 => {}
                _ => built.many_feet += 1,
            }
            let from = u32::try_from(corners.len()).unwrap_or(u32::MAX);
            corners.extend(cut(&ring, faces, is_foot, place));
            kept.push(Polygon {
                slot: *slot,
                faces: ring.iter().map(|&n| faces(n)).collect(),
                ring,
                cut: (from, u32::try_from(corners.len()).unwrap_or(u32::MAX)),
            });
        }
    }
    (kept, corners)
}

impl ToolSurface {
    /// The surface over `lattice`, levels `spacing` apart up from its Bottom,
    /// cut there, and each level vertex placed by `cross(from, to)`, a level
    /// move from the clear end to the blocked end; the moves are made in
    /// parallel, and the mesh is the same however many there are. Refused
    /// where the lattice's drops, classes or domain are not one a node.
    /// Its phases are timed on `timer`, the moves as the pieces of `levels`
    /// (decision 0126).
    ///
    /// # Errors
    ///
    /// [`Mismatch`] where they are not.
    pub fn build(
        lattice: &Lattice<'_>,
        spacing: f64,
        cross: impl Fn(DVec3, DVec3) -> Crossing + Sync,
        timer: &Timer,
    ) -> Result<Self, Mismatch> {
        let grid = lattice.grid;
        let nodes = grid.nodes() as usize;
        let (drops, classes, domain) = (
            lattice.drops.len(),
            lattice.classes.len(),
            lattice.domain.len(),
        );
        if drops != nodes || classes != nodes || domain != nodes {
            return Err(Mismatch {
                nodes,
                drops,
                classes,
                domain,
            });
        }
        let at = Nodes {
            lattice,
            levels: (lattice.bottom, spacing),
        };
        let mut built = Built::default();
        let (tris, edge_tris) = timer.time("triangles", || at.triangles());
        let polygons = timer.time("prisms", || at.polygons(&tris, &mut built));
        let levels = timer.start("levels");
        let (ids, keys, placed) = at.placed(&polygons, cross, &levels);
        levels.end();
        at.count_moves(&keys, &placed, &mut built);
        let merging = timer.start("merge");
        let Merged {
            to_new,
            points,
            vertices,
            class,
        } = at.merged(&placed, &mut built);
        let new_of = |k: &Key| {
            ids.get(k)
                .and_then(|&o| to_new.get(o as usize))
                .copied()
                .unwrap_or(u32::MAX)
        };
        let (start, on_edge, flank) = at.flags((&placed, &to_new), &edge_tris, points.len());
        merging.end();
        let cutting = timer.start("cut");
        let foot: Vec<bool> = vertices.iter().map(|v| at.own_foot(v)).collect();
        let is_foot = |n: u32| foot.get(n as usize).copied().unwrap_or(false);
        let (kept, corners) = cut_polygons(&polygons, new_of, (&points, is_foot), &mut built);
        let (round_start, round) = rounds(points.len(), &corners);
        cutting.end();
        Ok(Self {
            points,
            vertices,
            class,
            start,
            on_edge,
            foot,
            flank,
            polygons: kept,
            grid: grid.clone(),
            corners,
            round_start,
            round,
            built,
            close: lattice.close,
        })
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;

    /// [`kept`] as it was, every cell round a vertex's own looked in.
    fn as_it_was(placed: &[Laid], own: impl Fn(&Vertex) -> bool) -> Vec<u32> {
        let cell = |p: DVec3| {
            #[allow(clippy::cast_possible_truncation)]
            let q = |v: f64| (v / MERGE_CELL).floor() as i64;
            (q(p.x), q(p.y), q(p.z))
        };
        let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
        let mut out = Vec::new();
        for (old, (p, v, _)) in (0u32..).zip(placed) {
            let (cx, cy, cz) = cell(*p);
            let mut same = None;
            'look: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        for &o in cells
                            .get(&(cx + dx, cy + dy, cz + dz))
                            .into_iter()
                            .flatten()
                        {
                            let Some((q, w, _)) = placed.get(o as usize) else {
                                continue;
                            };
                            let reach = if own(v) || own(w) { 0.0 } else { ROUNDING };
                            if q.distance(*p) <= reach {
                                same = Some(o);
                                break 'look;
                            }
                        }
                    }
                }
            }
            if same.is_none() {
                cells.entry((cx, cy, cz)).or_default().push(old);
            }
            out.push(same.unwrap_or(old));
        }
        out
    }

    /// The vertices kept, and which each other is made one with, are those
    /// found looking in every cell round it: about a cell's sides, edges and
    /// corners, where those within rounding lie in several cells and more than
    /// one is near enough, far from nought and near it, with feet of their own
    /// among them.
    #[test]
    fn the_vertices_kept_are_as_they_were() {
        let mut seed = 11u64;
        let mut any = |most: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % most
        };
        // How far from a cell's side, in roundings: at it, and either side of
        // one and of two, near which a cell beside begins to be asked.
        let off = [
            -2.0, -1.0, -0.999, -0.6, -0.3, 0.0, 0.3, 0.6, 0.999, 1.0, 2.0, 500.0,
        ];
        let corners = [
            [0.0, 0.0, 0.0],
            [190.0, -57.0, 12.5],
            [-0.004, 0.31, -8.0],
            [75.25, 75.25, 75.25],
        ];
        let mut placed: Vec<Laid> = Vec::new();
        for i in 0..40_000u32 {
            let corner = corners.get(any(4) as usize).unwrap();
            let p = corner.map(|c: f64| {
                let side = (c / MERGE_CELL).round() * MERGE_CELL;
                side + off.get(any(12) as usize).unwrap() * ROUNDING
            });
            placed.push((DVec3::from_array(p), Vertex::Node(i), 0));
        }
        let own = |v: &Vertex| matches!(*v, Vertex::Node(n) if n % 7 == 3);
        let cell = |p: DVec3| (p / MERGE_CELL).floor();
        for count in [0, 1, 300, 3_000, placed.len()] {
            let placed = placed.get(..count).unwrap();
            let want = as_it_was(placed, own);
            assert!(kept(placed, own) == want, "{count} vertices");
            if count < 40_000 {
                continue;
            }
            // The hard cases are among them: made one across a side, an edge
            // and a corner, and with a choice of two in different cells.
            let mut across = [0u32; 4];
            let mut chosen = 0u32;
            let first: Vec<usize> = (0..count).filter(|&i| want[i] as usize == i).collect();
            for (i, &k) in want.iter().enumerate().filter(|&(i, &k)| k as usize != i) {
                let (p, q) = (placed[i].0, placed[k as usize].0);
                let d = (cell(p) - cell(q)).abs();
                across[[d.x, d.y, d.z].iter().filter(|&&d| d > 0.0).count()] += 1;
                chosen += u32::from(
                    !own(&placed[i].1)
                        && first.iter().any(|&o| {
                            let (r, w, _) = placed[o];
                            o < i && !own(&w) && r.distance(p) <= ROUNDING && cell(r) != cell(q)
                        }),
                );
            }
            assert!(
                across.iter().all(|&n| n > 10) && chosen > 10,
                "{across:?} {chosen}"
            );
        }
    }
}
