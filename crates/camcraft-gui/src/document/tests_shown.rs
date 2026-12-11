//! What the view shows, kept, and the one way to select ([decision 0093]).
//!
//! [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md

use super::*;
use crate::document::with_plate;
use crate::view::camera::Camera;

/// The plate's job with a second setup, `second`, holding its layout too,
/// with an operation in each.
fn two_setups() -> (Document, String, String) {
    let (mut doc, first) = with_plate();
    let second = doc.add_setup();
    doc.job.setups[1].places = doc.job.setups[0].places.clone();
    for s in [first.clone(), second.clone()] {
        doc.add_operation(
            &s,
            camcraft_core::job::StrategySpec::Parallel { angle: 0.0 },
        );
        doc.add_operation(
            &s,
            camcraft_core::job::StrategySpec::Parallel { angle: 0.0 },
        );
    }
    doc.select(Selection::Setup(first.clone()));
    (doc, first, second)
}

/// A thing with a shape selected is shown: a setup, an operation (its
/// setup, that operation in it), a layout (a stock or a part its layout), a
/// model. Anything else selected leaves the view as it was.
#[test]
fn selecting_a_thing_with_a_shape_shows_it_and_anything_else_leaves_the_view() {
    let (mut doc, first, second) = two_setups();
    doc.select(Selection::Operation(second.clone(), 1));
    assert_eq!(doc.showing(), Some(Showing::Setup(second.clone())));
    assert_eq!(doc.shown_operation(&second), Some(1));
    assert_eq!(doc.shown_operation(&first), None);
    assert_eq!(doc.active.as_deref(), Some(second.as_str()));

    for other in [
        Selection::Job,
        Selection::Variables,
        Selection::Models,
        Selection::Layouts,
        Selection::Setups,
        Selection::Outputs,
        Selection::Output(doc.job.outputs[0].name.clone()),
    ] {
        doc.select(other.clone());
        assert_eq!(
            doc.showing(),
            Some(Showing::Setup(second.clone())),
            "{other:?}"
        );
        assert_eq!(doc.shown_operation(&second), Some(1), "{other:?}");
    }

    doc.select(Selection::Part("Layout 1".into(), "p".into()));
    assert_eq!(doc.showing(), Some(Showing::Layout("Layout 1".into())));
    assert_eq!(doc.shown_setup(), None);
    assert_eq!(
        doc.active.as_deref(),
        Some(second.as_str()),
        "the setup in hand is the one shown last"
    );
    doc.select(Selection::Job);
    assert_eq!(doc.showing(), Some(Showing::Layout("Layout 1".into())));
    doc.select(Selection::Model("p".into()));
    assert_eq!(doc.showing(), Some(Showing::Model("p".into())));
    doc.select(Selection::Setup(first.clone()));
    assert_eq!(doc.showing(), Some(Showing::Setup(first.clone())));
    assert_eq!(doc.shown_operation(&first), None);
}

/// The caption names what is shown, an operation by its place and name,
/// and selects it again.
#[test]
fn the_caption_names_what_is_shown() {
    let (mut doc, first, _) = two_setups();
    let name = doc.job.setups[0].operations[1].name.clone();
    doc.select(Selection::Operation(first.clone(), 1));
    doc.select(Selection::Job);
    let (text, again) = doc.shown_caption().unwrap();
    assert_eq!(text, format!("Setup {first} \u{203a} 2. {name}"));
    assert_eq!(again, Selection::Operation(first.clone(), 1));
    doc.select(again);
    assert_eq!(doc.selection, Selection::Operation(first, 1));

    doc.select(Selection::Stock("Layout 1".into(), "Stock 1".into()));
    assert_eq!(
        doc.shown_caption(),
        Some((
            "Layout Layout 1".into(),
            Selection::Layout("Layout 1".into())
        ))
    );
    doc.select(Selection::Model("p".into()));
    assert_eq!(
        doc.shown_caption(),
        Some(("Model p".into(), Selection::Model("p".into())))
    );
}

/// An operation duplicated, moved or removed from another setup's menu, and
/// models added from a setup's panel, select through the one way, so the
/// view shows the setup the panel is of.
#[test]
fn every_edit_that_selects_shows_what_it_selects() {
    let (mut doc, first, second) = two_setups();
    assert_eq!(doc.shown_setup(), Some(first.as_str()));
    doc.duplicate_operation(&second, 0);
    assert_eq!(doc.selection, Selection::Operation(second.clone(), 1));
    assert_eq!(doc.shown_setup(), Some(second.as_str()));
    assert_eq!(doc.shown_operation(&second), Some(1));

    doc.select(Selection::Setup(first.clone()));
    doc.move_operation(&second, 0, 1);
    assert_eq!(doc.shown_setup(), Some(second.as_str()));
    assert_eq!(doc.shown_operation(&second), Some(1));

    doc.select(Selection::Setup(first.clone()));
    doc.remove_operation(&second, 0);
    assert_eq!(doc.selection, Selection::Setup(second.clone()));
    assert_eq!(doc.shown_setup(), Some(second.as_str()));

    doc.select(Selection::Model("p".into()));
    doc.include_models(&first, &["p".to_string()]);
    assert_eq!(doc.shown_setup(), Some(first.as_str()));

    // An operation shown, moved within its setup by dragging: the one shown
    // follows it.
    doc.select(Selection::Operation(first.clone(), 0));
    doc.select(Selection::Job);
    doc.reorder_operation(&first, 0, 1);
    assert_eq!(doc.shown_operation(&first), Some(1));
}

/// A choice in the tree put off while a field is typed in puts back the
/// view with the selection, and is made after through the one way.
#[test]
fn a_choice_put_off_puts_back_the_view_too() {
    let (mut doc, first, second) = two_setups();
    let was = doc.chosen();
    doc.select(Selection::Operation(second.clone(), 0));
    doc.put_back(was);
    assert_eq!(doc.selection, Selection::Setup(first.clone()));
    assert_eq!(doc.shown_setup(), Some(first.as_str()));
    assert_eq!(doc.active.as_deref(), Some(first.as_str()));
}

/// A setup left, for a layout, a model or another setup, is paused, not
/// played unseen; shown again, it is where it was left, Simulate kept.
#[test]
fn a_setup_left_is_paused_and_shown_again_where_it_was() {
    let (mut doc, first, second) = two_setups();
    doc.simulate(true);
    let state = doc.setups.entry(first.clone()).or_default();
    state.view.at = crate::view::scene::Playhead::at(7);
    state.view.transport.playing = true;
    for away in [
        Selection::Model("p".into()),
        Selection::Layout("Layout 1".into()),
        Selection::Setup(second.clone()),
    ] {
        doc.setups.get_mut(&first).unwrap().view.transport.playing = true;
        doc.select(Selection::Setup(first.clone()));
        doc.select(away.clone());
        let view = &doc.setups[&first].view;
        assert!(!view.transport.playing, "{away:?}");
        assert!(doc.simulating(), "{away:?}");
        assert_eq!(view.at, crate::view::scene::Playhead::at(7), "{away:?}");
    }
    // Something with no shape selected leaves it playing: it is still shown.
    doc.select(Selection::Setup(first.clone()));
    doc.setups.get_mut(&first).unwrap().view.transport.playing = true;
    doc.select(Selection::Job);
    assert!(doc.setups[&first].view.transport.playing);
}

/// A model added from a file becomes a part of the layout in hand, which is
/// selected, so the view shows it where it stands; in a job with no layout,
/// the setup made for it is. A box added selects the model, whose panel has
/// its size.
#[test]
fn a_model_added_selects_the_part_it_became() {
    let file = |name: &str| ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: name.into(),
        path: format!("{name}.stl"),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
    };
    let (mut doc, setup) = with_plate();
    doc.select(Selection::Setup(setup.clone()));
    doc.job.models.push(file("q"));
    let taken = doc.take_in(&["q".to_string()]);
    doc.select_taken_in(taken, "q");
    assert_eq!(
        doc.selection,
        Selection::Part("Layout 1".into(), "q".into())
    );
    assert_eq!(doc.showing(), Some(Showing::Layout("Layout 1".into())));

    let mut bare = Document::opened(2, None, camcraft_core::job::Job::default());
    bare.job.models.push(file("q"));
    let taken = bare.take_in(&["q".to_string()]);
    bare.select_taken_in(taken, "q");
    let made = bare.job.setups[0].name.clone();
    assert!(bare.job.layouts[0].holds("q"));
    assert_eq!(bare.selection, Selection::Setup(made.clone()));
    assert_eq!(bare.showing(), Some(Showing::Setup(made)));

    doc.select(Selection::Setup(setup));
    let b = doc.add_box();
    assert!(doc.job.layouts[0].holds(&b));
    assert_eq!(doc.selection, Selection::Model(b.clone()));
    assert_eq!(doc.showing(), Some(Showing::Model(b)));
}

/// What is shown gone, the setup in hand is shown; an operation shown gone,
/// its setup.
#[test]
fn what_is_shown_gone_the_setup_in_hand_is() {
    let (mut doc, first, _) = two_setups();
    doc.select(Selection::Model("p".into()));
    doc.select(Selection::Job);
    doc.remove_model("p");
    doc.tidy_selection();
    assert_eq!(doc.showing(), Some(Showing::Setup(first.clone())));

    doc.select(Selection::Operation(first.clone(), 1));
    doc.select(Selection::Job);
    doc.job.setups[0].operations.truncate(1);
    doc.tidy_selection();
    assert_eq!(doc.shown_operation(&first), None);
    assert_eq!(doc.showing(), Some(Showing::Setup(first)));
}

/// A layout or a model shown again is looked at as it was left: its camera
/// is kept while something else is shown.
#[test]
fn a_layout_or_a_model_keeps_its_camera() {
    let (mut doc, first, _) = two_setups();
    crate::document::load_all(&mut doc);
    doc.select(Selection::Model("p".into()));
    doc.refresh_alone();
    let camera = Camera::framing(glam::Vec3::ZERO, glam::Vec3::splat(3.0), 1.5);
    doc.view_of_mut(&Showing::Model("p".into())).unwrap().camera = Some(camera);
    doc.select(Selection::Layout("Layout 1".into()));
    doc.refresh_alone();
    doc.select(Selection::Setup(first));
    doc.refresh_alone();
    assert!(doc.alone.is_none());
    assert_eq!(
        doc.view_of_mut(&Showing::Model("p".into())).unwrap().camera,
        Some(camera),
        "kept while hidden"
    );
    doc.select(Selection::Model("p".into()));
    doc.refresh_alone();
    assert_eq!(doc.shown_state().unwrap().view.camera, Some(camera));
}
