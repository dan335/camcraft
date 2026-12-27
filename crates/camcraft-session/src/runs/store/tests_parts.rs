//! What [`edits_hold`](super::tests) says of the held jobs, said of small
//! jobs on parts made for it (camcraft-geom's `parts`): each has one or two
//! things its operations do to each other, and runs in seconds.

use camcraft_engine::run::Made;
use camcraft_geom::parts;
use camcraft_geom::topology::Body;
use camcraft_job::{HolderSegment, Job};
use camcraft_toolpath::path::toolpath::MoveRole;

use super::tests::{edits_hold_of, made, run_all};
use super::*;
use crate::Models;
use crate::test_support::{model_of, repo};

/// The nook's job (`nook.toml`), read as the test runs, so that a change to
/// it builds nothing.
fn nook() -> Job {
    let text = std::fs::read_to_string(repo("crates/camcraft-session/src/runs/store/nook.toml"));
    let job: Job = toml::from_str(&text.unwrap()).unwrap();
    job.validate().unwrap();
    job
}

/// The job is what it is there to be: every operation cuts, the last inside
/// the gap the wide tool could not pass, and a wide spindle nose leaves the
/// first as it was, changes the second's own passes, moves the third only in
/// how it is linked and makes the last again.
#[test]
fn the_nooks_operations_reach_each_other() {
    let job = nook();
    let model = model_of(Body::derived(parts::nook::mesh()));
    let models: Models<'_> = [("nook", &model)].into_iter().collect();
    let mut store = Store::default();
    let runs = run_all(&job, &models, &mut store);
    let [(_, ran)] = &runs[..] else {
        panic!("{} runs", runs.len());
    };
    for op in &ran.result.operations {
        let cuts = op
            .path
            .moves()
            .iter()
            .filter(|m| m.role == MoveRole::Cut)
            .count();
        eprintln!("{}: {cuts} cuts, {:.0} mm³", op.name, op.sim.removed_mm3);
        assert!(cuts > 10, "{} cuts nothing", op.name);
    }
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
    let model = model_of(Body::derived(parts::nook::mesh()));
    let models: Models<'_> = [("nook", &model)].into_iter().collect();
    edits_hold_of("nook", &nook(), &models);
}
