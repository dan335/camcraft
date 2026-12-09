//! A setup that starts from what another left ([decision 0079], stage 4): the
//! setups its panel offers, the order runs are made in and what a setup
//! waits for, when one is out of date and made again, what removing,
//! renaming and copying a setup does to it, and playback from what it
//! started from.
//!
//! [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md

use std::path::Path;

use super::*;
use camcraft_core::job::{StockDef, StrategySpec, ToolKind, ToolSpec};
use camcraft_core::run::Plan;
use camcraft_core::setup::frame::Orientation;
use camcraft_session::checks::{Finding, Level as CheckLevel};

use crate::worker::{Reply, execute};

/// The plate of [`with_plate`], finished from above with a 3 mm flat, then
/// turned over and finished again, twice, starting from what the top left:
/// the job, and its top and bottom setups' names.
fn two_sided_plate() -> (Document, String, String) {
    let (mut doc, top) = with_plate();
    doc.job.tools.insert(
        "t".into(),
        ToolSpec {
            kind: ToolKind::Flat,
            diameter: 3.0,
            flute_length: Some(20.0),
            stickout: Some(25.0),
            ..ToolSpec::default()
        },
    );
    let op = doc
        .add_operation(&top, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    doc.job.setups[0].operations[op].tool = Some("t".into());
    let bottom = doc.duplicate_setup(&top).unwrap();
    doc.rename_setup(&bottom, "bottom").unwrap();
    let bottom = "bottom".to_string();
    let across = doc
        .add_operation(&bottom, StrategySpec::Parallel { angle: 90.0 })
        .unwrap();
    let s = doc.setup_mut(&bottom).unwrap();
    s.operations[across].tool = Some("t".into());
    s.orientation = Orientation::default().flipped();
    s.starts_from = Some(top.clone());
    doc.job.validate().unwrap();
    (doc, top, bottom)
}

/// Setup `name` of `doc` generated as the app generates it: the run started
/// as [`Document::start_run`] starts it, for the machine it is shown for,
/// its request done by the worker's own hand, and the reply taken in.
pub(super) fn generate(doc: &mut Document, name: &str) {
    let machine = doc.shown_machine_of(name);
    assert_eq!(
        doc.cannot_generate_for(name, machine.as_deref(), None),
        None
    );
    // Laid out first, as the window lays it out every frame: a run takes
    // the setup made ready, and with it the start kept on it.
    doc.refresh_ready(name);
    let Some((seq, request)) = doc.start_run(name, machine.as_deref()) else {
        panic!("{name} cannot start");
    };
    let Reply::Ran(ran) = execute(request, &mut |_| {}) else {
        panic!("no run");
    };
    doc.finished(seq, *ran);
    assert!(
        matches!(
            doc.status(name),
            Status::Verified | Status::Warnings | Status::Refused
        ),
        "{name}: {:?}, {:?}",
        doc.status(name),
        doc.log
    );
}

/// Setup `name`'s last run.
fn ran(doc: &Document, name: &str) -> camcraft_session::Ran {
    doc.setups[name].ran.as_ref().unwrap().ran.clone()
}

/// The choice offers only the setups the job takes as where a setup starts:
/// not itself, not one that starts from it (a loop), not one on other
/// stocks; a setup on its own stock is offered nothing. A copy starts where
/// its original does where the job takes that, and from fresh blocks where
/// it does not; a new setup, and so what each setting goes back to, starts
/// from fresh blocks; the setting is undone and redone as any other.
#[test]
fn the_choice_offers_only_what_the_job_takes() {
    let (mut doc, top, bottom) = two_sided_plate();
    let side = doc.duplicate_setup(&top).unwrap();
    doc.job.stocks.push(StockDef {
        name: "offcut".into(),
        material: None,
        expressions: Default::default(),
        spec: Default::default(),
    });
    let other = doc.duplicate_setup(&top).unwrap();
    doc.setup_mut(&other).unwrap().stocks = vec!["offcut".into()];

    assert_eq!(
        doc.starts_offered(&top),
        std::slice::from_ref(&side),
        "not the bottom: a loop"
    );
    assert_eq!(doc.starts_offered(&bottom), [top.clone(), side.clone()]);
    assert_eq!(doc.starts_offered(&side), [top.clone(), bottom.clone()]);
    assert!(doc.starts_offered(&other).is_empty(), "on other stocks");

    // A copy of the bottom starts from the top too; one of a setup whose
    // start the job refuses, from fresh blocks.
    let copy = doc.duplicate_setup(&bottom).unwrap();
    assert_eq!(doc.setup(&copy).unwrap().starts_from, Some(top.clone()));
    doc.setup_mut(&other).unwrap().starts_from = Some(top.clone());
    assert!(
        doc.job
            .check_starts(doc.setup_index(&other).unwrap())
            .is_err()
    );
    let copy = doc.duplicate_setup(&other).unwrap();
    assert_eq!(doc.setup(&copy).unwrap().starts_from, None);
    assert_eq!(doc.setup_defaults(&bottom).unwrap().starts_from, None);

    // Undone and redone.
    doc.setup_mut(&other).unwrap().starts_from = None;
    doc.checkpoint();
    doc.setup_mut(&side).unwrap().starts_from = Some(bottom.clone());
    doc.checkpoint();
    doc.undo();
    assert_eq!(doc.setup(&side).unwrap().starts_from, None);
    doc.redo();
    assert_eq!(doc.setup(&side).unwrap().starts_from, Some(bottom));
}

/// A job file whose setups start from each other round a loop opens, as a
/// file with any other setup the job refuses does, and each setup round it
/// says why it cannot be generated, where the panel and the tree say it.
#[test]
fn a_job_with_a_loop_opens_and_says_why() {
    let (doc, top, bottom) = two_sided_plate();
    let mut job = doc.job.clone();
    job.setups[0].starts_from = Some(bottom.clone());
    let dir = std::env::temp_dir().join(format!("camcraft-starts-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("loop.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();
    let opened = camcraft_session::open_job(&path).unwrap();
    let doc = Document::opened(1, Some(path), opened.job);
    let _ = std::fs::remove_dir_all(&dir);
    let said = format!(
        "setup '{top}' starts from '{bottom}', which starts from '{top}': they start from each \
         other round a loop, so none of them has material to start from; start one of them \
         from fresh blocks"
    );
    assert_eq!(doc.cannot_generate(&top, None), Some(said));
    assert!(
        doc.cannot_generate(&bottom, None)
            .is_some_and(|why| why.contains("round a loop")),
        "{:?}",
        doc.cannot_generate(&bottom, None)
    );
    // Nothing is waited for: it cannot run, and says so.
    assert_eq!(doc.waits_for_start(&bottom, None), None);
    assert!(doc.wanting_runs().is_empty());
}

/// A bottom that starts from a top with no operation turned on does not wait
/// for it without end, as if the top were still to be generated: it cannot
/// be generated, and says why, in the words a headless run refuses it with;
/// the tree says the top has nothing to generate. The top itself can still
/// be generated. With an operation of the top turned on again, the bottom
/// waits for it as before.
#[test]
fn a_start_with_nothing_to_generate_says_so() {
    let (mut doc, top, bottom) = two_sided_plate();
    let ops = doc.setup(&top).unwrap().operations.len();
    for op in &mut doc.setup_mut(&top).unwrap().operations {
        op.enabled = false;
    }
    let said = format!(
        "setup '{bottom}' starts from what setup '{top}' left, but '{top}' has nothing to \
         generate, as none of its operations is turned on, so there is nothing to start from; \
         turn one of them on, or start '{bottom}' from fresh blocks"
    );
    assert_eq!(doc.cannot_generate(&bottom, None), Some(said));
    assert_eq!(
        doc.waits_for_start(&bottom, None),
        None,
        "nothing to wait for"
    );
    assert!(!doc.waits(&bottom, None));
    assert!(doc.start_run(&bottom, mine().as_deref()).is_none());
    assert_eq!(doc.starts_from_nothing(&bottom), Some(top.clone()));
    assert_eq!(
        nothing_to_generate(&top),
        format!("'{top}' has nothing to generate")
    );
    assert_eq!(doc.starts_from_nothing(&top), None);
    assert_eq!(doc.cannot_generate(&top, None), None);
    assert!(doc.wanting_runs().is_empty());

    doc.setup_mut(&top).unwrap().operations[ops - 1].enabled = true;
    assert_eq!(doc.cannot_generate(&bottom, None), None);
    assert_eq!(doc.starts_from_nothing(&bottom), None);
    assert_eq!(
        doc.waits_for_start(&bottom, None),
        Some((top.clone(), Status::NotRun))
    );
    assert_eq!(doc.wanting_runs(), vec![(top, mine())]);
}

/// The bottom is not started while the top is generated, and says what it
/// waits for; asked for meanwhile, it is generated once the top is.
#[test]
fn the_bottom_waits_while_the_top_is_generated() {
    let (mut doc, top, bottom) = two_sided_plate();
    assert_eq!(doc.wanting_runs(), vec![(top.clone(), mine())]);
    assert_eq!(
        doc.waits_for_start(&bottom, None),
        Some((top.clone(), Status::NotRun))
    );
    let (seq, request) = doc.start_run(&top, mine().as_deref()).unwrap();
    assert_eq!(doc.status(&top), Status::Running);
    assert!(doc.wanting_runs().is_empty(), "the bottom waits");
    assert_eq!(
        doc.waits_for_start(&bottom, None),
        Some((top.clone(), Status::Running))
    );
    assert_eq!(
        waiting_for(&top, Status::Running),
        format!("for '{top}', which it starts from: it is generating")
    );
    assert!(
        doc.start_run(&bottom, mine().as_deref()).is_none(),
        "not started"
    );
    assert_eq!(doc.status(&bottom), Status::NotRun);
    doc.generate_after(&bottom, mine().as_deref());
    assert!(doc.waited_runs().is_empty(), "still waiting");

    let Reply::Ran(ran) = execute(request, &mut |_| {}) else {
        panic!("no run");
    };
    doc.finished(seq, *ran);
    assert_eq!(doc.waits_for_start(&bottom, None), None);
    assert_eq!(doc.waited_runs(), vec![(bottom.clone(), mine())]);
    assert_eq!(doc.wanting_runs(), vec![(bottom, mine())]);
}

/// Both generated, the bottom from what the top left. Editing the top puts
/// both out of date (the top's one operation changed, its run is gone): the top is made again first, the bottom, still drawn,
/// waits for it, and is then made again from what it leaves now, keeping
/// nothing of its run before. Editing the bottom's second operation remakes
/// the bottom alone, its first operation put back as it was: the start it
/// is kept on is the very one it started from before.
#[test]
fn editing_the_top_remakes_the_bottom_and_not_the_other_way() {
    let (mut doc, top, bottom) = two_sided_plate();
    generate(&mut doc, &top);
    assert_eq!(doc.wanting_runs(), vec![(bottom.clone(), mine())]);
    generate(&mut doc, &bottom);
    assert!(doc.wanting_runs().is_empty());
    let first = ran(&doc, &bottom);
    assert_eq!(first.result.started_from, std::slice::from_ref(&top));
    let volume = |ran: &camcraft_session::Ran| ran.result.keyframes[0].unpack().unwrap().volume();
    assert!(
        volume(&first) < volume(&ran(&doc, &top)),
        "it starts from what the top left, not a fresh block: {} against {}",
        volume(&first),
        volume(&ran(&doc, &top))
    );

    doc.job.setups[0].operations[0].passes.stepover = 1.5;
    doc.invalidate_changed_operations();
    doc.stop_changed_runs();
    // The top's one operation changed: its run is forgotten. The bottom's
    // stands drawn, out of date.
    assert_eq!(doc.status(&top), Status::NotRun);
    assert_eq!(doc.status(&bottom), Status::Stale);
    assert!(doc.setups[&bottom].ran.is_some(), "drawn, out of date");
    assert_eq!(
        doc.waits_for_start(&bottom, None),
        Some((top.clone(), Status::NotRun))
    );
    assert_eq!(doc.wanting_runs(), vec![(top.clone(), mine())]);
    generate(&mut doc, &top);
    assert_eq!(doc.wanting_runs(), vec![(bottom.clone(), mine())]);
    let plans = doc.plans(1, None);
    assert!(
        plans.iter().all(|p| !matches!(p, Plan::Keep(_))),
        "{plans:?}"
    );
    generate(&mut doc, &bottom);
    let again = ran(&doc, &bottom);
    assert_eq!(again.result.started_from, std::slice::from_ref(&top));

    // The bottom's second operation edited: the bottom alone.
    doc.job.setups[1].operations[1].passes.stepover = 1.0;
    doc.invalidate_changed_operations();
    assert!(matches!(
        doc.status(&top),
        Status::Verified | Status::Warnings | Status::Refused
    ));
    assert_eq!(doc.status(&bottom), Status::Stale);
    assert_eq!(doc.waits_for_start(&bottom, None), None);
    assert_eq!(doc.wanting_runs(), vec![(bottom.clone(), mine())]);
    let plans = doc.plans(1, None);
    assert!(matches!(plans[0], Plan::Keep(_)), "{plans:?}");
    generate(&mut doc, &bottom);
    let kept = ran(&doc, &bottom);
    assert!(
        Arc::ptr_eq(&kept.result.keyframes[1], &again.result.keyframes[1]),
        "the first operation's material put back, not cut again"
    );
}

/// A top that did not pass its checks: the bottom starts from it all the
/// same, runs and can be played back, but fails CC116, and is refused as
/// any setup that did not pass is: not posted by itself, nor without asking.
#[test]
fn a_top_that_failed_fails_the_bottom_with_cc116() {
    let (mut doc, top, bottom) = two_sided_plate();
    generate(&mut doc, &top);
    let made = doc.setups.get_mut(&top).unwrap().ran.as_mut().unwrap();
    let group = made
        .ran
        .checks
        .groups
        .iter_mut()
        .find(|g| g.op.is_none())
        .unwrap();
    group.findings.insert(
        0,
        Finding {
            level: CheckLevel::Fail,
            code: "CC101",
            message: "a failure made for the test".into(),
            detail: String::new(),
            at_move: None,
        },
    );
    assert_eq!(doc.status(&top), Status::Refused);
    assert_eq!(doc.waits_for_start(&bottom, None), None, "not waited for");
    assert_eq!(doc.wanting_runs(), vec![(bottom.clone(), mine())]);
    generate(&mut doc, &bottom);
    assert_eq!(doc.status(&bottom), Status::Refused);
    let made = ran(&doc, &bottom);
    assert!(made.finished);
    assert!(made.result.operations.iter().all(|o| !o.path.is_empty()));
    let cc116: Vec<String> = made
        .checks
        .failures()
        .filter(|(_, f)| f.code == "CC116")
        .map(|(_, f)| f.message.clone())
        .collect();
    assert_eq!(
        cc116,
        [format!(
            "starts from what '{top}' left, which did not pass its checks: do not run this \
             program"
        )]
    );
    assert!(matches!(
        camcraft_session::gate(&made, false),
        Err(SessionError::Refused)
    ));
    let setup = doc.setup(&bottom).unwrap();
    assert!(camcraft_core::run::replay::Replay::new(&doc.job, setup, &made.result).is_ok());
}

/// Removing the top starts the bottom from fresh blocks, says so, and the
/// bottom is made again from them; renaming it is followed, and the bottom
/// waits for the top under its new name.
#[test]
fn removing_or_renaming_the_top_is_followed() {
    let (mut doc, top, bottom) = two_sided_plate();
    generate(&mut doc, &top);
    generate(&mut doc, &bottom);

    doc.rename_setup(&top, "upper").unwrap();
    assert_eq!(
        doc.setup(&bottom).unwrap().starts_from.as_deref(),
        Some("upper")
    );
    assert_eq!(doc.status(&bottom), Status::Stale);
    assert_eq!(
        doc.waits_for_start(&bottom, None),
        Some(("upper".to_string(), Status::Stale))
    );
    assert_eq!(doc.wanting_runs(), vec![("upper".to_string(), mine())]);

    doc.remove_setup("upper");
    assert_eq!(doc.setup(&bottom).unwrap().starts_from, None);
    assert!(
        doc.log
            .iter()
            .any(|(_, l)| l.contains("starts from fresh blocks now")),
        "{:?}",
        doc.log
    );
    assert_eq!(doc.status(&bottom), Status::Stale);
    assert_eq!(doc.waits_for_start(&bottom, None), None);
    assert_eq!(doc.wanting_runs(), vec![(bottom.clone(), mine())]);
    generate(&mut doc, &bottom);
    assert!(ran(&doc, &bottom).result.started_from.is_empty());
}

/// The two-sided fixture's bottom setup played back as the app plays it: the
/// replay made from its run as the app holds it, and the material of the
/// app's own playback thread, stand at each position, forward and back, as
/// the run's keyframe there with the moves up to it swept in (what
/// `Replay::stock_at`, the core's own yardstick, does; it is the core's
/// test's alone). Its first frame is what the top left, with what the top
/// cut lying beneath it, not a fresh block.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_bottom_plays_back_from_what_the_top_left() {
    use camcraft_core::run::replay::{Live, Position, ReplaySource};
    use std::time::{Duration, Instant};

    use crate::stock::live::{Goal, LiveStock};

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jobs/two-sides.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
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
    generate(&mut doc, "top");
    generate(&mut doc, "bottom");

    let held = doc.setups["bottom"].ran.as_ref().unwrap();
    let result = &held.ran.result;
    assert_eq!(result.started_from, ["top"]);
    let first = result.keyframes[0].unpack().unwrap();
    assert!(first.under().is_some(), "what the top cut lies beneath");
    let fresh = ran(&doc, "top").result.keyframes[0].unpack().unwrap();
    assert!(fresh.under().is_none());
    assert!(
        first.volume() < fresh.volume(),
        "{} against a fresh block's {}",
        first.volume(),
        fresh.volume()
    );

    let setup = held
        .job
        .setups
        .iter()
        .find(|s| s.name == result.setup)
        .unwrap();
    let replay = ReplaySource::new(&held.job, setup, result)
        .unwrap()
        .replay();
    let truth = |at: Position| {
        let mut stock = result.keyframes[at.op].unpack().unwrap();
        replay.advance(&mut stock, at.op, 0, at.moves);
        stock
    };
    let n = |op: usize| replay.moves_in(op);
    let positions = [
        Position { op: 0, moves: 0 },
        Position {
            op: 1,
            moves: n(1) / 3,
        },
        Position {
            op: 2,
            moves: n(2) / 2,
        },
        Position { op: 3, moves: n(3) },
        Position {
            op: 1,
            moves: n(1) / 2,
        },
        Position {
            op: 0,
            moves: n(0) / 2,
        },
        Position { op: 0, moves: 0 },
    ];

    // The material as playback recovers it.
    let mut live = Live::new(&replay, 256 << 20).unwrap();
    assert!(*live.stock() == first, "it starts from the carried start");
    for at in positions {
        while !live.seek(&replay, at, 0.0, 1 << 20).1 {}
        assert!(*live.stock() == truth(at), "at {at:?}");
    }

    // The app's own playback thread: the tops it draws.
    let ctx = eframe::egui::Context::default();
    let mut shown = LiveStock::start(&ctx, held).unwrap();
    for at in positions {
        shown.seek(Goal { at, fraction: 0.0 });
        let deadline = Instant::now() + Duration::from_secs(120);
        while !shown.caught_up() {
            assert!(Instant::now() < deadline, "playback never got to {at:?}");
            std::thread::sleep(Duration::from_millis(10));
            shown.poll();
        }
        let (_, image, _) = shown.shown().unwrap();
        let image = image.lock().unwrap();
        let stock = truth(at);
        let floor = camcraft_geom::heightmap::narrow(stock.floor());
        let tops: Vec<f32> = stock
            .top()
            .data()
            .iter()
            .map(|h| if h.is_finite() { *h } else { floor })
            .collect();
        assert!(image.heights == tops, "at {at:?}");
    }
}

/// The machine a new job's NC program is on, by name, as a run is for it.
fn mine() -> Option<String> {
    Some(super::NEW_MACHINE.to_string())
}
