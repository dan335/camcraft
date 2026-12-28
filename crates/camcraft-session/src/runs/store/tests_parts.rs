//! What [`edits_hold`](super::tests) says of the held jobs, said of small
//! jobs on parts made for it (camcraft-geom's `parts`): each has one or two
//! things its operations do to each other, and runs in seconds.
//!
//! A job is `<name>.toml` beside this file, read as the test runs, so that a
//! change to it builds nothing.

use std::collections::BTreeMap;

use camcraft_engine::arrange::Arrangement;
use camcraft_engine::run::Made;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::parts;
use camcraft_geom::topology::Body;
use camcraft_job::{FixtureShape, Grain, GrainAxis, HolderSegment, Job};
use camcraft_toolpath::path::toolpath::MoveRole;

use super::tests::{alike, edits_hold_of, made, run_all};
use super::*;
use crate::files::model::place_part;
use crate::test_support::{model_of, repo};
use crate::{Loaded, Models, Ran, SetupRun, models_of};

/// What an edit is called, and the edit.
type Edit = (&'static str, fn(&mut Job));

/// The job in `<name>.toml`, and its one model, `mesh`, as loaded: as it is,
/// and placed for each layout that puts it elsewhere.
fn job_on(name: &str, mesh: TriMesh) -> (Job, Loaded) {
    let path = format!("crates/camcraft-session/src/runs/store/{name}.toml");
    let text = std::fs::read_to_string(repo(&path)).unwrap();
    let job: Job = toml::from_str(&text).unwrap();
    job.validate().unwrap();
    let model = model_of(Body::derived(mesh));
    let mut placed = BTreeMap::new();
    for layout in &job.layouts {
        for (i, part) in layout.parts.iter().enumerate() {
            if let Some(there) = place_part(&model, part).unwrap() {
                placed.insert((layout.name.clone(), i), there);
            }
        }
    }
    let loaded = Loaded {
        models: [(job.models[0].name.clone(), model)].into(),
        placed,
        arrangement: Arrangement::none().clone(),
    };
    (job, loaded)
}

/// That every operation of every run cuts: one that does not holds nothing.
fn every_operation_cuts(runs: &[SetupRun]) {
    for op in runs.iter().flat_map(|(_, ran)| &ran.result.operations) {
        let moves = op.path.moves();
        let cuts = moves.iter().filter(|m| m.role == MoveRole::Cut).count();
        eprintln!("{}: {cuts} cuts, {:.0} mm³", op.name, op.sim.removed_mm3);
        assert!(op.sim.removed_mm3 > 10.0, "{} cuts nothing", op.name);
    }
}

/// That each of `edits` made to `job` and run keeping what a store kept of
/// `job` as it was is that run made afresh, and is an edit that changes what
/// is made: one that did not would hold nothing. And that every operation
/// cuts.
fn changes_hold(name: &str, (job, models): (&Job, &Models<'_>), edits: &[Edit]) {
    let mut store = Store::default();
    let before = run_all(job, models, &mut store);
    every_operation_cuts(&before);
    let left = |r: &Ran| r.result.keyframes.last().unwrap().unpack().unwrap();
    for (what, edit) in edits {
        let mut job = job.clone();
        edit(&mut job);
        job.validate().unwrap();
        let kept = run_all(&job, models, &mut store.clone());
        let fresh = run_all(&job, models, &mut Store::default());
        alike(&kept, &fresh, &format!("{name}, {what}"));
        let moved = before.len() != fresh.len()
            || before.iter().zip(&fresh).any(|((_, a), (_, b))| {
                let (x, y) = (&a.result.operations, &b.result.operations);
                x.iter().map(|o| &o.path).ne(y.iter().map(|o| &o.path)) || left(a) != left(b)
            });
        assert!(moved, "{name}, {what}: changes nothing");
    }
}

/// The nook's job is what it is there to be: the last operation cuts in the
/// gap the wide tool could not pass, and a wide spindle nose leaves the
/// first as it was, changes the second's own passes, moves the third only in
/// how it is linked and makes the last again.
#[test]
fn the_nooks_operations_reach_each_other() {
    let (job, loaded) = job_on("nook", parts::nook::mesh());
    let models = models_of(&loaded);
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
    let (job, loaded) = job_on("nook", parts::nook::mesh());
    edits_hold_of("nook", &job, &models_of(&loaded));
}

/// Every edit of the turned plate's job holds, and those that reach across
/// its setups or into what only it has: each is run keeping what a store
/// kept and afresh, the two the same, and is no edit that changes nothing.
#[test]
fn edits_hold_on_the_turned_plate() {
    let (job, loaded) = job_on("turned", parts::plate::mesh());
    let models = models_of(&loaded);
    edits_hold_of("turned", &job, &models);

    changes_hold(
        "turned",
        (&job, &models),
        &[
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
        ],
    );
}

/// Every edit of the job of the nook held by clamps holds, and those of its
/// clamps and of the face it keeps clear of.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn edits_hold_on_the_nook_held_by_clamps() {
    let (job, loaded) = job_on("held", parts::nook::mesh());
    let models = models_of(&loaded);
    edits_hold_of("held", &job, &models);
    changes_hold(
        "held",
        (&job, &models),
        &[
            ("the strap taller", |job| {
                let FixtureShape::Box { top, .. } = &mut job.setups[0].fixtures[0].shape else {
                    panic!("the strap is a box");
                };
                top.offset += 9.0;
            }),
            ("the screw's clearance", |job| {
                job.setups[0].fixtures[1].clearance += 1.5;
            }),
            ("the strap gone", |job| {
                job.setups[0].fixtures.remove(0);
            }),
            ("the island kept further clear of", |job| {
                let kept_clear = &mut job.setups[0].operations[2].surfaces.groups[0];
                kept_clear.radial += 1.0;
            }),
        ],
    );
}

/// Every edit of the job of the plate at several places holds, on both its
/// machines, and those of its places and layouts.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn edits_hold_on_the_plate_at_several_places() {
    let (job, loaded) = job_on("places", parts::plate::mesh());
    let models = models_of(&loaded);
    edits_hold_of("places", &job, &models);
    changes_hold(
        "places",
        (&job, &models),
        &[
            ("a place moved", |job| {
                job.setups[0].places[1].position[1] += 2.0;
            }),
            ("a place turned", |job| {
                job.setups[0].places[1].orientation = job.setups[0].places[0].orientation;
            }),
            ("a place gone", |job| {
                for setup in &mut job.setups[..2] {
                    setup.places.pop();
                }
            }),
            ("the pair's tabs wider", |job| {
                job.layouts[0].tabs.as_mut().unwrap().width += 2.0;
            }),
        ],
    );
}
