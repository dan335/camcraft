//! How finely a setup's material is simulated.

use camcraft_job::must::is_positive;
use camcraft_job::{Job, Setup};
use glam::DVec2;

/// The diameter of the narrowest tool any operation of `setup` names, turned
/// on or off: what its material's grid is made fine enough for
/// ([`sim_pitch`]), with the job's tolerance and the stock's size. `None`
/// where no operation names a tool `job` has.
pub fn narrowest_tool(job: &Job, setup: &Setup) -> Option<f64> {
    setup
        .operations
        .iter()
        .filter_map(|op| job.tool_for(op))
        .map(|t| t.diameter)
        .fold(None, |n: Option<f64>, d| Some(n.map_or(d, |n| n.min(d))))
}

/// Cells a small stock is given, at least: as fine as that allows, so a small
/// part is simulated, verified and shown in fine detail whatever its tools.
pub(super) const SIM_CELLS: f64 = 2.0e6;

/// Most cells any stock is given, to bound memory: each copy of the material is
/// four bytes a cell, and a run and its playback keep several. A full 5 by 12
/// foot sheet reaches this at about 0.3 mm.
pub(super) const MAX_SIM_CELLS: f64 = 64.0e6;

/// Finest simulation pitch, in millimetres, however small the stock.
pub(super) const FINEST_PITCH: f64 = 0.02;

/// Cells across the smallest tool: its slot is this many cells wide.
pub(super) const CELLS_PER_TOOL: f64 = 8.0;

/// How many times coarser the grid is, at least, where a test asks for a
/// coarser one ([`coarse_pitch`]).
const COARSER: f64 = 3.0;

/// The grid pitch for the material over a stock `size` across, at `tolerance`,
/// for a setup whose narrowest tool is `narrowest` across.
///
/// Fine enough for that tool to cut a slot [`CELLS_PER_TOOL`] cells wide, and
/// never coarser than eight times the tolerance (at most 1 mm); finer still when
/// the stock is small enough to spend [`SIM_CELLS`] on it; but never so fine that
/// it takes more than [`MAX_SIM_CELLS`], and never finer than [`FINEST_PITCH`].
pub(super) fn sim_pitch(tolerance: f64, size: DVec2, narrowest: Option<f64>) -> f64 {
    let wanted = asked_pitch(tolerance, narrowest);
    let area = (size.x * size.y).abs();
    if !area.is_finite() {
        return wanted.max(FINEST_PITCH);
    }
    let small = (area / SIM_CELLS).sqrt();
    let most = (area / MAX_SIM_CELLS).sqrt();
    wanted.min(small).max(most).max(FINEST_PITCH)
}

/// What the tolerance and the narrowest tool ask of the grid, whatever the
/// stock's size.
fn asked_pitch(tolerance: f64, narrowest: Option<f64>) -> f64 {
    let wanted = (tolerance * 8.0).clamp(0.05, 1.0);
    match narrowest.filter(|d| is_positive(*d)) {
        Some(d) => wanted.min(d / CELLS_PER_TOOL),
        None => wanted,
    }
}

/// The pitch where a test asks for a coarse grid
/// ([`Control::simulate_coarsely`](camcraft_toolpath::control::Control::simulate_coarsely)):
/// [`COARSER`] times [`sim_pitch`]'s, and for a small stock the pitch a large
/// one cut with the same tools is given, not the finer one a small stock has
/// cells to spare for, so that a small part is quick to run.
pub(super) fn coarse_pitch(tolerance: f64, size: DVec2, narrowest: Option<f64>) -> f64 {
    less_fine_pitch(tolerance, size, narrowest).max(asked_pitch(tolerance, narrowest))
}

/// [`COARSER`] times [`sim_pitch`]'s, however small the stock
/// ([`Control::simulate_less_finely`](camcraft_toolpath::control::Control::simulate_less_finely)).
pub(super) fn less_fine_pitch(tolerance: f64, size: DVec2, narrowest: Option<f64>) -> f64 {
    sim_pitch(tolerance, size, narrowest) * COARSER
}
