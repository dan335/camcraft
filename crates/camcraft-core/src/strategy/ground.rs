//! The ground a finish over the part runs over, and its edges: the surface
//! of places the tool's tip can be, cut where a face it machines stops
//! holding it, as Scallop's fields and the 3D spiral's blends are measured
//! on it ([`guided`] lays a line drawn on it onto the part).
//!
//! The tool is dropped at every node of a lattice over the area, exactly, and
//! the surface of places its tip can be is built over them, walls and the
//! flank beside the part faces of it, cut at the Bottom
//! ([`tool_surface::over`]). Each of its vertices is classed by what holds
//! the tool there: a face it machines ([`MACHINED`]), faces it avoids alone
//! ([`AVOIDED`]), or nothing, off the part ([`OFF_PART`]). The ground is where
//! a face machined holds it. Where the class changes along a side of a
//! prism's polygon, the place is found by halving the exact measurements
//! along it, and the polygons there are cut, each side triangulated right up
//! to it: so the ground, and the field measured over it, run right to where
//! it ends (decision 0037). The ground is a mesh of its own ([`SurfaceMesh`]),
//! and everything after is done on it, the lattice kept only as what is under
//! a place seen from above (decision 0042).
//!
//! Its edges are lines through those cuts, the ground on their left, in
//! pieces by what lies past them: the edge of a face avoided, the line where
//! the tool leaves the part, or a strip where it rolls over a sharp edge.
//!
//! # Strips where the tool rolls over a sharp edge
//!
//! Where the tool rests on the part by a sharp convex edge alone, its contact
//! stays on the edge while its tip goes round it, a tool's radius times the
//! angle the faces turn through ([`Seat::rest_in`]). Rings that meet such an
//! edge at a slant climb over it and back, each cutting the same line again.
//! Where those nodes make a ring-shaped strip, closed round one hole, the
//! strip is a break in the ground ([`ROLLING`]): the ground stops at its near
//! border and starts again at its far one, each found exactly as the ground's
//! other edges are, and each a ring of its own, the tool touching the edge
//! from one side, then from the other. The ground either side is a zone of its
//! own, a band of the mesh (decision 0039). Rolling nodes that make no such
//! strip stay ground, and the rings cross them as before. The strips are
//! found on the surface the drops make before it is cut, by its triangles: a
//! strip's nodes joined through the triangles they share, its holes by its
//! Euler number `V − E + F` ([`camcraft_geom::surface`]); the ground round
//! it, two nodes deep, seen from above, where the nodes were sampled.

use camcraft_geom::contour::{Contour, Indexed, Region};
use camcraft_geom::cut::{Chain, NO_BAND};
use camcraft_geom::geodesic::{Seed, Unfolded, Unfolding};
use camcraft_geom::isoline::{Lies, Mark};
use camcraft_geom::spiral_blend::{self, Shape, SpiralBand};
use camcraft_geom::surface::{self, Origin, Overhead, SurfaceMesh};
use camcraft_geom::timer::Timer;
use camcraft_geom::tool_surface::{Along, Change, ToolSurface, Vertex};
use camcraft_geom::trigrid::TriSurface;
use camcraft_toolpath::control::Watch;
use camcraft_toolpath::cutter::keep_out::Sweep;
use camcraft_toolpath::cutter::surfaces::Seat;
use glam::{DVec2, DVec3};
use rayon::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::strategy::StrategyError;
use crate::strategy::field::{AreaGrid, OFF_PART};
use crate::strategy::tool_surface;

pub(crate) mod guided;

/// What went wrong building the surface of places the tool's tip can be and
/// cutting the ground from it, for a finish over the ground (Scallop's and
/// the 3D spiral's): counted, so the run can say so. The surface's other
/// counts (polygons merged away, cut into loops, with one foot) are cases its
/// construction handles, and are not faults.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroundFaults {
    /// Prisms whose faces did not cross as a prism's can, left out: a hole
    /// in the surface, none by its construction.
    pub odd_prisms: u64,
    /// Places where the ground ends whose search stopped at its bound of
    /// halvings before the place settled.
    pub halvings_bounded: u64,
}

impl GroundFaults {
    /// What the run says of the prisms left out, where any were: what, and
    /// what it means, worded once for its warnings and the checks.
    pub fn left_out(&self) -> Option<(String, String)> {
        (self.odd_prisms > 0).then(|| {
            (
                format!(
                    "The surface the tool's tip follows has a hole in it, where {} could not be \
                     made.",
                    camcraft_job::say::many(self.odd_prisms, "piece", "pieces")
                ),
                "The passes over that place may be wrong. Look at the toolpath there.".into(),
            )
        })
    }
}

/// What the ground is sampled for: the stepover its lattice is a third of,
/// the tolerance its edges are found to, the Bottom it is cut at, the most
/// lattice nodes it may have, and what it tells how far it has got.
#[derive(Clone, Copy)]
pub(crate) struct Asked<'w> {
    /// The distance between neighbouring passes, in millimetres.
    pub(crate) stepover: f64,
    /// The chordal tolerance, in millimetres.
    pub(crate) tolerance: f64,
    /// The lowest the surface goes: the operation's Bottom.
    pub(crate) bottom: f64,
    /// The most lattice nodes; past it the lattice is coarsened.
    pub(crate) max_nodes: u32,
    /// What it tells how far it has got, and asks whether to stop.
    pub(crate) watch: &'w Watch,
    /// Whether the ground ends exactly where the area's boundary crosses the
    /// surface ([`BEYOND`]); else it runs on over the lattice's triangles to
    /// the nodes beside the area, a step of the lattice at a time.
    pub(crate) to_boundary: bool,
    /// Where given, the lattice is sampled only as finely as the surface
    /// needs, flat to this error, in millimetres, across each square kept
    /// whole ([`crate::strategy::sparse`]); else at every node.
    pub(crate) coarse: Option<f64>,
}

/// How the ground was sampled.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Sampling {
    /// What the node budget counted: the lattice's nodes, or, sampled
    /// coarsely, those of them the tool was dropped at.
    pub(crate) nodes: u64,
    /// Vertices of the surface built over them.
    pub(crate) vertices: u64,
    /// The lattice's pitch, in millimetres.
    pub(crate) pitch: f64,
    /// Whether the lattice was coarsened to stay within its budget.
    pub(crate) coarsened: bool,
}

/// The class of a node the tool rests on a face it machines at.
pub(crate) const MACHINED: u32 = 0;

/// The class of a node the tool rests on faces it avoids alone at.
pub(crate) const AVOIDED: u32 = 1;

/// The class of a node where the tool rests by a sharp convex edge alone, in
/// a strip ring-shaped round one hole: a break between the ground either
/// side.
pub(crate) const ROLLING: u32 = 2;

/// How many nodes deep, seen from above, the ground lies round a strip that
/// breaks it, at the least: so the cells cut where the ground ends
/// against the strip are cut by nothing else. The strip's border cuts the
/// cells next to it, a node deep, and a second node keeps a whole cell
/// between that cut and any other (decision 0039). Up a wall nearly
/// upright, seen from above a node or two wide, the cells at its top are cut
/// at its foot too, and the ground between, a sliver, breaks into pieces: on
/// a bowl in the tests, its wall 0.6 mm wide at its steepest, its rings up
/// the wall came out open; one node deep, its rings up the inside wall came
/// out from 0.23 to 2.74 mm apart at a 0.8 mm stepover
/// (`a_bowl_is_finished_in_one_family_of_rings`). Three deep keeps the
/// tests and the held programs as they are, and takes as ground strips two
/// deep would break it at.
const BESIDE: u32 = 2;

/// The class, in a ground split at its rim flats ([`Ground::split`]), of a
/// vertex of a flat.
const FLAT: u32 = 3;

/// And of a vertex of the rest the tool rests or rolls on.
const REST: u32 = 4;

/// The class of a vertex of the surface outside the area, the tool on the
/// part there, where the ground is cut at the boundary ([`Asked::to_boundary`]):
/// the ground ends where the area's boundary crosses the surface, found as
/// any other end of it is, along the measurements of the surface between a
/// vertex inside and one outside.
const BEYOND: u32 = 5;

/// The ground: where the tool was dropped, and the surface of places its tip
/// can be, cut where the ground ends, as a mesh.
pub(crate) struct Ground {
    /// The grid over the area the tool was dropped at, a node's height given
    /// inside it and beside it: what was sampled where, seen from above.
    /// Shared with the grounds cut again from the same surface.
    pub(crate) on: Arc<AreaGrid>,
    /// The ground as a mesh: its nodes where the tool can be, sampled or
    /// found where the ground ends, its triangles and its edges. Fields are
    /// measured on it and its lines drawn across it.
    pub(crate) mesh: SurfaceMesh,
    /// The surface of places the tool's tip can be, walls included, the mesh
    /// was cut from, shared with the grounds cut again from it.
    places: Arc<ToolSurface>,
    /// The mesh's obtuse corners split, once, for every field measured on it:
    /// built the first time a field is measured, so a ground no field is
    /// measured on (the 3D spiral's) never pays for it.
    unfolded: OnceLock<Unfolded>,
    /// Whether each node of the mesh is inside the area.
    inside: Vec<bool>,
    /// Whether each vertex of the surface is inside the area, seen from
    /// above: asked once, for every ground cut from the surface.
    in_area: Arc<Vec<bool>>,
    /// The mesh's bands, found the first time they are asked for.
    bands: OnceLock<Vec<Result<SpiralBand, spiral_blend::Fault>>>,
    /// The class of each vertex of the surface, the strips' [`ROLLING`]:
    /// what the mesh is cut by.
    classes: Vec<u32>,
    /// Whether each node of the mesh is of the flank beside the part, as
    /// the surface was built ([`ToolSurface::flank`]).
    flank: Vec<bool>,
    /// How it was sampled.
    pub(crate) sampling: Sampling,
    /// Places where it ends whose search stopped at its bound of halvings.
    halvings_bounded: u64,
}

/// A piece of an edge of the ground: a line through the nodes of the mesh
/// where the ground ends, the ground on its left.
pub(crate) struct Edge {
    /// Its nodes, where the ground ends.
    pub(crate) nodes: Vec<u32>,
    /// Their places, at their heights.
    pub(crate) points: Vec<DVec3>,
    /// One a node: the ground's triangle the edge runs along from it to the
    /// next; at the end of an open piece, the one it came along.
    through: Vec<u32>,
    /// Whether it closes on itself.
    pub(crate) closed: bool,
    /// The class of what lies past it: [`AVOIDED`], [`OFF_PART`] or
    /// [`ROLLING`].
    pub(crate) past: u32,
    /// The band of the mesh it bounds.
    pub(crate) band: u32,
}

impl Edge {
    /// It as a line on the ground, each point the node it is, at its height.
    pub(crate) fn line(&self) -> Vec<Mark> {
        self.nodes
            .iter()
            .zip(&self.points)
            .zip(&self.through)
            .map(|((&node, &at), &onward)| Mark {
                at,
                lies: Lies::Node(node),
                onward,
            })
            .collect()
    }
}

impl Ground {
    /// The ground over `area`, whose bounds are `lo` to `hi`: the surface of
    /// places the tool's tip can be, down to the Bottom, sampled on a lattice
    /// a third of a stepover apart, and fine enough for the tool's own
    /// curvature; coarsened, if it must be, to stay within the budget, and no
    /// further than half a stepover ([`tool_surface::over`]). The tool's height
    /// at each node, dropped exactly, where a level move up each wall first
    /// goes into the part, and whether a face it machines holds it there. The
    /// strips where it rolls over a sharp edge round a hole are breaks in it.
    pub(crate) fn sampled(
        seat: &Seat<'_>,
        area: &Region,
        bounds: (DVec2, DVec2),
        params: &Asked<'_>,
    ) -> Result<Self, StrategyError> {
        let class_of = |machined: bool, rolling: bool| match (machined, rolling) {
            (false, _) => AVOIDED,
            (true, true) => ROLLING,
            (true, false) => MACHINED,
        };
        // Timed as the stage `ground`, its parts within it (decision 0126).
        let _ground = params.watch.timer().start("ground");
        let within = params.watch.within("ground");
        let (on, lattice, places) = tool_surface::over(
            seat,
            area,
            bounds,
            (params.stepover, params.tolerance, params.bottom),
            // The drops are most of the field's work; the field, a third of
            // the whole.
            (params.max_nodes, &within.part(0.0, 0.3), params.coarse),
            class_of,
        )?;
        let sampling = Sampling {
            nodes: on.counted,
            vertices: u64::from(places.nodes()),
            pitch: on.grid.pitch(),
            coarsened: on.coarsened,
        };
        params.watch.check()?;
        let ringed = within.timer().start("rings");
        let mut classes: Vec<u32> = (0..places.nodes())
            .map(|n| places.class(n).unwrap_or(OFF_PART))
            .collect();
        keep_ring_shaped(&on, &lattice, &places, &mut classes);
        ringed.end();
        // Each vertex asked of the area on its own, so shared among
        // threads, and once for every ground cut from the surface: timed as
        // the stage `area`. The area's edges are filed first, as asking every
        // one of them of every vertex is most of the work.
        let asked = within.timer().start("area");
        let filed = Indexed::of(area);
        let in_area: Vec<bool> = (0..places.nodes())
            .into_par_iter()
            .map(|n| {
                places
                    .point(n)
                    .is_some_and(|p| filed.contains(p.truncate()))
            })
            .collect();
        if params.to_boundary {
            for (n, (class, &inside)) in (0u32..).zip(classes.iter_mut().zip(&in_area)) {
                if !inside && *class != OFF_PART && places.point(n).is_some() {
                    *class = BEYOND;
                }
            }
        }
        asked.end();
        let _cut = within.timer().start("cut");
        Self::cut(
            seat,
            (Arc::new(on), Arc::new(places), sampling),
            (classes, Arc::new(in_area)),
            area,
            (params, &within.timer().within("cut")),
        )
    }

    /// `places`, its vertices of `classes`, cut where the ground ends, as a
    /// mesh, inside `area`: where the class changes along a side of a prism's
    /// polygon, found by halving the exact measurements along it to a
    /// hundredth of the tolerance; toward a strip, where the tool starts
    /// rolling. Its phases are timed on `timer`.
    fn cut(
        seat: &Seat<'_>,
        (on, places, sampling): (Arc<AreaGrid>, Arc<ToolSurface>, Sampling),
        (classes, in_area): (Vec<u32>, Arc<Vec<bool>>),
        area: &Region,
        (params, timer): (&Asked<'_>, &Timer),
    ) -> Result<Self, StrategyError> {
        let sweep = Sweep::new(seat);
        let close = tool_surface::close(params.tolerance);
        let bounded = AtomicU64::new(0);
        let (mesh, flank) = places.ground_and_flank(
            &classes,
            |c| c == MACHINED,
            OFF_PART,
            |change| {
                if let Some(place) = wall_exit(seat, area, change) {
                    return Some(place);
                }
                let rolls = change.other.2 == ROLLING;
                let (found, hit) = tool_surface::change_at(
                    (seat, &sweep),
                    change,
                    (
                        |machined, rolling| machined && !(rolls && rolling),
                        within(area, change.other.2),
                    ),
                    close,
                );
                if hit {
                    bounded.fetch_add(1, Ordering::Relaxed);
                }
                found
            },
            timer,
        );
        params.watch.check()?;
        Ok(Self::of_mesh(
            (on, places, sampling),
            (classes, in_area),
            (mesh, flank),
            area,
            bounded.into_inner(),
        ))
    }

    /// The ground that is `mesh`, cut from `places` by `classes`, with
    /// `flank` each of its nodes', inside `area`, `in_area` whether each
    /// vertex of the surface is.
    fn of_mesh(
        (on, places, sampling): (Arc<AreaGrid>, Arc<ToolSurface>, Sampling),
        (classes, in_area): (Vec<u32>, Arc<Vec<bool>>),
        (mesh, flank): (SurfaceMesh, Vec<bool>),
        area: &Region,
        halvings_bounded: u64,
    ) -> Self {
        // A vertex of the surface keeps its number in the mesh and its
        // place, so what was asked of it stands; a place found where the
        // ground ends is asked.
        let inside = (0..mesh.nodes())
            .into_par_iter()
            .map(|n| match mesh.origin(n) {
                Some(Origin::Sampled(i)) => usize::try_from(i)
                    .ok()
                    .and_then(|i| on.inside.get(i))
                    .copied()
                    .unwrap_or(false),
                _ => match in_area.get(n as usize) {
                    Some(&w) => w,
                    None => mesh.place(n).is_some_and(|p| area.contains(p.truncate())),
                },
            })
            .collect();
        Self {
            on,
            mesh,
            places,
            unfolded: OnceLock::new(),
            inside,
            in_area,
            bands: OnceLock::new(),
            classes,
            flank,
            sampling,
            halvings_bounded,
        }
    }

    /// The mesh's bands ([`spiral_blend::bands_of`]), found once.
    pub(crate) fn bands(&self) -> &[Result<SpiralBand, spiral_blend::Fault>] {
        self.bands
            .get_or_init(|| spiral_blend::bands_of(&self.mesh))
    }

    /// What went wrong building the surface it was cut from and cutting it.
    pub(crate) fn faults(&self) -> GroundFaults {
        GroundFaults {
            odd_prisms: self.places.built().odd,
            halvings_bounded: self.halvings_bounded,
        }
    }

    /// Which vertices of the surface are of a rim flat: a band of the mesh
    /// between two strips, ring-shaped, both its borders against a strip
    /// where the tool rolls over a sharp edge for the most part, as the flat
    /// top of a bowl's rim lies between its two edges; of it, the vertices
    /// where a face machined holds the tool, the tool resting on it.
    pub(crate) fn flats(&self) -> Vec<bool> {
        let mesh = &self.mesh;
        let against_a_strip = |band: &SpiralBand, k: usize| {
            band.borders.get(k).is_some_and(|ring| {
                let rolling = ring
                    .iter()
                    .filter(|&&v| {
                        band.nodes
                            .get(v as usize)
                            .is_some_and(|&n| mesh.class(n) == Some(ROLLING))
                    })
                    .count();
                2 * rolling > ring.len()
            })
        };
        let flat_bands: Vec<u32> = self
            .bands()
            .iter()
            .filter_map(|b| b.as_ref().ok())
            .filter(|b| b.shape() == Shape::Ring && against_a_strip(b, 0) && against_a_strip(b, 1))
            .filter_map(|b| b.nodes.first().map(|&n| mesh.band(n)))
            .collect();
        (0..self.places.nodes())
            .map(|v| {
                flat_bands.contains(&mesh.band(v))
                    && self.classes.get(v as usize) == Some(&MACHINED)
            })
            .collect()
    }

    /// The same surface cut again at the borders of the rim flats `flat`,
    /// one a vertex of the surface ([`Ground::flats`]), and only there: the
    /// flats as one ground, and everything else the tool rests or rolls on
    /// as another, the strips between them ground again, inside `area`.
    /// Each crossing of a side with an end on a flat is found from that end,
    /// where the tool starts rolling, and the same in both, so that the two
    /// share their borders exactly, point for point; where none is found it
    /// is at the flat's end.
    ///
    /// The two are cut at once, each on the threads it finds free. Where
    /// there is no flat and no strip the rest is this ground as it is cut
    /// already, vertex for vertex, and is not cut again.
    ///
    /// Timed as the stage `split`, each ground cut within it: cut at once,
    /// the two together take more than the split does.
    pub(crate) fn split(
        self,
        seat: &Seat<'_>,
        area: &Region,
        params: &Asked<'_>,
        flat: &[bool],
    ) -> Result<(Self, Self), StrategyError> {
        let sweep = Sweep::new(seat);
        let close = tool_surface::close(params.tolerance);
        let is_flat = |n: u32| flat.get(n as usize).copied().unwrap_or(false);
        let class = |n: u32| self.classes.get(n as usize).copied().unwrap_or(OFF_PART);
        let classes: Vec<u32> = (0..self.places.nodes())
            .map(|n| match class(n) {
                _ if is_flat(n) => FLAT,
                MACHINED | ROLLING => REST,
                c => c,
            })
            .collect();
        let find = |bounded: &AtomicU64, change: &Change| -> Option<DVec3> {
            let from_flat = is_flat(change.ground.0) || is_flat(change.other.0);
            let change = if from_flat && !is_flat(change.ground.0) {
                change.reversed()
            } else {
                *change
            };
            if let Some(place) = wall_exit(seat, area, &change) {
                return Some(place);
            }
            let rolls = class(change.other.0) == ROLLING;
            let (found, hit) = tool_surface::change_at(
                (seat, &sweep),
                &change,
                (
                    |machined, rolling| machined && !(rolls && rolling),
                    within(area, class(change.other.0)),
                ),
                close,
            );
            if hit {
                bounded.fetch_add(1, Ordering::Relaxed);
            }
            match found {
                // From a flat, where none is found the ground ends at the
                // flat's end, as the two grounds' shared border must.
                None if from_flat => Some(change.ground.1),
                found => found,
            }
        };
        let _split = params.watch.timer().start("split");
        let within = params.watch.timer().within("split");
        let cut = |ground: u32, stage: &str| {
            let _cut = within.start(stage);
            let bounded = AtomicU64::new(0);
            let cut = self.places.ground_and_flank(
                &classes,
                |c| c == ground,
                OFF_PART,
                |change| find(&bounded, change),
                &within.within(stage),
            );
            Self::of_mesh(
                (
                    Arc::clone(&self.on),
                    Arc::clone(&self.places),
                    self.sampling,
                ),
                (classes.clone(), Arc::clone(&self.in_area)),
                cut,
                area,
                bounded.into_inner(),
            )
        };
        if flat.iter().any(|&f| f) || self.has_strips() {
            let (flats, rest) = rayon::join(|| cut(FLAT, "flat"), || cut(REST, "rest"));
            params.watch.check()?;
            return Ok((flats, rest));
        }
        // No flat and no strip: every side the rest would be cut at is one
        // this ground was, the same search made from the same end, so the
        // rest is this mesh with its machined vertices named the rest's.
        let flats = cut(FLAT, "flat");
        params.watch.check()?;
        let mut rest = self;
        rest.mesh
            .map_classes(|c| if c == MACHINED { REST } else { c });
        rest.classes = classes;
        Ok((flats, rest))
    }

    /// Whether strips break it ([`ROLLING`]).
    pub(crate) fn has_strips(&self) -> bool {
        self.classes.contains(&ROLLING)
    }

    /// The same ground with its strips ground again, every rolling vertex
    /// machined, as it was before strips broke it, inside `area`: the
    /// surface kept, cut again.
    pub(crate) fn without_strips(
        &self,
        seat: &Seat<'_>,
        area: &Region,
        params: &Asked<'_>,
    ) -> Result<Self, StrategyError> {
        let classes = self
            .classes
            .iter()
            .map(|&c| if c == ROLLING { MACHINED } else { c })
            .collect();
        // Timed as the stage `unstripped` (decision 0126).
        let _cut = params.watch.timer().start("unstripped");
        Self::cut(
            seat,
            (
                Arc::clone(&self.on),
                Arc::clone(&self.places),
                self.sampling,
            ),
            (classes, Arc::clone(&self.in_area)),
            area,
            (params, &params.watch.timer().within("unstripped")),
        )
    }

    /// What is under a place seen from above, of the mesh over the lattice
    /// it was sampled on, the highest of its triangles there: for what is
    /// placed so by nature, and only that (the list in [`scallop`](super::scallop)'s
    /// documentation).
    pub(crate) fn overhead(&self) -> Overhead<'_> {
        self.mesh.overhead(&self.on.grid)
    }

    /// Whether node `n` is inside the area.
    pub(crate) fn inside(&self, n: u32) -> bool {
        usize::try_from(n)
            .ok()
            .and_then(|i| self.inside.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Whether `mark`, a point of a line on the mesh, lies on the flank beside
    /// the part, where nothing is under the tool, as the surface knows from
    /// how it was built: at a node of it, or on an edge between two, or
    /// inside a triangle of three. No drop is asked: on the flank's upright
    /// faces the tool's side touches the part, and a drop there comes out
    /// either way by rounding.
    pub(crate) fn on_the_flank(&self, mark: &Mark) -> bool {
        let flank = |n: u32| {
            usize::try_from(n)
                .ok()
                .and_then(|i| self.flank.get(i))
                .copied()
                .unwrap_or(false)
        };
        match mark.lies {
            Lies::Node(n) => flank(n),
            Lies::Edge { ends: (a, b), .. } => flank(a) && flank(b),
            Lies::Inside => self
                .mesh
                .triangle(mark.onward)
                .is_some_and(|c| c.into_iter().all(flank)),
        }
    }

    /// Each node's distance along the surface from `seeds`: walls are faces
    /// of it, so down each its edges are the way.
    pub(crate) fn measure(&self, seeds: &[Seed]) -> Vec<f64> {
        let mesh = &self.mesh;
        self.unfolded().march(mesh, seeds, |n| mesh.point(n))
    }

    /// The mesh's obtuse corners split, built the first time it is asked for.
    fn unfolded(&self) -> &Unfolded {
        let mesh = &self.mesh;
        self.unfolded
            .get_or_init(|| Unfolded::new(mesh, |n| mesh.point(n)))
    }

    /// What became of the obtuse corners of its triangles, which every
    /// field [`measure`](Self::measure) works out is measured across.
    pub(crate) fn unfolding(&self) -> Unfolding {
        self.unfolded().unfolding()
    }

    /// Its edges, each piece by what lies past it.
    pub(crate) fn edges(&self) -> Vec<Edge> {
        let mesh = &self.mesh;
        (0..mesh.bands())
            .flat_map(|b| mesh.edges(b))
            .flat_map(|chain| pieces(mesh, chain))
            .filter(|e| e.past == AVOIDED || e.past == OFF_PART || e.past == ROLLING)
            .collect()
    }

    /// The nodes where the ground ends, in order, with what lies past each.
    pub(crate) fn borders(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let mesh = &self.mesh;
        (0..mesh.nodes())
            .filter(|&n| mesh.origin(n) == Some(Origin::Border))
            .filter_map(|n| Some((n, mesh.class(n)?)))
    }
}

/// Where a side up a wall (level moves) from a ground vertex to one past the
/// area's boundary ([`BEYOND`]) ends the ground: the tool dropped where the
/// side, seen from above, first crosses the boundary, its centre on it. The
/// surface is a height seen from above, and every other place on the
/// ground's border is found on it by a drop or a level move.
///
/// A search by halving does not find it there. Low on such a side, at the
/// height of the level ground below the wall, a level move touches that
/// ground at once wherever it starts, so the place found is where the move
/// begins, not where the boundary is, and the ground's border runs out up the
/// wall and back: a spike in it a lattice edge long, which a spiral's turn
/// along the border follows, turning back on itself. `None` for any other
/// side, and where the drop there is not held as ground: those are searched.
fn wall_exit(seat: &Seat<'_>, area: &Region, change: &Change) -> Option<DVec3> {
    if change.other.2 != BEYOND || !matches!(change.along, Along::Levels { .. }) {
        return None;
    }
    let (from, to) = (change.ground.1.truncate(), change.other.1.truncate());
    let at = from.lerp(to, first_crossing(area, from, to)?);
    let (rest, _) = seat.rest_in(at.x, at.y, &mut Vec::new())?;
    rest.machined.then_some(at.extend(rest.z))
}

/// The share of the way from `a` to `b` where the segment between them first
/// crosses an edge of `area`, where it does short of `b`.
fn first_crossing(area: &Region, a: DVec2, b: DVec2) -> Option<f64> {
    let d = b - a;
    let (lo, hi) = (a.min(b), a.max(b));
    let mut first = f64::INFINITY;
    for (c, e) in area.rings().iter().flat_map(Contour::edges) {
        if c.max(e).cmplt(lo).any() || c.min(e).cmpgt(hi).any() {
            continue;
        }
        let f = e - c;
        let den = d.perp_dot(f);
        if den == 0.0 {
            continue;
        }
        let t = (c - a).perp_dot(f) / den;
        let u = (c - a).perp_dot(d) / den;
        if t > 0.0 && t < first && (0.0..=1.0).contains(&u) {
            first = t;
        }
    }
    (first < 1.0).then_some(first)
}

/// Which places a side toward a vertex of class `past` keeps to, from its
/// ground end: inside `area` where that vertex is outside it ([`BEYOND`]),
/// so the ground ends where the boundary crosses the surface; anywhere else.
fn within(area: &Region, past: u32) -> impl Fn(DVec3) -> bool + '_ {
    move |p: DVec3| past != BEYOND || area.contains(p.truncate())
}

/// Each strip of `classes`, one a vertex of `places`, where the tool rolls
/// over a sharp edge ([`ROLLING`]) kept a break in the ground only where it
/// is ring-shaped, one piece, its vertices joined through the triangles they
/// share, round one hole, with ground all round it, [`BESIDE`] nodes deep
/// seen from above where it was sampled on `on`, by the nodes' classes,
/// `lattice`: a break between two pieces of ground. Any other is ground, as
/// one that runs off the grid, or to where the tool leaves the part, or to a
/// face avoided, or beside ground too narrow seen from above, as up a wall
/// nearly upright.
///
/// A piece's holes are counted by its Euler number, `V − E + F` of its
/// vertices, the edges between two of them and the triangles of three
/// ([`surface::euler_numbers`]): pieces less holes, nought for one piece round
/// one hole.
fn keep_ring_shaped(on: &AreaGrid, lattice: &[u32], places: &ToolSurface, classes: &mut [u32]) {
    let class = |n: u32| {
        usize::try_from(n)
            .ok()
            .and_then(|i| classes.get(i))
            .copied()
    };
    let (piece, pieces) = surface::pieces(places, |n| class(n) == Some(ROLLING));
    let between = ground_round(on, lattice, places, (&piece, pieces));
    let euler = surface::euler_numbers(places, &piece, pieces);
    let kept: Vec<bool> = euler
        .iter()
        .zip(&between)
        .map(|(&e, &round)| e == 0 && round)
        .collect();
    for (class, &p) in classes.iter_mut().zip(&piece) {
        let keep = usize::try_from(p).ok().and_then(|p| kept.get(p)).copied();
        if *class == ROLLING && keep != Some(true) {
            *class = MACHINED;
        }
    }
}

/// For each of the `pieces` of the strips, `piece` each vertex of `places`',
/// whether the ground lies all round it, [`BESIDE`] nodes deep seen from
/// above, where its vertices were sampled on `on`: a node's vertex at the
/// node, a level vertex along the lattice edge between its two; every node
/// sampled so near either way rolling or machined (`lattice`), and the grid
/// reaching that far. Narrowness seen from above is what it is for, as up a
/// wall nearly upright, which the surface has vertices all the way up but
/// the lattice sees a node or two wide (decision 0050).
fn ground_round(
    on: &AreaGrid,
    lattice: &[u32],
    places: &ToolSurface,
    (piece, pieces): (&[u32], u32),
) -> Vec<bool> {
    let class = |n: u32| {
        usize::try_from(n)
            .ok()
            .and_then(|i| lattice.get(i))
            .copied()
    };
    let pitch = on.grid.pitch();
    let reach = f64::from(BESIDE) * pitch;
    // Within half a pitch of the box's sides: the nodes in it, and no others.
    let within = reach + 0.5 * pitch;
    let wide = 2 * usize::try_from(BESIDE).unwrap_or(0) + 1;
    let round_node = |n: u32| {
        let Some(at) = on.grid.xy(n) else {
            return false;
        };
        let near: Vec<u32> = on
            .nodes_near(at - DVec2::splat(reach), at + DVec2::splat(reach))
            .filter(|&m| {
                on.grid.xy(m).is_some_and(|q| {
                    let d = (q - at).abs();
                    d.x <= within && d.y <= within
                })
            })
            .collect();
        near.len() == wide * wide
            && near
                .iter()
                .all(|&m| matches!(class(m), Some(ROLLING | MACHINED)))
    };
    let mut round = vec![true; usize::try_from(pieces).unwrap_or(0)];
    for (v, &p) in (0u32..).zip(piece) {
        let Some(ok) = usize::try_from(p).ok().and_then(|p| round.get_mut(p)) else {
            continue;
        };
        if !*ok {
            continue;
        }
        *ok = match places.vertex(v) {
            Some(Vertex::Node(n)) => round_node(n),
            Some(Vertex::Level { clear, blocked, .. }) => round_node(clear) && round_node(blocked),
            None => false,
        };
    }
    round
}

/// What lies past node `n` of `mesh`, where the ground ends; `None` where `n`
/// is no border node.
fn past(mesh: &SurfaceMesh, n: u32) -> Option<u32> {
    (mesh.origin(n)? == Origin::Border)
        .then(|| mesh.class(n))
        .flatten()
}

/// Where border node `n` of `mesh` is, its height NaN where it has none.
fn at(mesh: &SurfaceMesh, n: u32) -> Option<DVec3> {
    (mesh.origin(n)? == Origin::Border)
        .then(|| mesh.place(n))
        .flatten()
}

/// `chain`, a line through border nodes of `mesh` with the ground on its
/// left, in pieces by what lies past each, each beginning where the last
/// ended so none leaves a gap.
fn pieces(mesh: &SurfaceMesh, chain: &Chain) -> Vec<Edge> {
    let Chain {
        cuts,
        through,
        closed,
    } = chain;
    let past = |n: u32| past(mesh, n).unwrap_or(OFF_PART);
    let at = |n: u32| at(mesh, n);
    let Some(&first) = cuts.first() else {
        return Vec::new();
    };
    let band = if mesh.origin(first) == Some(Origin::Border) {
        mesh.band(first)
    } else {
        NO_BAND
    };
    if cuts.iter().all(|&c| past(c) == past(first)) {
        return vec![Edge {
            nodes: cuts.clone(),
            points: cuts.iter().filter_map(|&c| at(c)).collect(),
            through: through.clone(),
            closed: *closed,
            past: past(first),
            band,
        }];
    }
    // A closed chain started where what lies past it changes, so no piece
    // runs round its join.
    let n = cuts.len();
    let past_at = |i: usize| cuts.get(i % n).map_or(OFF_PART, |&c| past(c));
    let start = if *closed {
        (0..n)
            .find(|&i| past_at(i) != past_at(i + n - 1))
            .unwrap_or(0)
    } else {
        0
    };
    let order: Vec<(u32, u32)> = cuts
        .iter()
        .copied()
        .zip(through.iter().copied())
        .cycle()
        .skip(start)
        .take(n)
        .collect();
    let mut out: Vec<Edge> = Vec::new();
    let mut last: Option<u32> = None;
    for (i, &(c, onward)) in order.iter().enumerate() {
        let class = past(c);
        let Some(p) = at(c) else { continue };
        match out.last_mut() {
            Some(piece) if last == Some(class) => {
                piece.nodes.push(c);
                piece.points.push(p);
                piece.through.push(onward);
            }
            _ => {
                let before = i.checked_sub(1).and_then(|j| order.get(j)).copied();
                let before = before.filter(|&(q, _)| at(q).is_some());
                let mut nodes: Vec<u32> = before.map(|(q, _)| q).into_iter().collect();
                let mut points: Vec<DVec3> = before.and_then(|(q, _)| at(q)).into_iter().collect();
                let mut along: Vec<u32> = before.map(|(_, t)| t).into_iter().collect();
                nodes.push(c);
                points.push(p);
                along.push(onward);
                out.push(Edge {
                    nodes,
                    points,
                    through: along,
                    closed: false,
                    past: class,
                    band,
                });
            }
        }
        last = Some(class);
    }
    // Each piece ends on the cut the next begins at: it came along the
    // triangle before.
    for piece in &mut out {
        let n = piece.through.len();
        if n >= 2
            && let Some(&came) = piece.through.get(n - 2)
            && let Some(end) = piece.through.last_mut()
        {
            *end = came;
        }
    }
    out
}
