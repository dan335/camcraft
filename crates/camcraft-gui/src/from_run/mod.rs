//! What the 3D view is given of a run: its toolpaths and cutters as a
//! [`Scene`], the limits its material is judged by, and the material as it
//! is cut during playback ([`live`]).
//!
//! The view draws plain data and knows nothing of a run; what reads one for
//! it is here.

pub mod live;

use camcraft_engine::run::{OperationResult, SetupResult, StrategyDetail};
use camcraft_job::{Job, Setup};
use camcraft_session::checks::{chips, power, sense, timing};
use camcraft_toolpath::fixtures::Fixtures;
use camcraft_toolpath::fixtures::PlacedFixture;
use camcraft_toolpath::load::{GrainReading, SurfaceTravel};
use camcraft_toolpath::path::drilling::hole_bottoms;
use rayon::prelude::*;

use camcraft_view::scene::{Made, Scene};
use camcraft_view::stock::stock_view::Judge;

/// The scene for a finished run of `setup`, in `job`, generated for
/// `machine`, by name, where it was for one, with `fixtures`, the setup's
/// as it was laid out for the run.
pub fn scene_of(
    job: &Job,
    setup: &Setup,
    machine: Option<&str>,
    (result, fixtures): (&SetupResult, &[PlacedFixture]),
) -> Scene {
    // Its operations in the order cut, as its results are (decision 0122).
    let cut = result.cut_setup(setup);
    let setup: &Setup = &cut;
    let fixtures = Fixtures::of(fixtures);
    let timed = timing::motion_of(job, machine);
    let machine = machine.and_then(|m| job.spec(m));
    let stock = chips::Stock::of(job, setup, &result.places, &result.stocks);
    let material = stock.material;
    let mut scene = Scene {
        machine: timed.map(|(name, _)| name.to_string()),
        material,
        grained: !stock.grain.is_none(),
        ..Scene::default()
    };
    // How each finishing operation meets the grain, as the report reads
    // it: a roughing's walls are cut again.
    let grains: Vec<Option<GrainReading>> = result
        .operations
        .par_iter()
        .enumerate()
        .map(|(i, run)| {
            let spec = setup.operations.get(i)?;
            if spec.strategy.uses().clears {
                return None;
            }
            chips::grain_of(run, i, &stock, &result.keyframes)
        })
        .collect();
    // How each finish's travel meets the surfaces it makes, which side it
    // cuts on read there, as the checks read it.
    let surfaces: Vec<Option<SurfaceTravel>> = result
        .operations
        .par_iter()
        .enumerate()
        .map(|(i, run)| chips::surface_of(run, i, &stock, &result.keyframes))
        .collect();
    for (i, run) in result.operations.iter().enumerate() {
        let tool = setup.operations.get(i).and_then(|spec| job.tool_for(spec));
        let held = setup
            .operations
            .get(i)
            .and_then(|spec| sense::held_over(job, spec, run, &fixtures));
        let dwell = dwell(run);
        scene.add_operation(&Made {
            name: &run.name,
            path: &run.path,
            met: run.engagement.as_deref(),
            rpm: run.rpm,
            tool,
            tool_name: setup.operations.get(i).and_then(|o| o.tool.as_deref()),
            machine,
            asked: setup
                .operations
                .get(i)
                .map(|spec| sense::asked(spec, run.spindle)),
            allowance: run.max_cut_step,
            motion: timed.map(|(_, motion)| motion),
            material,
            fixtures: held.as_ref(),
            bend_limit: power::bend_limit_of(job, run.resolved.as_ref()),
            dwell,
            bottoms: if dwell > 0.0 {
                hole_bottoms(&run.path)
            } else {
                Vec::new()
            },
            grain: grains.get(i).and_then(Option::as_ref),
            eased: run.grain_eased,
            surface: surfaces.get(i).and_then(Option::as_ref),
            walls: run.detail.walls(),
            ways: run.grain_ways,
        });
    }
    scene.finish();
    scene
}

/// How long `run` stands still at the bottom of each hole, in seconds: a
/// drilling's pause, as its program pauses there ([`chips::paused`] counts
/// them all).
fn dwell(run: &OperationResult) -> f64 {
    match &run.detail {
        StrategyDetail::Drill(r) => r.dwell.filter(|&s| s > 0.0).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// What `result`'s run judged its material by.
pub fn judge_of(result: &SetupResult) -> Judge {
    Judge {
        budget: result.verify_budget,
        leftover: result.leftover_limit,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]
mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests_judge;
