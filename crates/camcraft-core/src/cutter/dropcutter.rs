//! The drop-cutter: the exact, authoritative cutter-location query.
//!
//! Drop a tool straight down at `(x, y)` until it first touches the mesh, and report
//! the tool-tip Z. Every emitted path point is sampled this way: *this* is the
//! ground truth, and no grid stands in for it.
//!
//! # Why not grid dilation
//!
//! Taking a maximum over a rasterised height field rounds sharp edges — the known
//! ZMap accuracy problem. The `step` fixture exists precisely to catch that: a flat
//! mill of radius `R` must report the full step height right up to `x = R` and the
//! floor immediately past it, with no ramp between.
//!
//! # Decomposition
//!
//! For a tool at `(x, y)`, contact happens at a triangle **vertex**, along an
//! **edge**, or on the **facet** interior. Taking the maximum over all three for
//! every candidate triangle is exact, because the tool stops at the *highest*
//! contact it meets on the way down.
//!
//! The maximum is associative and commutative over non-NaN floats, so the result
//! does not depend on the order candidates are visited. That is what makes this
//! deterministic under `rayon`.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::mesh::TriMesh;
use glam::{DVec2, DVec3, dvec2, dvec3};

use crate::cutter::contact::{
    APART, Contact, Feature, Holder, Kind, Resting, feature_of, resting_normal,
};
pub use ball_over::BallOver;

use crate::cutter::tool::{Ball, Bullnose, Cone, Cutter, Flat, ToolProfile};

/// Triangles smaller than this in squared normal length are treated as degenerate
/// and contribute only through their vertices.
const DEGENERATE: f64 = 1.0e-24;

/// Slack for "is this point inside the triangle", as a fraction of barycentric span.
const IN_TRI_EPS: f64 = 1.0e-9;

/// A tool that can be dropped onto a triangle exactly.
///
/// Separate from [`ToolProfile`] because a profile is just geometry, whereas this is
/// a contact query with an analytic solution per cutter shape. A new cutter must
/// provide one; there is deliberately no silently-approximate default.
pub trait DropTest: ToolProfile {
    /// Lowest tool-tip Z at `(x, y)` that does not penetrate this triangle, or
    /// `None` when the tool footprint does not reach it.
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64>;

    /// As [`DropTest::drop_triangle`], with the point of the triangle touched
    /// and which part of it that is: the same height, by the same walk of the
    /// triangle's features.
    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched>;

    /// How steeply the tool's surface rises at `d` from its axis, its profile's
    /// slope just inside and just outside: the same where it is smooth,
    /// different on a crease circle, infinite where it stands upright.
    fn slopes(&self, d: f64) -> (f64, f64);

    /// How the tool dropped at `(x, y)` touches this triangle, as
    /// [`crate::cutter::contact`] says: its height is
    /// [`DropTest::drop_triangle`]'s.
    fn contact_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Contact> {
        let (z, at, found) = self.touch_triangle(x, y, tri)?;
        // A face's point on its rim is on an edge or a corner.
        let feature = match found {
            Feature::Facet => feature_of(at, tri),
            f => f,
        };
        Some(Contact {
            z,
            at,
            feature,
            kind: Kind::Rests,
            normal: resting_normal(self, dvec2(x, y), at, feature, tri),
        })
    }

    /// The most a drop can come to rest above the highest point it touches. A
    /// tool's tip is its lowest point, so nothing, unless the tool is held off
    /// the part.
    fn above_contact(&self) -> f64 {
        0.0
    }

    /// Whether [`DropTest::drop_triangle`] gives a height concave along any
    /// straight line within reach of the triangle, to rounding, so that what
    /// two drops say bounds the rest: as it is for a convex tool dropped
    /// exactly. False unless a shape says so.
    fn drops_concave(&self) -> bool {
        false
    }

    /// The tool held over `tri`, where it is a ball: for dropping it there over
    /// and over, to the same heights [`DropTest::drop_triangle`] gives.
    fn ball_over(&self, _tri: &[DVec3; 3]) -> Option<BallOver> {
        None
    }
}

/// A tip height, the point of the triangle touched there, and which part of
/// it that is.
pub type Touched = (f64, DVec3, Feature);

/// Exact cutter-location queries against a mesh.
#[derive(Debug, Clone)]
pub struct DropCutter<'a> {
    mesh: &'a TriMesh,
    bvh: Arc<MeshBvh>,
}

impl<'a> DropCutter<'a> {
    /// Build a drop-cutter over `mesh`, constructing its spatial index.
    pub fn new(mesh: &'a TriMesh) -> Self {
        Self::sharing(mesh, Arc::new(MeshBvh::new(mesh)))
    }

    /// A drop-cutter over `mesh` with `bvh`, its spatial index built already:
    /// one built once for a part serves every drop-cutter over it.
    pub fn sharing(mesh: &'a TriMesh, bvh: Arc<MeshBvh>) -> Self {
        Self { mesh, bvh }
    }

    /// The mesh it drops onto.
    pub fn mesh(&self) -> &'a TriMesh {
        self.mesh
    }

    /// The triangles a tool of radius `r` could touch anywhere along the
    /// line from `a` to `b` seen from above, reaching `low` or higher, into
    /// `out` in order: found generously, from their boxes.
    pub fn candidates_along(&self, (a, b): (DVec2, DVec2), r: f64, low: f64, out: &mut Vec<u32>) {
        let pad = DVec2::splat(r);
        self.bvh
            .candidates_in_box(a.min(b) - pad, a.max(b) + pad, low, out);
        out.sort_unstable();
    }

    /// As [`DropCutter::candidates_along`], `r` and `low` those of `tool`, less
    /// those it can rest no higher on than `most`, dropped anywhere in the box
    /// round the move ([`ceiling`]).
    pub(crate) fn candidates_over<T: DropTest>(
        &self,
        tool: &T,
        (a, b): (DVec2, DVec2),
        (r, low, most): (f64, f64, f64),
        out: &mut Vec<u32>,
    ) {
        let (min, max) = (a.min(b), a.max(b));
        let pad = DVec2::splat(r);
        self.bvh.candidates_worth(
            (min - pad, max + pad),
            low,
            |lo, hi| ceiling_over(tool, (min, max), (lo, hi)).is_some_and(|c| c > most),
            out,
        );
        out.sort_unstable();
    }

    /// Triangle `i` of the mesh, its corners.
    pub fn triangle(&self, i: u32) -> Option<[DVec3; 3]> {
        self.mesh.triangle(usize::try_from(i).ok()?)
    }

    /// Tool-tip Z at `(x, y)`, or `None` when no geometry lies under the tool.
    ///
    /// "Nothing underneath" is a normal answer — over open stock there is simply no
    /// contact — so it is `None` rather than an error.
    pub fn drop_at<T: DropTest>(&self, tool: &T, x: f64, y: f64) -> Option<f64> {
        thread_local! {
            /// The triangles a drop looks at: one list a thread, kept between
            /// drops, so a drop does not allocate.
            static SCRATCH: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
        }
        SCRATCH.with(|scratch| match scratch.try_borrow_mut() {
            Ok(mut scratch) => self.drop_at_in(tool, x, y, &mut scratch),
            // A drop made while another is under way on this thread.
            Err(_) => self.drop_at_in(tool, x, y, &mut Vec::new()),
        })
    }

    /// As [`drop_at`](Self::drop_at), with `scratch` for the triangles it looks
    /// at: for a caller making many drops, which then allocates once.
    pub fn drop_at_in<T: DropTest>(
        &self,
        tool: &T,
        x: f64,
        y: f64,
        scratch: &mut Vec<u32>,
    ) -> Option<f64> {
        self.drop_holding(tool, (x, y), scratch, None)
    }

    /// As [`drop_at_in`](Self::drop_at_in), with the triangles that hold the
    /// tool there in `holding`: each whose own drop is where the tool comes to
    /// rest, to rounding.
    pub fn rest_on_in<T: DropTest>(
        &self,
        tool: &T,
        (x, y): (f64, f64),
        scratch: &mut Vec<u32>,
        holding: &mut Vec<u32>,
    ) -> Option<f64> {
        self.drop_holding(tool, (x, y), scratch, Some(holding))
    }

    /// The drop at `(x, y)`, and, given `holding`, the triangles that hold
    /// the tool there. Without it, the triangles are looked at only until no
    /// later one can be higher; with it, on while one could be as high.
    fn drop_holding<T: DropTest>(
        &self,
        tool: &T,
        (x, y): (f64, f64),
        scratch: &mut Vec<u32>,
        mut holding: Option<&mut Vec<u32>>,
    ) -> Option<f64> {
        thread_local! {
            /// The triangles looked at: one list a thread, kept between drops.
            static LOOKED: RefCell<Vec<Looked>> = const { RefCell::new(Vec::new()) };
            /// A triangle that held the tool at this thread's last drop, over
            /// whichever mesh: a guess at what holds it at this one, most drops
            /// being made near the last.
            static HELD: Cell<u32> = const { Cell::new(0) };
        }
        let lift = tool.above_contact();
        let at = dvec2(x, y);
        let held = holding.is_some();
        // The least a triangle's own drop may be and still matter, over a
        // drop `b` found: with what holds the tool asked, as high to rounding.
        let least = |b: f64| if held { b - rounding(b) } else { b };
        let reach = DVec2::splat(tool.max_radius());
        let (under, low) = ((at - reach, at + reach), f64::NEG_INFINITY);
        // The tool rests no lower than on any one triangle this drop looks at:
        // so what cannot be as high as on the one guessed is not looked at. What
        // a triangle says may rule out others only if it is one the drop itself
        // looks at, by the very test that chooses them: its box is under the tool
        // ([`MeshBvh::reaches`]) and could hold it as high as what is said.
        // Dropped onto alone, a triangle a rounding out of reach can still say it
        // holds the tool: taken at its word it rules out the floor the tool rests
        // on, and the tool comes down lower than it should.
        let could = |within: (DVec3, DVec3), z: f64| {
            ceiling_over(tool, (at, at), within).is_some_and(|c| c >= z)
        };
        let guess = self
            .triangle(HELD.get())
            .filter(|tri| MeshBvh::reaches(under, low, box_of(tri)))
            .and_then(|tri| {
                let z = least(tool.drop_triangle(x, y, &tri)?);
                could(box_of(&tri), z).then_some(z)
            })
            .unwrap_or(f64::NEG_INFINITY);
        self.bvh
            .candidates_worth(under, low, |min, max| could((min, max), guess), scratch);
        let drop = |looked: &mut Vec<Looked>| {
            // Each triangle within reach, with the most its own drop can be.
            looked.clear();
            looked.extend(scratch.iter().filter_map(|&index| {
                let tri = self.mesh.triangle(index as usize)?;
                Some(Looked {
                    ceiling: ceiling(tool, (at, at), &tri)?,
                    top: highest_of(&tri),
                    index,
                    z: None,
                })
            }));
            // Dropped onto the most hopeful first; then, of the rest, only
            // those that can still be as high as the best found.
            let mut best: Option<f64> = None;
            let dropped = |l: &mut Looked, best: &mut Option<f64>| {
                let tri = self.mesh.triangle(l.index as usize);
                l.z = tri.and_then(|tri| tool.drop_triangle(x, y, &tri));
                if l.z.is_some_and(|z| best.is_none_or(|b| z > b)) {
                    *best = l.z;
                }
            };
            if let Some(l) = looked
                .iter_mut()
                .max_by(|a, b| a.ceiling.total_cmp(&b.ceiling))
            {
                dropped(l, &mut best);
            }
            if let Some(b) = best {
                looked.retain(|l| l.ceiling >= least(b));
            }
            looked.sort_unstable_by(|a, b| b.ceiling.total_cmp(&a.ceiling));
            for l in looked.iter_mut() {
                if best.is_some_and(|b| l.ceiling < least(b)) {
                    break;
                }
                if l.z.is_none() {
                    dropped(l, &mut best);
                }
            }
            // The drops found, read highest triangle first. The tip is the
            // tool's lowest point, so it never rests above the highest point
            // it touches, and once the best so far is at or above a
            // triangle's highest, it is above every one after. The highest
            // contact is the same in any order but for its last bit, where
            // rounding puts a drop a hair above the triangle's highest point,
            // and the sign of a nought: the order is kept for those.
            looked.retain(|l| l.z.is_some());
            looked.sort_unstable_by(|a, b| b.top.total_cmp(&a.top).then(a.index.cmp(&b.index)));
            let mut best: Option<f64> = None;
            let mut read = 0;
            for l in looked.iter() {
                let past = |b: f64| {
                    if held {
                        l.top + lift < least(b)
                    } else {
                        l.top + lift <= b
                    }
                };
                if best.is_some_and(past) {
                    break;
                }
                read += 1;
                best = match (best, l.z) {
                    (Some(b), Some(z)) if b >= z => Some(b),
                    (b, z) => z.or(b),
                };
            }
            looked.truncate(read);
            let holds = looked.iter().find(|l| l.z == best);
            if let Some(l) = holds {
                HELD.set(l.index);
            }
            best
        };
        let mut found = |looked: &mut Vec<Looked>| {
            let best = drop(looked);
            if let (Some(out), Some(b)) = (holding.as_deref_mut(), best) {
                out.clear();
                out.extend(
                    looked
                        .iter()
                        .filter(|l| l.z.is_some_and(|z| z >= b - rounding(b)))
                        .map(|l| l.index),
                );
            }
            best
        };
        LOOKED.with(|l| match l.try_borrow_mut() {
            Ok(mut looked) => found(&mut looked),
            Err(_) => found(&mut Vec::new()),
        })
    }
}

/// A triangle a drop looks at.
struct Looked {
    /// The most its own drop can be ([`ceiling`]).
    ceiling: f64,
    /// Its highest point.
    top: f64,
    index: u32,
    /// Its own drop, once made.
    z: Option<f64>,
}

/// The least and greatest corners of the box round `tri`.
fn box_of(&[a, b, c]: &[DVec3; 3]) -> (DVec3, DVec3) {
    (a.min(b).min(c), a.max(b).max(c))
}

/// The height of `tri`'s highest point.
fn highest_of(tri: &[DVec3; 3]) -> f64 {
    tri.iter().map(|v| v.z).fold(f64::MIN, f64::max)
}

/// How much room [`ceiling`] leaves for rounding, in millimetres either way
/// and up, for each millimetre the numbers it is worked out from are large.
/// A drop's arithmetic is out by some units in the last place of its
/// coordinates, a few parts in 1e16, and takes a contact outside the triangle
/// by up to [`IN_TRI_EPS`] of its size for one in it: ten times the larger.
const ROOM: f64 = 10.0 * IN_TRI_EPS;

/// The margin either side of the edge of a tool's reach within which whether a
/// drop onto a triangle finds anything turns on rounding, `size` the largest of
/// the numbers it is worked out from ([`ROOM`]): farther out than it nothing is
/// ever found, farther in something always is.
pub(crate) fn room(size: f64) -> f64 {
    ROOM * (1.0 + size)
}

/// The most `tool`'s tip can come to rest at, dropped onto `tri` alone
/// anywhere in the box `places` seen from above: `None` where it reaches it
/// from nowhere in it. A bound, never less than the drop itself as
/// [`DropTest::drop_triangle`] works it out, and more by [`ROOM`] at the least.
///
/// The point touched is on the triangle, so no higher than its highest point,
/// and no nearer the axis than the triangle's own box is to `places`. The
/// tool's surface only rises away from its axis, so at the point touched it
/// stands at least as far above the tip as at that distance; and the tip is
/// that far under the point touched. A profile that is not one height at each
/// distance is taken as nowhere above its tip, which bounds any.
pub(crate) fn ceiling<T: DropTest>(
    tool: &T,
    places: (DVec2, DVec2),
    tri: &[DVec3; 3],
) -> Option<f64> {
    ceiling_over(tool, places, box_of(tri))
}

/// [`ceiling`], over any triangle in the box from `min` to `max`.
fn ceiling_over<T: DropTest>(
    tool: &T,
    places: (DVec2, DVec2),
    (min, max): (DVec3, DVec3),
) -> Option<f64> {
    let size = min.abs().max_element().max(max.abs().max_element());
    let room = room(size);
    let gap = (min.truncate() - places.1)
        .max(places.0 - max.truncate())
        .max(DVec2::ZERO);
    let apart = gap.length() - room;
    if apart > tool.max_radius() {
        return None;
    }
    let risen = tool.height_at(apart.max(0.0)).unwrap_or(0.0);
    Some(max.z + tool.above_contact() - risen + room)
}

impl DropCutter<'_> {
    /// Where `tool` dropped at `(x, y)` comes to rest, at the height
    /// [`DropCutter::drop_at`] gives, and what holds it there
    /// ([`crate::cutter::contact`]): a triangle that does and how, and another
    /// touched somewhere else where it is held twice. `None` where nothing is
    /// under it.
    pub fn contact_at<T: DropTest>(&self, tool: &T, x: f64, y: f64) -> Option<Resting> {
        let mut scratch = Vec::new();
        self.bvh
            .candidates_in_column(x, y, tool.max_radius(), &mut scratch);
        let lift = tool.above_contact();
        let mut order: Vec<(f64, u32)> = scratch
            .iter()
            .filter_map(|&i| {
                let tri = self.mesh.triangle(i as usize)?;
                Some((tri.iter().map(|v| v.z).fold(f64::MIN, f64::max), i))
            })
            .collect();
        // Highest first, as a drop looks, and on while one could hold it.
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut best: Option<f64> = None;
        // Where the plain drop stops looking: the height is the highest found
        // before then, as it is there, and what holds it is looked for on.
        let mut settled = false;
        let mut touched: Vec<(u32, Contact)> = Vec::new();
        for &(top, index) in &order {
            if best.is_some_and(|b| top + lift < b - rounding(b)) {
                break;
            }
            settled |= best.is_some_and(|b| top + lift <= b);
            let Some(tri) = self.mesh.triangle(index as usize) else {
                continue;
            };
            if let Some(c) = tool.contact_triangle(x, y, &tri) {
                touched.push((index, c));
                if !settled {
                    best = Some(match best {
                        Some(b) if b >= c.z => b,
                        _ => c.z,
                    });
                }
            }
        }
        let z = best?;
        let holder = |&(triangle, contact): &(u32, Contact)| Holder {
            group: 0,
            machined: true,
            triangle,
            contact,
        };
        let by = touched.iter().find(|(_, c)| c.z.total_cmp(&z).is_eq())?;
        let crease = touched
            .iter()
            .filter(|(_, c)| c.z >= z - rounding(z) && c.at.distance(by.1.at) > APART)
            .max_by(|a, b| {
                a.1.at
                    .distance(by.1.at)
                    .total_cmp(&b.1.at.distance(by.1.at))
            });
        Some(Resting {
            z,
            by: holder(by),
            crease: crease.map(holder),
        })
    }
}
/// How far below where the tool rests a triangle's own drop may be and still
/// hold it: rounding, at the height's scale.
fn rounding(z: f64) -> f64 {
    1e-9 * (1.0 + z.abs())
}

// ---------------------------------------------------------------------------
// Shared geometry helpers
// ---------------------------------------------------------------------------

fn component(v: DVec3, axis: u8) -> f64 {
    match axis {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

/// Unnormalised triangle normal, or `None` if the triangle has no area.
fn normal(tri: &[DVec3; 3]) -> Option<DVec3> {
    let (a, b, c) = (tri[0], tri[1], tri[2]);
    let n = (b - a).cross(c - a);
    (n.length_squared() > DEGENERATE).then_some(n)
}

/// Is `p`, known to lie in the triangle's plane, inside the triangle?
///
/// Tested in the axis-aligned plane where the triangle projects largest, which keeps
/// the barycentric denominators well away from zero for steep faces.
fn point_in_triangle(p: DVec3, tri: &[DVec3; 3], n: DVec3) -> bool {
    let (ax, ay) = {
        let (nx, ny, nz) = (n.x.abs(), n.y.abs(), n.z.abs());
        if nx >= ny && nx >= nz {
            (1u8, 2u8)
        } else if ny >= nz {
            (2u8, 0u8)
        } else {
            (0u8, 1u8)
        }
    };
    let flat = |v: DVec3| dvec2(component(v, ax), component(v, ay));
    let (a, b, c, q) = (flat(tri[0]), flat(tri[1]), flat(tri[2]), flat(p));

    let area = (b - a).perp_dot(c - a);
    if area.abs() < DEGENERATE {
        return false;
    }
    let s = (b - a).perp_dot(q - a) / area;
    let t = (c - b).perp_dot(q - b) / area;
    let u = (a - c).perp_dot(q - c) / area;
    s >= -IN_TRI_EPS && t >= -IN_TRI_EPS && u >= -IN_TRI_EPS
}

/// Height of the plane through `p0` with normal `n` at XY position `(x, y)`.
fn plane_z(n: DVec3, p0: DVec3, x: f64, y: f64) -> f64 {
    p0.z - (n.x * (x - p0.x) + n.y * (y - p0.y)) / n.z
}

/// Parameter range of segment `q0 -> q1` lying within the disc of radius `r` about
/// `c`, clipped to `[0, 1]`: where it goes in and where it comes out, if it
/// passes within `r` at all.
///
/// A segment whose length squared is under `degenerate` projects to a point, so
/// it is wholly in or wholly out, as its start is.
pub(crate) fn segment_in_disc(
    q0: DVec2,
    q1: DVec2,
    c: DVec2,
    r: f64,
    degenerate: f64,
) -> Option<(f64, f64)> {
    let d = q1 - q0;
    let f = q0 - c;
    let a = d.length_squared();

    if a < degenerate {
        // The segment projects to a point: a vertical edge, or a move straight
        // up or down.
        return (f.length_squared() <= r * r).then_some((0.0, 1.0));
    }

    let b = 2.0 * d.dot(f);
    let cc = f.length_squared() - r * r;
    let disc = b * b - 4.0 * a * cc;

    if disc < 0.0 {
        // The line misses the circle, so the segment is wholly outside it.
        return None;
    }
    let root = disc.sqrt();
    let lo = ((-b - root) / (2.0 * a)).max(0.0);
    let hi = ((-b + root) / (2.0 * a)).min(1.0);
    (lo <= hi).then_some((lo, hi))
}

fn edges(tri: &[DVec3; 3]) -> [(DVec3, DVec3); 3] {
    [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])]
}

fn raise(best: &mut Option<f64>, z: f64) {
    if z.is_finite() {
        *best = Some(match *best {
            Some(b) if b >= z => b,
            _ => z,
        });
    }
}

// ---------------------------------------------------------------------------
// Flat end mill
// ---------------------------------------------------------------------------

impl DropTest for Flat {
    /// The cutting face is a disc at the tip, so the tool rests at
    /// `max{ p.z : p in triangle, |p.xy - c| <= R }` — the maximum of a linear
    /// function over the triangle clipped to the disc.
    ///
    /// That maximum lies on the boundary of the clipped region, which is exactly:
    /// vertices inside the disc, edge segments inside the disc, and the disc rim
    /// where it passes through the triangle. The rim contributes its uphill point,
    /// since a plane increases fastest along its gradient.
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
        flat_drop(self.max_radius(), x, y, tri)
    }

    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched> {
        let mut s = Touches::default();
        flat_touch(self.max_radius(), x, y, tri, &mut s);
        s.0
    }

    fn slopes(&self, d: f64) -> (f64, f64) {
        flat_slopes(self.max_radius(), d)
    }

    fn drops_concave(&self) -> bool {
        true
    }
}

/// [`Flat::drop_triangle`] for a flat mill of radius `r`.
fn flat_drop(r: f64, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
    let c = dvec2(x, y);
    let mut best: Option<f64> = None;

    // Vertices lying under the cutting face.
    for v in tri {
        if (v.truncate() - c).length_squared() <= r * r {
            raise(&mut best, v.z);
        }
    }

    // Facet: the highest point of the disc, if it falls inside the triangle.
    if let Some(n) = normal(tri)
        && n.z.abs() > 0.0
    {
        let grad = dvec2(-n.x / n.z, -n.y / n.z);
        let at = if grad.length_squared() > DEGENERATE {
            c + grad.normalize() * r
        } else {
            c // Horizontal facet: every point of the disc is equally high.
        };
        let z = plane_z(n, tri[0], at.x, at.y);
        if point_in_triangle(dvec3(at.x, at.y, z), tri, n) {
            raise(&mut best, z);
        }
    }

    // Edges clipped to the disc; z is linear along an edge, so the maximum is
    // at one end of the clipped interval.
    for (p0, p1) in edges(tri) {
        if let Some((lo, hi)) = segment_in_disc(p0.truncate(), p1.truncate(), c, r, DEGENERATE) {
            let dz = p1.z - p0.z;
            raise(&mut best, p0.z + lo * dz);
            raise(&mut best, p0.z + hi * dz);
        }
    }

    best
}

// ---------------------------------------------------------------------------
// Ball-nose end mill
// ---------------------------------------------------------------------------

impl DropTest for Ball {
    /// The ball centre sits `R` above the tip, so contact means the centre is exactly
    /// `R` from the triangle. Solve for the centre height at each feature and return
    /// the highest, less `R` to get back to the tip.
    ///
    /// The `- R` is why the sphere fixture exists: the *centre* traces the offset
    /// surface, the controlled point does not.
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
        ball_drop(self.max_radius(), x, y, tri)
    }

    fn ball_over(&self, tri: &[DVec3; 3]) -> Option<BallOver> {
        Some(BallOver::new(self.max_radius(), tri))
    }

    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched> {
        let r = self.max_radius();
        let mut s = Touches::default();
        ball_touch(r, x, y, tri, &mut s);
        s.0.map(|(zc, at, f)| (zc - r, at, f))
    }

    fn slopes(&self, d: f64) -> (f64, f64) {
        let g = ball_slope(self.max_radius(), d);
        (g, g)
    }

    fn drops_concave(&self) -> bool {
        true
    }
}

/// [`Ball::drop_triangle`] for a ball mill of radius `r`.
fn ball_drop(r: f64, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
    BallOver::new(r, tri).drop(x, y)
}

// ---------------------------------------------------------------------------
// Bullnose (corner-radius) end mill
// ---------------------------------------------------------------------------

/// Iterations of the ternary search used for a bullnose edge contact.
///
/// Fixed, so the result cannot vary with input or thread. Each step shrinks the
/// bracket by a third, so 80 steps reduce it by a factor of about `1e-14` — past
/// double precision for any edge of a real part.
const EDGE_SEARCH_STEPS: u32 = 80;

impl DropTest for Bullnose {
    /// The cutting end is a flat disc of radius `R - c` swept by a ball of radius
    /// `c` — that is, `disc(R - c) ⊕ Ball(c)`. So "the tool touches X" means "the
    /// disc is exactly `c` away from X", and the distance from a point to a
    /// horizontal disc has a closed form. Vertex and facet follow directly; the edge
    /// does not, and is handled below.
    ///
    /// A flat mill (no corner) and a ball mill (no flat) are bullnoses too, and
    /// are dropped as their own shapes, whose edge contacts are exact and need no
    /// search.
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
        let c = self.corner();
        let rho = self.flat_radius();
        if c == 0.0 {
            return flat_drop(rho, x, y, tri);
        }
        if rho == 0.0 {
            return ball_drop(c, x, y, tri);
        }
        let centre = dvec2(x, y);
        let mut best: Option<f64> = None;

        // Vertex: horizontal gap to the disc rim, then the ball reaches the rest.
        for v in tri {
            if let Some(z) = disc_ball_contact(v.z, (v.truncate() - centre).length(), rho, c) {
                raise(&mut best, z);
            }
        }

        // Facet: the disc sits `c` from the plane. Its lowest point relative to the
        // plane is displaced `rho` down the in-plane component of the normal.
        if let Some(n) = normal(tri) {
            let n = if n.z < 0.0 { -n } else { n };
            let n = n.normalize();
            if n.z > 0.0 {
                let nh = dvec2(n.x, n.y).length();
                let disc_z = (c + rho * nh + n.dot(tri[0]) - n.x * x - n.y * y) / n.z;
                let rim = if nh > 0.0 {
                    dvec3(x - rho * n.x / nh, y - rho * n.y / nh, disc_z)
                } else {
                    dvec3(x, y, disc_z)
                };
                if point_in_triangle(rim - n * c, tri, n) {
                    raise(&mut best, disc_z - c);
                }
            }
        }

        // Edge: see `bullnose_edge_contact`.
        for (p0, p1) in edges(tri) {
            if let Some(z) = bullnose_edge_contact(p0, p1, centre, rho, c) {
                raise(&mut best, z);
            }
        }

        best
    }

    fn drops_concave(&self) -> bool {
        true
    }

    fn ball_over(&self, tri: &[DVec3; 3]) -> Option<BallOver> {
        (self.flat_radius() == 0.0 && self.corner() != 0.0)
            .then(|| BallOver::new(self.corner(), tri))
    }

    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched> {
        let c = self.corner();
        let rho = self.flat_radius();
        let mut s = Touches::default();
        if c == 0.0 {
            flat_touch(rho, x, y, tri, &mut s);
            return s.0;
        }
        if rho == 0.0 {
            ball_touch(c, x, y, tri, &mut s);
            return s.0.map(|(zc, at, f)| (zc - c, at, f));
        }
        bullnose_touch(rho, c, x, y, tri, &mut s);
        s.0
    }

    fn slopes(&self, d: f64) -> (f64, f64) {
        let (c, rho) = (self.corner(), self.flat_radius());
        if c == 0.0 {
            return flat_slopes(rho, d);
        }
        if d <= rho {
            return (0.0, 0.0);
        }
        // Round the corner, as a ball of its radius, from its edge.
        let g = ball_slope(c, d - rho);
        (g, g)
    }
}

/// Tip height at which `disc(rho) ⊕ Ball(c)` touches a point whose height is `pz`
/// and whose horizontal distance from the tool axis is `dxy`.
///
/// The disc sits `c` above the tip, so the horizontal gap the ball must span is
/// `max(0, dxy - rho)`; beyond `c` there is no contact.
///
/// Reduces correctly at both limits: with `c = 0` contact needs `dxy <= rho` and
/// gives `pz`, the flat-mill answer; with `rho = 0` it gives
/// `pz - c + sqrt(c^2 - dxy^2)`, the ball answer.
fn disc_ball_contact(pz: f64, dxy: f64, rho: f64, c: f64) -> Option<f64> {
    if (dxy - rho).max(0.0) > c {
        return None;
    }
    Some(disc_ball_tip(pz, dxy, rho, c))
}

/// [`disc_ball_contact`] of a point known to be within reach, whatever `dxy`
/// comes out as: a rounding past the reach is at it.
fn disc_ball_tip(pz: f64, dxy: f64, rho: f64, c: f64) -> f64 {
    let gap = (dxy - rho).max(0.0).min(c);
    pz - c + (c * c - gap * gap).max(0.0).sqrt()
}

/// Tip height at which a bullnose touches the segment `p0 -> p1`.
///
/// Along the segment, the tip height that would touch point `p(t)` is
///
/// ```text
/// f(t) = p(t).z - c + sqrt(c^2 - gap(t)^2),   gap(t) = max(0, D(t) - rho)
/// ```
///
/// and the tool rests at the maximum of `f`, since it stops at the highest contact
/// on the way down. `D(t)` is a distance and therefore convex, `max(0, ·)` preserves
/// convexity, and `sqrt(c^2 - ·^2)` is concave and decreasing, so the composition is
/// concave and the sum with a linear term stays concave. A concave function on an
/// interval is unimodal, so a ternary search converges — this is a bounded solve of a
/// known-shaped problem, not a hopeful approximation.
///
/// The feasible domain `D(t) <= rho + c` is itself an interval, found analytically.
/// Both endpoints are always evaluated, so the linear case `c = 0` lands exactly.
fn bullnose_edge_contact(p0: DVec3, p1: DVec3, centre: DVec2, rho: f64, c: f64) -> Option<f64> {
    edge_contact(p0, p1, centre, rho + c, |pz, d| {
        disc_ball_tip(pz, d, rho, c)
    })
}

/// Tip height at which a tool touches the segment `p0 -> p1`, for any tool whose
/// surface height `h` over horizontal distance is convex and increasing out to
/// `reach`: `tip(pz, d)` is `pz - h(d)`, the tip height touching one point.
///
/// `f(t) = tip(p(t).z, D(t))` is then concave, as for the bullnose, and its
/// maximum is found the same way: both ends of the feasible interval, and a
/// fixed-length ternary search between.
///
/// `tip` is asked only of points of that interval, all within reach, and gives a
/// height for each: at an end where the edge leaves the reach, `d` comes out as
/// often a rounding past `reach` as short of it, and is `reach`. A cone's flank
/// less steep than the edge is held just there, so an end taken to be out of
/// reach would lose the edge.
fn edge_contact(
    p0: DVec3,
    p1: DVec3,
    centre: DVec2,
    reach: f64,
    tip: impl Fn(f64, f64) -> f64,
) -> Option<f64> {
    let e = p1 - p0;
    let a = p0.truncate() - centre;
    let exy = e.truncate();

    // Feasible range of t, from |a + t*exy|^2 <= reach^2.
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    let qa = exy.length_squared();
    if qa < DEGENERATE {
        // Vertical edge: horizontal distance does not vary along it.
        if a.length() > reach {
            return None;
        }
    } else {
        let qb = 2.0 * a.dot(exy);
        let qc = a.length_squared() - reach * reach;
        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        lo = lo.max((-qb - root) / (2.0 * qa));
        hi = hi.min((-qb + root) / (2.0 * qa));
        if lo > hi {
            return None;
        }
    }

    let f = |t: f64| tip(p0.z + e.z * t, (a + exy * t).length());

    let mut best: Option<f64> = None;
    raise(&mut best, f(lo));
    raise(&mut best, f(hi));

    // Ternary search for an interior maximum of the concave f.
    let (mut left, mut right) = (lo, hi);
    for _ in 0..EDGE_SEARCH_STEPS {
        let third = (right - left) / 3.0;
        let (m1, m2) = (left + third, right - third);
        if f(m1) < f(m2) {
            left = m1;
        } else {
            right = m2;
        }
    }
    raise(&mut best, f((left + right) / 2.0));
    best
}

// ---------------------------------------------------------------------------
// Cone: V-bit, chamfer mill, drill point
// ---------------------------------------------------------------------------

impl DropTest for Cone {
    /// The surface over horizontal distance `d` is `h(d) = max(0, d - tip) * k`,
    /// with `k = 1 / tan(α)`: flat out to the tip, then a straight flank. A point
    /// at height `pz` and distance `d` is touched with the tip at `pz - h(d)`.
    ///
    /// Vertex: that directly. Edge: `h` is convex, so the shared concave search.
    /// Facet: over a plane rising at slope `s` along its gradient, the tip height
    /// touching the point at distance `r` along it is `z0 + s r - h(r)`, which
    /// peaks at the tip's rim when the plane is shallower than the flank (`s < k`)
    /// and at the full radius when steeper. Both are tried, each only where it
    /// lands inside the triangle; anywhere else the peak is on an edge or the rim,
    /// which the edge test and the other candidate cover.
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
        let (tip, k, reach) = (self.tip(), self.rise(), self.max_radius());
        let centre = dvec2(x, y);
        let held = |pz: f64, d: f64| pz - (d.min(reach) - tip).max(0.0) * k;
        let contact = |pz: f64, d: f64| (d <= reach).then(|| held(pz, d));
        let mut best: Option<f64> = None;

        for v in tri {
            if let Some(z) = contact(v.z, (v.truncate() - centre).length()) {
                raise(&mut best, z);
            }
        }

        if let Some(n) = normal(tri)
            && n.z.abs() > 0.0
        {
            let grad = dvec2(-n.x / n.z, -n.y / n.z);
            let dir = if grad.length_squared() > DEGENERATE {
                grad.normalize()
            } else {
                DVec2::ZERO // Horizontal: every direction is as high.
            };
            for r in [tip, reach] {
                let at = centre + dir * r;
                let z = plane_z(n, tri[0], at.x, at.y);
                if point_in_triangle(dvec3(at.x, at.y, z), tri, n)
                    && let Some(tz) = contact(z, r)
                {
                    raise(&mut best, tz);
                }
            }
        }

        for (p0, p1) in edges(tri) {
            if let Some(z) = edge_contact(p0, p1, centre, reach, held) {
                raise(&mut best, z);
            }
        }
        best
    }

    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched> {
        let mut s = Touches::default();
        cone_touch(self, x, y, tri, &mut s);
        s.0
    }

    fn drops_concave(&self) -> bool {
        true
    }

    /// Level over the tip, the flank's slope beyond it, upright past the full
    /// radius; creased where they meet.
    fn slopes(&self, d: f64) -> (f64, f64) {
        let (tip, k, r) = (self.tip(), self.rise(), self.max_radius());
        let near = crease(r);
        if d >= r - near {
            (k, f64::INFINITY)
        } else if tip > 0.0 && (d - tip).abs() <= near {
            (0.0, k)
        } else if d < tip {
            (0.0, 0.0)
        } else {
            (k, k)
        }
    }
}

impl DropTest for Cutter {
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
        match self {
            Cutter::Bullnose(t) => t.drop_triangle(x, y, tri),
            Cutter::Cone(t) => t.drop_triangle(x, y, tri),
        }
    }

    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched> {
        match self {
            Cutter::Bullnose(t) => t.touch_triangle(x, y, tri),
            Cutter::Cone(t) => t.touch_triangle(x, y, tri),
        }
    }

    fn ball_over(&self, tri: &[DVec3; 3]) -> Option<BallOver> {
        match self {
            Cutter::Bullnose(t) => t.ball_over(tri),
            Cutter::Cone(t) => t.ball_over(tri),
        }
    }

    fn drops_concave(&self) -> bool {
        match self {
            Cutter::Bullnose(t) => t.drops_concave(),
            Cutter::Cone(t) => t.drops_concave(),
        }
    }

    fn slopes(&self, d: f64) -> (f64, f64) {
        match self {
            Cutter::Bullnose(t) => t.slopes(d),
            Cutter::Cone(t) => t.slopes(d),
        }
    }
}

// ---------------------------------------------------------------------------
// Where a drop onto one triangle touches it
// ---------------------------------------------------------------------------

/// Where a touch walk keeps its candidates. Each shape's touch walk tries the
/// same candidates as its drop, in the same order and by the same arithmetic,
/// and keeps where each touches as well; a test holds the two to one height.
trait Sink {
    /// A candidate tip height, `z`, touching at what `at` says.
    fn offer(&mut self, z: f64, at: impl FnOnce() -> (DVec3, Feature));
}

/// The highest candidate, with where it touches.
#[derive(Default)]
struct Touches(Option<Touched>);

impl Sink for Touches {
    #[inline]
    fn offer(&mut self, z: f64, at: impl FnOnce() -> (DVec3, Feature)) {
        // As `raise`: a candidate replaces the best only where it is higher.
        if z.is_finite() && self.0.is_none_or(|(b, _, _)| z > b) {
            let (p, feature) = at();
            self.0 = Some((z, p, feature));
        }
    }
}

/// Corner `k` of a triangle, as a [`Feature`].
fn corner(k: usize) -> Feature {
    Feature::Corner(u8::try_from(k).unwrap_or(0))
}

/// Edge `k` of a triangle, from corner `k`, as a [`Feature`].
fn edge(k: usize) -> Feature {
    Feature::Edge(u8::try_from(k).unwrap_or(0))
}

// ---------------------------------------------------------------------------
// Flat end mill
// ---------------------------------------------------------------------------

/// A flat face of radius `r` and nothing round it: level inside, a crease at
/// its rim, from level to upright.
fn flat_slopes(r: f64, d: f64) -> (f64, f64) {
    if d >= r - crease(r) {
        (0.0, f64::INFINITY)
    } else {
        (0.0, 0.0)
    }
}

/// How near a crease circle of a tool of radius `r` a contact must be to be
/// on it: rounding.
fn crease(r: f64) -> f64 {
    1e-9 * (1.0 + r)
}

/// [`flat_drop`]'s candidates, into `sink`.
fn flat_touch(r: f64, x: f64, y: f64, tri: &[DVec3; 3], sink: &mut Touches) {
    let c = dvec2(x, y);

    // Vertices lying under the cutting face.
    for (k, v) in tri.iter().enumerate() {
        if (v.truncate() - c).length_squared() <= r * r {
            sink.offer(v.z, || (*v, corner(k)));
        }
    }

    // Facet: the highest point of the disc, if it falls inside the triangle.
    if let Some(n) = normal(tri)
        && n.z.abs() > 0.0
    {
        let grad = dvec2(-n.x / n.z, -n.y / n.z);
        let at = if grad.length_squared() > DEGENERATE {
            c + grad.normalize() * r
        } else {
            c // Horizontal facet: every point of the disc is equally high.
        };
        let z = plane_z(n, tri[0], at.x, at.y);
        if point_in_triangle(dvec3(at.x, at.y, z), tri, n) {
            sink.offer(z, || (dvec3(at.x, at.y, z), Feature::Facet));
        }
    }

    // Edges clipped to the disc; z is linear along an edge, so the maximum is
    // at one end of the clipped interval.
    for (k, (p0, p1)) in edges(tri).into_iter().enumerate() {
        if let Some((lo, hi)) = segment_in_disc(p0.truncate(), p1.truncate(), c, r, DEGENERATE) {
            let dz = p1.z - p0.z;
            for t in [lo, hi] {
                sink.offer(p0.z + t * dz, || (p0.lerp(p1, t), edge(k)));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Ball-nose end mill
// ---------------------------------------------------------------------------

/// How steeply a ball of radius `r` rises at `d` from its axis: upright at
/// its equator.
fn ball_slope(r: f64, d: f64) -> f64 {
    let s = r * r - d * d;
    if d >= r - crease(r) || s <= 0.0 {
        f64::INFINITY
    } else {
        d / s.sqrt()
    }
}

/// [`ball_drop`]'s candidates, as heights of its centre, into `sink`.
fn ball_touch(r: f64, x: f64, y: f64, tri: &[DVec3; 3], sink: &mut Touches) {
    let c = dvec2(x, y);

    // Vertex: |centre - v| = R.
    for (k, v) in tri.iter().enumerate() {
        let d2 = (v.truncate() - c).length_squared();
        if d2 <= r * r {
            sink.offer(v.z + (r * r - d2).sqrt(), || (*v, corner(k)));
        }
    }

    // Facet: the centre lies on the plane offset by R, and the contact point —
    // the centre projected back down the normal — must be inside the triangle.
    if let Some(n) = normal(tri) {
        let n = if n.z < 0.0 { -n } else { n }; // We always approach from above.
        let n = n.normalize();
        if n.z > 0.0 {
            let zc = (r + n.dot(tri[0]) - n.x * x - n.y * y) / n.z;
            let contact = dvec3(x, y, zc) - n * r;
            if point_in_triangle(contact, tri, n) {
                sink.offer(zc, || (contact, Feature::Facet));
            }
        }
    }

    // Edge: distance from the centre to the segment equals R.
    for (k, (p0, p1)) in edges(tri).into_iter().enumerate() {
        if let Some((zc, t)) = ball_edge_touch(p0, p1, x, y, r) {
            sink.offer(zc, || (p0.lerp(p1, t), edge(k)));
        }
    }
}

/// As a [`BallOver`] touches an edge, with how far along it that is.
fn ball_edge_touch(p0: DVec3, p1: DVec3, x: f64, y: f64, r: f64) -> Option<(f64, f64)> {
    let e = p1 - p0;
    let ee = e.length_squared();
    let qa = ee - e.z * e.z; // horizontal length squared
    if qa < DEGENERATE || ee < DEGENERATE {
        return None;
    }

    let a = dvec3(x - p0.x, y - p0.y, 0.0);
    let aa = a.length_squared();
    let ae = a.dot(e);

    let qb = -2.0 * ae * e.z;
    let qc = ee * aa - ae * ae - r * r * ee;
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();

    // Prefer the higher contact, but fall back to the lower root if only that one
    // lands on the segment rather than past an end.
    let mut best: Option<(f64, f64)> = None;
    for u in [(-qb + root) / (2.0 * qa), (-qb - root) / (2.0 * qa)] {
        let t = (ae + u * e.z) / ee;
        if (0.0..=1.0).contains(&t) {
            let z = p0.z + u;
            if z.is_finite() && best.is_none_or(|(b, _)| z > b) {
                best = Some((z, t));
            }
        }
    }
    best
}

// ---------------------------------------------------------------------------
// Bullnose (corner-radius) end mill
// ---------------------------------------------------------------------------

/// [`Bullnose::drop_triangle`]'s candidates, into `sink`.
fn bullnose_touch(rho: f64, c: f64, x: f64, y: f64, tri: &[DVec3; 3], sink: &mut Touches) {
    let centre = dvec2(x, y);

    // Vertex: horizontal gap to the disc rim, then the ball reaches the rest.
    for (k, v) in tri.iter().enumerate() {
        if let Some(z) = disc_ball_contact(v.z, (v.truncate() - centre).length(), rho, c) {
            sink.offer(z, || (*v, corner(k)));
        }
    }

    // Facet: the disc sits `c` from the plane. Its lowest point relative to the
    // plane is displaced `rho` down the in-plane component of the normal.
    if let Some(n) = normal(tri) {
        let n = if n.z < 0.0 { -n } else { n };
        let n = n.normalize();
        if n.z > 0.0 {
            let nh = dvec2(n.x, n.y).length();
            let disc_z = (c + rho * nh + n.dot(tri[0]) - n.x * x - n.y * y) / n.z;
            let rim = if nh > 0.0 {
                dvec3(x - rho * n.x / nh, y - rho * n.y / nh, disc_z)
            } else {
                dvec3(x, y, disc_z)
            };
            let at = rim - n * c;
            if point_in_triangle(at, tri, n) {
                sink.offer(disc_z - c, || (at, Feature::Facet));
            }
        }
    }

    // Edge: see `bullnose_edge_touch`.
    for (k, (p0, p1)) in edges(tri).into_iter().enumerate() {
        if let Some((z, t)) = bullnose_edge_touch(p0, p1, centre, rho, c) {
            sink.offer(z, || (p0.lerp(p1, t), edge(k)));
        }
    }
}

/// As [`bullnose_edge_contact`], with how far along the segment it touches.
fn bullnose_edge_touch(
    p0: DVec3,
    p1: DVec3,
    centre: DVec2,
    rho: f64,
    c: f64,
) -> Option<(f64, f64)> {
    edge_touch(p0, p1, centre, rho + c, |pz, d| {
        disc_ball_tip(pz, d, rho, c)
    })
}

/// As [`edge_contact`], with how far along the segment it touches.
fn edge_touch(
    p0: DVec3,
    p1: DVec3,
    centre: DVec2,
    reach: f64,
    tip: impl Fn(f64, f64) -> f64,
) -> Option<(f64, f64)> {
    let e = p1 - p0;
    let a = p0.truncate() - centre;
    let exy = e.truncate();

    // Feasible range of t, from |a + t*exy|^2 <= reach^2.
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    let qa = exy.length_squared();
    if qa < DEGENERATE {
        // Vertical edge: horizontal distance does not vary along it.
        if a.length() > reach {
            return None;
        }
    } else {
        let qb = 2.0 * a.dot(exy);
        let qc = a.length_squared() - reach * reach;
        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        lo = lo.max((-qb - root) / (2.0 * qa));
        hi = hi.min((-qb + root) / (2.0 * qa));
        if lo > hi {
            return None;
        }
    }

    let f = |t: f64| tip(p0.z + e.z * t, (a + exy * t).length());

    let mut best: Option<(f64, f64)> = None;
    let mut keep = |t: f64, v: f64| {
        if v.is_finite() && best.is_none_or(|(b, _)| v > b) {
            best = Some((v, t));
        }
    };
    keep(lo, f(lo));
    keep(hi, f(hi));

    // Ternary search for an interior maximum of the concave f.
    let (mut left, mut right) = (lo, hi);
    for _ in 0..EDGE_SEARCH_STEPS {
        let third = (right - left) / 3.0;
        let (m1, m2) = (left + third, right - third);
        if f(m1) < f(m2) {
            left = m1;
        } else {
            right = m2;
        }
    }
    let mid = (left + right) / 2.0;
    keep(mid, f(mid));
    best
}

// ---------------------------------------------------------------------------
// Cone: V-bit, chamfer mill, drill point
// ---------------------------------------------------------------------------

/// [`Cone::drop_triangle`]'s candidates, into `sink`.
fn cone_touch(cone: &Cone, x: f64, y: f64, tri: &[DVec3; 3], sink: &mut Touches) {
    let (tip, k, reach) = (cone.tip(), cone.rise(), cone.max_radius());
    let centre = dvec2(x, y);
    let held = |pz: f64, d: f64| pz - (d.min(reach) - tip).max(0.0) * k;
    let contact = |pz: f64, d: f64| (d <= reach).then(|| held(pz, d));

    for (i, v) in tri.iter().enumerate() {
        if let Some(z) = contact(v.z, (v.truncate() - centre).length()) {
            sink.offer(z, || (*v, corner(i)));
        }
    }

    if let Some(n) = normal(tri)
        && n.z.abs() > 0.0
    {
        let grad = dvec2(-n.x / n.z, -n.y / n.z);
        let dir = if grad.length_squared() > DEGENERATE {
            grad.normalize()
        } else {
            DVec2::ZERO // Horizontal: every direction is as high.
        };
        for r in [tip, reach] {
            let at = centre + dir * r;
            let z = plane_z(n, tri[0], at.x, at.y);
            if point_in_triangle(dvec3(at.x, at.y, z), tri, n)
                && let Some(tz) = contact(z, r)
            {
                sink.offer(tz, || (dvec3(at.x, at.y, z), Feature::Facet));
            }
        }
    }

    for (i, (p0, p1)) in edges(tri).into_iter().enumerate() {
        if let Some((z, t)) = edge_touch(p0, p1, centre, reach, held) {
            sink.offer(z, || (p0.lerp(p1, t), edge(i)));
        }
    }
}

mod ball_over;

#[cfg(test)]
pub(crate) mod as_it_was;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
