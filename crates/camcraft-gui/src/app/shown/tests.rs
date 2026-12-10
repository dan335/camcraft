//! What the view shows, on the whole app, a frame at a time
//! ([decision 0093]): a "go there" selects its operation and brings the view
//! in on the move once the view shows its setup; the caption selects what
//! is shown; a setup changed while hidden is fitted again when shown again.
//!
//! [decision 0093]: ../../../../../docs/decisions/0093-what-is-shown.md

use camcraft_core::job::{FixedBox, Place, StockSpec, StrategySpec};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use glam::DVec3;

use crate::app::App;
use crate::document::{Selection, Showing};
use crate::playback::GoneTo;

/// The app with the plate's job open, its setup with two operations, the
/// setup selected and shown, nothing generated.
fn app() -> (Harness<'static, App>, String) {
    let dir = std::env::temp_dir().join("camcraft-shown-tests");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|cc| App::new(cc));
    h.state_mut().generate_by_itself_for_snapshot(false);
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    let (mut doc, setup) = crate::document::with_plate();
    for _ in 0..2 {
        doc.add_operation(&setup, StrategySpec::Parallel { angle: 0.0 });
    }
    doc.select(Selection::Setup(setup.clone()));
    doc.asked_missing = true;
    doc.checkpoint();
    let app = h.state_mut();
    app.docs.push(doc);
    app.active = 0;
    h.run_steps(4);
    (h, setup)
}

/// A "go there" with a model shown: the operation the move is in is
/// selected, the view shows its setup, and once it does, the view is
/// brought in on the move, in the setup's coordinates.
#[test]
fn a_go_there_selects_its_operation_and_brings_the_view_there() {
    let (mut h, setup) = app();
    h.state_mut()
        .select_for_snapshot(Selection::Model("p".into()));
    h.run_steps(3);
    let id = h.state_mut().doc_for_snapshot().unwrap().id;
    let at = DVec3::new(3.0, -2.0, 1.0);
    let ctx = h.ctx.clone();
    h.state_mut().gone_to(
        &ctx,
        id,
        setup.clone(),
        GoneTo {
            op: 1,
            at,
            around: 25.0,
        },
    );
    h.run_steps(3);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.selection, Selection::Operation(setup.clone(), 1));
    assert_eq!(doc.showing(), Some(Showing::Setup(setup)));
    let target = h.state().camera_for_snapshot().target;
    assert!(
        (target - at.as_vec3()).length() < 1e-3,
        "brought in on the move: {target:?}"
    );
    assert!(h.state().focus.is_none(), "done once");
}

/// The caption names the operation shown while the job is selected, and a
/// click on it selects the operation again.
#[test]
fn the_caption_selects_what_is_shown() {
    let (mut h, setup) = app();
    h.state_mut()
        .select_for_snapshot(Selection::Operation(setup.clone(), 1));
    h.run_steps(2);
    h.state_mut().select_for_snapshot(Selection::Job);
    h.run_steps(3);
    let (text, _) = h
        .state_mut()
        .doc_for_snapshot()
        .unwrap()
        .shown_caption()
        .unwrap();
    assert!(
        text.starts_with(&format!("Setup {setup} \u{203a} 2. ")),
        "{text}"
    );
    h.get_by_label(&text).click();
    h.run_steps(3);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.selection, Selection::Operation(setup, 1));
}

/// A setup shown again keeps the camera it was left with, unless what it
/// shows changed meanwhile: then it is to be fitted again, from the angle it
/// was left at, on the next frame drawn. The harness has no GPU, so nothing
/// is drawn and the fitting itself is seen in the pictures
/// (`ui_snapshots::what_is_shown`); here, that it is asked for.
#[test]
fn a_setup_changed_while_hidden_is_fitted_again() {
    let (mut h, setup) = app();
    h.run_steps(4);
    let kept = h.state().camera_for_snapshot();

    // Away and back with nothing changed: the same camera.
    h.state_mut()
        .select_for_snapshot(Selection::Model("p".into()));
    h.run_steps(4);
    h.state_mut()
        .select_for_snapshot(Selection::Setup(setup.clone()));
    h.run_steps(4);
    assert_eq!(h.state().camera_for_snapshot(), kept, "as it was left");
    assert!(!h.state().viewport.fits_again(), "nothing changed");

    // Away, its block made much larger from the layout's panel, and back.
    h.state_mut()
        .select_for_snapshot(Selection::Layout("Layout 1".into()));
    h.run_steps(4);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.layouts[0].stocks[0].spec = StockSpec::FixedBox(FixedBox {
        size: [400.0, 300.0, 60.0],
        models: Vec::new(),
        place: [
            Place::Center {},
            Place::Center {},
            Place::Max { offset: 0.0 },
        ],
    });
    h.run_steps(4);
    h.state_mut().select_for_snapshot(Selection::Setup(setup));
    h.run_steps(4);
    assert!(
        h.state().viewport.fits_again(),
        "to be fitted again to the larger block"
    );
}
