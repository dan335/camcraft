//! A setup's fixtures as the app edits them ([decision 0080], stage 6): each
//! edit one step undone and redone by name, the setup laid out and made
//! again, a model fixture following its model, and a fixture stood where
//! the stock is clicked, however the part is turned.
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use super::*;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_job::starting;
use camcraft_job::{FixturePlace, FixtureShape, Origin, StrategySpec, ToolKind, ToolSpec};
use glam::{DVec2, DVec3};

use crate::picking::ray::Target;
use crate::picking::slots::{Slot, apply};
use crate::worker::{Reply, execute};
use camcraft_view::viewport::OutlineKind;

/// The plate of [`with_plate`] finished from above with a 3 mm flat: the
/// job and its setup's name.
fn plate_with_a_cut() -> (Document, String) {
    let (mut doc, setup) = with_plate();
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
        .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    doc.job.setups[0].operations[op].tool = Some("t".into());
    doc.checkpoint();
    (doc, setup)
}

/// Setup `name` generated as the app generates it, as the tests of a
/// setup that starts from another do.
fn generate(doc: &mut Document, name: &str) {
    let machine = doc.shown_machine_of(name);
    doc.refresh_ready(name);
    let Some((seq, request)) = doc.start_run(name, machine.as_deref()) else {
        panic!("{name} cannot start: {:?}", doc.log);
    };
    let Reply::Ran(ran) = execute(crate::test_jobs::coarsely(request), &mut |_| {}) else {
        panic!("no run");
    };
    doc.finished(seq, *ran);
}

/// The machine a new job's NC program is on, by name, as a run is for it.
fn mine() -> Option<String> {
    Some(crate::test_jobs::MACHINE.to_string())
}

/// Setup `name` as made ready now.
fn laid_out(doc: &mut Document, name: &str) -> Arc<camcraft_engine::setup::Prepared> {
    doc.refresh_ready(name);
    let ready = doc.setups[name].ready.as_ref().unwrap();
    match &ready.prepared {
        Ok(p) => p.clone(),
        Err(e) => panic!("{name} not laid out: {e}"),
    }
}

/// The middle of a placed fixture's footprint, seen from above.
fn middle(p: &camcraft_engine::setup::Prepared, i: usize) -> DVec2 {
    let b = p.fixtures[i].mesh.bounds().unwrap();
    ((b.min + b.max) * 0.5).truncate()
}

/// Adding a box and a round post, editing one, copying, renaming and
/// removing are each one step, named with the fixture and the setup, and
/// undone and redone as any other edit. A new box is a 50 by 25 clamp, 25
/// over the stock, its middle on the stock's left side halfway along it; a
/// copy of it stands as far against the right.
#[test]
fn each_edit_is_one_step_named_for_the_fixture() {
    let (mut doc, setup) = with_plate();
    doc.checkpoint();
    let step = |doc: &mut Document| {
        doc.checkpoint();
        doc.undo_name().unwrap()
    };

    assert_eq!(
        doc.add_fixture(&setup, &NewFixture::Box).as_deref(),
        Some("clamp")
    );
    assert_eq!(
        step(&mut doc),
        format!("add fixture clamp to setup {setup}")
    );
    let f = &doc.setup(&setup).unwrap().fixtures[0];
    let FixtureShape::Box {
        size,
        angle,
        x,
        y,
        top,
        ..
    } = &f.shape
    else {
        panic!("a box: {f:?}");
    };
    assert_eq!(*size, starting::CLAMP_BOX.mm);
    assert_eq!(*angle, 0.0);
    assert_eq!(*x, FixturePlace::Min { offset: 0.0 });
    assert_eq!(*y, FixturePlace::Center {});
    assert_eq!(top.offset, starting::CLAMP_ABOVE.mm);
    assert_eq!(f.clearance, camcraft_job::FIXTURE_CLEARANCE);
    // The job takes it as it is.
    doc.job.check_fixtures(0).unwrap();

    assert_eq!(
        doc.add_fixture(&setup, &NewFixture::Cylinder).as_deref(),
        Some("clamp 2")
    );
    assert_eq!(
        step(&mut doc),
        format!("add fixture clamp 2 to setup {setup}")
    );

    doc.setup_mut(&setup).unwrap().fixtures[0].clearance = 8.0;
    assert_eq!(
        step(&mut doc),
        format!("clearance of fixture clamp of setup {setup}")
    );

    assert_eq!(
        doc.duplicate_fixture(&setup, "clamp").as_deref(),
        Some("clamp copy")
    );
    assert_eq!(
        step(&mut doc),
        format!("add fixture clamp copy to setup {setup}")
    );
    let names: Vec<&str> = doc
        .setup(&setup)
        .unwrap()
        .fixtures
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["clamp", "clamp copy", "clamp 2"],
        "after its original"
    );
    let copy = &doc.setup(&setup).unwrap().fixtures[1];
    assert!(
        matches!(copy.shape, FixtureShape::Box { x: FixturePlace::Max { offset }, .. } if offset == 0.0),
        "against the other side: {copy:?}"
    );
    assert_eq!(copy.clearance, 8.0);

    doc.rename_fixture(&setup, "clamp", "left clamp").unwrap();
    assert_eq!(
        step(&mut doc),
        format!("rename fixture clamp to left clamp of setup {setup}")
    );
    assert!(
        doc.rename_fixture(&setup, "left clamp", "clamp 2").is_err(),
        "two of a setup's fixtures share no name"
    );

    doc.remove_fixture(&setup, "clamp 2");
    assert_eq!(
        step(&mut doc),
        format!("delete fixture clamp 2 of setup {setup}")
    );
    assert_eq!(doc.setup(&setup).unwrap().fixtures.len(), 2);

    // Back, a step at a time, to none; and forward again.
    doc.undo();
    assert_eq!(doc.setup(&setup).unwrap().fixtures.len(), 3);
    doc.undo();
    assert_eq!(doc.setup(&setup).unwrap().fixtures[0].name, "clamp");
    doc.undo();
    doc.undo();
    assert_eq!(doc.setup(&setup).unwrap().fixtures[0].clearance, 5.0);
    doc.undo();
    doc.undo();
    assert!(doc.setup(&setup).unwrap().fixtures.is_empty());
    assert_eq!(doc.selection, Selection::Setup(setup.clone()));
    for _ in 0..6 {
        doc.redo();
    }
    let names: Vec<&str> = doc
        .setup(&setup)
        .unwrap()
        .fixtures
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(names, ["left clamp", "clamp copy"]);
}

/// A fixture added puts the setup's run out of date, is laid out and drawn
/// with its clearance round it, and is in the run made again; one changed
/// or removed does the same.
#[test]
fn a_changed_fixture_remakes_the_setup() {
    let (mut doc, setup) = plate_with_a_cut();
    generate(&mut doc, &setup);
    assert!(matches!(
        doc.status(&setup),
        Status::Verified | Status::Warnings | Status::Refused
    ));
    assert!(doc.wanting_runs().is_empty());

    doc.add_fixture(&setup, &NewFixture::Box);
    doc.invalidate_changed_operations();
    doc.stop_changed_runs();
    assert!(
        !matches!(
            doc.status(&setup),
            Status::Verified | Status::Warnings | Status::Refused
        ),
        "{:?}",
        doc.status(&setup)
    );
    assert_eq!(doc.wanting_runs(), vec![(setup.clone(), mine())]);
    let p = laid_out(&mut doc, &setup);
    assert_eq!(p.fixtures.len(), 1);
    let clear = doc.setups[&setup]
        .ready
        .as_ref()
        .unwrap()
        .outline
        .iter()
        .filter(|o| o.kind == OutlineKind::Fixture)
        .count();
    assert!(clear > 4, "its clearance drawn round it: {clear} lines");
    // Its middle on the stock's left side, halfway along it, 25 over it.
    let b = p.stock_bounds();
    let at = middle(&p, 0);
    assert!(
        (at - DVec2::new(b.min.x, (b.min.y + b.max.y) * 0.5)).length() < 1e-9,
        "{at}"
    );
    let top = p.fixtures[0].mesh.bounds().unwrap().max.z;
    assert!(
        (top - (b.max.z + starting::CLAMP_ABOVE.mm)).abs() < 1e-9,
        "{top}"
    );

    generate(&mut doc, &setup);
    let ran = &doc.setups[&setup].ran.as_ref().unwrap().ran;
    assert_eq!(ran.prepared.fixtures.len(), 1);
    assert!(doc.wanting_runs().is_empty());

    doc.setup_mut(&setup).unwrap().fixtures[0].clearance = 2.0;
    doc.invalidate_changed_operations();
    assert_eq!(doc.wanting_runs(), vec![(setup.clone(), mine())]);
    generate(&mut doc, &setup);
    doc.remove_fixture(&setup, "clamp");
    doc.invalidate_changed_operations();
    assert_eq!(doc.wanting_runs(), vec![(setup.clone(), mine())]);
    assert!(laid_out(&mut doc, &setup).fixtures.is_empty());
}

/// A second model, "v", loaded as the plate is, for a fixture to be.
fn with_a_vise(doc: &mut Document) {
    let mut def = doc.job.models[0].clone();
    def.name = "v".into();
    def.path = "v.stl".into();
    let ModelSlot::Ready(_, model, bvh) = &doc.models["p"] else {
        panic!("the plate is loaded");
    };
    let (model, bvh) = (model.clone(), bvh.clone());
    let key = ModelKey::of(&doc.dir(), &def, doc.job.tolerance);
    doc.models
        .insert("v".into(), ModelSlot::Ready(key, model, bvh));
    doc.job.models.push(def);
    doc.checkpoint();
}

/// Every model the job takes as a fixture is offered, the setup's own
/// part's too, since a fixture stands where it says, apart from any part.
/// One added follows its model through a rename, which the log says,
/// and goes with it when it is removed, which the log says too; undone, it
/// is back.
#[test]
fn a_model_fixture_goes_with_its_model() {
    let (mut doc, setup) = with_plate();
    with_a_vise(&mut doc);
    assert_eq!(doc.fixture_models(&setup), ["p", "v"]);
    assert_eq!(
        doc.add_fixture(&setup, &NewFixture::Model("v".into()))
            .as_deref(),
        Some("v")
    );
    // Beside the part, where a vise's jaw would be.
    let FixtureShape::Model { transform, .. } =
        &mut doc.setup_mut(&setup).unwrap().fixtures[0].shape
    else {
        panic!("a model fixture");
    };
    transform.position = [60.0, 0.0, 0.0];
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().unwrap(),
        format!("add fixture v to setup {setup}")
    );
    assert_eq!(laid_out(&mut doc, &setup).fixtures.len(), 1);

    doc.rename_model("v", "vise").unwrap();
    assert_eq!(doc.setup(&setup).unwrap().fixtures[0].model(), Some("vise"));
    let said = &doc.log.last().unwrap().1;
    assert!(
        said.contains(&format!("fixture 'v' of setup '{setup}'")),
        "{said}"
    );
    assert_eq!(doc.fixture_models(&setup), ["p", "vise"]);

    doc.checkpoint();
    doc.remove_model("vise");
    assert!(doc.setup(&setup).unwrap().fixtures.is_empty());
    let said = &doc.log.last().unwrap().1;
    assert!(said.contains("Fixture 'v'"), "{said}");
    doc.undo();
    assert_eq!(doc.setup(&setup).unwrap().fixtures[0].model(), Some("vise"));
}

/// A click on the stock stands a box's middle where it was clicked, kept
/// from the stock's nearer side and rounded to a millimetre: with the part
/// as modelled, turned over, and stood on its side. Moving the work zero
/// moves the stock and the fixture with it, as one, in the setup's frame.
#[test]
fn a_pick_stands_the_fixture_where_clicked() {
    let turns = [
        Orientation::default(),
        Orientation::default().flipped(),
        Orientation {
            z: Axis::PosY,
            x: Axis::PosX,
        },
    ];
    for turn in turns {
        let (mut doc, setup) = with_plate();
        doc.setup_mut(&setup).unwrap().places[0].orientation = turn;
        doc.add_fixture(&setup, &NewFixture::Box);
        doc.checkpoint();
        let p = laid_out(&mut doc, &setup);
        let b = p.stock_bounds();
        let slot = Slot::PlaceFixture {
            setup: setup.clone(),
            fixture: "clamp".into(),
        };
        // Beyond the left side by 7.3 and the back by 4.2: the table
        // beside the stock, whose Y may be its thickness, turned on its side.
        let at = DVec3::new(b.min.x - 7.3, b.max.y + 4.2, b.min.z);
        let target = Target::OnStock {
            at,
            stock: b,
            footprint: Vec::new(),
        };
        assert!(apply(&mut doc, &slot, &target, |_, _| None), "{turn:?}");
        let f = &doc.setup(&setup).unwrap().fixtures[0];
        let FixtureShape::Box { x, y, .. } = f.shape else {
            panic!("a box");
        };
        assert_eq!(x, FixturePlace::Min { offset: 7.0 }, "{turn:?}");
        assert_eq!(y, FixturePlace::Max { offset: 4.0 }, "{turn:?}");
        doc.checkpoint();
        assert_eq!(
            doc.undo_name().unwrap(),
            format!("edit fixture clamp of setup {setup}")
        );
        let p = laid_out(&mut doc, &setup);
        let want = DVec2::new(b.min.x - 7.0, b.max.y + 4.0);
        assert!(
            (middle(&p, 0) - want).length() < 1e-9,
            "{turn:?}: {}",
            middle(&p, 0)
        );

        // The work zero moved: the stock moves in the setup's frame, and
        // the fixture with it.
        doc.setup_mut(&setup).unwrap().origin = Origin::ModelOrigin {
            offset: [5.0, 7.0, 0.0],
        };
        let p = laid_out(&mut doc, &setup);
        let moved = p.stock_bounds();
        assert!(
            (moved.min - b.min).length() > 1.0,
            "{turn:?}: the stock moved"
        );
        let want = DVec2::new(moved.min.x - 7.0, moved.max.y + 4.0);
        assert!(
            (middle(&p, 0) - want).length() < 1e-9,
            "{turn:?}: {}",
            middle(&p, 0)
        );
    }
}

/// Model files added for a setup's fixtures are models of the job, laid in
/// no layout and machined by no setup, each a fixture of the setup standing
/// where its file puts it, the last selected; one undo takes them away.
#[test]
fn model_files_added_for_fixtures_are_fixtures_only() {
    let (mut doc, setup) = with_plate();
    let laid = |doc: &Document| -> usize { doc.job.layouts.iter().map(|l| l.parts.len()).sum() };
    let (parts, fixtures) = (laid(&doc), doc.setup(&setup).unwrap().fixtures.len());
    let files = [
        std::path::PathBuf::from("clamp.stl"),
        std::path::PathBuf::from("vise.stl"),
    ];
    let names = doc.add_models_for(&files, &ModelsFor::Fixtures(setup.clone()));
    assert_eq!(names, ["clamp", "vise"]);
    assert!(names.iter().all(|n| doc.job.model(n).is_some()));
    assert_eq!(laid(&doc), parts, "laid in no layout");
    let s = doc.setup(&setup).unwrap();
    assert!(
        names.iter().all(|n| !s.models.contains(n)),
        "machined by none"
    );
    let made: Vec<(&str, &str)> = s
        .fixtures
        .iter()
        .skip(fixtures)
        .filter_map(|f| match &f.shape {
            FixtureShape::Model { model, transform } => {
                assert_eq!(*transform, camcraft_job::Transform::default());
                Some((f.name.as_str(), model.as_str()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(made, [("clamp", "clamp"), ("vise", "vise")]);
    assert_eq!(
        doc.selection,
        Selection::Fixture(setup.clone(), "vise".into())
    );
    doc.checkpoint();
    doc.undo();
    assert!(doc.job.model("clamp").is_none());
    assert_eq!(doc.setup(&setup).unwrap().fixtures.len(), fixtures);
}
