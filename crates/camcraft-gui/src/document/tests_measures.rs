//! A model's measures for its panel: asked for only while its panel shows,
//! worked out once on the worker's thread, kept with the model as loaded,
//! and asked for again only when it is loaded again.

use super::tests::with_plate;
use super::*;
use crate::worker::{Reply, Request, execute};

/// Measures `model` as the worker does.
fn measure(model: Arc<Model>) {
    let reply = execute(Request::Measure { model }, &mut |_| {});
    assert!(matches!(reply, Reply::Measured), "{reply:?}");
}

/// The model whose panel shows is measured once, off the window's thread,
/// and its panel says it is being measured until then; then it shows the
/// rows the command line logs, in the job's unit. Another selection asks
/// for nothing.
#[test]
fn the_model_shown_is_measured_once_off_the_window() {
    let (mut doc, _) = with_plate();
    assert_eq!(doc.measures_wanted().map(|(n, ..)| n), None, "not shown");
    doc.select(Selection::Model("p".into()));
    assert_eq!(doc.measures_of("p"), Some(ModelMeasures::Measuring));
    let (name, key, model) = doc.measures_wanted().unwrap();
    assert_eq!(name, "p");
    doc.measuring(&name, key.clone());
    assert!(doc.measures_wanted().is_none(), "asked for once");
    assert_eq!(doc.measures_of("p"), Some(ModelMeasures::Measuring));

    measure(Arc::clone(&model));
    doc.measured(&name, &key, false);
    let Some(ModelMeasures::Rows(rows)) = doc.measures_of("p") else {
        panic!("{:?}", doc.measures_of("p"));
    };
    let lines: Vec<String> = rows
        .iter()
        .map(camcraft_session::MeasureRow::line)
        .collect();
    assert_eq!(lines, model.measure_lines(LengthUnit::Mm));
    assert!(
        lines.iter().any(|l| l.starts_with("Smallest hole: ")),
        "{lines:#?}"
    );
    assert!(doc.measures_wanted().is_none(), "kept with the model");

    // In the job's unit.
    doc.job.unit = LengthUnit::Inch;
    let Some(ModelMeasures::Rows(rows)) = doc.measures_of("p") else {
        panic!("measured");
    };
    assert!(
        rows.iter()
            .any(|r| r.label == "Lowest point" && r.value.ends_with(" in below the top")),
        "{rows:#?}"
    );
}

/// A worker that stops without an answer is said on the panel and not asked
/// again; the model loaded again, turned or scaled, is measured afresh.
#[test]
fn a_lost_measure_waits_for_the_model_loaded_again() {
    let (mut doc, _) = with_plate();
    doc.select(Selection::Model("p".into()));
    let (name, key, model) = doc.measures_wanted().unwrap();
    doc.measuring(&name, key.clone());
    doc.measured(&name, &key, true);
    assert_eq!(doc.measures_of("p"), Some(ModelMeasures::Lost));
    assert!(doc.measures_wanted().is_none(), "not asked again");

    // Turned: loaded again as another key, its measures not worked out.
    doc.job.models[0].rotation = [90.0, 0.0, 0.0];
    let turned = ModelKey::of(&doc.dir(), &doc.job.models[0], doc.job.tolerance);
    let again = Arc::new(
        model
            .placed(&camcraft_core::job::Transform::default())
            .unwrap(),
    );
    let bvh = Arc::new(MeshBvh::new(again.mesh()));
    doc.models.insert(
        "p".into(),
        ModelSlot::Ready(turned.clone(), Arc::clone(&again), bvh),
    );
    assert_eq!(doc.measures_of("p"), Some(ModelMeasures::Measuring));
    let (_, now, wanted) = doc.measures_wanted().unwrap();
    assert_eq!(now, turned);
    assert!(Arc::ptr_eq(&wanted, &again));

    // An answer for the model as it was is not taken for it.
    doc.measuring("p", turned.clone());
    doc.measured("p", &key, true);
    assert_eq!(doc.measures_of("p"), Some(ModelMeasures::Measuring));
}

/// A model not loaded shows no measures, and asks for none.
#[test]
fn a_model_not_loaded_has_no_measures() {
    let (mut doc, _) = with_plate();
    doc.models.remove("p");
    doc.select(Selection::Model("p".into()));
    assert_eq!(doc.measures_of("p"), None);
    assert!(doc.measures_wanted().is_none());
}
