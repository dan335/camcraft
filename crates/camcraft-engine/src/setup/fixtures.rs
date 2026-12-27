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
use camcraft_job::{FixtureDef, FixturePlace, FixtureShape, Height, Job, Setup, Transform};
use camcraft_toolpath::fixtures::PlacedFixture;
use glam::{DVec2, DVec3};

use super::{Bodies, PrepareError, Prepared};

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
            let own = job.model(model).and_then(|m| m.own(file.mesh().vertices()));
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
