//! A STEP file read and meshed by SolidCraft's kernel, solidcore.
//!
//! The kernel parses the file, reads every solid and surface model into a B-rep
//! record in millimetres (the pcurves an edge has no closed form for made by
//! SMLib, as SolidCraft's own import makes them), follows the product tree to
//! where it places each body, and meshes each solid with its planner, the faces
//! either side of an edge drawn to the very same points along it. What it says of
//! its own mesh is not taken on trust: see [`crate::measure`].

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use glam::{DAffine3, DMat3, DVec3, dvec3};
use rayon::prelude::*;
use solidcore::eval::CurveEval;
use solidcore_record::brep::{self, Loop, Shell};
use solidcore_record::step::p21::{Exchange, Param};
use solidcore_record::step::product::{self, ItemKind, ProductStructure};
use solidcore_step::assembly::Solid;
use solidcore_tess::MeshTolerance;

use crate::face::FaceMesh;
use crate::measure::{at, drawn};

/// The kernel, as a message names it.
pub(crate) const KERNEL: &str = "SolidCraft's kernel (solidcore)";

/// How much finer than the tolerance a file's edge is drawn to measure a mesh
/// against: a point of the edge is never further than this part of the
/// tolerance from the drawing, so the drawing's own error is small beside what
/// is measured.
const DRAWN_PER_TOLERANCE: f64 = 1.0 / 16.0;

/// How far from a turn and a move a placement may be, as a part of a unit
/// length, and still be taken for one.
const RIGID: f64 = 1e-9;

/// A STEP file as the kernel read it.
pub(crate) struct Read {
    /// Every solid and surface model, as the file states it.
    pub(crate) solids: Vec<Solid>,
    /// The file's bodies, in order: each part where the product tree places
    /// it, then each solid or surface model the tree does not reach, as the
    /// file states it.
    pub(crate) bodies: Vec<Piece>,
}

/// One body of a file as it is read: see [`crate::step::StepBody`].
pub(crate) struct Piece {
    /// Which of [`Read::solids`] it is.
    pub(crate) solid: usize,
    /// Where the product tree places it: a turn, and a move.
    pub(crate) place: DAffine3,
    /// Its name, as [`crate::step::StepBody::name`].
    pub(crate) name: Option<String>,
    /// Its faces, by their numbers in the whole file.
    pub(crate) faces: Range<usize>,
    /// Whether it is a sheet, whose mesh may have a rim: an open shell as the
    /// file states it and as the kernel finds it. Anything else is a solid,
    /// whose mesh must close (`step::close`), the kernel finding no shell of
    /// it closed included: a solid with a gap in it is no sheet.
    pub(crate) sheet: bool,
}

/// Read a STEP file's `text`, and find its bodies. A solid the kernel cannot
/// read is refused with the kernel's reason, since missing geometry is a hole.
pub(crate) fn read(text: &str) -> Result<Read, String> {
    let exchange = solidcore_step::p21::parse(text).map_err(|e| e.to_string())?;
    let read = solidcore_step::topology::read_solids_with(
        &exchange,
        &solidcraft_smlib::pcurves::SmlibImportTrims,
    );
    if let Some(failure) = read.failures.first() {
        let more = match read.failures.len() {
            1 => String::new(),
            n => format!(", and {} more would not either", n - 1),
        };
        return Err(format!(
            "solid #{} would not read: {}{more}",
            failure.item, failure.message
        ));
    }
    let solids = read.solids;
    let structure = product::read(&exchange)
        .map_err(|e| format!("its product tree cannot be followed: {e}"))?;
    let placed = solidcore_ops::step_assembly::placed_bodies(&structure)
        .map_err(|e| format!("its product tree cannot be followed: {e}"))?;

    // Every part where the product tree places it, then any body the tree does
    // not reach, as the file states it.
    let by_item: BTreeMap<u64, usize> = solids
        .iter()
        .enumerate()
        .map(|(i, s)| (s.item, i))
        .collect();
    let holders = holders(&structure);
    let mut units: Vec<(usize, DAffine3, Option<String>)> = Vec::new();
    for body in &placed {
        let place = rigid(&body.transform)
            .ok_or_else(|| format!("its product tree places body #{} with a scale or a shear, which camcraft does not follow", body.entity))?;
        // A surface model of open and closed shells is read as a body for each.
        let pieces = solidcore_step::topology::items(&exchange, body.entity);
        // A product's name is the body's where it is all the product holds.
        let product = holders
            .get(&body.entity)
            .filter(|&&(_, held)| held == 1 && pieces.len() == 1)
            .and_then(|&(d, _)| structure.definitions.get(d))
            .and_then(|d| structure.products.get(d.product))
            .map(|p| p.name.trim().to_string())
            .filter(|n| !n.is_empty());
        for piece in pieces {
            let solid = by_item.get(&piece).copied().ok_or_else(|| {
                format!("its product tree places body #{piece}, which was not read")
            })?;
            units.push((solid, place, product.clone()));
        }
    }
    let reached: BTreeSet<usize> = units.iter().map(|&(s, ..)| s).collect();
    for s in 0..solids.len() {
        if !reached.contains(&s) {
            units.push((s, DAffine3::IDENTITY, None));
        }
    }

    let mut bodies = Vec::with_capacity(units.len());
    let mut face = 0;
    for (solid, place, product) in units {
        let Some(s) = solids.get(solid) else {
            continue;
        };
        let n = s.brep.faces.len();
        bodies.push(Piece {
            solid,
            place,
            name: own_name(&exchange, s.item).or(product),
            faces: face..face + n,
            sheet: s.sheet && !stated_closed(&exchange, s.item),
        });
        face += n;
    }
    Ok(Read { solids, bodies })
}

/// The kinds of entity a file states a closed body with, whose mesh must close
/// whatever the kernel makes of it.
const CLOSED: [&str; 5] = [
    "MANIFOLD_SOLID_BREP",
    "BREP_WITH_VOIDS",
    "FACETED_BREP",
    "CLOSED_SHELL",
    "ORIENTED_CLOSED_SHELL",
];

/// Whether the file states entity `item` as a closed body: a solid, a closed
/// shell, or a surface model whose shells are all closed (the kernel names a
/// surface model's body by the model).
fn stated_closed(exchange: &Exchange, item: u64) -> bool {
    let closed = |id: u64| {
        exchange
            .get(id)
            .is_some_and(|e| CLOSED.iter().any(|&kind| e.has(kind)))
    };
    if closed(item) {
        return true;
    }
    let shells: Option<Vec<u64>> = exchange
        .get(item)
        .and_then(|e| e.record("SHELL_BASED_SURFACE_MODEL"))
        .and_then(|params| params.get(1))
        .and_then(Param::as_list)
        .map(|list| list.iter().filter_map(Param::as_ref_id).collect());
    shells.is_some_and(|shells| !shells.is_empty() && shells.into_iter().all(closed))
}

/// The name the file gives entity `item`, where it gives one.
fn own_name(exchange: &Exchange, item: u64) -> Option<String> {
    exchange
        .get(item)?
        .params()
        .first()?
        .as_str()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
}

/// For each body the product tree's definitions hold in their own shapes, by
/// its entity: the first definition that holds it, and how many bodies that
/// definition holds.
fn holders(structure: &ProductStructure) -> BTreeMap<u64, (usize, usize)> {
    let mut out = BTreeMap::new();
    for (d, definition) in structure.definitions.iter().enumerate() {
        let mut seen = BTreeSet::new();
        let mut todo = definition.shapes.clone();
        let mut held: Vec<u64> = Vec::new();
        while let Some(r) = todo.pop() {
            if !seen.insert(r) {
                continue;
            }
            if let Some(representation) = structure.representations.get(r) {
                for item in &representation.items {
                    if matches!(item.kind, ItemKind::Body(_)) && !held.contains(&item.entity) {
                        held.push(item.entity);
                    }
                }
            }
            // Representations related without a placement are one shape.
            for link in structure
                .links
                .iter()
                .filter(|l| l.transformation.is_none())
            {
                if link.rep_1 == r {
                    todo.push(link.rep_2);
                } else if link.rep_2 == r {
                    todo.push(link.rep_1);
                }
            }
        }
        for &body in &held {
            out.entry(body).or_insert((d, held.len()));
        }
    }
    out
}

/// The product tree's placement `m` (rows, a point times it, the move in the
/// last row) as a turn and a move, or `None` where it scales or shears.
fn rigid(m: &[[f64; 4]; 4]) -> Option<DAffine3> {
    let row = |i: usize| m.get(i).map(|r| dvec3(r[0], r[1], r[2]));
    let linear = DMat3::from_cols(row(0)?, row(1)?, row(2)?);
    let shift = row(3)?;
    let projective = m.iter().map(|r| r[3]).collect::<Vec<_>>();
    let gram = linear.transpose() * linear;
    let off = (gram - DMat3::IDENTITY)
        .to_cols_array()
        .iter()
        .fold(0.0_f64, |w, x| w.max(x.abs()));
    (off <= RIGID && projective == [0.0, 0.0, 0.0, 1.0] && shift.is_finite())
        .then(|| DAffine3::from_mat3_translation(linear, shift))
}

/// The box of `solid` where `place` puts it, least corner then greatest, from
/// its exact curves and surfaces: the extremes of every vertex, edge and face,
/// as the kernel solves them, with no mesh made.
pub(crate) fn bounds(solid: &Solid, place: DAffine3) -> Result<(DVec3, DVec3), String> {
    let (body, _) = solidcore_ops::Body::from_record(&solid.brep, false)
        .map_err(|e| format!("body #{} could not be bounded: {e}", solid.item))?;
    if place != DAffine3::IDENTITY {
        let m = place.matrix3;
        let t = place.translation;
        // The kernel's matrix takes a point times it: its rows are the images of
        // x, y and z, and the move.
        let rows = [
            [m.x_axis.x, m.x_axis.y, m.x_axis.z, 0.0],
            [m.y_axis.x, m.y_axis.y, m.y_axis.z, 0.0],
            [m.z_axis.x, m.z_axis.y, m.z_axis.z, 0.0],
            [t.x, t.y, t.z, 1.0],
        ];
        body.transform(&rows)
            .map_err(|e| format!("body #{} could not be placed: {e}", solid.item))?;
    }
    let (lo, hi) = body
        .bounds()
        .map_err(|e| format!("body #{} could not be bounded: {e}", solid.item))?;
    Ok((dvec3(lo[0], lo[1], lo[2]), dvec3(hi[0], hi[1], hi[2])))
}

/// One solid meshed by the kernel, where the file states it, with its edges
/// drawn finely and what the kernel said of its mesh.
pub(crate) struct Meshed {
    /// Each face, in the record's order.
    pub(crate) faces: Vec<FaceMesh>,
    /// Each edge of the record, drawn to within a sixteenth of the tolerance of
    /// its curve; `None` where its curve does not evaluate.
    pub(crate) edges: Vec<Option<Vec<DVec3>>>,
    /// The faces the planner stopped short of the tolerance at a bound of its
    /// own, with how far off their surfaces the kernel says their triangles lie.
    pub(crate) capped: BTreeMap<usize, f64>,
}

/// Mesh `solid` to `chord` millimetres with the kernel's planner, and draw its
/// edges for `tolerance`. A face the kernel does not mesh, or only fills for
/// display, is refused, with the kernel's reason and its number in the file
/// counted from `first`, since a face missing is a hole.
pub(crate) fn mesh(
    solid: &Solid,
    chord: f64,
    tolerance: f64,
    first: usize,
) -> Result<Meshed, String> {
    let brep = &solid.brep;
    // The body's size, by its vertices, which the planner holds its chord to a
    // millionth of at least.
    let (lo, hi) = brep.vertices.iter().fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), v| {
            let p = dvec3(v.point[0], v.point[1], v.point[2]);
            (lo.min(p), hi.max(p))
        },
    );
    let size = if lo.is_finite() && hi.is_finite() {
        lo.distance(hi).max(1e-3)
    } else {
        1.0
    };
    let (plan, stats) = solidcore_tess::plan(brep, &MeshTolerance::chord(chord), size)
        .map_err(|e| format!("it would not mesh: {e}"))?;
    if let Some(r) = stats.unmeshed.first() {
        return Err(format!(
            "face {} would not mesh: {}",
            first + r.face,
            r.reason
        ));
    }
    if let Some(r) = stats.lenient.first() {
        return Err(format!(
            "face {} would not mesh, and was only filled roughly, as for a picture: {}",
            first + r.face,
            r.reason
        ));
    }
    let (mesh, refused) = plan.evaluate();
    if let Some(r) = refused.first() {
        return Err(format!(
            "face {} could not be worked out: {}",
            first + r.face,
            r.reason
        ));
    }
    let capped = stats
        .over_tolerance
        .iter()
        .filter(|o| !o.caps.is_empty())
        .map(|o| (o.face, o.sag))
        .collect();

    // Each face's triangles, in order, and the plan of each face.
    let mut by_face: Vec<Vec<[u32; 3]>> = vec![Vec::new(); brep.faces.len()];
    for (t, &f) in mesh.triangles.iter().zip(&mesh.tri_face) {
        if let Some(list) = by_face.get_mut(f as usize) {
            list.push(*t);
        }
    }
    let plans: BTreeMap<u32, &solidcore_tess::FacePlan> =
        plan.faces.iter().map(|p| (p.face, p)).collect();
    let mut faces = Vec::with_capacity(brep.faces.len());
    for (f, triangles) in (0u32..).zip(by_face) {
        // A face's points are a block of the mesh's of its own.
        let (Some(&lo), Some(&hi)) = (
            triangles.iter().flatten().min(),
            triangles.iter().flatten().max(),
        ) else {
            faces.push(FaceMesh::default());
            continue;
        };
        let positions: Vec<DVec3> = mesh
            .positions
            .get(lo as usize..=hi as usize)
            .unwrap_or_default()
            .iter()
            .map(|p| dvec3(p.x, p.y, p.z))
            .collect();
        let triangles: Vec<[u32; 3]> = triangles.iter().map(|t| t.map(|i| i - lo)).collect();
        // Each point's parameters, from the plan's triangles, which the mesh's
        // are in order, one for one: a point the kernel copied for each
        // triangle round a pole takes its node's. A point no planned triangle
        // names keeps NaN, which [`FaceMesh::at`] gives as no parameters.
        let mut parameters = Vec::new();
        if let Some(p) = plans.get(&f)
            && p.triangles.len() == triangles.len()
        {
            let mut uv = vec![[f64::NAN; 2]; positions.len()];
            for (t, planned) in triangles.iter().zip(&p.triangles) {
                for (&i, &k) in t.iter().zip(planned) {
                    if let (Some(slot), Some(&q)) = (uv.get_mut(i as usize), p.uv.get(k as usize)) {
                        *slot = q;
                    }
                }
            }
            parameters = uv;
        }
        faces.push(FaceMesh {
            positions,
            parameters,
            triangles,
        });
    }

    let sag = tolerance * DRAWN_PER_TOLERANCE;
    let edges = brep.edges.par_iter().map(|e| draw(e, sag)).collect();
    Ok(Meshed {
        faces,
        edges,
        capped,
    })
}

/// A plane's point and unit normal, for a face on a plane: what its points
/// are measured against, and put onto, in [`crate::step`]'s measuring of a
/// face.
pub(crate) fn plane(surface: &brep::Surface) -> Option<(DVec3, DVec3)> {
    let v = |a: &[f64; 3]| dvec3(a[0], a[1], a[2]);
    let (origin, normal) = match surface {
        brep::Surface::Plane {
            origin,
            u_axis,
            v_axis,
        } => (v(origin), v(u_axis).cross(v(v_axis))),
        brep::Surface::PlaneThrough {
            origin,
            u_point,
            v_point,
        } => {
            let o = v(origin);
            (o, (v(u_point) - o).cross(v(v_point) - o))
        }
        _ => return None,
    };
    Some((origin, normal.try_normalize()?))
}

/// `edge` drawn as a polyline whose chords lie within `sag` of it, or `None`
/// where its curve does not evaluate.
fn draw(edge: &brep::Edge, sag: f64) -> Option<Vec<DVec3>> {
    // The interval is in the parameter of the edge's NURBS form where it has
    // one, else of its curve.
    let curve = edge.nurbs.as_ref().unwrap_or(&edge.curve);
    let eval = CurveEval::new(&solidcore_convert::curve(curve).ok()?).ok()?;
    let pieces = match curve {
        brep::Curve::Line { .. } => 1,
        brep::Curve::Spline { points, .. } => 4 * points.len(),
        brep::Curve::RationalSpline { homogeneous, .. } => 4 * homogeneous.len(),
        brep::Curve::Polyline { points } => points.len(),
        _ => 64,
    };
    drawn(|t| eval.point(t).map(at), edge.interval, pieces, sag)
}

/// The edges of `face`, each once, with whether it is a seam: an edge the face
/// runs twice, once each way. A loop of one vertex, a pole or a boundary drawn
/// to a point, has no edge and no curve, and adds none.
pub(crate) fn edges_of(face: &brep::Face) -> Vec<(usize, bool)> {
    let mut uses: Vec<(usize, usize)> = Vec::new();
    for l in &face.loops {
        let edges = match l {
            Loop::Edges { edges } => edges,
            Loop::Vertex { .. } => continue,
        };
        for e in edges {
            let e = e.edge as usize;
            match uses.iter_mut().find(|(x, _)| *x == e) {
                Some((_, n)) => *n += 1,
                None => uses.push((e, 1)),
            }
        }
    }
    uses.into_iter().map(|(e, n)| (e, n > 1)).collect()
}

/// For each face of `brep`, whether its shell uses it the way its surface's
/// natural normal points: whether that normal points out of the part.
pub(crate) fn forward(brep: &brep::Brep) -> Vec<bool> {
    let mut out = vec![true; brep.faces.len()];
    for shell in &brep.shells {
        if let Shell::Faces { faces, .. } = shell {
            for f in faces {
                if let Some(slot) = out.get_mut(f.face as usize) {
                    *slot = f.forward;
                }
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// A turn and a move is taken; a scale is not.
    #[test]
    fn only_a_turn_and_a_move_place_a_body() {
        let turned = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [4.0, 2.0, 1.0, 1.0],
        ];
        let place = rigid(&turned).unwrap();
        // A point times the rows: x goes to y.
        let p = place.transform_point3(DVec3::X);
        assert!((p - dvec3(4.0, 3.0, 1.0)).length() < 1e-12, "{p}");
        let mut scaled = turned;
        scaled[0] = [0.0, 2.0, 0.0, 0.0];
        assert!(rigid(&scaled).is_none());
    }
}
