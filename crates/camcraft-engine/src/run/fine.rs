//! What an operation's tool met, read again on a finer raster than the run's
//! ([decision 0069]).
//!
//! The run reads what each tool meets from the material at the run's own
//! cell, which is chosen for the setup's tools and its stock's size. At a
//! light load the bite is about that cell, and the arc of the side in
//! material is read no better than the cell allows. So where an adaptive
//! operation's target asks a finer cell ([`camcraft_strategy::score::raster_pitch`]),
//! its setup's material is made again at that cell over the ground the
//! operation's tool covers, the operations before it cut into it as they
//! were, and its own path cut into it with the same reading the run makes,
//! [`Recorder`]: the same measure, finer.
//!
//! [decision 0069]: ../../../../docs/decisions/0069-what-adaptive-clearing-is-for.md

use camcraft_job::Job;
use camcraft_sim::stock::Stock;
use camcraft_toolpath::load::{Engagement, Reading, Recorder};
use camcraft_toolpath::path::simadapt::sim_moves;
use glam::DVec2;

use super::{RunError, SetupResult, cutting_tool, tool_of};

/// The most cells a finer raster is given: a quarter of the most a run gives
/// its material, as it is made beside the run's own. Past it the cell is
/// coarsened to fit, and the raster says the cell it was read at.
pub const FINE_CELLS: f64 = 16.0e6;

/// Operation `op` of setup `index` of `job`, as `result` ran it, its tool's
/// meeting read again at `pitch`, or as near it as [`FINE_CELLS`] allows over
/// the ground its tool covers: what it met, and the cell it was read at.
/// `None` where it has no path, or no stock lies under it, or the setup
/// starts from what earlier setups left: its material is made again from
/// its fresh blocks, which that setup does not start from, so the run's own
/// reading is the one that holds there ([decision 0079]).
///
/// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
pub fn read_finely(
    job: &Job,
    index: usize,
    result: &SetupResult,
    op: usize,
    pitch: f64,
) -> Result<Option<(Engagement, f64)>, RunError> {
    let setup = job
        .setups
        .get(index)
        .ok_or(camcraft_job::JobError::NoSetups)?;
    let (Some(made), Some(spec)) = (result.operations.get(op), setup.operations.get(op)) else {
        return Ok(None);
    };
    if made.path.is_empty() || !pitch.is_finite() || pitch <= 0.0 || !result.started_from.is_empty()
    {
        return Ok(None);
    }
    let (tool_spec, tool) = tool_of(job, spec)?;
    // The ground its tool covers, and a cell round it.
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for (from, m) in made.path.steps() {
        let points = match from {
            Some(from) => m.chords(from, pitch),
            None => vec![m.to],
        };
        for p in points {
            lo = lo.min(p.truncate());
            hi = hi.max(p.truncate());
        }
    }
    let reach = tool_spec.diameter / 2.0 + 2.0 * pitch;
    let (lo, hi) = (lo - DVec2::splat(reach), hi + DVec2::splat(reach));
    let blocks: Vec<(DVec2, DVec2, f64)> = result
        .stocks
        .iter()
        .filter_map(|b| {
            let (min, max) = (b.min.truncate().max(lo), b.max.truncate().min(hi));
            (min.x < max.x && min.y < max.y).then_some((min, max, b.max.z))
        })
        .collect();
    let Some(span) = blocks
        .iter()
        .map(|&(min, max, _)| (min, max))
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
        .map(|(min, max)| max - min)
    else {
        return Ok(None);
    };
    let pitch = pitch.max((span.x * span.y / FINE_CELLS).sqrt());
    // A millimetre under the blocks as bought, as the run lays them; a
    // carried setup is never read again finer.
    let bottom = result
        .stocks
        .iter()
        .map(|b| b.min.z)
        .fold(f64::INFINITY, f64::min);
    let mut stock = Stock::from_boxes(&blocks, bottom - 1.0, pitch)?;
    // The operations before it, cut as they were.
    for (k, before) in result.operations.iter().enumerate().take(op) {
        let Some(spec) = setup.operations.get(k) else {
            continue;
        };
        if before.path.is_empty() || !spec.enabled {
            continue;
        }
        let tool = cutting_tool(job, spec)?;
        stock.apply(&sim_moves(&before.path), &tool);
    }
    let Some(mut recorder) = Recorder::new(tool.base(), tool_spec.flutes, &stock) else {
        return Ok(None);
    };
    let mut reading = Reading::new(Some(&mut recorder), made.path.moves(), 0);
    stock.apply_watched(&sim_moves(&made.path), &tool, &mut reading);
    Ok(Some((recorder.finish(), pitch)))
}
