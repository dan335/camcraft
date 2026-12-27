//! What [`edits_hold`](super::tests) says of the held jobs, said of small
//! jobs on parts made for it (camcraft-geom's `parts`): each has one or two
//! things its operations do to each other, and runs in seconds.
//!
//! A job is `<name>.toml` beside this file, read as the test runs, so that a
//! change to it builds nothing.

use camcraft_engine::run::Made;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::parts;
use camcraft_geom::topology::Body;
use camcraft_job::{Grain, GrainAxis, HolderSegment, Job};
use camcraft_toolpath::path::toolpath::MoveRole;

use super::tests::{alike, edits_hold_of, made, run_all};
use super::*;
use crate::test_support::{model_of, repo};
use crate::{Model, Models, SetupRun};

/// What an edit is called, and the edit.
type Edit = (&'static str, fn(&mut Job));

/// The job in `<name>.toml`, and its one model, `mesh`.
fn job_on(name: &str, mesh: TriMesh) -> (Job, Model) {
    let path = format!("crates/camcraft-session/src/runs/store/{name}.toml");
    let text = std::fs::read_to_string(repo(&path)).unwrap();
    let job: Job = toml::from_str(&text).unwrap();
    job.validate().unwrap();
    (job, model_of(Body::derived(mesh)))
}

/// `job`'s models: `model`, by the only name it has.
fn models<'a>(job: &'a Job, model: &'a Model) -> Models<'a> {
    [(job.models[0].name.as_str(), model)].into_iter().collect()
}

/// That every operation of every run cuts: one that does not holds nothing.
fn every_operation_cuts(runs: &[SetupRun]) {
    for op in runs.iter().flat_map(|(_, ran)| &ran.result.operations) {
        let moves = op.path.moves();
        let cuts = moves.iter().filter(|m| m.role == MoveRole::Cut).count();
        eprintln!("{}: {cuts} cuts, {:.0} mm³", op.name, op.sim.removed_mm3);
        assert!(cuts > 10, "{} cuts nothing", op.name);
    }
}

/// The nook's job is what it is there to be: the last operation cuts in the
/// gap the wide tool could not pass, and a wide spindle nose leaves the
/// first as it was, changes the second's own passes, moves the third only in
/// how it is linked and makes the last again.
#[test]
fn the_nooks_operations_reach_each_other() {
    let (job, model) = job_on("nook", parts::nook::mesh());
    let models = models(&job, &model);
    let mut store = Store::default();
    every_operation_cuts(&run_all(&job, &models, &mut store));
    let mut wide = job.clone();
    for machine in wide.machines.values_mut() {
        machine.nose = vec![HolderSegment::cylinder(40.0, 30.0)];
    }
    let kept = run_all(&wide, &models, &mut store);
    assert_eq!(
        made(&kept)[0].2,
        [Made::Kept, Made::Generated, Made::Relinked, Made::Generated]
    );
}

/// Every edit of the nook's job holds.
#[test]
fn edits_hold_on_the_nook() {
    let (job, model) = job_on("nook", parts::nook::mesh());
    edits_hold_of("nook", &job, &models(&job, &model));
}

/// Every edit of the turned plate's job holds, and those that reach across
/// its setups or into what only it has: each is run keeping what a store
/// kept and afresh, the two the same, and is no edit that changes nothing.
#[test]
fn edits_hold_on_the_turned_plate() {
    let (job, model) = job_on("turned", parts::plate::mesh());
    let models = models(&job, &model);
    edits_hold_of("turned", &job, &models);

    let mut store = Store::default();
    let before = run_all(&job, &models, &mut store);
    every_operation_cuts(&before);
    let edits: [Edit; 5] = [
        ("the tabs wider", |job| {
            job.layouts[0].tabs.as_mut().unwrap().width += 2.0;
        }),
        ("the tabs gone", |job| {
            job.layouts[0].tabs = None;
            job.setups[1].held_from_below = true;
        }),
        ("the grain turned", |job| {
            let stock = job.layouts[0].stocks[0].material.as_mut().unwrap();
            stock.grain = Some(Grain::Along(GrainAxis::Y));
        }),
        ("a narrower tool, on an operation turned off", |job| {
            let mut narrow = job.tools["flat-4"].clone();
            narrow.diameter = 2.0;
            job.tools.insert("flat-2".into(), narrow);
            let mut off = job.setups[1].operations[0].clone();
            off.name = "off".into();
            off.tool = Some("flat-2".into());
            off.enabled = false;
            job.setups[1].operations.push(off);
        }),
        ("the top's outside cut less deep", |job| {
            let heights = &mut job.setups[0].operations[2].heights;
            heights.bottom.as_mut().unwrap().offset += 2.0;
        }),
    ];
    for (what, edit) in edits {
        let mut job = job.clone();
        edit(&mut job);
        job.validate().unwrap();
        let kept = run_all(&job, &models, &mut store.clone());
        let fresh = run_all(&job, &models, &mut Store::default());
        alike(&kept, &fresh, &format!("turned, {what}"));
        let moved = before.iter().zip(&fresh).any(|((_, a), (_, b))| {
            let last = |r: &crate::Ran| r.result.keyframes.last().unwrap().unpack().unwrap();
            a.result
                .operations
                .iter()
                .zip(&b.result.operations)
                .any(|(x, y)| x.path != y.path)
                || last(a) != last(b)
        });
        assert!(moved, "turned, {what}: changes nothing");
    }
}
