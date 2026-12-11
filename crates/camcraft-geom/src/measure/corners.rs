//! Inside corners and holes, face by face: read from a face's exact surface
//! where the model has one, estimated from its triangles where it does not.
//!
//! A face is concave where it curves round the air: a bore, a fillet in a
//! corner, a hollow ([`Facing::Toward`]). Its axis says which corner it is:
//! one standing up is a corner between walls, round the tool's axis, or, when
//! it goes all the way round, a hole; one lying down, a torus or a sphere is
//! the round at the foot of a wall. Two faces meeting with the air on the
//! inside of the angle between them, and no round between, meet in a sharp
//! inside corner. Only what a tool coming straight down can reach counts:
//! nothing of the model may stand over it.
//!
//! A round lying down is a fillet at a wall's foot only where it turns from
//! a wall to a floor. One that turns less, as a bowl's side does, is a
//! hollow curve: what it says of a tool is only how large a round end fits.
//!
//! A curved face with no exact surface, every curved face of an STL file
//! among them, is estimated. Its upright triangles are fitted with a circle
//! seen from above (Kåsa's least squares), which gives a corner between walls
//! or a hole. Its others give the round at a wall's foot: a round tessellated
//! with its points on it folds by the angle `θ` its facets turn through over
//! the chord `c` between them, so its radius is `c / (2 sin(θ / 2))`, and the
//! face's radius is the middle of its folds'.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DAffine3, DVec2, DVec3};

use super::Frame;
use crate::mesh::TriMesh;
use crate::topology::{Body, FaceKind, FaceSurface, Facing};

/// Faces meeting at an angle of more than this, in degrees, with the air
/// inside it, meet in a sharp inside corner.
pub const SHARP_FOLD: f64 = 50.0;

/// Folds by less than this, in degrees, say nothing of a radius.
const FLAT_FOLD: f64 = 0.2;

/// An axis this close to up, as the cosine of the angle, stands up.
const STANDING: f64 = 0.996; // 5°

/// A triangle whose normal is this close to level, as its upward part,
/// stands up.
const UPRIGHT: f64 = 0.05;

/// A cone standing up that narrows downwards by no more than this, in
/// degrees, is a drafted corner; a steeper one is a chamfer or a V, which no
/// flat tool's corner fits.
const DRAFT: f64 = 20.0;

/// How far off the surface into the air a point is tried from above.
const OFF: f64 = 0.01;

/// A round reaches a wall where its normal's upward part is less than this:
/// steeper than about 70°, a drafted wall's.
const WALL: f64 = 0.35;

/// A round reaches a floor where its normal's upward part is more than this:
/// flatter than about 20°.
const FLOOR: f64 = 0.94;

/// What kind of corner one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Round, between walls, round the tool's axis.
    Wall,
    /// Round, at the foot of a wall.
    Foot,
    /// Sharp, between walls.
    SharpWall,
    /// Sharp, at the foot of a wall.
    SharpFoot,
    /// Round, lying down, not turning from a wall to a floor: a hollow in a
    /// curved surface, as a bowl's side.
    Hollow,
    /// A bore all the way round, its axis up.
    Hole,
}

/// One corner found, or one hole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// What kind.
    pub kind: Kind,
    /// Its radius; nothing for a sharp one.
    pub radius: f64,
    /// A point on it, in the body's coordinates; for a hole, the middle of
    /// its top.
    pub at: DVec3,
    /// Whether it was read from an exact surface.
    pub exact: bool,
}

/// Every inside corner and hole of `body` a tool from above can reach.
pub fn found(body: &Body, frame: &Frame) -> Vec<Found> {
    let topology = body.topology();
    let into = DAffine3::from_quat(frame.turned());
    let near = Adjacent::new(&frame.mesh);
    let mut out = Vec::new();
    // Bores standing up, gathered by axis and radius: a file may write one
    // all the way round as two halves, and a mesh's faces may split one.
    let mut bores: Vec<Bore> = Vec::new();
    for face in topology.faces() {
        match face.surface.and_then(|s| s.placed(into)) {
            Some(surface) if surface.is_exact() => {
                exact_face(frame, surface, &face.triangles, &mut bores, &mut out);
            }
            _ if face.kind == FaceKind::Curved => {
                estimated_face(frame, &near, &face.triangles, &mut bores, &mut out);
            }
            _ => {}
        }
    }
    for bore in gathered(bores, topology.tolerance().max(1e-3)) {
        let points = vertices_of(&frame.mesh, &bore.triangles);
        if coverage(bore.centre, &points) >= FULL {
            out.extend(hole(frame, bore.centre, bore.radius, &points, bore.exact));
        } else if let Some(p) = reached(frame, &bore.triangles) {
            out.push(Found {
                kind: Kind::Wall,
                radius: bore.radius,
                at: frame.back(p),
                exact: bore.exact,
            });
        }
    }
    out.extend(sharp_edges(body, frame, &near));
    out.sort_by(|a, b| {
        (a.kind, a.radius)
            .partial_cmp(&(b.kind, b.radius))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.at.to_array()
                    .partial_cmp(&b.at.to_array())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    out
}

/// A hole round `centre` seen from above, `radius` across, its sides
/// `points`: where a tool from above gets into it.
fn hole(frame: &Frame, centre: DVec2, radius: f64, points: &[DVec3], exact: bool) -> Option<Found> {
    let top = points.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    let bottom = points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    frame
        .open_above(centre.extend((top + bottom) * 0.5))
        .then(|| Found {
            kind: Kind::Hole,
            radius,
            at: frame.back(centre.extend(top)),
            exact,
        })
}

/// A face on an exact surface: its corner, if it is one, or its bore, kept
/// to be gathered with others on its axis.
fn exact_face(
    frame: &Frame,
    surface: FaceSurface,
    triangles: &[u32],
    bores: &mut Vec<Bore>,
    out: &mut Vec<Found>,
) {
    let (kind, radius) = match surface {
        FaceSurface::Cylinder {
            origin,
            axis,
            radius,
            facing: Facing::Toward,
        } => {
            if axis.z.abs() >= STANDING {
                bores.push(Bore {
                    centre: origin.truncate(),
                    radius,
                    triangles: triangles.to_vec(),
                    exact: true,
                });
                return;
            }
            (foot_or_hollow(&frame.mesh, triangles), radius)
        }
        FaceSurface::Cone {
            origin,
            axis,
            half_angle,
            facing: Facing::Toward,
            ..
        } => {
            // A countersink or a V is a hole's or a groove's, not a corner a
            // flat tool's side fits.
            if axis.z.abs() < STANDING || half_angle.to_degrees() > DRAFT {
                return;
            }
            let points = vertices_of(&frame.mesh, triangles);
            if coverage(origin.truncate(), &points) >= FULL {
                return;
            }
            let least = points
                .iter()
                .map(|p| (*p - origin).reject_from(axis).length())
                .fold(f64::INFINITY, f64::min);
            (Kind::Wall, least)
        }
        FaceSurface::Torus {
            minor,
            facing: Facing::Toward,
            ..
        } => (foot_or_hollow(&frame.mesh, triangles), minor),
        FaceSurface::Sphere {
            radius,
            facing: Facing::Toward,
            ..
        } => (foot_or_hollow(&frame.mesh, triangles), radius),
        _ => return,
    };
    if let Some(p) = reached(frame, triangles) {
        out.push(Found {
            kind,
            radius,
            at: frame.back(p),
            exact: true,
        });
    }
}

/// One fold of a face's triangles towards the air, by less than a sharp
/// corner's.
#[derive(Debug, Clone, Copy)]
struct Fold {
    a: u32,
    b: u32,
    t: u32,
    u: u32,
    /// The radius of the round it is a piece of, from its angle and chord.
    radius: f64,
}

/// Whether two folds' radii are near enough to be one round's.
fn alike(r: f64, s: f64) -> bool {
    (r - s).abs() <= 0.25 * r.max(s)
}

/// A curved face with no exact surface: its folds towards the air gathered
/// into rounds, each fold joined to those on its own triangles and on the
/// triangle across a flat side of one of them, where their radii agree. A
/// round of upright triangles is fitted with a circle seen from above, and is
/// a corner between walls or a hole; one of other triangles is a round at a
/// wall's foot, of its folds' middle radius, unless its slope hardly varies,
/// which is a cone's: a chamfer or a countersink.
fn estimated_face(
    frame: &Frame,
    near: &Adjacent,
    triangles: &[u32],
    bores: &mut Vec<Bore>,
    out: &mut Vec<Found>,
) {
    let mesh = &frame.mesh;
    let inside: BTreeSet<u32> = triangles.iter().copied().collect();
    let (mut folds, mut flat, mut convex) = (Vec::new(), Vec::new(), 0usize);
    for &t in triangles {
        for (a, b, u) in near.across(mesh, t) {
            if u <= t || !inside.contains(&u) {
                continue;
            }
            let Some((angle, concave, _)) = fold(mesh, t, u) else {
                continue;
            };
            if angle < FLAT_FOLD {
                flat.push((t, u));
            } else if !concave {
                convex += 1;
            } else if angle <= SHARP_FOLD {
                let (Some(pa), Some(pb)) = (vertex(mesh, a), vertex(mesh, b)) else {
                    continue;
                };
                let along = (pb - pa).normalize_or_zero();
                let chord = height_over(mesh, t, pa, along).min(height_over(mesh, u, pa, along));
                folds.push(Fold {
                    a,
                    b,
                    t,
                    u,
                    radius: chord / (2.0 * (angle.to_radians() * 0.5).sin()),
                });
            }
        }
    }
    // A face that bulges more than it hollows is no corner.
    if folds.len() <= convex {
        return;
    }
    let mut on: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, f) in folds.iter().enumerate() {
        on.entry(f.t).or_default().push(i);
        on.entry(f.u).or_default().push(i);
    }
    let mut sets = Sets::new(folds.len());
    let join = |i: usize, j: usize, sets: &mut Sets| {
        if let (Some(fi), Some(fj)) = (folds.get(i), folds.get(j))
            && alike(fi.radius, fj.radius)
        {
            sets.join(i, j);
        }
    };
    for list in on.values() {
        for w in list.windows(2) {
            if let [i, j] = *w {
                join(i, j, &mut sets);
            }
        }
    }
    for &(t, u) in &flat {
        let (Some(ft), Some(fu)) = (on.get(&t), on.get(&u)) else {
            continue;
        };
        for &i in ft {
            for &j in fu {
                join(i, j, &mut sets);
            }
        }
    }
    let mut rounds: BTreeMap<usize, Vec<Fold>> = BTreeMap::new();
    for (i, f) in folds.iter().enumerate() {
        rounds.entry(sets.root(i)).or_default().push(*f);
    }
    for round in rounds.values() {
        let mut tris: Vec<u32> = round.iter().flat_map(|f| [f.t, f.u]).collect();
        tris.sort_unstable();
        tris.dedup();
        let normals: Vec<DVec3> = tris
            .iter()
            .filter_map(|&t| facet(mesh, t).map(|f| f.0))
            .collect();
        let upright = normals.iter().all(|n| n.z.abs() < UPRIGHT);
        if upright {
            let mut points: Vec<DVec3> = round
                .iter()
                .flat_map(|f| [f.a, f.b])
                .filter_map(|v| vertex(mesh, v))
                .collect();
            points.sort_by(|p, q| {
                p.to_array()
                    .partial_cmp(&q.to_array())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            points.dedup();
            // No one circle, as an oval's wall: where it bends tightest, the
            // tightest twentieth of its folds passed over as noise.
            let mut by_radius = round.clone();
            by_radius.sort_by(|f, g| f.radius.total_cmp(&g.radius));
            if let Some(f) = by_radius.get(by_radius.len() / 20)
                && let (Some(a), Some(b)) = (vertex(mesh, f.a), vertex(mesh, f.b))
            {
                upright_round(frame, &tris, &points, (f.radius, (a + b) * 0.5), bores, out);
            }
            continue;
        }
        let (low, high) = normals
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), n| {
                (l.min(n.z), h.max(n.z))
            });
        if high - low < 0.1 {
            continue;
        }
        let mut radii: Vec<f64> = round.iter().map(|f| f.radius).collect();
        radii.sort_by(f64::total_cmp);
        if let Some(&radius) = radii.get(radii.len() / 2)
            && let Some(p) = reached(frame, &tris)
        {
            out.push(Found {
                kind: if low < WALL && high > FLOOR {
                    Kind::Foot
                } else {
                    Kind::Hollow
                },
                radius,
                at: frame.back(p),
                exact: false,
            });
        }
    }
}

/// A round of upright triangles `tris`, its folds' points `points`, bending
/// tightest at `tightest` by its folds: fitted with a circle seen from above,
/// a bore, to be gathered with others on its axis as an exact one is. Where
/// no circle fits, as round an oval, a corner of the radius it bends
/// tightest at.
fn upright_round(
    frame: &Frame,
    tris: &[u32],
    points: &[DVec3],
    (tightest, at): (f64, DVec3),
    bores: &mut Vec<Bore>,
    out: &mut Vec<Found>,
) {
    let mesh = &frame.mesh;
    let Some((centre, radius)) = circle_fit(points) else {
        return;
    };
    #[allow(clippy::cast_precision_loss)]
    let off = (points
        .iter()
        .map(|p| (p.truncate().distance(centre) - radius).powi(2))
        .sum::<f64>()
        / points.len() as f64)
        .sqrt();
    if off > 0.02 * radius + 0.01 {
        if reached(frame, tris).is_some() {
            out.push(Found {
                kind: Kind::Wall,
                radius: tightest,
                at: frame.back(at),
                exact: false,
            });
        }
        return;
    }
    // Too little of a circle to say which way it curves.
    if coverage(centre, points) < 15f64.to_radians() {
        return;
    }
    let towards = tris
        .iter()
        .filter_map(|&t| facet(mesh, t))
        .filter(|(n, c)| n.truncate().dot(centre - c.truncate()) > 0.0)
        .count();
    if towards * 2 <= tris.len() {
        return;
    }
    bores.push(Bore {
        centre,
        radius,
        triangles: tris.to_vec(),
        exact: false,
    });
}

/// Sets of things by number, joined one pair at a time (union-find).
struct Sets(Vec<usize>);

impl Sets {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    /// The first of `i`'s set, by which the set is known.
    fn root(&mut self, mut i: usize) -> usize {
        while let Some(&up) = self.0.get(i)
            && up != i
        {
            let next = self.0.get(up).copied().unwrap_or(up);
            if let Some(slot) = self.0.get_mut(i) {
                *slot = next;
            }
            i = next;
        }
        i
    }

    /// `i`'s set and `j`'s as one.
    fn join(&mut self, i: usize, j: usize) {
        let (ri, rj) = (self.root(i), self.root(j));
        if ri != rj
            && let Some(slot) = self.0.get_mut(ri.max(rj))
        {
            *slot = ri.min(rj);
        }
    }
}

/// A round lying down of `triangles`: at a wall's foot where it turns from a
/// wall to a floor, else a hollow.
fn foot_or_hollow(mesh: &TriMesh, triangles: &[u32]) -> Kind {
    let (low, high) = triangles
        .iter()
        .filter_map(|&t| facet(mesh, t))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (n, _)| {
            (l.min(n.z), h.max(n.z))
        });
    if low < WALL && high > FLOOR {
        Kind::Foot
    } else {
        Kind::Hollow
    }
}

/// Point `v` of `mesh`.
fn vertex(mesh: &TriMesh, v: u32) -> Option<DVec3> {
    mesh.vertices().get(v as usize).copied()
}

/// A triangle's outward normal and its centroid.
fn facet(mesh: &TriMesh, t: u32) -> Option<(DVec3, DVec3)> {
    let [a, b, c] = mesh.triangle(t as usize)?;
    let n = (b - a).cross(c - a).try_normalize()?;
    Some((n, (a + b + c) / 3.0))
}

/// Of `triangles`, up to nine spread over them, the first whose middle a tool
/// from above reaches: the point on the surface, in the frame.
fn reached(frame: &Frame, triangles: &[u32]) -> Option<DVec3> {
    let step = (triangles.len() / 9).max(1);
    triangles.iter().step_by(step).find_map(|&t| {
        let (n, c) = facet(&frame.mesh, t)?;
        frame.open_above(c + n * OFF).then_some(c)
    })
}

/// A bore standing up: its axis seen from above, its radius, its triangles,
/// and whether it was read from an exact surface or fitted to triangles.
struct Bore {
    centre: DVec2,
    radius: f64,
    triangles: Vec<u32>,
    exact: bool,
}

/// How far apart two fitted bores' axes and radii may be, as a share of their
/// radius, and still be one.
const FITTED: f64 = 0.02;

/// Bores on one axis with one radius as one: within `tolerance` where both
/// are exact, within [`FITTED`] of their radius where one was fitted.
fn gathered(bores: Vec<Bore>, tolerance: f64) -> Vec<Bore> {
    let mut out: Vec<Bore> = Vec::new();
    for b in bores {
        match out.iter_mut().find(|o| {
            let within = if o.exact && b.exact {
                tolerance
            } else {
                tolerance.max(FITTED * o.radius.max(b.radius))
            };
            o.centre.distance(b.centre) <= within && (o.radius - b.radius).abs() <= within
        }) {
            Some(o) => {
                o.triangles.extend(b.triangles);
                o.triangles.sort_unstable();
                o.exact &= b.exact;
            }
            None => out.push(b),
        }
    }
    out
}

/// The points of `triangles`, each once.
fn vertices_of(mesh: &TriMesh, triangles: &[u32]) -> Vec<DVec3> {
    let mut ids: Vec<u32> = triangles
        .iter()
        .filter_map(|&t| mesh.triangles().get(t as usize))
        .flatten()
        .copied()
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids.iter()
        .filter_map(|&v| mesh.vertices().get(v as usize).copied())
        .collect()
}

/// A bore goes all the way round where the widest gap between its points,
/// seen round its axis, is less than this, in radians.
const FULL: f64 = std::f64::consts::TAU - 45f64.to_radians();

/// How far round `centre` `points` reach, seen from above, in radians: a
/// full turn less the widest gap between them.
fn coverage(centre: DVec2, points: &[DVec3]) -> f64 {
    let mut angles: Vec<f64> = points
        .iter()
        .filter_map(|p| {
            let d = p.truncate() - centre;
            (d.length_squared() > 1e-18).then(|| d.y.atan2(d.x))
        })
        .collect();
    if angles.len() < 2 {
        return 0.0;
    }
    angles.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (angles.first(), angles.last()) else {
        return 0.0;
    };
    let mut widest = first + std::f64::consts::TAU - last;
    for w in angles.windows(2) {
        if let [a, b] = *w {
            widest = widest.max(b - a);
        }
    }
    std::f64::consts::TAU - widest
}

/// The triangles at each point of a mesh.
pub struct Adjacent {
    at: Vec<Vec<u32>>,
}

impl Adjacent {
    fn new(mesh: &TriMesh) -> Self {
        let mut at = vec![Vec::new(); mesh.vertices().len()];
        for (t, tri) in mesh.triangles().iter().enumerate() {
            let t = u32::try_from(t).unwrap_or(u32::MAX);
            for &v in tri {
                if let Some(list) = at.get_mut(v as usize) {
                    list.push(t);
                }
            }
        }
        Self { at }
    }

    /// The triangles with the side from `a` to `b`.
    fn side(&self, a: u32, b: u32) -> impl Iterator<Item = u32> + '_ {
        let bs: &[u32] = self.at.get(b as usize).map_or(&[], Vec::as_slice);
        let as_: &[u32] = self.at.get(a as usize).map_or(&[], Vec::as_slice);
        as_.iter().copied().filter(move |t| bs.contains(t))
    }

    /// Each side of triangle `t` and the other triangle on it: `(a, b, u)`.
    fn across<'a>(
        &'a self,
        mesh: &'a TriMesh,
        t: u32,
    ) -> impl Iterator<Item = (u32, u32, u32)> + 'a {
        let [p, q, r] = mesh.triangles().get(t as usize).copied().unwrap_or([0; 3]);
        let sides = if mesh.triangles().get(t as usize).is_some() {
            vec![(p, q), (q, r), (r, p)]
        } else {
            Vec::new()
        };
        sides.into_iter().flat_map(move |(a, b)| {
            self.side(a, b)
                .filter(move |&u| u != t)
                .map(move |u| (a, b, u))
        })
    }
}

/// How triangles `t1` and `t2` meet: the angle they fold by, in degrees,
/// whether towards the air (concave), and the direction halfway between
/// their normals.
fn fold(mesh: &TriMesh, t1: u32, t2: u32) -> Option<(f64, bool, DVec3)> {
    let (n1, c1) = facet(mesh, t1)?;
    let (n2, c2) = facet(mesh, t2)?;
    let angle = n1.dot(n2).clamp(-1.0, 1.0).acos().to_degrees();
    // The other triangle lies on the air side of this one's plane.
    let concave = (c2 - c1).dot(n1) > 0.0;
    Some((angle, concave, (n1 + n2).normalize_or_zero()))
}

/// Sharp inside corners: along an edge between two faces where the
/// triangles on either side fold towards the air by more than
/// [`SHARP_FOLD`] over most of it.
fn sharp_edges(body: &Body, frame: &Frame, near: &Adjacent) -> Vec<Found> {
    let topology = body.topology();
    let mesh = &frame.mesh;
    let labels = topology.triangle_faces();
    // Each sharp edge with its ends; edges of one kind meeting at an end
    // are one corner.
    let mut edges: Vec<(Found, Option<[u32; 2]>)> = Vec::new();
    for edge in topology.edges() {
        let [f1, f2] = edge.faces[..] else { continue };
        let mut sides: Vec<(u32, u32)> = edge
            .points
            .windows(2)
            .filter_map(|w| match *w {
                [a, b] => Some((a, b)),
                _ => None,
            })
            .collect();
        if edge.closed
            && let (Some(&a), Some(&b)) = (edge.points.last(), edge.points.first())
        {
            sides.push((a, b));
        }
        let (mut sharp, mut total) = (0usize, 0usize);
        let mut place = None;
        let mut upright = 0.0;
        for (a, b) in sides {
            let on = |f: u32| {
                near.side(a, b)
                    .find(|&t| labels.get(t as usize) == Some(&f))
            };
            let (Some(t1), Some(t2)) = (on(f1), on(f2)) else {
                continue;
            };
            total += 1;
            let Some((angle, concave, bisector)) = fold(mesh, t1, t2) else {
                continue;
            };
            if concave && angle > SHARP_FOLD {
                let (Some(pa), Some(pb)) = (vertex(mesh, a), vertex(mesh, b)) else {
                    continue;
                };
                sharp += 1;
                upright += (pb - pa).normalize_or_zero().z.abs();
                if place.is_none() {
                    let middle = (pa + pb) * 0.5;
                    if frame.open_above(middle + bisector * OFF) {
                        place = Some(middle);
                    }
                }
            }
        }
        if total == 0 || sharp * 2 <= total {
            continue;
        }
        let Some(p) = place else { continue };
        #[allow(clippy::cast_precision_loss)]
        let upright = upright / sharp as f64;
        edges.push((
            Found {
                kind: if upright > 0.7 {
                    Kind::SharpWall
                } else {
                    Kind::SharpFoot
                },
                radius: 0.0,
                at: frame.back(p),
                exact: edge.curves.is_some(),
            },
            edge.ends,
        ));
    }
    let mut sets = Sets::new(edges.len());
    let mut by_end: BTreeMap<(Kind, u32), Vec<usize>> = BTreeMap::new();
    for (i, (f, ends)) in edges.iter().enumerate() {
        for end in ends.iter().flatten() {
            by_end.entry((f.kind, *end)).or_default().push(i);
        }
    }
    for list in by_end.values() {
        for w in list.windows(2) {
            if let [i, j] = *w {
                sets.join(i, j);
            }
        }
    }
    edges
        .iter()
        .enumerate()
        .filter(|&(i, _)| sets.root(i) == i)
        .map(|(_, (f, _))| *f)
        .collect()
}

/// How far triangle `t`'s farthest point stands off the line through `p`
/// along `along`.
fn height_over(mesh: &TriMesh, t: u32, p: DVec3, along: DVec3) -> f64 {
    mesh.triangle(t as usize).map_or(0.0, |tri| {
        tri.iter()
            .map(|q| (*q - p).reject_from_normalized(along).length())
            .fold(0.0, f64::max)
    })
}

/// The circle through `points` seen from above, fitted by least squares
/// (Kåsa's): its centre and radius.
fn circle_fit(points: &[DVec3]) -> Option<(DVec2, f64)> {
    if points.len() < 3 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = points.len() as f64;
    let mean = points.iter().map(|p| p.truncate()).sum::<DVec2>() / n;
    let (mut suu, mut svv, mut suv, mut suuu, mut svvv, mut suvv, mut svuu) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (u, v) = (p.x - mean.x, p.y - mean.y);
        suu += u * u;
        svv += v * v;
        suv += u * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    let det = suu * svv - suv * suv;
    if det.abs() < 1e-18 {
        return None;
    }
    let (r1, r2) = (0.5 * (suuu + suvv), 0.5 * (svvv + svuu));
    let uc = (r1 * svv - r2 * suv) / det;
    let vc = (r2 * suu - r1 * suv) / det;
    let radius = (uc * uc + vc * vc + (suu + svv) / n).sqrt();
    Some((mean + DVec2::new(uc, vc), radius))
}
