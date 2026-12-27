//! Setups cut tool by tool (decision 0122), run on the held `passes` job's
//! parts: what moves, what never does, and that the stock left is the
//! stock the order listed leaves.

use camcraft_core::job::{Job, Operation};

use super::*;
use crate::checks::Level;
use crate::test_support::repo;

const PASSES: &str = "fixtures/jobs/passes.camcraft";

/// The held `passes` job's setup `setup`, its operations those named in
/// `ops`, in that order, each changed as `change` says, cut tool by tool
/// where `grouped`.
fn job(setup: &str, ops: &[&str], grouped: bool, change: impl Fn(&str, &mut Operation)) -> Job {
    let mut job = crate::read_job(&repo(PASSES)).unwrap();
    job.setups.retain(|s| s.name == setup);
    let setup = &mut job.setups[0];
    let all = std::mem::take(&mut setup.operations);
    for name in ops {
        let mut op = all.iter().find(|o| o.name == *name).unwrap().clone();
        change(name, &mut op);
        setup.operations.push(op);
    }
    setup.group_by_tool = grouped;
    job
}

/// `job`'s first setup run.
fn run(job: &Job) -> crate::Ran {
    let file = repo(PASSES);
    let loaded = crate::load_models(job, &crate::files::fs::job_dir(&file), &[0]).unwrap();
    crate::run_setup(job, 0, &crate::models_of(&loaded)).unwrap()
}

/// The greatest difference in height between the stock `a` and `b` left,
/// cell by cell, and how many cells stand differently by more than `by`.
fn differ(a: &crate::Ran, b: &crate::Ran, by: f64) -> (f64, usize) {
    apart(
        a.result.keyframes.last().unwrap(),
        b.result.keyframes.last().unwrap(),
        by,
    )
}

/// The greatest difference in height between two stocks, cell by cell, and
/// how many cells stand differently by more than `by`.
fn apart(
    a: &camcraft_sim::stock::PackedStock,
    b: &camcraft_sim::stock::PackedStock,
    by: f64,
) -> (f64, usize) {
    let (a, b) = (a.unpack().unwrap(), b.unpack().unwrap());
    let (a, b) = (a.top(), b.top());
    assert_eq!((a.nx(), a.ny()), (b.nx(), b.ny()), "on other grids");
    let (mut most, mut cells) = (0.0f64, 0);
    for iy in 0..a.ny() {
        for ix in 0..a.nx() {
            let d = match (a.get(ix, iy), b.get(ix, iy)) {
                (Some(p), Some(q)) => (p - q).abs(),
                (None, None) => 0.0,
                _ => f64::INFINITY,
            };
            most = most.max(d);
            cells += usize::from(d > by);
        }
    }
    (most, cells)
}

/// The names of `ran`'s operations, in the order cut.
fn cut(ran: &crate::Ran) -> Vec<&str> {
    ran.result
        .operations
        .iter()
        .map(|o| o.name.as_str())
        .collect()
}

/// The plate's round pocket traced and engraved with the V-bit, and a hole
/// beside it drilled between them as listed. The drilling's marks meet the
/// trace's ring, 15 mm from the hole's middle, so it stays after the trace;
/// the engraving, inside the ring, is apart from it.
fn plate(grouped: bool) -> Job {
    job(
        "plate",
        &["trace-twice", "drill-held", "engrave"],
        grouped,
        |name, op| {
            if name == "drill-held" {
                // The hole the drill fits.
                op.selection.edges.remove(0);
            }
        },
    )
}

#[test]
fn a_tool_that_comes_back_is_changed_to_once_and_leaves_the_same_stock() {
    let listed = run(&plate(false));
    let grouped = run(&plate(true));
    assert_eq!(cut(&listed), ["trace-twice", "drill-held", "engrave"]);
    assert!(listed.result.order.is_empty());
    assert_eq!(cut(&grouped), ["trace-twice", "engrave", "drill-held"]);
    assert_eq!(grouped.result.order, [0, 2, 1]);
    // The stock left is the same, to the simulator's own resolution.
    let pitch = grouped.result.keyframes[0].pitch();
    let (most, cells) = differ(&listed, &grouped, 1e-4);
    println!("greatest difference {most:.6} mm over {cells} cell(s), pitch {pitch:.3} mm");
    assert_eq!(cells, 0, "the stock left differs by up to {most} mm");
    // Where the drilling really drills, in either order.
    for (ran, at) in [(&listed, 1), (&grouped, 2)] {
        let k = &ran.result.keyframes;
        let (_, drilled) = apart(&k[at], &k[at + 1], 1e-4);
        assert!(drilled > 0, "the drilling cut nothing");
    }
    // And it is said, the operation moved named.
    let found = grouped
        .checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .find(|f| f.code == "CC262")
        .unwrap();
    assert_eq!(found.level, Level::Note);
    assert_eq!(
        found.message,
        "The operations are cut tool by tool, with 1 fewer tool change: \
         'engrave' now runs after 'trace-twice'."
    );
    assert_eq!(
        found.detail,
        "cut in this order: trace-twice, engrave, drill-held"
    );
    assert!(
        grouped
            .notes
            .iter()
            .any(|n| n == "cut tool by tool: trace-twice, engrave, drill-held")
    );
    assert!(
        grouped.checks.passed(),
        "{:?}",
        grouped.checks.failure_lines()
    );
    // Listed, nothing is said.
    assert!(
        listed
            .checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .all(|f| f.code != "CC262")
    );
}

#[test]
fn drilling_and_a_clearing_over_the_same_holes_keep_their_order() {
    // Both holes drilled, the second after facing the whole top with
    // another tool: the drilling may not move up past the facing.
    let job = job(
        "plate",
        &["drill-held", "engrave", "drill-held"],
        true,
        |_, _| {},
    );
    let mut job = job;
    let face = crate::read_job(&repo(PASSES)).unwrap().setups[0]
        .operations
        .iter()
        .find(|o| o.name == "face")
        .unwrap()
        .clone();
    job.setups[0].operations[1] = face;
    job.setups[0].operations[2].name = "drill-again".into();
    let ran = run(&job);
    assert_eq!(cut(&ran), ["drill-held", "face", "drill-again"]);
    assert!(ran.result.order.is_empty());
}

#[test]
fn a_finish_after_another_tools_cut_of_the_same_ground_keeps_its_place() {
    // The ball comes back after the flat end mill has cut the pocket's
    // flats: its contour of the same pocket may not move up past them.
    let job = job(
        "pocket",
        &["parallel-band", "flat", "contour-climb"],
        true,
        |_, _| {},
    );
    let ran = run(&job);
    assert_eq!(cut(&ran), ["parallel-band", "flat", "contour-climb"]);
    assert!(ran.result.order.is_empty());
    assert!(grouped(&job, 0, &ran.result).is_none());
}

#[test]
fn nothing_moves_past_rest_machining() {
    // Pocket clearing clears what the operations before it left, so it
    // cannot be placed before it is cut: the ball's contour may not move up
    // past it, even to join the ball's band.
    let job = job(
        "pocket",
        &["parallel-band", "clear", "contour-climb"],
        true,
        |_, _| {},
    );
    let ran = run(&job);
    assert_eq!(cut(&ran), ["parallel-band", "clear", "contour-climb"]);
    assert!(ran.result.order.is_empty());
}

#[test]
fn a_program_resumes_at_an_operation_counted_in_the_order_cut() {
    // The engraving, listed third, is cut second: resumed there, the
    // program starts in it and does the drilling after.
    let job = plate(true);
    let ran = run(&job);
    let place = ran.result.place_of(2);
    assert_eq!(place, 1);
    let r = crate::resume(
        (&job, &job.setups[0], &ran),
        &crate::files::fs::job_dir(&repo(PASSES)),
        (None, None),
        crate::ResumeAt { op: place, at: 0 },
    )
    .unwrap();
    assert_eq!(r.op_name, "engrave");
    assert_eq!(r.from.op, 1);
    assert!(r.of.contains("plate"), "{}", r.of);
}
