//! Simulate, one switch for the job, and what takes the view into the
//! simulation and out of it ([decision 0093], stage 2): a rule a test.
//!
//! [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md

use eframe::egui;

use super::tests::{quick_example, ran_zero, start};
use super::*;
use crate::playback::{content, transport};
use camcraft_view::scene::Playhead;

/// The example, its setup `top` (roughing, then finishing) generated.
fn generated() -> Document {
    let (mut doc, dir) = quick_example();
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    doc.select(Selection::Setup("top".into()));
    doc
}

/// Where operation `op` of `top`'s run starts, and how many moves it has.
fn span(doc: &Document, op: usize) -> (usize, usize) {
    let o = &doc.setups["top"].ran.as_ref().unwrap().scene.ops[op];
    (o.first, o.count)
}

/// Off, the view shows the setup as designed: the part, the stock's outline
/// and the toolpaths in full, the one selected alone where one is; on, the
/// material and the cutter as far as the playhead, every operation, the
/// toolpaths only when asked for.
#[test]
fn off_the_view_is_as_designed_and_on_it_is_cut_to_the_playhead() {
    let (mut none, _) = quick_example();
    let state = none.setup_state_mut("top");
    assert!(
        !paths_fit(state) && !out_of_date(state),
        "nothing generated, nothing to simulate and nothing to say"
    );
    assert!(!playing_back(state, true));

    let mut doc = generated();
    assert!(!doc.simulating(), "a job opens as designed");
    let whole = doc.setups["top"].ran.as_ref().unwrap().scene.segments.len();
    let state = doc.setups.get_mut("top").unwrap();
    assert_eq!(
        state.view.at,
        Playhead::default(),
        "a first run from its start"
    );
    state.view.at = Playhead::at(3);

    let c = content(state, None, false);
    assert!(c.stock.is_none() && c.view.cutter.is_none());
    assert!(c.view.part && c.view.stock && c.view.roles != 0);
    assert_eq!(
        (c.view.shown, c.view.ops),
        (whole, u128::MAX),
        "all, in full"
    );
    assert_eq!(
        content(state, Some(1), false).view.ops,
        0b10,
        "the one shown"
    );

    assert!(playing_back(state, true));
    let c = content(state, Some(1), true);
    assert_eq!(c.view.shown, 3, "as far as the playhead");
    assert_eq!(
        c.view.ops,
        u128::MAX,
        "every operation, whatever is selected"
    );
    assert!(c.view.cutter.is_some());
    assert!(!c.view.part && c.view.roles == 0, "the material alone");
    state.view.looks.of_mut(Look::Playback).toolpaths = true;
    assert_ne!(content(state, Some(1), true).view.roles, 0);
    assert_eq!(
        content(state, Some(1), false).view.roles,
        content(state, None, false).view.roles,
        "each look keeps what it shows"
    );
}

/// Simulate is the job's: kept as other setups, a model or a layout are
/// shown, not each setup's; switched off, what plays pauses; and a job
/// opened, as it is not saved, starts with it off.
#[test]
fn simulate_is_the_jobs_and_kept_whatever_is_shown() {
    let mut doc = generated();
    doc.simulate(true);
    let second = doc.add_setup();
    for s in [
        Selection::Setup(second.clone()),
        Selection::Model(doc.job.models[0].name.clone()),
        Selection::Layout(doc.job.layouts[0].name.clone()),
        Selection::Job,
        Selection::Operation("top".into(), 0),
    ] {
        doc.select(s.clone());
        assert!(doc.simulating(), "{s:?}");
    }
    doc.setups.get_mut("top").unwrap().view.transport.playing = true;
    doc.simulate(false);
    assert!(!doc.setups["top"].view.transport.playing, "off, it pauses");
    let text = camcraft_session::job_text(&doc.job).unwrap();
    assert!(!text.contains("simulat"), "not saved");
}

/// Simulating, an operation selected: the playhead stays where it is if it
/// stands in that operation, a place found in the cut not lost by clicking
/// its operation; otherwise it goes to the operation's end, paused. The
/// setup selected moves nothing, nor does anything selected with Simulate
/// off.
#[test]
fn an_operation_selected_keeps_a_playhead_in_it_or_takes_it_to_its_end() {
    let mut doc = generated();
    let (rough, rough_n) = span(&doc, 0);
    let (finish, finish_n) = span(&doc, 1);
    doc.simulate(true);

    // In it: it stays.
    let inside = Playhead {
        shown: finish + finish_n / 2,
        fraction: 0.5,
    };
    doc.setups.get_mut("top").unwrap().view.at = inside;
    doc.select(Selection::Operation("top".into(), 1));
    assert_eq!(doc.setups["top"].view.at, inside, "in it, it stays");

    // At the end of roughing, which is in roughing: it stays.
    let end_of_rough = Playhead::at(rough + rough_n);
    doc.setups.get_mut("top").unwrap().view.at = end_of_rough;
    doc.select(Selection::Operation("top".into(), 0));
    assert_eq!(doc.setups["top"].view.at, end_of_rough);

    // Elsewhere: to the end of the one selected, paused.
    doc.setups.get_mut("top").unwrap().view.transport.playing = true;
    doc.select(Selection::Operation("top".into(), 1));
    let view = &doc.setups["top"].view;
    assert_eq!(view.at, Playhead::at(finish + finish_n));
    assert!(!view.transport.playing);

    // The setup selected moves nothing.
    doc.setups.get_mut("top").unwrap().view.at = inside;
    doc.select(Selection::Setup("top".into()));
    assert_eq!(doc.setups["top"].view.at, inside);

    // Off, nothing moves.
    doc.simulate(false);
    doc.select(Selection::Operation("top".into(), 0));
    assert_eq!(doc.setups["top"].view.at, inside);
}

/// The operation the playhead is in, for the tree to mark: that of the move
/// part made, or else of the last made, so an operation's end is in it; at
/// the very start, the first.
#[test]
fn the_playhead_is_in_the_operation_of_the_move_it_stands_on() {
    let mut doc = generated();
    let (finish, finish_n) = span(&doc, 1);
    let mut at = |p| {
        doc.setups.get_mut("top").unwrap().view.at = p;
        doc.playhead_operation("top")
    };
    assert_eq!(at(Playhead::default()), Some(0));
    assert_eq!(at(Playhead::at(finish)), Some(0), "roughing's end");
    assert_eq!(
        at(Playhead {
            shown: finish,
            fraction: 0.25
        }),
        Some(1)
    );
    assert_eq!(at(Playhead::at(finish + finish_n)), Some(1), "the end");
    assert_eq!(doc.playhead_operation("nothing"), None);
}

/// An edit never switches Simulate off. The run cut back to what still
/// stands, its material stays shown and the setup is out of date; when the
/// new run comes the playhead is at the same time as before, as far as the
/// new run goes, paused. An edit that leaves nothing standing shows the
/// setup as designed until the new run, Simulate still on.
#[test]
fn an_edit_keeps_simulate_and_the_new_run_comes_back_to_the_same_time() {
    let (_, dir) = quick_example();
    let mut doc = generated();
    let (finish, finish_n) = span(&doc, 1);
    doc.simulate(true);
    let state = doc.setups.get_mut("top").unwrap();
    state.view.at = Playhead::at(finish + finish_n / 2);
    let time = state.ran.as_ref().unwrap().scene.time_of(state.view.at);

    // Finishing changed: roughing still stands, and is shown.
    doc.job.setups[0].operations[1].passes.feed += 100.0;
    doc.invalidate_changed_operations();
    assert!(doc.simulating());
    let state = &doc.setups["top"];
    assert!(playing_back(state, true), "what still stands is shown");
    assert_eq!(state.view.at, Playhead::at(finish), "as far as it goes");
    assert_eq!(doc.status("top"), Status::Stale);

    // The new run: the same time, paused.
    let seq = start(&mut doc, "top");
    doc.setups.get_mut("top").unwrap().view.transport.playing = true;
    doc.finished(seq, ran_zero(&doc.job, &dir));
    let state = &doc.setups["top"];
    let scene = &state.ran.as_ref().unwrap().scene;
    let now = scene.time_of(state.view.at);
    assert!(
        (now - time.min(scene.total_time())).abs() < 1e-6,
        "{now} s, was {time} s"
    );
    assert!(!state.view.transport.playing);
    assert_eq!(state.view.resume, None, "reached, let go");

    // Roughing changed: nothing stands, the setup as designed until the new
    // run, which comes back to the same time.
    doc.job.setups[0].operations[0].passes.feed += 100.0;
    doc.invalidate_changed_operations();
    assert!(doc.simulating());
    assert!(!playing_back(&doc.setups["top"], true));
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    let state = &doc.setups["top"];
    assert!(playing_back(state, true), "shown again by itself");
    let scene = &state.ran.as_ref().unwrap().scene;
    assert!((scene.time_of(state.view.at) - now.min(scene.total_time())).abs() < 1e-6);
}

/// A finding shown from the analysis takes the playhead to the end of its
/// move, and says which operation to select and where to bring the view in;
/// selected, the operation keeps the playhead there.
#[test]
fn a_finding_gone_to_stands_at_its_move() {
    let mut doc = generated();
    doc.simulate(true);
    let state = doc.setups.get_mut("top").unwrap();
    let segment = 40;
    let at = state.ran.as_ref().unwrap().scene.segments[segment].b;
    let gone = crate::analyze::show_flag(state, segment).unwrap();
    assert_eq!(gone.at, at);
    let op = state.ran.as_ref().unwrap().scene.segments[segment].op as usize;
    assert_eq!(gone.op, op, "the operation the move is in, to select");
    // The place in its surroundings: some tool diameters round it.
    assert!(gone.around >= 25.0, "{}", gone.around);
    assert_eq!(state.view.at, Playhead::at(segment + 1));
    doc.select(Selection::Operation("top".into(), gone.op));
    assert_eq!(doc.setups["top"].view.at, Playhead::at(segment + 1));
}

/// Another setup selected while simulating has its own playhead, paused;
/// the one left waits where it was.
#[test]
fn another_setup_has_its_own_playhead_paused() {
    let mut doc = generated();
    doc.simulate(true);
    let first = doc.setups.get_mut("top").unwrap();
    first.view.at = Playhead::at(9);
    first.view.transport.playing = true;
    // Added, it is selected.
    let second = doc.add_setup();
    assert_eq!(doc.shown_setup(), Some(second.as_str()));
    let other = doc.setup_state_mut(&second);
    assert_eq!(other.view.at, Playhead::default());
    assert!(!other.view.transport.playing);
    assert!(!playing_back(other, true), "not generated: as designed");
    assert_eq!(doc.status(&second), Status::NotRun);
    let top = &doc.setups["top"].view;
    assert_eq!((top.at, top.transport.playing), (Playhead::at(9), false));
}

/// A key pressed in a frame of `ctx`, for job `doc`'s keys.
fn press(ctx: &egui::Context, doc: &mut Document, key: egui::Key) {
    let input = egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| transport::keys(ui.ctx(), doc));
    // Nothing is drawn: what it would upload is let go.
    out.textures_delta.clear();
}

/// M switches Simulate; Space plays and pauses, switching Simulate on first
/// where it was off. Neither switches it on where nothing generated is shown.
#[test]
fn m_switches_simulate_and_space_plays() {
    let ctx = egui::Context::default();
    let mut doc = generated();
    press(&ctx, &mut doc, egui::Key::M);
    assert!(doc.simulating());
    press(&ctx, &mut doc, egui::Key::M);
    assert!(!doc.simulating());

    press(&ctx, &mut doc, egui::Key::Space);
    assert!(doc.simulating(), "Space switches it on");
    assert!(doc.setups["top"].view.transport.playing, "and plays");
    press(&ctx, &mut doc, egui::Key::Space);
    assert!(!doc.setups["top"].view.transport.playing, "and pauses");
    assert!(doc.simulating());

    // A model shown: M still switches it off, but not on again.
    doc.select(Selection::Model(doc.job.models[0].name.clone()));
    press(&ctx, &mut doc, egui::Key::M);
    assert!(!doc.simulating());
    press(&ctx, &mut doc, egui::Key::M);
    assert!(!doc.simulating(), "a model has nothing to simulate");
    press(&ctx, &mut doc, egui::Key::Space);
    assert!(!doc.simulating(), "nor does Space switch it on");
}

/// Simulate can be switched on only where it would show a cut: the setup
/// shown generated, its run laid out as the setup is now. Nothing generated,
/// or a model or a layout shown, it can't; once on, it can always be
/// switched off.
#[test]
fn simulate_can_be_switched_on_only_with_a_run_to_show() {
    let (mut none, _) = quick_example();
    none.select(Selection::Setup("top".into()));
    assert!(!none.can_simulate(), "nothing generated");

    let mut doc = generated();
    assert!(doc.can_simulate(), "generated");
    for s in [
        Selection::Model(doc.job.models[0].name.clone()),
        Selection::Layout(doc.job.layouts[0].name.clone()),
    ] {
        doc.select(s.clone());
        assert!(!doc.can_simulate(), "{s:?} has no run");
    }
    doc.select(Selection::Setup("top".into()));
    doc.simulate(true);
    doc.select(Selection::Model(doc.job.models[0].name.clone()));
    assert!(doc.can_simulate(), "on, it can be switched off");
}

/// An operation left out of the toolpaths is the same one wherever in the
/// order it goes.
#[test]
fn a_hidden_operation_stays_hidden_where_it_is_moved_to() {
    let mut doc = generated();
    let state = doc.setups.get_mut("top").unwrap();
    let name = state.ran.as_ref().unwrap().scene.ops[1].name.clone();
    state.view.hidden.insert(name);
    assert_eq!(content(state, None, true).view.ops, !0b10);
    state.ran.as_mut().unwrap().scene.ops.swap(0, 1);
    assert_eq!(content(state, None, true).view.ops, !0b01);

    // Renamed, in the run that stands and in the next, which names it anew.
    doc.rename_operation("top", 1, "last").unwrap();
    let state = doc.setups.get_mut("top").unwrap();
    assert_eq!(content(state, None, true).view.ops, !0b01);
    state.ran.as_mut().unwrap().scene.ops[0].name = "last".into();
    assert_eq!(content(state, None, true).view.ops, !0b01);
}
