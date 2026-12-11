//! What a model standing at two places of one setup is refused, said where
//! it is set ([decision 0091]): a work zero picked on it, at the work zero
//! and on the setup's panel; a Morph's curves picked on it, on the
//! operation's panel; drawn headless as the app draws them.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use camcraft_core::job::{FeatureRef, Origin, PointRef, Snap, StrategySpec};
use camcraft_session::library::follow::Libraries;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::*;
use crate::document::{Document, Selection, load_all, with_plate};
use crate::picking::Picking;
use crate::ui::measure::Measure;

/// No tools nor machines: these tests are not about them.
fn no_machines() -> Libraries<'static> {
    static NONE: std::collections::BTreeMap<String, camcraft_core::job::Machine> =
        std::collections::BTreeMap::new();
    Libraries {
        tools: None,
        machines: Some(&NONE),
        system_machines: &[],
    }
}

/// The plate job, its one layout stood at two places of its setup, whose
/// name is returned.
fn at_two_places() -> (Document, String) {
    let (mut doc, setup) = with_plate();
    load_all(&mut doc);
    assert!(
        doc.add_place(&setup).is_some(),
        "the plate's block measured"
    );
    load_all(&mut doc);
    (doc, setup)
}

/// The panel of what `doc` has selected, with the picks the view shows of
/// its setup, as the app draws it: the picker made ready from the setup laid
/// out, as each frame of the app does.
fn panel(doc: Document) -> Harness<'static, (Document, Picking)> {
    let mut fonts = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 1600.0))
        .build_ui_state(
            move |ui, (doc, picking): &mut (Document, Picking)| {
                if !fonts {
                    crate::ui::theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                doc.work_out_expressions();
                if let Some(s) = doc.active.clone() {
                    doc.refresh_ready(&s);
                }
                picking.refresh(Some(doc), Measure::Metric);
                let picks = ViewPicks {
                    armed: None,
                    shown: picking.shown(doc.id),
                };
                show(
                    ui,
                    doc,
                    Measure::Metric,
                    picks,
                    &no_machines(),
                    crate::properties::Open::default(),
                );
            },
            (doc, Picking::default()),
        );
    h.run();
    h.run();
    h.run();
    h
}

/// A work zero picked on a model the setup stands at two places is no one
/// place: the work zero's row says so in the pick's own words, and the
/// setup's panel why it cannot be generated, naming the places.
#[test]
fn a_work_zero_on_a_model_at_two_places_is_refused_where_it_is_set() {
    let (mut doc, setup) = at_two_places();
    // Something to generate, so what is refused is the work zero.
    doc.add_operation(&setup, StrategySpec::named("parallel").unwrap())
        .unwrap();
    doc.job.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "p".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    doc.select(Selection::Setup(setup.clone()));
    doc.active = Some(setup.clone());
    let why = doc.cannot_generate(&setup, None).expect("refused");
    assert!(
        why.contains("the setup's places stand 2 copies of"),
        "{why}"
    );
    let mut h = panel(doc);
    // The work zero is on the Position tab.
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 1usize));
    h.run();
    h.run();
    assert!(
        h.query_by_label(&why).is_some(),
        "the setup's panel says: {why}"
    );
    let (doc, picking) = h.state();
    let at_zero = picking
        .shown(doc.id)
        .and_then(|s| s.origin.clone())
        .expect("the work zero's row is worked out");
    let at_zero = at_zero.expect_err("no one place");
    assert!(at_zero.contains("'p', which stands 2 times"), "{at_zero}");
    assert!(
        h.query_by_label(&at_zero).is_some(),
        "the work zero's row says: {at_zero}"
    );
}

/// A Morph whose curves are picked on a model the setup stands at two
/// places cannot morph across copies: its operation's panel says so.
#[test]
fn a_morph_on_a_model_at_two_places_is_refused_on_its_operation() {
    let (mut doc, setup) = at_two_places();
    let op = doc
        .add_operation(&setup, StrategySpec::named("morph").unwrap())
        .unwrap();
    doc.job.setups[0].operations[op].selection.edges = vec![FeatureRef {
        model: "p".into(),
        index: 0,
        at: [0.0; 3],
    }];
    doc.select(Selection::Operation(setup.clone(), op));
    doc.active = Some(setup.clone());
    let why = doc.cannot_generate(&setup, Some(op)).expect("refused");
    assert!(
        why.contains("Morph cannot yet morph across copies"),
        "{why}"
    );
    assert!(
        why.contains("the setup's places stand 2 copies of"),
        "{why}"
    );
    let h = panel(doc);
    assert!(
        h.query_by_label(&why).is_some(),
        "the operation's panel says: {why}"
    );
}

/// Whether the panel shows `text`, a label's or a link's.
fn says(h: &Harness<'_, (Document, Picking)>, text: &str) -> bool {
    h.query_all_by(|n| n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text))
        .next()
        .is_some()
}

/// The setup's panel on its Models tab, the setup of `doc` selected.
fn on_models(mut doc: Document, setup: &str) -> Harness<'static, (Document, Picking)> {
    doc.select(Selection::Setup(setup.to_string()));
    doc.active = Some(setup.to_string());
    let mut h = panel(doc);
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 0usize));
    h.run_steps(2);
    h
}

/// The Layout row above the tabs is the place's own setting: a layout
/// chosen there is the one its place holds, and undoing takes it back as
/// one step.
#[test]
fn the_layout_row_changes_the_place_and_undoes_as_one() {
    let (mut doc, setup) = with_plate();
    load_all(&mut doc);
    let first = doc.job.layouts[0].name.clone();
    let second = doc.add_layout();
    doc.checkpoint();
    let before = doc.job.clone();
    let mut h = on_models(doc, &setup);
    // On the Models tab, the Layout row's chooser is the only one.
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some(first.as_str())
    })
    .click();
    h.run_steps(2);
    h.get_by_label(&second).click();
    h.run_steps(3);
    let (doc, _) = h.state_mut();
    assert_eq!(doc.job.setups[0].places[0].layout, second);
    doc.checkpoint();
    assert!(doc.undo().is_some(), "something to undo");
    assert_eq!(doc.job, before, "one undo takes it all back");
}

/// Holding several places, the row says what they hold, and is a way to
/// the Position tab, where each is chosen.
#[test]
fn several_places_say_what_they_hold_and_lead_to_position() {
    let (doc, setup) = at_two_places();
    let layout = doc.job.layouts[0].name.clone();
    let mut h = on_models(doc, &setup);
    let text = format!("2 places: {layout} ×2");
    assert!(says(&h, &text), "the row says: {text}");
    assert!(!says(&h, "Add place"), "on the Models tab");
    // A link, to a screen reader a label that is clicked.
    h.query_all_by(|n| {
        n.role() == egui::accesskit::Role::Label && n.value().as_deref() == Some(text.as_str())
    })
    .next()
    .unwrap()
    .click();
    h.run_steps(3);
    assert!(says(&h, "Add place"), "the Position tab is open");
}

/// Holding no layout, the row says none and chooses one, as the Position
/// tab does; the Models tab does not say it again.
#[test]
fn a_setup_holding_no_layout_chooses_one_in_its_row() {
    let (mut doc, setup) = with_plate();
    load_all(&mut doc);
    let layout = doc.job.layouts[0].name.clone();
    doc.job.setups[0].places.clear();
    let mut h = on_models(doc, &setup);
    assert!(
        !says(&h, "It holds no layout yet: choose one under Position."),
        "said once, in the row"
    );
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("none")
    })
    .click();
    h.run_steps(2);
    h.get_by_label(&layout).click();
    h.run_steps(3);
    let (doc, _) = h.state();
    assert_eq!(doc.job.setups[0].places.len(), 1);
    assert_eq!(doc.job.setups[0].places[0].layout, layout);
}
