//! Where a setup's part has an opening no tool of it fits into: a hole, a
//! slot or a gap narrower than the narrowest of them, where stock left
//! standing is where the part has none ([`PartSurface::openings`], CC258).
//!
//! It is asked of the setup that leaves the stock as it is finished: one no
//! other setup of the job starts from. A first side that leaves a hole for
//! the second to cut through is not asked, and the second is, of the stock
//! both left.

use std::sync::Arc;

use camcraft_job::{HeightContext, Job, StrategySpec};
use camcraft_sim::stock::{Openings, PartSurface};

/// The openings of setup `index` of `job`, its part `part` on its grid,
/// each cell more than `near` from the part, and stock in them measured from
/// the part's bottom, or the stock's where that is higher (`heights`):
/// `None` where another setup starts from it, or none of the setups that
/// cut it has a tool that cuts sideways.
pub(super) fn openings(
    job: &Job,
    index: usize,
    heights: &HeightContext,
    part: &PartSurface,
    near: f64,
) -> Option<Arc<Openings>> {
    let followed = (0..job.setups.len())
        .filter(|&i| i != index)
        .any(|i| job.starts(i).is_ok_and(|from| from.contains(&index)));
    if followed {
        return None;
    }
    let radius = narrowest_cutting(job, index)? / 2.0;
    let floor = heights.model_bottom.max(heights.stock_bottom);
    Some(Arc::new(part.openings(radius, near, floor)))
}

/// The narrowest tool, across, that the operations turned on of setup
/// `index` of `job` and of every setup it starts from cut with, a drill's
/// left out: a drill cuts only the round hole it is, not a slot or a gap.
fn narrowest_cutting(job: &Job, index: usize) -> Option<f64> {
    let mut setups = job.starts(index).ok()?;
    setups.push(index);
    setups
        .iter()
        .filter_map(|&i| job.setups.get(i))
        .flat_map(|s| &s.operations)
        .filter(|op| op.enabled && !matches!(op.strategy, StrategySpec::Drill { .. }))
        .filter_map(|op| job.tool_for(op))
        .map(|t| t.diameter)
        .filter(|d| d.is_finite() && *d > 0.0)
        .reduce(f64::min)
}
