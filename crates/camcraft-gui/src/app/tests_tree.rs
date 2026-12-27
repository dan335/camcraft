//! The tree's mark of the operation the playhead is in, run on the whole
//! app: it follows the playhead while Simulate is on and the setup is shown,
//! goes with either, and playing never changes the selection.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::App;
use super::tests_job::settle;
use crate::browser::PLAYHEAD_HERE;
use crate::document::Selection;
use camcraft_view::scene::Playhead;

/// The rail jig open, its setup `top` (roughing, then finishing) selected,
/// generated and simulated.
fn rail_jig() -> Harness<'static, App> {
    let dir = std::env::temp_dir()
        .join("camcraft-tree")
        .join("playhead-mark");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|cc| App::new(cc));
    h.state_mut().generate_by_itself_for_snapshot(false);
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    let ctx = h.ctx.clone();
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().docs[0].select(Selection::Setup("top".into()));
    h.run_steps(3);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.run_steps(3);
    h
}

/// The rows the playhead's mark is on, by the number its operation's name
/// starts with: none, or one.
fn marked(h: &Harness<'_, App>) -> Vec<usize> {
    let marks: Vec<egui::Rect> = h
        .query_all_by_label(PLAYHEAD_HERE)
        .map(|n| n.rect())
        .collect();
    marks
        .iter()
        .filter_map(|m| {
            h.query_all_by(|n| {
                n.role() == egui::accesskit::Role::Button
                    && n.label()
                        .is_some_and(|l| l.starts_with("1. ") || l.starts_with("2. "))
            })
            .find(|n| {
                (n.rect().center().y - m.center().y).abs() < 4.0 && n.rect().left() > m.left()
            })
            .and_then(|n| n.accesskit_node().label()?.split('.').next()?.parse().ok())
        })
        .collect()
}

/// Stand the setup's playhead at move `at`, as the timeline does.
fn stand(h: &mut Harness<'_, App>, at: usize) {
    let doc = &mut h.state_mut().docs[0];
    doc.setups.get_mut("top").unwrap().view.at = Playhead::at(at);
    h.run_steps(3);
}

#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_playhead_is_marked_in_its_operation() {
    let mut h = rail_jig();
    assert!(h.state().docs[0].simulating());
    let moves = {
        let state = &h.state().docs[0].setups["top"];
        state.ran.as_ref().unwrap().scene.segments.len()
    };
    assert!(moves > 0, "nothing generated");

    stand(&mut h, 0);
    assert_eq!(h.state().docs[0].playhead_operation("top"), Some(0));
    assert_eq!(marked(&h), [1], "at the start");
    stand(&mut h, moves);
    assert_eq!(h.state().docs[0].playhead_operation("top"), Some(1));
    assert_eq!(marked(&h), [2], "at the end");
    assert_eq!(
        h.state().docs[0].selection,
        Selection::Setup("top".into()),
        "the playhead moved the selection"
    );

    h.state_mut().docs[0].simulate(false);
    h.run_steps(3);
    assert!(marked(&h).is_empty(), "Simulate off");

    h.state_mut().docs[0].simulate(true);
    h.state_mut().docs[0].select(Selection::Model("sled_base".into()));
    h.run_steps(3);
    assert!(marked(&h).is_empty(), "a model shown");
    h.state_mut().docs[0].select(Selection::Setup("top".into()));
    h.run_steps(3);
    assert_eq!(marked(&h), [2], "the setup shown again");
}
