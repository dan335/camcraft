//! The ground cut from the surface where the class changes, and the
//! measurements along a side it is found by.

use std::collections::HashMap;

use glam::DVec3;
use rayon::prelude::*;

use super::polygon::{Polygon, cut, cut_ring, one_ring, sides_of};
use super::{Along, Change, Faces, ToolSurface, Vertex};
use crate::surface::{Origin, SurfaceMesh};
use crate::timer::{Span, Timer};
use crate::trigrid::TriSurface;

impl ToolSurface {
    /// The ground: the surface where `classes`, one a vertex, are what
    /// `ground` calls ground, ending where the class changes and where the
    /// surface is cut at the Bottom, as a mesh of its own.
    ///
    /// Each side of a polygon with a ground end and another is crossed where
    /// `find` says the class changes along it, given the [`Change`]; `None`
    /// leaves the crossing at the ground end. The crossings are found in
    /// parallel, and the mesh is the same however many there are. Every
    /// vertex of the surface keeps its number; the crossings follow. A
    /// crossing is a border, its class what lies past it; so is a vertex of
    /// the ground on the cut, of class `off_part`. A triangle is whole where
    /// it is a lattice triangle at its three nodes' drops, cut neither by a
    /// level nor where the class changes, and so as well shaped as the
    /// lattice. Each piece of a polygon is cut into its best-shaped
    /// triangles as the polygon is, a crossing lying in the face its side
    /// does; a piece with a level vertex may still hold a sliver where every
    /// way to cut it has one.
    ///
    /// And whether each of its nodes is of the flank beside the part: a
    /// vertex of the surface as [`ToolSurface::flank`] says, a crossing where
    /// both ends of its side are.
    ///
    /// Its phases are timed on `timer`, each call of `find` as a piece of
    /// `crossings` (decision 0126).
    pub fn ground_and_flank(
        &self,
        classes: &[u32],
        ground: impl Fn(u32) -> bool + Sync,
        off_part: u32,
        find: impl Fn(&Change) -> Option<DVec3> + Sync,
        timer: &Timer,
    ) -> (SurfaceMesh, Vec<bool>) {
        let class_of = |n: u32| classes.get(n as usize).copied().unwrap_or(off_part);
        let is_ground = |n: u32| ground(class_of(n));
        let crossing_span = timer.start("crossings");
        let (sides, found) = self.crossings(is_ground, class_of, find, &crossing_span);
        crossing_span.end();
        let Vertices {
            places,
            origin,
            class,
            flank,
            crossing,
        } = timer.time("vertices", || {
            self.with_crossings((&sides, &found), (is_ground, class_of), off_part)
        });
        let (corners, whole, slots) =
            timer.time("pieces", || self.pieces(is_ground, &crossing, &places));
        let _mesh = timer.start("mesh");
        let mesh = SurfaceMesh::of_pieces(
            crate::surface::Pieces {
                places,
                origin,
                class,
                corners,
                whole,
                slots,
                spacing: self.grid.pitch(),
            },
            self.grid.nodes() as usize,
        );
        (mesh, flank)
    }

    /// The sides of the polygons to cross, each once, by their ends, lower
    /// first: those with one end `is_ground` and the other not; and where
    /// `find` puts each crossing, the ground end where it finds none, each
    /// end of class `class_of`, found in parallel.
    fn crossings(
        &self,
        is_ground: impl Fn(u32) -> bool + Sync,
        class_of: impl Fn(u32) -> u32 + Sync,
        find: impl Fn(&Change) -> Option<DVec3> + Sync,
        timed: &Span,
    ) -> (Vec<(u32, u32)>, Vec<DVec3>) {
        let mut sides: Vec<(u32, u32)> = Vec::new();
        let mut seen: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
        for Polygon { ring, .. } in &self.polygons {
            for (a, b) in sides_of(ring) {
                if is_ground(a) != is_ground(b) && seen.insert((a.min(b), a.max(b))) {
                    sides.push((a.min(b), a.max(b)));
                }
            }
        }
        let found: Vec<DVec3> = sides
            .par_iter()
            .map_init(
                || timed.pieces(),
                |pieces, &(a, b)| {
                    let (g, o) = if is_ground(a) { (a, b) } else { (b, a) };
                    let (pg, po) = (
                        self.point(g).unwrap_or(DVec3::NAN),
                        self.point(o).unwrap_or(DVec3::NAN),
                    );
                    let change = Change {
                        ground: (g, pg, class_of(g)),
                        other: (o, po, class_of(o)),
                        along: self.along(g, o),
                    };
                    pieces.time(|| find(&change)).unwrap_or(pg)
                },
            )
            .collect();
        (sides, found)
    }

    /// The surface's vertices, then the crossings `found` on `sides`; a
    /// crossing nearer either end of its side than places are resolved to
    /// ([`super::Lattice::close`]) is that end. Each
    /// a border, of the class past it, as is a vertex of the ground on the
    /// cut, of class `off_part`.
    fn with_crossings(
        &self,
        (sides, found): (&[(u32, u32)], &[DVec3]),
        (is_ground, class_of): (impl Fn(u32) -> bool, impl Fn(u32) -> u32),
        off_part: u32,
    ) -> Vertices {
        let mut places = self.points.clone();
        let mut origin: Vec<Origin> = self
            .vertices
            .iter()
            .map(|v| match *v {
                Vertex::Node(n) => Origin::Sampled(n),
                Vertex::Level { .. } => Origin::Level,
            })
            .collect();
        let mut class: Vec<u32> = (0..self.nodes()).map(&class_of).collect();
        let mut flank = self.flank.clone();
        let mut crossing: HashMap<(u32, u32), u32> = HashMap::new();
        for (&(a, b), &p) in sides.iter().zip(found) {
            let (g, o) = if is_ground(a) { (a, b) } else { (b, a) };
            let near = |n: u32| self.point(n).is_some_and(|q| q.distance(p) <= self.close);
            let id = if near(g) {
                g
            } else if near(o) {
                o
            } else {
                places.push(p);
                origin.push(Origin::Border);
                class.push(class_of(o));
                flank.push(self.flank(g) && self.flank(o));
                u32::try_from(places.len() - 1).unwrap_or(u32::MAX)
            };
            if let (Some(s), Some(c)) = (origin.get_mut(id as usize), class.get_mut(id as usize)) {
                *s = Origin::Border;
                *c = class_of(o);
            }
            crossing.insert((a, b), id);
        }
        // On the cut, the ground's vertices are borders too: the tool goes
        // on down past them, off the part.
        for (n, s) in (0u32..).zip(&self.start) {
            if *s
                && is_ground(n)
                && let (Some(o), Some(c)) = (origin.get_mut(n as usize), class.get_mut(n as usize))
            {
                *o = Origin::Border;
                *c = off_part;
            }
        }
        Vertices {
            places,
            origin,
            class,
            flank,
            crossing,
        }
    }

    /// Each polygon's runs of ground corners, `is_ground` each corner's,
    /// each with the crossings either side of it, `crossing` each side's, a
    /// piece, cut into triangles, its vertices at `places`: the triangles,
    /// whether each is whole, and the lattice slot of each.
    fn pieces(
        &self,
        is_ground: impl Fn(u32) -> bool + Copy,
        crossing: &HashMap<(u32, u32), u32>,
        places: &[DVec3],
    ) -> (Vec<[u32; 3]>, Vec<bool>, Vec<u32>) {
        let mut corners = Vec::new();
        let mut whole = Vec::new();
        let mut slots = Vec::new();
        for polygon in &self.polygons {
            let (slot, ring) = (polygon.slot, &polygon.ring);
            let all = ring.iter().all(|&n| is_ground(n));
            let lattice = ring
                .iter()
                .all(|&n| matches!(self.vertices.get(n as usize), Some(Vertex::Node(_))));
            // All of it ground: the triangles it was cut into when the
            // surface was built, the same polygon cut the same way.
            if all
                && let Some(cut) = self
                    .corners
                    .get(polygon.cut.0 as usize..polygon.cut.1 as usize)
            {
                for c in cut {
                    corners.push(*c);
                    whole.push(lattice);
                    slots.push(slot);
                }
                continue;
            }
            let side_crossing = |a: u32, b: u32| crossing.get(&(a.min(b), a.max(b))).copied();
            let pieces = if all {
                vec![ring.clone()]
            } else {
                cut_ring(ring, is_ground, side_crossing)
            };
            // A crossing lies in the faces both ends of its side do.
            let on_sides: Vec<(u32, Faces)> = sides_of(ring)
                .filter_map(|(a, b)| {
                    let x = side_crossing(a, b)?;
                    Some((x, polygon.faces_at(a) & polygon.faces_at(b)))
                })
                .collect();
            let faces = |n: u32| {
                on_sides
                    .iter()
                    .filter(|&&(m, _)| m == n)
                    .fold(polygon.faces_at(n), |s, &(_, f)| s | f)
            };
            let place = |n: u32| places.get(n as usize).copied().unwrap_or(DVec3::NAN);
            for piece in pieces {
                let piece = one_ring(piece);
                if piece.len() < 3 {
                    continue;
                }
                let foot = |n: u32| self.foot.get(n as usize).copied().unwrap_or(false);
                for c in cut(&piece, faces, foot, place) {
                    corners.push(c);
                    whole.push(all && lattice);
                    slots.push(slot);
                }
            }
        }
        (corners, whole, slots)
    }

    /// The measurements between the ends of a side, vertex `g` and vertex
    /// `o`: drops along the lattice edge between two nodes; level moves up
    /// a lattice edge's wall, between ends on one lattice edge; level moves
    /// across the lattice triangle, between ends at one level.
    fn along(&self, g: u32, o: u32) -> Along {
        let (pg, po) = (
            self.point(g).unwrap_or(DVec3::NAN),
            self.point(o).unwrap_or(DVec3::NAN),
        );
        let ends = |v: Option<Vertex>| match v {
            Some(Vertex::Level { clear, blocked, .. }) => Some((clear, blocked)),
            _ => None,
        };
        let node = |v: Option<Vertex>| match v {
            Some(Vertex::Node(n)) => Some(n),
            _ => None,
        };
        let xy = |n: u32| self.lattice_xy(n);
        let (vg, vo) = (self.vertex(g), self.vertex(o));
        match (ends(vg), ends(vo)) {
            // Up a wall over one lattice edge.
            (Some(e), Some(f)) if e == f || e == (f.1, f.0) => {
                let (c, b) = (xy(e.0), xy(e.1));
                Along::Levels {
                    from: [c.extend(pg.z), c.extend(po.z)],
                    to: [b.extend(pg.z), b.extend(po.z)],
                }
            }
            // Across the lattice triangle at a level.
            (Some(e), Some(f)) if pg.z.to_bits() == po.z.to_bits() => Along::Levels {
                from: [xy(e.0).extend(pg.z), xy(f.0).extend(po.z)],
                to: [xy(e.1).extend(pg.z), xy(f.1).extend(po.z)],
            },
            // From a node's vertex up or down one of its lattice edges.
            (Some(e), None) | (None, Some(e))
                if node(vg).or(node(vo)).is_some_and(|n| n == e.0 || n == e.1) =>
            {
                let (c, b) = (xy(e.0), xy(e.1));
                Along::Levels {
                    from: [c.extend(pg.z), c.extend(po.z)],
                    to: [b.extend(pg.z), b.extend(po.z)],
                }
            }
            _ => Along::Drops(pg.truncate(), po.truncate()),
        }
    }
}

/// The surface's vertices with the crossings ([`ToolSurface::with_crossings`]):
/// each one's place, origin and class, and whether it is of the flank; and
/// each side's crossing by its ends.
struct Vertices {
    places: Vec<DVec3>,
    origin: Vec<Origin>,
    class: Vec<u32>,
    flank: Vec<bool>,
    crossing: HashMap<(u32, u32), u32>,
}
