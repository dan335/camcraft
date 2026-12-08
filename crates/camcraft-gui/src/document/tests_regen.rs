//! What the app keeps of a run when the job changes is what a run made
//! afresh would make (decision 0086): after the setup a setup starts from
//! has changed, and after a narrower tool comes into a setup, the paths, the
//! material after each operation and the checks are those of a fresh run.
//!
//! [decision 0086]: ../../../../docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md

use std::path::Path;

use super::tests_starts::generate;
use super::*;
use camcraft_core::job::{ToolKind, ToolSpec};
use camcraft_session::Ran;

/// The two-sided brick (`fixtures/jobs/two-sides.camcraft`), as `edit`
/// leaves it, opened and its models loaded as the app loads them.
fn two_sides(edit: impl FnOnce(&mut Job)) -> Document {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jobs/two-sides.camcraft");
    let mut job = camcraft_session::read_job(&path).unwrap();
    edit(&mut job);
    job.validate().unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    let dir = doc.dir();
    for (def, key, _) in doc.wanted_loads() {
        doc.loading(&def.name, key.clone());
        let loaded = camcraft_session::load_job_model(&dir, &def, doc.job.tolerance).map(|m| {
            let bvh = Arc::new(MeshBvh::new(m.mesh()));
            (Arc::new(m), bvh)
        });
        doc.loaded(&def.name, &key, loaded);
    }
    doc
}

/// Setup `name`'s last run.
fn ran(doc: &Document, name: &str) -> Ran {
    doc.setups[name].ran.as_ref().unwrap().ran.clone()
}

/// That `made`, what the app made of a setup, is what `fresh`, a run of it
/// made afresh, made: each operation's paths, the material after each, and
/// the checks.
fn alike(made: &Ran, fresh: &Ran) {
    let (a, b) = (&made.result, &fresh.result);
    assert_eq!(a.operations.len(), b.operations.len());
    for (x, y) in a.operations.iter().zip(&b.operations) {
        assert!(
            x.path == y.path,
            "{}: the paths differ ({:?}, {} moves, against {} moves made afresh)",
            x.name,
            x.made,
            x.path.moves().len(),
            y.path.moves().len()
        );
    }
    assert_eq!(a.keyframes.len(), b.keyframes.len());
    for (i, (x, y)) in a.keyframes.iter().zip(&b.keyframes).enumerate() {
        assert!(
            x.unpack().unwrap() == y.unpack().unwrap(),
            "the material after {i} operations differs"
        );
    }
    assert_eq!(made.checks, fresh.checks, "the checks");
}

/// The bottom of the brick also clears round it from below, with an
/// adaptive clearing that reads what the top left (the top's own roughing
/// put into the bottom): it clears only where that material still stands.
fn clears_round_from_below(job: &mut Job) {
    let mut round = job.setups[0].operations[1].clone();
    round.name = "round".into();
    job.setups[1].operations.insert(1, round);
}

/// The top cuts nothing round the brick: its roughing and its walls turned
/// off, so the bottom starts from the block with only its top faced.
fn the_top_only_faced(job: &mut Job) {
    job.setups[0].operations[1].enabled = false;
    job.setups[0].operations[2].enabled = false;
}

/// After the top changes, the bottom's adaptive clearing, which reads what
/// the top left, is worked out again: the bottom as the app makes it again
/// is the bottom made afresh from the top as it is now.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_changed_start_works_out_again_what_reads_it() {
    let mut doc = two_sides(clears_round_from_below);
    generate(&mut doc, "top");
    generate(&mut doc, "bottom");
    let before = ran(&doc, "bottom");

    the_top_only_faced(&mut doc.job);
    doc.invalidate_changed_operations();
    doc.stop_changed_runs();
    generate(&mut doc, "top");
    generate(&mut doc, "bottom");
    let made = ran(&doc, "bottom");

    let mut fresh = two_sides(|job| {
        clears_round_from_below(job);
        the_top_only_faced(job);
    });
    generate(&mut fresh, "top");
    generate(&mut fresh, "bottom");
    let fresh = ran(&fresh, "bottom");

    // What the top left decides the clearing: the test can tell.
    assert!(
        before.result.operations[1].path != fresh.result.operations[1].path,
        "the clearing round the brick is the same from either start"
    );
    alike(&made, &fresh);
}

/// A narrower tool's operation added to the top, last, turned off: the
/// material is simulated finer for it, and the operations kept from before
/// are as a run made afresh makes them.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_narrower_tool_keeps_nothing_made_on_the_coarser_grid() {
    fn with_a_narrow_tool(job: &mut Job) {
        job.tools.insert(
            "engraver".into(),
            ToolSpec {
                kind: ToolKind::Flat,
                diameter: 0.2,
                number: 2,
                flute_length: Some(1.0),
                stickout: Some(20.0),
                ..ToolSpec::default()
            },
        );
        let mut fine = job.setups[0].operations[2].clone();
        fine.name = "fine".into();
        fine.tool = Some("engraver".into());
        fine.enabled = false;
        job.setups[0].operations.push(fine);
    }
    let mut doc = two_sides(|_| {});
    generate(&mut doc, "top");
    let before = ran(&doc, "top");

    with_a_narrow_tool(&mut doc.job);
    doc.invalidate_changed_operations();
    doc.stop_changed_runs();
    generate(&mut doc, "top");
    let made = ran(&doc, "top");

    let mut fresh = two_sides(with_a_narrow_tool);
    generate(&mut fresh, "top");
    let fresh = ran(&fresh, "top");

    // The grid is finer: the test can tell.
    let pitch = |r: &Ran| r.result.keyframes[0].unpack().unwrap().top().pitch();
    assert!(
        pitch(&fresh) < pitch(&before),
        "{} against {}",
        pitch(&fresh),
        pitch(&before)
    );
    alike(&made, &fresh);
}
