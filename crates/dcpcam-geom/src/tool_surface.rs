//! The surface of places the tool's tip can be, walls included, meshed from
//! exact crossings on a lattice seen from above.
//!
//! # The surface
//!
//! The tool only gets wider upward, so a place is blocked exactly when the
//! tip is below the drop there: the surface, S, is the drop's surface made
//! whole with an upright face wherever the drop leaps, and below where the
//! tool leaves the part it goes straight down beside it. It is sampled along
//! three directions on the lattice the drops were made on:
//!
//! - **Each lattice node** with a drop is a vertex at its drop. A node with no
//!   drop, off the part, is never blocked.
//! - **Each lattice edge** (the cell's sides and the diagonal it is split
//!   on), at each level where exactly one of its ends is blocked, holds a
//!   vertex where a level move at that height from the clear end towards the
//!   blocked end first goes into the part. Levels are a spacing apart from
//!   nought, one set for the whole part. Where that move starts already in,
//!   the end being on the surface to rounding, the vertex is at the clear end;
//!   where it never goes in, at the blocked end: the connections never depend
//!   on a measurement. A vertex nearer either end's own vertex than the caller
//!   resolves places to ([`Lattice::close`]) is that vertex: kept apart, a
//!   level a hair above a node's drop left a fan of vertices one place round
//!   it, and a field solved over them could not tell them apart.
//! - **Each lattice edge between two drops** also holds a vertex where a
//!   level move at the lower end's own drop first goes into the part: the
//!   foot of what stands on the floor that node is on, where the surface
//!   turns up from it. On a slope it goes in at once, and where the other
//!   end is higher by no more than rounding it never goes in and is at that
//!   end: a foot nearer either end's vertex than the caller resolves places
//!   to ([`Lattice::close`]) is that vertex. It is a vertex of its own only
//!   where it is a different place from both, and then it is made one with
//!   nothing but the very same place.
//!
//! # Prisms and their cases
//!
//! Each lattice triangle between two neighbouring levels is a prism. Which of
//! its six corners are blocked comes from the drops alone, and a corner
//! blocked at the prism's top is blocked at its bottom, so each node is one of
//! three: blocked all through (B), crossed between, its drop in the prism (X),
//! or clear all through (C). Every face of the prism then has its blocked
//! corners on one side, none in two pieces, and the surface in it is one
//! polygon through the crossings on its edges: a node's vertex on the upright
//! edge of an X; a level vertex on a bottom edge between a node blocked there
//! (B or X) and a C; one on a top edge between a B and a node clear there (X
//! or C). With the corners' order left aside, eight cases hold surface:
//!
//! | Case | Upright | Bottom | Top | Vertices |
//! |------|---------|--------|-----|----------|
//! | BBX  | 1       | 0      | 2   | 3 |
//! | BBC  | 0       | 2      | 2   | 4 |
//! | BXX  | 2       | 0      | 2   | 4 |
//! | BXC  | 1       | 2      | 2   | 5 |
//! | BCC  | 0       | 2      | 2   | 4 |
//! | XXX  | 3       | 0      | 0   | 3 |
//! | XXC  | 2       | 2      | 0   | 4 |
//! | XCC  | 1       | 2      | 0   | 3 |
//!
//! The polygon's order is found by walking the prism's faces, each of which
//! holds two of its crossings or none; it is turned to face from the blocked
//! corners to the clear ones. A side from an X's node up the upright face
//! over a lattice edge to a higher node goes through that edge's foot vertex
//! at the node's drop, so it follows the floor to the foot and then the face
//! rather than a chord across the corner. Two prisms sharing a face share the
//! crossings on it and its sides, so every edge inside the mesh is two
//! triangles'.
//!
//! The polygon is cut into triangles along its own sides, so the mesh stays
//! closed, and of the ways to cut it the one taken has no triangle lying in a
//! face of its prism where any way has none: such a triangle, three vertices
//! up one upright face or on one level, would stand in the face the prism
//! shares with the next, off the surface, and its edges would be more than
//! two triangles'. Of those, it is the one whose smallest corner, measured in
//! space, is largest, the next smallest deciding where those are equal, and
//! so on; where all are equal, the first found from the polygon's least
//! vertex, so the same polygon is always cut the same way. A vertex lying
//! almost on the line between its two neighbours is then joined across the
//! polygon rather than left between two slivers, which is what a distance
//! carried over the mesh needs at it.
//!
//! # Where it is cut off
//!
//! The surface is cut at the Bottom, the lowest level: a node whose drop is
//! below it is off the part. Where a node on the part neighbours one off it,
//! the surface goes straight down beside the part to the Bottom, and the
//! crossings on that level are the mesh's edge and a field's start. Those
//! faces, over lattice edges from a node off the part to one on it, are the
//! flank: each level vertex on them is marked so as it is made
//! ([`ToolSurface::flank`]), since a drop there, the tool's side touching the
//! part, comes out either way by rounding.
//!
//! # What holds the tool, and the ground
//!
//! Every vertex carries a class, what holds the tool there, as the caller
//! tells it: a node's with its drop, a level vertex's from its level move.
//! [`ToolSurface::ground_and_flank`] keeps the surface where the class is one the caller
//! calls ground and ends it where it changes, the same way the levels are
//! crossed: each side of a prism's polygon whose two ends are of the two
//! kinds holds a crossing, where the caller finds the class change along a
//! family of exact measurements between them ([`Along`]); the polygon's
//! corners decide the connections, so every run of ground corners with the
//! two crossings either side of it is one piece. Two prisms sharing a face
//! share its sides' crossings, so the ground is closed but where it ends.

use std::collections::HashMap;

use glam::{DVec2, DVec3};

use crate::trigrid::{TriGrid, TriSurface};
use polygon::Polygon;

mod build;
mod ground;
mod polygon;
mod prism;

/// How near two vertices are to be one, in millimetres: rounding.
pub const ROUNDING: f64 = 1e-9;

/// What a level move from a lattice edge's clear end towards its blocked end
/// found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Crossing {
    /// It goes in a share `t` of the way along, the tool there clear and
    /// held as `class` says.
    At {
        /// How far along, from 0 to 1.
        t: f64,
        /// What holds the tool there.
        class: u32,
    },
    /// It starts already in.
    StartsIn,
    /// It never goes in.
    Never,
}

/// How a vertex was placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// Where a level move first went into the part.
    Entered,
    /// At the clear end: the move started in.
    StartsIn,
    /// At the blocked end: the move never went in.
    Never,
}

/// A vertex of the surface, and where it came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Vertex {
    /// A lattice node, at its drop.
    Node(u32),
    /// On the lattice edge from node `clear` to node `blocked`, at height `z`.
    Level {
        /// The edge's end clear at `z`.
        clear: u32,
        /// The end blocked at `z`.
        blocked: u32,
        /// The level.
        z: f64,
        /// How it was placed.
        placed: Placed,
    },
}

/// The lattice the surface is sampled on: its nodes and how each cell is
/// split, each node's drop, NaN where nothing is under the tool, what holds
/// the tool there, which nodes are of the domain, and the Bottom. A lattice
/// triangle is meshed where all three of its nodes are.
#[derive(Debug, Clone, Copy)]
pub struct Lattice<'a> {
    /// The nodes and each cell's diagonal.
    pub grid: &'a TriGrid,
    /// Each node's drop, NaN where it has none.
    pub drops: &'a [f64],
    /// Each node's class: what holds the tool at its drop.
    pub classes: &'a [u32],
    /// Whether each node is of the domain.
    pub domain: &'a [bool],
    /// The lowest level, where the surface is cut: a node whose drop is
    /// below it is off the part.
    pub bottom: f64,
    /// How near a place is to be the same as another: what the caller
    /// resolves the surface's places to. A level vertex this near the vertex
    /// of either end of its lattice edge is that vertex.
    pub close: f64,
    /// The lattice triangles to mesh, each a slot of the grid that names it
    /// and its nodes, anticlockwise seen from above, where they are not the
    /// grid's own: a lattice sampled coarsely, its triangles any size, their
    /// corners nodes of the grid, together covering each place once with
    /// every side inside two triangles'. `None` meshes the grid's own
    /// triangles, each where all three of its nodes are of the domain.
    pub triangles: Option<&'a [(u32, [u32; 3])]>,
    /// Whether each of `triangles` is plain: one the caller knows the surface
    /// to be flat across, to what it asked, all its nodes on the part above
    /// the Bottom. It is meshed as it is, one triangle from drop to drop,
    /// with no level cut across it and no level move made for it; on a side
    /// it shares with a triangle that is not plain it has that one's level
    /// vertices, so the two still meet along the whole side. `None` where
    /// none is.
    pub plain: Option<&'a [bool]>,
    /// Level moves already made, each by the lattice edge's ends, the lower
    /// numbered first, and the level's bits: one found here is not made
    /// again. `None` where none was.
    pub moves: Option<&'a Moves>,
}

/// Level moves made, each by the lattice edge's ends, the lower numbered
/// first, and the level's bits ([`Lattice::moves`]).
pub type Moves = HashMap<(u32, u32, u64), Crossing>;

/// The heights the lattice edge from a node whose drop is `low`, `None`
/// where it is off the part, up to one whose drop is `high` is crossed at,
/// lowest first, on levels `levels` (the lowest and their spacing): the
/// lower node's own drop, its foot, then every level above that and below
/// `high`; from a node off the part, every level from the lowest below
/// `high`. What [`ToolSurface::build`] makes a level move for along it.
#[must_use]
pub fn edge_levels(low: Option<f64>, high: f64, levels: (f64, f64)) -> Vec<f64> {
    let mut out = Vec::new();
    let mut k = match low {
        Some(low) => {
            out.push(low);
            prism::floor_level(low, levels) + 1
        }
        None => 0,
    };
    while prism::level(k, levels) < high {
        out.push(prism::level(k, levels));
        k += 1;
    }
    out
}

/// Between the two ends of a side of a prism's polygon, the measurements of
/// the surface that run from one to the other, a share `s` of the way: what
/// a class change along that side is found by ([`ToolSurface::ground_and_flank`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Along {
    /// Drops along a lattice edge, from the first place seen from above to
    /// the second: the side runs between two nodes' vertices.
    Drops(DVec2, DVec2),
    /// Level moves, each from `from[0]` towards `from[1]` the share `s` of
    /// the way to the like point between `to[0]` and `to[1]`: up a lattice
    /// edge's wall, or across a lattice triangle at a level.
    Levels {
        /// Where the moves start at the two ends, each clear.
        from: [DVec3; 2],
        /// Where they go towards, each blocked.
        to: [DVec3; 2],
    },
}

/// One measurement of the surface ([`Along::at`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Probe {
    /// A drop at a place seen from above.
    Drop(DVec2),
    /// A level move from the first point towards the second, to where it
    /// first goes into the part.
    Level(DVec3, DVec3),
}

impl Along {
    /// The measurement the share `s` of the way along.
    pub fn at(&self, s: f64) -> Probe {
        match *self {
            Along::Drops(a, b) => Probe::Drop(a.lerp(b, s)),
            Along::Levels { from, to } => {
                Probe::Level(from[0].lerp(from[1], s), to[0].lerp(to[1], s))
            }
        }
    }
}

/// A side of a prism's polygon whose ends are of the two kinds, ground and
/// not: the ground end's vertex and class, the other's, and the
/// measurements between them, the ground end first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    /// The ground end: its vertex, place and class.
    pub ground: (u32, DVec3, u32),
    /// The other end.
    pub other: (u32, DVec3, u32),
    /// The measurements from the one to the other.
    pub along: Along,
}

impl Change {
    /// The same side from its other end: the ends swapped, and the
    /// measurements between them taken the other way.
    pub fn reversed(&self) -> Self {
        Self {
            ground: self.other,
            other: self.ground,
            along: match self.along {
                Along::Drops(a, b) => Along::Drops(b, a),
                Along::Levels { from, to } => Along::Levels {
                    from: [from[1], from[0]],
                    to: [to[1], to[0]],
                },
            },
        }
    }
}

/// A lattice whose drops, classes or domain are not one a node of its grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "the lattice has {nodes} nodes but {drops} drops, {classes} classes and {domain} domain \
     flags"
)]
pub struct Mismatch {
    /// The grid's nodes.
    pub nodes: usize,
    /// The drops given.
    pub drops: usize,
    /// The classes given.
    pub classes: usize,
    /// The domain flags given.
    pub domain: usize,
}

/// What building the surface did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Built {
    /// Prisms holding surface.
    pub prisms: u64,
    /// Of them, each case, in the order of the module's table.
    pub cases: [u64; 8],
    /// Level moves made, one a level vertex.
    pub level_moves: u64,
    /// Of them, those that started in, and those that never went in.
    pub starts_in: u64,
    /// Those that never went in.
    pub never: u64,
    /// Level moves made at a node's own drop, for the foot of what stands
    /// on its floor.
    pub feet: u64,
    /// Of them, those whose foot was an end's vertex, no further than
    /// [`Lattice::close`] from it.
    pub feet_at_node: u64,
    /// Level moves not at a node's own drop whose vertex was an end's,
    /// no further than [`Lattice::close`] from it.
    pub at_node: u64,
    /// Vertices made one with another within rounding.
    pub merged: u64,
    /// Prisms whose faces did not hold two crossings or none, or whose
    /// crossings did not make one polygon: none, by the module's argument.
    pub odd: u64,
    /// Polygons left with fewer than three vertices once near ones were made
    /// one.
    pub collapsed: u64,
    /// Polygons that came back to a vertex and were cut into loops there.
    pub pinched: u64,
    /// Polygons with one foot, whose crease leaves the cell through a level
    /// face, where nothing samples it: none kept.
    pub one_foot: u64,
    /// Polygons with two feet not neighbours round it, the crease between
    /// them kept.
    pub creases: u64,
    /// Polygons with three feet or more, each joined to the next round it.
    pub many_feet: u64,
}

impl Built {
    /// `other`'s counts added to these.
    pub(crate) fn add(&mut self, other: &Self) {
        for (mine, theirs) in self.cases.iter_mut().zip(other.cases) {
            *mine += theirs;
        }
        self.prisms += other.prisms;
        self.level_moves += other.level_moves;
        self.starts_in += other.starts_in;
        self.never += other.never;
        self.feet += other.feet;
        self.feet_at_node += other.feet_at_node;
        self.at_node += other.at_node;
        self.merged += other.merged;
        self.odd += other.odd;
        self.collapsed += other.collapsed;
        self.pinched += other.pinched;
        self.one_foot += other.one_foot;
        self.creases += other.creases;
        self.many_feet += other.many_feet;
    }
}

/// What [`ToolSurface::check`] found of its edges and triangles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Check {
    /// Edges two triangles share.
    pub inside: u64,
    /// Edges of one triangle on the level cut.
    pub at_cut: u64,
    /// Edges of one triangle on the domain's edge.
    pub at_domain: u64,
    /// Edges of one triangle anywhere else.
    pub open: u64,
    /// Edges of more than two triangles.
    pub over_two: u64,
    /// Triangles with no area.
    pub no_area: u64,
}

/// The surface of places the tool's tip can be, as a triangle mesh
/// (the module's documentation).
#[derive(Debug, Clone)]
pub struct ToolSurface {
    points: Vec<DVec3>,
    vertices: Vec<Vertex>,
    /// What holds the tool at each vertex.
    class: Vec<u32>,
    /// Whether each vertex is on the level cut, where the field starts.
    start: Vec<bool>,
    /// Whether each vertex lies on the domain's edge.
    on_edge: Vec<bool>,
    /// Whether each vertex is the foot of what stands on a node's floor, at
    /// the node's own drop, and not the node.
    foot: Vec<bool>,
    /// Whether each vertex is of the flank beside the part
    /// ([`ToolSurface::flank`]).
    flank: Vec<bool>,
    /// Each prism's polygon.
    polygons: Vec<Polygon>,
    /// The lattice, for where its nodes are seen from above.
    grid: TriGrid,
    corners: Vec<[u32; 3]>,
    round_start: Vec<u32>,
    round: Vec<u32>,
    built: Built,
    /// How near a place is to be the same as another ([`Lattice::close`]).
    close: f64,
}

/// A crossing of a prism's edge: a node's own vertex, or a level vertex on a
/// lattice edge, its ends lower number first, at a level by its bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Node(u32),
    Level(u32, u32, u64),
}

/// The faces of a prism a vertex lies in, a bit each: the upright faces over
/// its lattice triangle's sides from corner 0, 1 and 2 to the next, then its
/// bottom and its top.
type Faces = u8;

impl ToolSurface {
    /// What holds the tool at vertex `n`, as the lattice and the level moves
    /// told it.
    pub fn class(&self, n: u32) -> Option<u32> {
        self.class.get(n as usize).copied()
    }

    /// Where lattice node `n` is seen from above.
    fn lattice_xy(&self, n: u32) -> DVec2 {
        self.grid.xy(n).unwrap_or(DVec2::NAN)
    }

    /// What building it did.
    pub fn built(&self) -> Built {
        self.built
    }

    /// Vertex `n`, and where it came from.
    pub fn vertex(&self, n: u32) -> Option<Vertex> {
        self.vertices.get(n as usize).copied()
    }

    /// Whether vertex `n` is on the level cut: where a field starts.
    pub fn starts(&self, n: u32) -> bool {
        self.start.get(n as usize).copied().unwrap_or(false)
    }

    /// Whether vertex `n` is of the flank beside the part: a level vertex on
    /// a lattice edge from a node off the part to one on it, so on the
    /// upright face over that edge, from the on node's drop down to the
    /// Bottom. Seen from above nothing is under the tool there, by how the
    /// surface is built, and no drop is asked to say so; where the drop
    /// would be asked, on that face, the tool's side is just touching the
    /// part, and which way it comes out is rounding.
    pub fn flank(&self, n: u32) -> bool {
        self.flank.get(n as usize).copied().unwrap_or(false)
    }

    /// Whether vertex `n` is on the domain's edge.
    fn on_domain_edge(&self, n: u32) -> bool {
        self.on_edge.get(n as usize).copied().unwrap_or(false)
    }

    /// Its edges: each shared by two triangles inside, of one on the level
    /// cut or the domain's edge, and anything else; and its triangles with
    /// no area.
    pub fn check(&self) -> Check {
        let mut check = Check::default();
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for (_, c) in self.triangles() {
            for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
            let p = c.map(|n| self.point(n).unwrap_or(DVec3::NAN));
            if (p[1] - p[0]).cross(p[2] - p[0]).length() <= ROUNDING * ROUNDING {
                check.no_area += 1;
            }
        }
        for (&(a, b), &count) in &edges {
            match count {
                2 => check.inside += 1,
                1 if self.starts(a) && self.starts(b) => check.at_cut += 1,
                1 if self.on_domain_edge(a) && self.on_domain_edge(b) => check.at_domain += 1,
                1 => check.open += 1,
                _ => check.over_two += 1,
            }
        }
        check
    }
}

impl TriSurface for ToolSurface {
    fn nodes(&self) -> u32 {
        u32::try_from(self.points.len()).unwrap_or(0)
    }

    fn point(&self, n: u32) -> Option<DVec3> {
        self.points.get(n as usize).copied()
    }

    fn triangle(&self, t: u32) -> Option<[u32; 3]> {
        self.corners.get(t as usize).copied()
    }

    fn triangles(&self) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        (0u32..).zip(self.corners.iter().copied())
    }

    fn triangles_at(&self, n: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        let at = |i: usize| self.round_start.get(i).map_or(0, |&s| s as usize);
        let i = n as usize;
        let (from, to) = if i < self.points.len() {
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
