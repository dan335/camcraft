use std::path::{Path, PathBuf};

use camcraft_toolpath::control::Control;

use super::*;
use crate::document::Document;

/// The example, cutting the small fixture, its setup `top` (roughing, then
/// finishing) generated, and its folder.
fn generated() -> (Document, PathBuf) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft"))
        .unwrap()
        .replace("sled_base.step", "hinge_jig.step");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    let operations = doc.job.setups[0].operations.len();
    let seq = doc.started("top", Control::new(operations), &[]);
    let ran = crate::test_jobs::run_setup_zero(&doc.job, &dir);
    let scene = crate::from_run::scene_of(
        &doc.job,
        &doc.job.setups[0],
        doc.job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    doc.finished(seq, Ok((ran, scene)));
    (doc, dir)
}

/// `doc`'s setup `top` posted as the worker posts it for the tab: asked
/// once, and not again while its run and its job are as they were.
fn posted(doc: &mut Document, dir: &Path) {
    let job = doc.job.clone();
    let state = doc.setups.get_mut("top").unwrap();
    assert!(Program::wanted(state, &job));
    Program::ask(state, job.clone());
    assert!(!Program::wanted(state, &job), "asked once");
    let ran = state.ran.as_ref().unwrap();
    let listing = camcraft_session::listing(&job, &job.setups[0], &ran.ran, dir).unwrap();
    let (asking, _) = state.program.asked().unwrap();
    Program::posted(state, asking, Ok(Rows::of(listing)));
    let mut edited = job;
    edited.tolerance *= 2.0;
    assert!(
        Program::wanted(state, &edited),
        "asked again of another job"
    );
}

/// Every row whose line does a move.
fn moving(rows: &Rows) -> Vec<(usize, Source)> {
    (0..rows.len())
        .filter_map(|r| Some((r, rows.source(r)?)))
        .collect()
}

/// A line clicked puts the playhead at the end of the move it does, stopped,
/// and stays lit there: the playhead's move is the line's, but for an
/// operation's first move, which ends no segment and puts it at the
/// operation's start. Any line, every operation's, in order.
#[test]
fn a_line_clicked_puts_the_playhead_on_its_move() {
    let (mut doc, dir) = generated();
    posted(&mut doc, &dir);
    let state = doc.setups.get_mut("top").unwrap();
    let rows = state.program.rows().unwrap().clone();
    let lines = moving(&rows);
    assert!(lines.len() > 100, "{} lines move", lines.len());
    let ops: Vec<u32> = {
        let mut o: Vec<u32> = lines.iter().map(|(_, s)| s.op).collect();
        o.dedup();
        o
    };
    assert_eq!(ops, [0, 1], "each operation's lines, in order");
    let scene = state.ran.as_ref().unwrap().scene.clone();
    for &(row, source) in &lines {
        state.view.transport.playing = true;
        Program::click(state, row);
        assert!(!state.view.transport.playing, "stopped");
        let at = state.view.at;
        let op = &scene.ops[source.op as usize];
        let k = source.last as usize;
        assert_eq!(at, Playhead::at(op.first + k), "row {row}: {source}");
        assert_eq!(Program::lit_row(state), Some(row), "row {row} lit");
        if k > 0 {
            assert_eq!(
                playhead_move(&scene, at),
                Some((source.op as usize, k, None)),
                "row {row}: the playhead stands at the end of its move"
            );
        }
    }
    // A line that moves nothing is lit, and leaves the playhead.
    let still = (0..rows.len()).find(|&r| rows.source(r).is_none()).unwrap();
    let before = state.view.at;
    Program::click(state, still);
    assert_eq!(state.view.at, before);
    assert_eq!(Program::lit_row(state), Some(still));
}

/// Wherever the playhead is, the line lit is the one the machine is on: in
/// the middle of a move, a line that does it; at a move's end, the last line
/// that does it; where no line does it, as for a move too short to write,
/// the last line before it.
#[test]
fn the_playhead_lights_the_line_its_move_is_on() {
    let (mut doc, dir) = generated();
    posted(&mut doc, &dir);
    let state = doc.setups.get_mut("top").unwrap();
    let rows = state.program.rows().unwrap().clone();
    let scene = state.ran.as_ref().unwrap().scene.clone();
    let doing = |op: usize, k: usize| moving(&rows).into_iter().filter(move |(_, s)| s.has(op, k));
    let step = (scene.segments.len() / 400).max(1);
    for shown in (0..scene.segments.len()).step_by(step) {
        for fraction in [0.0, 0.5] {
            state.view.at = Playhead { shown, fraction };
            let Some((op, k, along)) = playhead_move(&scene, state.view.at) else {
                continue;
            };
            let lit = Program::lit_row(state).unwrap();
            let source = rows.source(lit).unwrap();
            let all: Vec<usize> = doing(op, k).map(|(r, _)| r).collect();
            if all.is_empty() {
                // The last line before it.
                assert!(
                    (source.op as usize, source.first as usize) < (op, k),
                    "{shown}: {source} for move {k} of {op}"
                );
                assert!(
                    moving(&rows)
                        .iter()
                        .all(|(r, s)| *r <= lit || (s.op as usize, s.first as usize) > (op, k))
                );
            } else {
                assert!(
                    all.contains(&lit),
                    "{shown} {fraction}: row {lit}, not {all:?}"
                );
                if along.is_none() {
                    assert_eq!(Some(&lit), all.last(), "at its end, its last line");
                }
            }
        }
    }
    // Playing, the lit line follows; clicked, the line clicked is lit while
    // the playhead stays where it put it.
    state.program.clicked = Some((3, Playhead::at(1)));
    state.view.at = Playhead::at(2);
    assert_ne!(Program::lit_row(state), Some(3));
}

/// Draw the tab for `state` in a window 900 by 400, `tree` selected, a few
/// frames.
fn draw(ctx: &egui::Context, state: &mut SetupState, tree: Option<usize>) {
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| show(ui, state, tree));
        out.textures_delta.clear();
    }
}

/// Selecting an operation in the tree scrolls the tab to its first line;
/// the playhead moved elsewhere brings its line into sight; and its move is
/// what the view lights, while the tab is shown.
#[test]
fn selecting_an_operation_scrolls_to_its_first_line() {
    let (mut doc, dir) = generated();
    posted(&mut doc, &dir);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let state = doc.setups.get_mut("top").unwrap();
    draw(&ctx, state, None);
    let rows = state.program.rows().unwrap().clone();
    let first = rows.first_of(1).unwrap();
    assert_eq!(rows.source(first).unwrap().op, 1);
    assert!(moving(&rows).iter().all(|(r, s)| s.op != 1 || *r >= first));
    assert!(
        !state.program.seen.contains(&first),
        "not in sight at first"
    );
    // Selected as the tree selects it, the playhead moved to its end in the
    // same frame: its first line, not its last.
    let scene = state.ran.as_ref().unwrap().scene.clone();
    let op = &scene.ops[1];
    state.view.at = Playhead::at(op.first + op.count);
    draw(&ctx, state, Some(1));
    assert!(
        state.program.seen.contains(&first),
        "{:?}",
        state.program.seen
    );

    // The playhead moved elsewhere, half way through roughing: its line in
    // sight.
    state.view.at = Playhead::at(scene.ops[0].first + scene.ops[0].count / 2);
    draw(&ctx, state, Some(1));
    let lit = Program::lit_row(state).unwrap();
    assert!(
        state.program.seen.contains(&lit),
        "{lit} {:?}",
        state.program.seen
    );

    // Lit in the view only while the tab is shown.
    assert!(Program::lit_move(state).is_none());
    state.program.set_shown(true);
    let (_, h) = Program::lit_move(state).unwrap();
    assert!(!h.lines.is_empty() && h.markers.len() == 1);
}

/// What is searched for is found in any case, a row a line it is on; and
/// nothing for nothing.
#[test]
fn a_search_finds_its_lines() {
    let (mut doc, dir) = generated();
    posted(&mut doc, &dir);
    let rows = doc.setups["top"].program.rows().unwrap().clone();
    let m3 = rows.find("m3");
    assert!(!m3.is_empty());
    assert_eq!(m3, rows.find("M3"));
    assert!(m3.iter().all(|&r| rows.text(r).unwrap().0.contains("M3")));
    assert!(rows.find("").is_empty());
    assert!(rows.find("no such words").is_empty());
}

/// What is searched for while the program is being posted again is looked for
/// once it is, not said to be missing from it.
#[cfg(feature = "ui-snapshots")]
#[test]
fn a_search_waits_for_the_program() {
    use egui_kittest::kittest::Queryable as _;
    let (mut doc, dir) = generated();
    let job = doc.job.clone();
    let state = doc.setups.get_mut("top").unwrap();
    Program::ask(state, job.clone());
    let (asking, _) = state.program.asked().unwrap();
    state.program.search = "G0".into();
    let mut h = egui_kittest::Harness::builder().build_ui_state(
        |ui, p: &mut Program| search_bar(ui, p, None),
        std::mem::take(&mut state.program),
    );
    h.run_steps(2);
    assert!(h.query_by_label("Not found").is_none());

    let state = doc.setups.get_mut("top").unwrap();
    std::mem::swap(&mut state.program, h.state_mut());
    let ran = state.ran.as_ref().unwrap();
    let listing = camcraft_session::listing(&job, &job.setups[0], &ran.ran, &dir).unwrap();
    Program::posted(state, asking, Ok(Rows::of(listing)));
    std::mem::swap(&mut state.program, h.state_mut());
    h.run_steps(2);
    assert!(h.query_by_label("Not found").is_none());
    assert!(!h.state().found.1.is_empty(), "never looked for");
}

/// Asked for again before it was posted, the answers coming in the other
/// order: the later one is shown.
#[test]
fn the_program_shown_is_the_last_asked_for() {
    let (mut doc, _) = generated();
    let mut job = doc.job.clone();
    let state = doc.setups.get_mut("top").unwrap();
    Program::ask(state, job.clone());
    let (first, _) = state.program.asked().unwrap();
    job.tolerance *= 2.0;
    Program::ask(state, job);
    let (second, _) = state.program.asked().unwrap();
    Program::posted(state, second, Err("second".into()));
    Program::posted(state, first, Err("first".into()));
    assert!(matches!(&state.program.posted, Some(Err(e)) if e == "second"));
}
