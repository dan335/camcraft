//! Generating as bars ([`super::progress`]): a run split into its
//! operations, each an equal share, as far as each has got; one kept from
//! the run before full from the start; a setup waiting its turn beside the
//! one it waits for, and only beside it; nothing once stopped or failed.

use std::path::Path;

use super::progress::{Doing, Part, overall};
use super::tests_starts::two_sided_plate;
use super::*;
use camcraft_engine::run::Stage;
use camcraft_session::SessionError;
use camcraft_toolpath::control::Control;

/// The example: one setup, "top", of two operations.
fn example() -> Document {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    Document::opened(1, Some(path), job)
}

/// How many operations setup `name` has.
fn ops(doc: &Document, name: &str) -> usize {
    doc.setup(name).map_or(0, |s| s.operations.len())
}

/// The example's setup's bar, for the machine it is shown for.
fn top_bar(doc: &Document) -> Option<super::progress::Bar> {
    let machine = doc.shown_machine_of("top");
    doc.bar_of("top", machine.as_deref())
}

/// Setup `name`'s run in flight.
fn running<'a>(doc: &'a mut Document, name: &str) -> &'a mut Running {
    doc.setups.get_mut(name).unwrap().running.as_mut().unwrap()
}

/// A run lays out with nothing yet to measure, then is split into its
/// operations, each an equal share, filled as far as each has got: one
/// under way named with its percent and what it is doing, one made full.
/// The tree's bar is the dock's, and so is the percent the setup's row
/// says.
#[test]
fn a_run_is_a_bar_split_into_its_operations() {
    let mut doc = example();
    assert!(doc.bars(false).is_empty(), "nothing generates");
    let names: Vec<String> = doc.job.setups[0]
        .operations
        .iter()
        .map(|o| o.name.clone())
        .collect();
    assert_eq!(names.len(), 2);
    let seq = doc.started("top", Control::new(2), &[]);

    let bars = doc.bars(false);
    assert_eq!(bars.len(), 1);
    let bar = &bars[0];
    assert_eq!(bar.setup, "top");
    assert_eq!(bar.machine, None, "one machine: not named");
    assert_eq!(bar.doing, Doing::LayingOut);
    assert_eq!(bar.share(), None, "nothing yet to measure");
    assert_eq!(overall(&bars), None);
    assert!(bar.since.is_some());
    let segments: Vec<(usize, &str, Part)> = bar
        .ops
        .iter()
        .map(|s| (s.index, s.name.as_str(), s.part))
        .collect();
    assert_eq!(
        segments,
        vec![
            (0, names[0].as_str(), Part::Waiting),
            (1, names[1].as_str(), Part::Waiting)
        ]
    );

    doc.progressed(seq, Stage::Operation(0));
    running(&mut doc, "top").control.watch(0).report(0.5);
    let bar = top_bar(&doc).unwrap();
    assert_eq!(bar.doing, Doing::Operations);
    assert!(matches!(
        bar.ops[0].part,
        Part::Working {
            work: OpWork::Planning,
            ..
        }
    ));
    assert_eq!(bar.share(), Some(0.25));
    assert_eq!(doc.generated_share("top"), Some(0.25), "the same share");
    assert_eq!(
        crate::progress::doing(&bar),
        format!("1. {} 50% · planning", names[0])
    );

    // The first made, the second not yet begun: it is next.
    running(&mut doc, "top").made = 1;
    let bar = top_bar(&doc).unwrap();
    assert_eq!(bar.ops[0].part, Part::Made);
    assert_eq!(bar.share(), Some(0.5));
    assert_eq!(
        crate::progress::doing(&bar),
        format!("2. {} next", names[1])
    );
    doc.progressed(seq, Stage::Operation(1));
    doc.progressed(seq, Stage::Cutting(1));
    running(&mut doc, "top").control.watch(1).report(0.8);
    let bar = top_bar(&doc).unwrap();
    assert!((bar.share().unwrap() - 0.9).abs() < 1e-12);
    assert!(crate::progress::doing(&bar).ends_with("80% · cutting"));

    doc.progressed(seq, Stage::Verifying);
    assert_eq!(top_bar(&doc).unwrap().doing, Doing::Verifying);
}

/// An operation kept from the run before is full from the start, and
/// counts as begun: the run is not said to be laying out.
#[test]
fn a_kept_operation_is_full_from_the_start() {
    let mut doc = example();
    doc.started("top", Control::new(2), &[]);
    running(&mut doc, "top").kept[0] = true;
    let bar = top_bar(&doc).unwrap();
    assert_eq!(bar.ops[0].part, Part::Kept);
    assert_eq!(bar.ops[1].part, Part::Waiting);
    assert_eq!(bar.doing, Doing::Operations);
    assert_eq!(bar.share(), Some(0.5));
}

/// An operation turned off is no part of the bar: the rest share it.
#[test]
fn an_operation_turned_off_is_left_out() {
    let mut doc = example();
    doc.job.setups[0].operations[0].enabled = false;
    doc.started("top", Control::new(2), &[]);
    let bar = top_bar(&doc).unwrap();
    assert_eq!(bar.ops.len(), 1);
    assert_eq!(bar.ops[0].index, 1);
}

/// A setup asked for while the one it starts from generates waits its turn
/// beside it, saying for which and why, none of its own done; generated by
/// itself, it waits as well, unasked. Alone, a run waiting is not shown.
/// Stopped, or failed, nothing is.
#[test]
fn a_setup_waiting_its_turn_shows_beside_the_one_it_waits_for() {
    let (mut doc, top, bottom) = two_sided_plate();
    // Asked for while the top is not generating: nothing is shown yet.
    let machine = doc.shown_machine_of(&bottom);
    doc.generate_after(&bottom, machine.as_deref());
    assert!(doc.bars(false).is_empty(), "a run waiting, alone");

    let seq = doc.started(&top, Control::new(ops(&doc, &top)), &[]);
    let bars = doc.bars(false);
    assert_eq!(bars.len(), 2, "{bars:?}");
    assert_eq!(bars[0].setup, top);
    assert_eq!(bars[1].setup, bottom);
    let Doing::Waits { on, why } = &bars[1].doing else {
        panic!("{:?}", bars[1].doing);
    };
    assert_eq!(on, &top);
    assert!(why.contains("which it starts from"), "{why}");
    assert_eq!(
        crate::progress::doing(&bars[1]),
        format!("waits for '{top}'")
    );
    assert!(bars[1].since.is_none());
    assert!(bars[1].ops.iter().all(|s| s.part == Part::Waiting));
    assert_eq!(bars[1].share(), Some(0.0));

    // Not asked for: generated by itself, it waits all the same; not
    // otherwise.
    doc.stop_generating(&bottom);
    doc.resume_generating(&bottom);
    assert_eq!(doc.bars(false).len(), 1);
    assert_eq!(doc.bars(true).len(), 2);

    // How far all have got: each run an equal share, the one waiting none.
    let last = ops(&doc, &top) - 1;
    doc.progressed(seq, Stage::Operation(last));
    running(&mut doc, &top).control.watch(last).report(0.5);
    let bars = doc.bars(true);
    let top_share = bars[0].share().unwrap();
    assert!(top_share > 0.0);
    assert_eq!(overall(&bars), Some(top_share / 2.0));

    // The top failed: the bottom waits on nothing that comes.
    doc.finished(seq, Err(SessionError::Refused));
    assert_eq!(doc.status(&top), Status::Failed);
    assert!(doc.bars(true).is_empty());
}

/// Stopping each setup the bars show leaves none at once, what Stop all
/// does: the run stopped is still in flight while its work winds down, but
/// shown no longer, in the dock or the tree, nor after it ends.
#[test]
fn stopping_every_setup_shown_leaves_no_bar() {
    let (mut doc, top, bottom) = two_sided_plate();
    let seq = doc.started(&top, Control::new(ops(&doc, &top)), &[]);
    let machine = doc.shown_machine_of(&bottom);
    doc.generate_after(&bottom, machine.as_deref());
    let names: Vec<String> = doc.bars(true).into_iter().map(|b| b.setup).collect();
    assert_eq!(names, vec![top.clone(), bottom.clone()]);
    for name in names {
        doc.stop_generating(&name);
    }
    assert!(doc.bars(true).is_empty());
    assert_eq!(doc.status(&top), Status::Running, "winding down");
    let shown = doc.shown_machine_of(&top);
    assert_eq!(doc.bar_of(&top, shown.as_deref()), None);
    // It ends: nothing is shown waiting for it.
    doc.lost(seq, "stopped".into());
    assert!(doc.bars(true).is_empty());
}
