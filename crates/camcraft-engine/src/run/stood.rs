//! What stands of a setup's stock at each keyframe (decision 0108): each
//! block's material, and how much of the top the setup started with is still
//! there. A setup that starts from this one stands on what is left, and a
//! program that starts at a keyframe says where its zero is against it.

use camcraft_geom::mesh::Aabb;
use camcraft_sim::stock::Stock;
use glam::DVec2;

use super::result::{CORNER, Stood};
use crate::setup::{Prepared, on_faces_of};

/// What stands of `stock`, the material of the setup laid out as `prepared`,
/// a face of a block within `tolerance` of where the block stood when the
/// setup started taken to be there.
pub(super) fn stood_of(stock: &Stock, prepared: &Prepared, tolerance: f64) -> Stood {
    let blocks: Vec<Option<Aabb>> = prepared
        .stocks
        .iter()
        .zip(&prepared.standing)
        .map(|(bought, standing)| {
            let standing = (*standing)?;
            let (min, max) = stock.material_within(
                bought.min.truncate(),
                bought.max.truncate(),
                standing.min.z,
            )?;
            Some(on_faces_of(&Aabb { min, max }, &standing, tolerance))
        })
        .collect();
    // The top the setup started with, to within the tolerance.
    let start = prepared.stock_bounds();
    let level = start.max.z - tolerance;
    let top_columns = prepared
        .stocks
        .iter()
        .zip(&prepared.standing)
        .filter(|(_, s)| s.is_some())
        .map(|(b, _)| stock.reaching(b.min.truncate(), b.max.truncate(), level).0)
        .sum();
    // Each corner of the stock as it started, as far in as there is room to
    // touch off on.
    let (lo, hi) = (start.min.truncate(), start.max.truncate());
    let reach = DVec2::new(
        CORNER.min((hi.x - lo.x) * 0.5),
        CORNER.min((hi.y - lo.y) * 0.5),
    );
    let corners = [
        (lo, lo + reach),
        (
            DVec2::new(hi.x - reach.x, lo.y),
            DVec2::new(hi.x, lo.y + reach.y),
        ),
        (
            DVec2::new(lo.x, hi.y - reach.y),
            DVec2::new(lo.x + reach.x, hi.y),
        ),
        (hi - reach, hi),
    ];
    let top_corners = corners.map(|(a, b)| {
        let (reaching, of) = stock.reaching(a, b, level);
        of > 0 && reaching == of
    });
    Stood {
        blocks,
        top_columns,
        top_corners,
    }
}
