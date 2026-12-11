//! A setup's fixtures placed in its frame ([`Prepared::fixtures`]): each a
//! mesh standing where the clamp, screw or vise stands on the machine.
//!
//! A box or a cylinder is built in the frame directly: its footprint's middle
//! against the box round the setup's stock blocks, or at a work coordinate
//! ([`FixturePlace::middle`]), standing from the table, the stock's bottom, up
//! to its top, which is measured as a height is ([`HeightContext`]). A
//! cylinder is a prism drawn round its circle, never inside it, and no more
//! than the job's tolerance outside it
//! ([`camcraft_geom::synthetic::prism_round_circle`]). A model is placed by
//! the fixture's own transform, on the bed, where the setup's places stand
//! their layouts turned and moved, then measured from the work zero
//! ([`Prepared::origin`](super::Prepared::origin)). No place moves it.
//!
//! Nothing here touches the part: a fixture is not merged into it, its faces,
//! its pieces or its bounds, so the part's shadow, its heights and its stock
//! are what they would be without it.

use camcraft_geom::mesh::{Aabb, TriMesh};
use camcraft_geom::synthetic::{cuboid, prism_round_circle};
use glam::{DVec2, DVec3};

use super::{Bodies, PrepareError, Prepared};
use crate::job::{FixtureDef, FixturePlace, FixtureShape, Height, Job, ModelDef, Setup, Transform};

/// One of a setup's fixtures, placed in the setup's frame.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFixture {
    /// Its name, unique among the setup's fixtures.
    pub name: String,
    /// How near any move may come to it, in millimetres, sideways and above.
    pub clearance: f64,
    /// Where it stands, in the setup's frame: a closed mesh, wound outward,
    /// for a box or a cylinder; the model's own mesh, placed, for a model.
    pub mesh: TriMesh,
}

/// Every fixture of `setup`, of `job`, placed in `prepared`'s frame, in the
/// setup's order: against its stock blocks and heights, its models from
/// `bodies`. A fixture's model not loaded is the error a part's is; one with
/// no geometry, or whose top is not above the table, is refused.
pub(super) fn place(
    job: &Job,
    setup: &Setup,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
) -> Result<Vec<PlacedFixture>, PrepareError> {
    setup
        .fixtures
        .iter()
        .map(|f| {
            Ok(PlacedFixture {
                name: f.name.clone(),
                clearance: f.clearance,
                mesh: mesh_of(job, f, prepared, bodies)?,
            })
        })
        .collect()
}

/// Fixture `f`'s mesh in `prepared`'s frame.
fn mesh_of(
    job: &Job,
    f: &FixtureDef,
    prepared: &Prepared,
    bodies: &Bodies<'_>,
) -> Result<TriMesh, PrepareError> {
    let stock = prepared.stock_bounds();
    match &f.shape {
        FixtureShape::Box {
            size,
            angle,
            x,
            y,
            top,
        } => {
            let (middle, table, top) = column(f, stock, *x, *y, *top, prepared)?;
            let [sx, sy] = size.map(|s| s * 0.5);
            let (sin, cos) = angle.to_radians().sin_cos();
            let block = cuboid(DVec3::new(-sx, -sy, table), DVec3::new(sx, sy, top));
            // Turned about its middle, then moved there: a turn about Z keeps
            // the winding.
            Ok(block.mapped(|p| {
                DVec3::new(
                    middle.x + p.x * cos - p.y * sin,
                    middle.y + p.x * sin + p.y * cos,
                    p.z,
                )
            })?)
        }
        FixtureShape::Cylinder {
            diameter,
            x,
            y,
            top,
        } => {
            let (middle, table, top) = column(f, stock, *x, *y, *top, prepared)?;
            Ok(prism_round_circle(
                middle,
                diameter * 0.5,
                table,
                top,
                job.tolerance,
            ))
        }
        FixtureShape::Model { model, transform } => {
            let file = bodies
                .file(model)
                .ok_or_else(|| PrepareError::NotLoaded(model.clone()))?;
            // No triangles is nothing to keep clear of, whatever its corners.
            if file.mesh().is_empty() {
                return Err(PrepareError::EmptyModel(model.clone()));
            }
            // Placed as a part is ([`camcraft_geom::topology::Body::placed`]),
            // so one at the transform a part had stands where the part did:
            // from its file's body, on top of the model's own turn and scale.
            let own = job
                .model(model)
                .filter(|m| !m.as_drawn())
                .map(ModelDef::matrix);
            let placed;
            let body = match own {
                None if *transform == Transform::default() => file,
                None => {
                    placed = file.placed(transform.matrix())?;
                    &placed
                }
                Some(own) => {
                    placed = file.placed(transform.matrix() * own)?;
                    &placed
                }
            };
            // On the bed already: the work zero alone is taken off.
            let origin = prepared.origin;
            Ok(body.mesh().mapped(|p| p - origin)?)
        }
    }
}

/// Where a box's or a cylinder's column stands: its footprint's middle,
/// placed by `x` and `y` against `stock`, the box round the setup's stock
/// blocks in its frame; the table, the stock's bottom; and its top, `top`
/// measured as `prepared`'s heights are, which must be above the table.
fn column(
    f: &FixtureDef,
    stock: Aabb,
    x: FixturePlace,
    y: FixturePlace,
    top: Height,
    prepared: &Prepared,
) -> Result<(DVec2, f64, f64), PrepareError> {
    let middle = DVec2::new(
        x.middle(stock.min.x, stock.max.x),
        y.middle(stock.min.y, stock.max.y),
    );
    let table = stock.min.z;
    let top = top.resolve(&prepared.heights());
    // Not above the table, it is nothing: a slip, never a fixture.
    if !top.is_finite() || top <= table {
        return Err(PrepareError::FixtureUnderTable {
            fixture: f.name.clone(),
            above: top - table,
        });
    }
    Ok((middle, table, top))
}

impl PlacedFixture {
    /// Its clearance seen from above, as it is drawn: for each separate
    /// piece of its mesh, the convex hull of the piece's corners grown by the
    /// clearance, round at its corners, anticlockwise, and how high the
    /// piece's top is. A box's and a cylinder's hull is their own outline; a
    /// model's pieces, a vise's two jaws or two copies of a jig, each have
    /// their own, and a piece's wraps it, taking in any hollow its true shape
    /// leaves open: it is a drawing, and what keeps moves clear goes by the
    /// mesh itself.
    pub fn clearance_outlines(&self) -> Vec<(Vec<DVec2>, f64)> {
        pieces(&self.mesh)
            .iter()
            .filter_map(|corners| footprint(corners))
            .map(|(hull, top)| (grown(&hull, self.clearance), top))
            .collect()
    }
}

/// The corners of each separate piece of `mesh`, the triangles joined by
/// the corners they share, in the order of each piece's first corner.
fn pieces(mesh: &TriMesh) -> Vec<Vec<DVec3>> {
    let corners = mesh.vertices();
    // Each corner's piece is named by the corner at its root.
    let mut parent: Vec<usize> = (0..corners.len()).collect();
    for t in mesh.triangles() {
        let roots = t.map(|i| root(&mut parent, i as usize));
        let lowest = roots[0].min(roots[1]).min(roots[2]);
        for r in roots {
            if let Some(up) = parent.get_mut(r) {
                *up = lowest;
            }
        }
    }
    let mut named: Vec<usize> = Vec::new();
    let mut out: Vec<Vec<DVec3>> = Vec::new();
    for (i, &p) in corners.iter().enumerate() {
        let r = root(&mut parent, i);
        let k = named.iter().position(|&n| n == r).unwrap_or_else(|| {
            named.push(r);
            out.push(Vec::new());
            out.len() - 1
        });
        if let Some(piece) = out.get_mut(k) {
            piece.push(p);
        }
    }
    out
}

/// The root of corner `i`'s piece in `parent`, each corner on the way
/// pointed past the next, so the way stays short.
///
/// A corner's parent is never after it ([`pieces`] joins a piece to the
/// lowest root), so each step goes to an earlier corner and the way is no
/// more than `i` steps. Were that bound ever reached, the corner reached is
/// given as the root: at worst a piece drawn as two, the outlines being a
/// drawing.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    let most = i;
    for _ in 0..=most {
        let Some(&up) = parent.get(i) else {
            return i;
        };
        if up == i {
            return i;
        }
        let further = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(i) {
            *slot = further;
        }
        i = further;
    }
    i
}

/// How far round a corner each straight piece of a grown outline turns, in
/// radians: ten degrees, round enough to read as round.
const ROUND_STEP: f64 = std::f64::consts::PI / 18.0;

/// `corners` seen from above: their convex hull, anticlockwise, and how high
/// the highest is. `None` for no corners.
fn footprint(corners: &[DVec3]) -> Option<(Vec<DVec2>, f64)> {
    let top = corners
        .iter()
        .map(|p| p.z)
        .fold(f64::NEG_INFINITY, f64::max);
    if !top.is_finite() {
        return None;
    }
    Some((hull(corners.iter().map(|p| p.truncate()).collect()), top))
}

/// The convex hull of `points`, anticlockwise from the lowest leftmost,
/// without points on its sides. Fewer than three distinct points, or all in a
/// line, are given back as they lie.
fn hull(mut points: Vec<DVec2>) -> Vec<DVec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let half = |points: &mut dyn Iterator<Item = DVec2>| {
        let mut side: Vec<DVec2> = Vec::new();
        for p in points {
            while let [.., o, a] = side[..] {
                if turn(o, a, p) > 0.0 {
                    break;
                }
                side.pop();
            }
            side.push(p);
        }
        side
    };
    let mut lower = half(&mut points.iter().copied());
    let mut upper = half(&mut points.iter().rev().copied());
    lower.pop();
    upper.pop();
    lower.extend(upper);
    if lower.len() < 3 { points } else { lower }
}

/// `ring`, a convex outline anticlockwise, grown outward by `by`, round at
/// its corners: every point of it `by` from the ring. As it is for `by` not
/// above zero, or a ring of fewer than three corners.
fn grown(ring: &[DVec2], by: f64) -> Vec<DVec2> {
    let n = ring.len();
    if n < 3 || by <= 0.0 || !by.is_finite() {
        return ring.to_vec();
    }
    // The outward normal of the side from `a` to `b`, anticlockwise.
    let out = |a: DVec2, b: DVec2| {
        let d = (b - a).normalize_or_zero();
        DVec2::new(d.y, -d.x)
    };
    let mut grown = Vec::new();
    // Each corner with the one before it and the one after, round the ring.
    let before = ring.iter().cycle().skip(n - 1);
    let after = ring.iter().cycle().skip(1);
    for ((&p, &before), &after) in ring.iter().zip(before).zip(after) {
        let from = out(before, p).to_angle();
        let mut sweep = out(p, after).to_angle() - from;
        if sweep < 0.0 {
            sweep += std::f64::consts::TAU;
        }
        // A whole number of pieces, at least one; the sweep is under a turn.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pieces = (sweep / ROUND_STEP).ceil().max(1.0) as u32;
        for k in 0..=pieces {
            let a = from + sweep * f64::from(k) / f64::from(pieces);
            grown.push(p + DVec2::from_angle(a) * by);
        }
    }
    grown
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::float_cmp, clippy::unwrap_used)]
mod outline_tests {
    use super::*;

    /// The hull of a square with a point inside and one on a side is its four
    /// corners, anticlockwise.
    #[test]
    fn a_hull_is_the_corners_round() {
        let h = hull(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(1.0, 0.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(0.0, 2.0),
        ]);
        assert_eq!(
            h,
            [
                DVec2::new(0.0, 0.0),
                DVec2::new(2.0, 0.0),
                DVec2::new(2.0, 2.0),
                DVec2::new(0.0, 2.0)
            ]
        );
    }

    /// Grown, every point of a square's outline is the clearance from the
    /// square, its sides moved out and its corners round.
    #[test]
    fn a_grown_outline_keeps_its_distance() {
        let square = [
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 10.0),
            DVec2::new(0.0, 10.0),
        ];
        let ring = grown(&square, 5.0);
        assert!(ring.len() > 8, "round at the corners");
        for p in &ring {
            let q = p.clamp(DVec2::ZERO, DVec2::splat(10.0));
            assert!((p.distance(q) - 5.0).abs() < 1e-9, "{p}");
        }
        assert_eq!(grown(&square, 0.0), square);
    }

    /// A vise of two jaws apart is two outlines, one round each jaw, each
    /// at its own top.
    #[test]
    fn each_piece_has_its_own_outline() {
        let a = cuboid(DVec3::new(0.0, 0.0, 0.0), DVec3::new(10.0, 10.0, 5.0));
        let b = cuboid(DVec3::new(50.0, 0.0, 0.0), DVec3::new(60.0, 10.0, 8.0));
        let mut corners = a.vertices().to_vec();
        corners.extend_from_slice(b.vertices());
        let n = u32::try_from(a.vertices().len()).unwrap();
        let mut triangles = a.triangles().to_vec();
        triangles.extend(b.triangles().iter().map(|t| t.map(|i| i + n)));
        let vise = PlacedFixture {
            name: "vise".into(),
            clearance: 2.0,
            mesh: TriMesh::new(corners, triangles).unwrap(),
        };
        let outlines = vise.clearance_outlines();
        assert_eq!(outlines.len(), 2);
        let ((first, top_a), (second, top_b)) = (&outlines[0], &outlines[1]);
        assert_eq!((*top_a, *top_b), (5.0, 8.0));
        assert!(first.iter().all(|p| p.x < 13.0) && second.iter().all(|p| p.x > 47.0));
    }
}
