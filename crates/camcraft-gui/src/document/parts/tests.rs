//! A file's parts added, a whole file split into them, and a face turned up.

use std::path::Path;

use camcraft_geom::topology::{FaceKind, FaceSurface};
use camcraft_session::StepBody;
use glam::DVec3;

use crate::document::{Document, Level, Selection, with_pins, with_plate};

/// A body of `faces` faces named `name`, one millimetre each way.
fn body(name: Option<&str>, faces: usize) -> StepBody {
    StepBody {
        name: name.map(Into::into),
        faces,
        min: DVec3::ZERO,
        max: DVec3::ONE,
    }
}

/// Each part is named by its body's name where it has one that no model
/// has, or else by the file and its number; the models added are the file's
/// bodies in order, each a part of the setup's layout, and a setup that
/// names the parts it machines names them too.
#[test]
fn parts_are_named_by_their_bodies_or_their_file() {
    let (mut doc, _) = with_plate();
    doc.job.setups[0].models = vec!["p".into()];
    let bodies = [
        body(Some("Leg"), 6),
        body(None, 6),
        body(Some("p"), 6),
        body(Some("Leg"), 6),
        body(Some("  "), 6),
    ];
    let file = Path::new("stool.step");
    let names = doc.add_parts(file, &bodies);
    assert_eq!(names, ["Leg", "stool 2", "stool 3", "stool 4", "stool 5"]);
    let added: Vec<_> = doc.job.models[1..]
        .iter()
        .map(|m| (m.name.as_str(), m.body, m.path.as_str()))
        .collect();
    assert_eq!(
        added,
        [
            ("Leg", Some(1), "stool.step"),
            ("stool 2", Some(2), "stool.step"),
            ("stool 3", Some(3), "stool.step"),
            ("stool 4", Some(4), "stool.step"),
            ("stool 5", Some(5), "stool.step"),
        ]
    );
    let parts: Vec<&str> = doc.job.layouts[0].models().collect();
    assert_eq!(
        parts,
        ["p", "Leg", "stool 2", "stool 3", "stool 4", "stool 5"]
    );
    assert_eq!(doc.job.setups[0].models[1..], names);
    // The part it became is selected, shown in its layout (decision 0093).
    assert_eq!(doc.selection, Selection::Part("Layout 1".into(), 1));
    // Asked again, "Leg" is taken: the file's name and the number instead,
    // and one taken too counted on.
    assert_eq!(
        doc.part_names(file, &bodies[..2]),
        ["stool 1", "stool 2 2"].map(String::from)
    );
}

/// A whole file of five bodies splits into five models, each its body, in
/// its place in the layout and in what the setup machines; the job's undo
/// has one step for it, and the log says so. A part, and a file of one body,
/// offer no split.
#[test]
fn a_whole_file_splits_into_its_parts() {
    let mut doc = with_pins("pins", None);
    doc.job.setups[0].models = vec!["pins".into()];
    assert_eq!(doc.splits_into("pins"), 5);
    let names = doc.split_into_parts("pins").unwrap();
    assert_eq!(names, ["Body1", "Body2", "Body3", "Body4", "Body5"]);
    let bodies: Vec<_> = doc.job.models.iter().map(|m| m.body).collect();
    assert_eq!(bodies, [1, 2, 3, 4, 5].map(Some));
    assert_eq!(doc.job.setups[0].models, names);
    let parts: Vec<&str> = doc.job.layouts[0].models().collect();
    assert_eq!(parts, names);
    assert!(!doc.models.contains_key("pins"), "the whole is gone");
    assert_eq!(doc.selection, Selection::Model("Body1".into()));
    assert!(
        doc.log
            .iter()
            .any(|(l, t)| *l == Level::Info && t.contains("into its 5 parts")),
        "{:?}",
        doc.log
    );

    // A whole turned and scaled as its file is read splits into parts turned
    // and scaled the same.
    let mut turned = with_pins("pins", None);
    turned.job.models[0].rotation = [0.0, 90.0, 0.0];
    turned.job.models[0].scale = 0.5;
    turned.split_into_parts("pins").unwrap();
    for m in &turned.job.models {
        assert_eq!((m.rotation, m.scale), ([0.0, 90.0, 0.0], 0.5), "{}", m.name);
    }

    let part = with_pins("pin", Some(2));
    assert_eq!(part.splits_into("pin"), 0, "a part is not split again");
    let (plate, _) = with_plate();
    assert_eq!(plate.splits_into("p"), 0, "an STL has no parts");
}

/// A side of a plate turned up: the side facing -X up is a quarter turn about
/// Y, and the plate stays where it stood, its middle over the same point and
/// its lowest point at the same height. Turned down, the side facing +X goes
/// under, which is the same turn.
#[test]
fn a_side_of_a_plate_turned_up_keeps_its_place() {
    let (mut doc, _) = with_plate();
    let model = doc.models["p"].model().unwrap().clone();
    let topology = model.body.topology();
    let side = |want: DVec3| {
        topology
            .faces()
            .iter()
            .position(|f| {
                matches!(f.kind, FaceKind::Plane { normal, .. } if normal.distance(want) < 1e-9)
            })
            .unwrap() as u32
    };
    let on = |face: u32| {
        let f = &topology.faces()[face as usize];
        let [a, b, c] = model.mesh().triangle(f.triangles[0] as usize).unwrap();
        (a + b + c) / 3.0
    };
    let west = side(DVec3::NEG_X);
    assert!(doc.turn_face_up(("Layout 1", 0), west, on(west), false));
    let t = &doc.job.layouts[0].parts[0].transform;
    assert_eq!(t.rotation, [0.0, 90.0, 0.0]);
    // The plate is [-20, 20] across and [0, 5] high: turned, it is 5 across
    // X and 40 high, standing on what was its west side.
    assert_eq!(t.position, [-2.5, 0.0, 20.0]);
    assert_eq!(t.scale, [1.0; 3]);

    let east = side(DVec3::X);
    let (mut again, _) = with_plate();
    assert!(again.turn_face_up(("Layout 1", 0), east, on(east), true));
    assert_eq!(
        again.job.layouts[0].parts[0].transform,
        doc.job.layouts[0].parts[0].transform
    );
    // Turned so again, nothing changes: no step to undo.
    assert!(!doc.turn_face_up(("Layout 1", 0), west, on(west), false));
}

/// On a model its job reads turned, a face is turned up as the model stands
/// turned, not as its file has it: the plate's top, which the model's
/// quarter turn about X faces towards -Y, comes up, and the side that turn
/// already put up is up already.
#[test]
fn a_face_of_a_turned_model_is_turned_up_as_it_stands() {
    use crate::document::ModelSlot;
    let (mut doc, _) = with_plate();
    let def = &mut doc.job.models[0];
    def.rotation = [90.0, 0.0, 0.0];
    let own = def.matrix();
    let def = def.clone();
    let model = doc.models["p"].model().unwrap().clone();
    let turned = std::sync::Arc::new((*model).clone().read_as(&def).unwrap());
    let bvh = std::sync::Arc::new(camcraft_geom::bvh::MeshBvh::new(turned.mesh()));
    let key = crate::document::ModelKey::of(&doc.dir(), &def, doc.job.tolerance);
    doc.models
        .insert("p".into(), ModelSlot::Ready(key, turned, bvh));
    // Faces found by their sides in the file; clicked where the turned
    // model has them.
    let topology = model.body.topology();
    let facing = |want: DVec3| {
        topology
            .faces()
            .iter()
            .position(|f| {
                matches!(f.kind, FaceKind::Plane { normal, .. } if normal.distance(want) < 1e-9)
            })
            .unwrap() as u32
    };
    let on = |face: u32| {
        let f = &topology.faces()[face as usize];
        let [a, b, c] = model.mesh().triangle(f.triangles[0] as usize).unwrap();
        (a + b + c) / 3.0
    };
    // The file's +Y side is up already.
    let up = facing(DVec3::Y);
    assert!(!doc.turn_face_up(("Layout 1", 0), up, own.transform_point3(on(up)), false));
    // The file's top faces -Y: turned up, the part's turn on top of the
    // model's own takes it to +Z.
    let top = facing(DVec3::Z);
    assert!(doc.turn_face_up(("Layout 1", 0), top, own.transform_point3(on(top)), false));
    let whole = doc.job.layouts[0].parts[0].transform.matrix() * own;
    let now = whole.transform_vector3(DVec3::Z);
    assert!(now.distance(DVec3::Z) < 1e-9, "the top faces {now}");
}

/// A formula of the rotation or the position is replaced, as typing a
/// number would replace it; one of the scale is kept.
#[test]
fn a_turn_replaces_the_formulas_it_sets() {
    let (mut doc, _) = with_plate();
    let kept = &mut doc.job.layouts[0].parts[0].expressions;
    kept.insert("transform.rotation.0".into(), "tilt".into());
    kept.insert("transform.position.2".into(), "lift".into());
    kept.insert("transform.scale.0".into(), "grow".into());
    let model = doc.models["p"].model().unwrap().clone();
    let top = model
        .body
        .topology()
        .faces()
        .iter()
        .position(|f| matches!(f.kind, FaceKind::Plane { normal, .. } if normal.z > 0.999))
        .unwrap() as u32;
    // Its top is up already: no turn, but its formulas are numbers now.
    assert!(doc.turn_face_up(("Layout 1", 0), top, DVec3::new(10.0, 10.0, 5.0), false));
    let kept: Vec<&str> = doc.job.layouts[0].parts[0]
        .expressions
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(kept, ["transform.scale.0"]);
}

/// A turn is one step to undo, written as numbers typed into what it sets
/// are; what was taken before it, a field's value taken as the view was
/// clicked, is a step of its own, undone after it.
#[test]
fn a_turn_is_one_step_after_what_was_taken_before() {
    let (mut doc, _) = with_plate();
    doc.checkpoint();
    let model = doc.models["p"].model().unwrap().clone();
    let topology = model.body.topology();
    let west = topology
        .faces()
        .iter()
        .position(|f| matches!(f.kind, FaceKind::Plane { normal, .. } if normal.x < -0.999))
        .unwrap();
    let f = &topology.faces()[west];
    let [a, b, c] = model.mesh().triangle(f.triangles[0] as usize).unwrap();
    // A value taken, not yet a step, then the turn.
    doc.job.tolerance = 0.05;
    let was = doc.job.layouts[0].parts[0].transform;
    assert!(doc.turn_face_up(("Layout 1", 0), west as u32, (a + b + c) / 3.0, false));
    assert_ne!(doc.job.layouts[0].parts[0].transform, was);
    doc.undo();
    assert_eq!(
        doc.job.layouts[0].parts[0].transform, was,
        "the turn undone alone"
    );
    assert_eq!(doc.job.tolerance, 0.05, "what came before still taken");
    doc.undo();
    assert_eq!(
        doc.job.tolerance,
        Document::untitled(1, camcraft_core::job::LengthUnit::Mm)
            .job
            .tolerance
    );
}

/// A STEP file's flat face turns up by its exact plane, to whole angles; its
/// curved faces are refused in words, and nothing changes.
#[test]
fn a_flat_face_of_a_step_part_turns_up_and_a_round_one_does_not() {
    let mut doc = with_pins("pin", Some(1));
    let model = doc.models["pin"].model().unwrap().clone();
    let faces = model.file.topology().faces();
    let curved = faces
        .iter()
        .position(|f| matches!(f.surface, Some(FaceSurface::Cylinder { .. })))
        .unwrap() as u32;
    let flat = faces
        .iter()
        .enumerate()
        .filter_map(|(k, f)| match f.surface {
            Some(FaceSurface::Plane { normal, .. }) if normal.z.abs() < 0.5 => Some(k as u32),
            _ => None,
        })
        .next()
        .unwrap();
    let before = doc.job.layouts[0].parts[0].clone();
    assert!(!doc.turn_face_up(("Layout 1", 0), curved, DVec3::ZERO, false));
    assert_eq!(doc.job.layouts[0].parts[0], before);
    assert!(
        doc.log
            .last()
            .is_some_and(|(l, t)| *l == Level::Warn && t.contains("curved")),
        "{:?}",
        doc.log
    );
    assert!(doc.turn_face_up(("Layout 1", 0), flat, DVec3::ZERO, false));
    let t = &doc.job.layouts[0].parts[0].transform;
    for a in t.rotation {
        assert_eq!(a, a.round(), "a whole angle: {:?}", t.rotation);
    }
    assert_eq!(t.rotation[2], 0.0, "no turn about Z");
}

/// Face up and Face down on a model under Models set the model's own
/// rotation, in every layout, so the face clicked, where its file has it,
/// points up or down; a corner picked on it becomes its origin, the point
/// picked kept where its file has it. Each is one step to undo, and done
/// again changes nothing.
#[test]
fn a_models_face_turns_it_and_a_corner_picked_is_its_origin() {
    use camcraft_core::job::{OwnOrigin, PointRef, Snap};
    let (mut doc, _) = with_plate();
    let model = doc.models["p"].model().unwrap().clone();
    let topology = model.body.topology();
    let facing = |want: DVec3| {
        topology
            .faces()
            .iter()
            .position(|f| {
                matches!(f.kind, FaceKind::Plane { normal, .. } if normal.distance(want) < 1e-9)
            })
            .unwrap() as u32
    };
    let on = |face: u32| {
        let f = &topology.faces()[face as usize];
        let [a, b, c] = model.mesh().triangle(f.triangles[0] as usize).unwrap();
        (a + b + c) / 3.0
    };
    let side = facing(DVec3::X);
    assert!(doc.turn_model_face_up("p", side, on(side), false));
    let def = doc.job.models[0].clone();
    let now = def.matrix().transform_vector3(DVec3::X);
    assert!(now.distance(DVec3::Z) < 1e-9, "the side faces {now}");
    assert_eq!(doc.job.layouts[0].parts[0].transform, Default::default());
    assert!(!doc.turn_model_face_up("p", side, on(side), false));
    assert!(doc.turn_model_face_up("p", side, on(side), true));
    let now = doc.job.models[0].matrix().transform_vector3(DVec3::X);
    assert!(now.distance(-DVec3::Z) < 1e-9, "the side faces {now}");
    doc.undo();
    assert_eq!(doc.job.models[0], def);

    let corner = topology.vertices()[0].position;
    let point = PointRef {
        model: "p".into(),
        snap: Snap::Vertex,
        index: 0,
        at: corner.to_array(),
    };
    assert!(doc.set_model_origin("p", &point));
    assert_eq!(
        doc.job.models[0].origin,
        Some(OwnOrigin::Point {
            snap: Snap::Vertex,
            index: 0,
            at: corner.to_array(),
        })
    );
    assert!(!doc.set_model_origin("p", &point));
    let own = doc.job.models[0].own(&[]).unwrap();
    assert!(own.transform_point3(corner).length() < 1e-9);
}
