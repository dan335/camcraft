//! A setup's fixtures placed in its frame ([`Prepared::fixtures`]): each a
//! mesh standing where the clamp, screw or vise stands on the machine.
//!
//! A box or a cylinder is built in the frame directly: its footprint's middle
//! against the box round the setup's stock blocks, or at a work coordinate
//! ([`FixturePlace::middle`]), standing from the table, the stock's bottom, up
//! to its top, which is measured as a height is ([`HeightContext`]). A
//! cylinder is a prism drawn round its circle, never inside it, and no more
//! than the job's tolerance outside it
//! ([`camcraft_geom::synthetic::prism_round_circle`]). A model is taken into
//! the frame as a part is, each copy of it where it stands.
//!
//! Nothing here touches the part: a fixture is not merged into it, its faces,
//! its pieces or its bounds, so the part's shadow, its heights and its stock
//! are what they would be without it.

use camcraft_geom::mesh::{Aabb, TriMesh};
use camcraft_geom::synthetic::{cuboid, prism_round_circle};
use glam::{DVec2, DVec3};

use super::{Bodies, PrepareError, Prepared, quoted};
use crate::job::{FixtureDef, FixturePlace, FixtureShape, Height, Job, Setup};

/// One of a setup's fixtures, placed in the setup's frame.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFixture {
    /// Its name, unique among the setup's fixtures.
    pub name: String,
    /// How near any move may come to it, in millimetres, sideways and above.
    pub clearance: f64,
    /// Where it stands, in the setup's frame: a closed mesh, wound outward,
    /// for a box or a cylinder; the model's own mesh, every copy of it, for a
    /// model.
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
        FixtureShape::Model { model } => {
            let copies = bodies
                .get(model)
                .ok_or_else(|| PrepareError::NotLoaded(model.clone()))?;
            if copies.body.mesh().vertices().is_empty() {
                return Err(PrepareError::EmptyModel(model.clone()));
            }
            let laid: Vec<TriMesh> = copies
                .stands
                .iter()
                .map(|stand| {
                    let frame = &prepared.frame;
                    copies.body.mesh().mapped(|p| frame.to_setup_as(stand, p))
                })
                .collect::<Result<_, _>>()?;
            match <[TriMesh; 1]>::try_from(laid) {
                Ok([one]) => Ok(one),
                Err(laid) if laid.is_empty() => {
                    Err(PrepareError::NoCopies(quoted(std::slice::from_ref(model))))
                }
                Err(laid) => Ok(TriMesh::merged(&laid.iter().collect::<Vec<_>>())?),
            }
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
