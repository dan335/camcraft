use super::*;
use crate::picking::describe::{describe_box_point, describe_circle};
use crate::ui::measure::Measure;
use crate::view::camera::Camera;
use camcraft_core::job::stand::WHERE_IT_IS;
use camcraft_core::job::{
    Job, Layout, LayoutPart, LayoutPlace, ModelDef, Setup, StockDef, StockSpec,
};
use camcraft_core::setup::{Bodies, prepare};
use camcraft_geom::synthetic;
use camcraft_geom::topology::FaceKind;
use eframe::egui::{Rect, pos2, vec2};
use glam::{Vec3, dvec3};

/// `j`'s models the parts of one layout, round which one stock stands, held
/// by setup "top", which machines `machined` of them.
fn held_by_top(j: &mut Job, machined: &[&str]) {
    let mut l = Layout::new("bed");
    l.parts = j
        .models
        .iter()
        .map(|m| LayoutPart::of(m.name.clone()))
        .collect();
    l.stocks.push(StockDef {
        expressions: Default::default(),
        name: "s".into(),
        material: None,
        spec: StockSpec::default(),
    });
    j.layouts.push(l);
    let mut s = Setup::new("top");
    s.places = vec![LayoutPlace::of("bed")];
    s.models = machined.iter().map(|m| m.to_string()).collect();
    j.setups.push(s);
}

/// The plate with a hole, 40 square and 5 thick, laid out with the stock 2 mm
/// round it and the work zero at the model's own.
fn scene() -> (PickScene, Arc<Model>) {
    let (scene, model, _) = laid_out();
    (scene, model)
}

/// The same, with what it was made ready from.
fn laid_out() -> (PickScene, Arc<Model>, Prepared) {
    let body =
        camcraft_geom::topology::Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let mesh = body.mesh();
    let model = Arc::new(Model {
        bounds: mesh.bounds().unwrap(),
        body: body.clone(),
        file: Arc::new(body.clone()),
        own: None,
        measured: Default::default(),
        path: "p.stl".into(),
        content: None,
        units: "mm".into(),
        notes: Vec::new(),
        warnings: Vec::new(),
        bodies: Vec::new(),
    });
    let bvh = Arc::new(MeshBvh::new(model.mesh()));
    let mut j = Job::default();
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "p".into(),
        path: "p.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    held_by_top(&mut j, &["p"]);
    let bodies: Bodies<'_> = [("p", &model.body)].into_iter().collect();
    let prepared = prepare(&j, 0, &bodies).unwrap();
    let scene = PickScene::new(
        &prepared,
        [(
            "bed".to_string(),
            0,
            "p".to_string(),
            model.clone(),
            bvh,
            WHERE_IT_IS.to_vec(),
        )],
        Vec::new(),
    );
    (scene, model, prepared)
}

/// Looking straight down on the plate from above, 800 by 600 points.
fn looking_down() -> (Camera, Projector, f32) {
    let mut c = Camera::framing(Vec3::new(0.0, 0.0, 2.5), Vec3::splat(23.0), 1.0);
    c.pitch = 1.5;
    c.yaw = -std::f32::consts::FRAC_PI_2;
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let aspect = 800.0 / 600.0;
    (c, Projector::new(c.view_projection(aspect), rect), aspect)
}

/// Looking straight down on the plate, orthographically, as the view cube's
/// Top does.
fn straight_down() -> (Camera, Projector, f32) {
    let c = Camera::framing(Vec3::new(0.0, 0.0, 2.5), Vec3::splat(23.0), 1.0).turned_to(Vec3::Z);
    assert!(c.orthographic());
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let aspect = 800.0 / 600.0;
    (c, Projector::new(c.view_projection(aspect), rect), aspect)
}

fn pick_at(scene: &PickScene, screen: Pos2, accept: Accept) -> Option<Target> {
    pick_from(looking_down(), scene, screen, accept)
}

fn pick_from(
    (c, proj, aspect): (Camera, Projector, f32),
    scene: &PickScene,
    screen: Pos2,
    accept: Accept,
) -> Option<Target> {
    let ray = c.ray(aspect, proj.ndc(screen));
    scene.pick(ray, c.sight(), &proj, screen, accept)
}

/// Looking straight down orthographically, a corner on top is picked, and
/// the one straight under it is hidden by the part.
#[test]
fn picking_works_straight_down() {
    let (scene, _) = scene();
    let (c, proj, _) = straight_down();
    let top = proj.screen(dvec3(20.0, 20.0, 5.0)).unwrap();
    let Some(Target::Point { point, .. }) = pick_from(straight_down(), &scene, top, Accept::Points)
    else {
        unreachable!("no point");
    };
    let at = DVec3::from(point.at);
    assert!(at.distance(dvec3(20.0, 20.0, 5.0)) < 1e-9, "{at}");
    // Under the top face, hidden by it.
    let under = dvec3(10.0, 12.0, 0.0);
    assert!(!scene.visible(c.sight(), under));
    assert!(scene.visible(c.sight(), dvec3(20.0, 20.0, 5.0)));
}

#[test]
fn a_face_under_the_pointer_is_picked_where_it_was_hit() {
    let (scene, model) = scene();
    let (_, proj, _) = looking_down();
    let at = proj.screen(dvec3(12.0, 12.0, 5.0)).unwrap();
    let Some(Target::Face { face, at, .. }) = pick_at(&scene, at, Accept::Faces) else {
        unreachable!("no face");
    };
    let kind = model.body.topology().face(face).unwrap().kind;
    assert!(matches!(kind, FaceKind::Plane { normal, .. } if normal.z > 0.5));
    assert!((at - dvec3(12.0, 12.0, 5.0)).length() < 0.05, "{at}");
    // Over the hole there is nothing: the ray goes straight through.
    let hole = proj.screen(dvec3(0.0, 0.0, 5.0)).unwrap();
    assert_eq!(pick_at(&scene, hole, Accept::Faces), None);
}

/// Pointing at a hole's rim offers its centre, for a work zero.
#[test]
fn a_round_rim_offers_its_centre() {
    let (scene, model) = scene();
    let (_, proj, _) = looking_down();
    // Between two of the rim's points, away from any of them.
    let a = std::f64::consts::TAU / 64.0;
    let rim = proj
        .screen(dvec3(4.0 * a.cos(), 4.0 * a.sin(), 5.0))
        .unwrap();
    let Some(Target::Point { point, setup }) = pick_at(&scene, rim, Accept::Points) else {
        unreachable!("no point");
    };
    assert_eq!(point.snap, Snap::CircleCenter);
    assert!(setup.distance(dvec3(0.0, 0.0, 5.0)) < 1e-9, "{setup}");
    assert!(
        describe_circle(&model.body, point.index, Measure::Metric)
            .unwrap()
            .contains("Ø8")
    );
    // The same place, picking edges, is the rim.
    let Some(Target::Edge { edge, .. }) = pick_at(&scene, rim, Accept::Edges) else {
        unreachable!("no edge");
    };
    assert_eq!(edge, point.index);
    // Picking corners alone, a model's origin, the rim offers no centre;
    // a corner is still a corner.
    assert_eq!(pick_at(&scene, rim, Accept::Corners), None);
    let top = proj.screen(dvec3(20.0, 20.0, 5.0)).unwrap();
    let Some(Target::Point { point, .. }) = pick_at(&scene, top, Accept::Corners) else {
        unreachable!("no corner");
    };
    assert_eq!(point.snap, Snap::Vertex);
}

/// A corner under the pointer is a vertex; one on the far side, hidden by the
/// plate, is not picked.
#[test]
fn hidden_points_are_not_picked() {
    let (scene, _) = scene();
    let (_, proj, _) = looking_down();
    let top = proj.screen(dvec3(20.0, 20.0, 5.0)).unwrap();
    let Some(Target::Point { point, .. }) = pick_at(&scene, top, Accept::Points) else {
        unreachable!("no point");
    };
    assert_eq!(point.snap, Snap::Vertex);
    let at = DVec3::from(point.at);
    assert!(at.distance(dvec3(20.0, 20.0, 5.0)) < 1e-9, "{at}");
    // A bottom corner lies straight under the top one, and is hidden by it.
    let v = scene.models[0].copies[0]
        .vertices
        .iter()
        .position(|p| (*p - dvec3(-20.0, -20.0, 0.0)).length() < 1e-9)
        .unwrap();
    let (c, _, _) = looking_down();
    assert!(!scene.visible(c.sight(), scene.models[0].copies[0].vertices[v]));
}

#[test]
fn a_stock_corner_is_named_by_where_it_is_on_the_box() {
    let (scene, _) = scene();
    let (_, proj, _) = looking_down();
    let b = scene.stock.unwrap();
    let corner = proj.screen(DVec3::new(b.min.x, b.min.y, b.max.z)).unwrap();
    let Some(Target::StockPoint { x, y, z, .. }) = pick_at(&scene, corner, Accept::Points) else {
        unreachable!("no stock point");
    };
    assert_eq!((x, y, z), (Along::Min, Along::Min, Along::Max));
    assert_eq!(describe_box_point(x, y, z), "top, front-left corner");
    assert_eq!(box_points().count(), 26);
}

/// A model the setup does not machine is picked only whole, and only when
/// whole models are wanted; a stock box, likewise.
#[test]
fn others_are_picked_only_whole() {
    let body =
        camcraft_geom::topology::Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let mesh = body.mesh();
    let model = |path: &str| {
        Arc::new(Model {
            bounds: mesh.bounds().unwrap(),
            body: body.clone(),
            file: Arc::new(body.clone()),
            own: None,
            measured: Default::default(),
            path: path.into(),
            content: None,
            units: "mm".into(),
            notes: Vec::new(),
            warnings: Vec::new(),
            bodies: Vec::new(),
        })
    };
    let (p, q) = (model("p.stl"), model("q.stl"));
    let bvh = Arc::new(MeshBvh::new(p.mesh()));
    let mut j = Job::default();
    for n in ["p", "q"] {
        j.models.push(ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: n.into(),
            path: format!("{n}.stl"),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        });
    }
    held_by_top(&mut j, &["p"]);
    let bodies: Bodies<'_> = [("p", &p.body), ("q", &q.body)].into_iter().collect();
    let prepared = prepare(&j, 0, &bodies).unwrap();
    // "q" lies exactly on "p", but only "p" is what the setup machines, so
    // only its faces are picked.
    let scene = PickScene::new(
        &prepared,
        [
            (
                "bed".to_string(),
                1,
                "q".to_string(),
                q,
                bvh.clone(),
                WHERE_IT_IS.to_vec(),
            ),
            (
                "bed".to_string(),
                0,
                "p".to_string(),
                p,
                bvh,
                WHERE_IT_IS.to_vec(),
            ),
        ],
        Vec::new(),
    );
    assert_eq!(scene.models[0].name(), "p", "the setup's own come first");
    assert!(!scene.models[1].in_setup);
    assert!(scene.models[1].copies[0].edges.is_empty());
    assert_eq!(scene.models.iter().filter(|m| m.in_setup).count(), 1);

    let (_, proj, _) = looking_down();
    let face = proj.screen(dvec3(12.0, 12.0, 5.0)).unwrap();
    assert!(matches!(
        pick_at(&scene, face, Accept::Faces),
        Some(Target::Face { model, .. }) if model == "p"
    ));
    assert!(matches!(
        pick_at(&scene, face, Accept::Models),
        Some(Target::Model { .. })
    ));
    let off = proj.screen(dvec3(105.0, 105.0, 5.0)).unwrap();
    assert!(pick_at(&scene, off, Accept::Models).is_none());
}

/// Two copies of the plate in one setup, each moved, turned and scaled its
/// own way: a face and a rim centre are picked where each copy now is, saved
/// where the file has them, and found again on the placed copy where they
/// were clicked.
#[test]
fn picks_on_placed_models_are_saved_where_their_file_has_them() {
    use camcraft_core::job::{FeatureRef, Transform};
    use camcraft_core::setup::features::{find_face, find_point};
    let file = Arc::new(camcraft_geom::topology::Body::derived(
        synthetic::plate_with_hole(20.0, 5.0, 4.0, 32),
    ));
    let at_file = Model {
        bounds: file.mesh().bounds().unwrap(),
        body: (*file).clone(),
        file,
        own: None,
        measured: Default::default(),
        path: "p.stl".into(),
        content: None,
        units: "mm".into(),
        notes: Vec::new(),
        warnings: Vec::new(),
        bodies: Vec::new(),
    };
    // "p" small and turned, to the right; "q" stretched upwards, to the left.
    let places = [
        (
            "p",
            Transform {
                position: [30.0, 0.0, 0.0],
                rotation: [0.0, 0.0, 90.0],
                scale: [0.5; 3],
            },
        ),
        (
            "q",
            Transform {
                position: [-30.0, 0.0, 0.0],
                rotation: [0.0; 3],
                scale: [1.0, 1.0, 2.0],
            },
        ),
    ];
    let mut j = Job::default();
    let mut loaded = Vec::new();
    for (name, transform) in places {
        j.models.push(ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: name.into(),
            path: format!("{name}.stl"),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        });
        let m = Arc::new(at_file.placed(&transform).unwrap());
        let bvh = Arc::new(MeshBvh::new(m.mesh()));
        loaded.push((
            "bed".to_string(),
            loaded.len(),
            name.to_string(),
            m,
            bvh,
            WHERE_IT_IS.to_vec(),
        ));
    }
    held_by_top(&mut j, &["p", "q"]);
    for (part, (_, transform)) in j.layouts[0].parts.iter_mut().zip(places) {
        part.transform = transform;
    }
    let bodies: Bodies<'_> = loaded
        .iter()
        .map(|(_, _, n, m, ..)| (n.as_str(), &m.body))
        .collect();
    let prepared = prepare(&j, 0, &bodies).unwrap();
    let (p, q) = (loaded[0].3.clone(), loaded[1].3.clone());
    let scene = PickScene::new(&prepared, loaded, Vec::new());
    let to_setup = |at: DVec3| prepared.places[0].frame.to_setup(at);

    let mut c = Camera::framing(Vec3::new(0.0, 0.0, 5.0), Vec3::splat(52.0), 1.0);
    c.pitch = 1.5;
    c.yaw = -std::f32::consts::FRAC_PI_2;
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let aspect = 800.0 / 600.0;
    let proj = Projector::new(c.view_projection(aspect), rect);
    let view = (c, proj, aspect);

    // q's top, now at 10.
    let clicked = dvec3(-18.0, 12.0, 10.0);
    let screen = proj.screen(to_setup(clicked)).unwrap();
    let Some(Target::Face { model, face, at }) = pick_from(view, &scene, screen, Accept::Faces)
    else {
        unreachable!("no face");
    };
    // Where q's file has the point clicked: as it is saved.
    assert_eq!(model, "q");
    assert!(at.distance(dvec3(12.0, 12.0, 5.0)) < 0.05, "{at}");
    let saved = FeatureRef {
        model,
        index: face,
        at: at.to_array(),
    };
    assert_eq!(find_face(&q.body, &saved, 0.01).unwrap().index, face);

    // p's rim, turned and halved: its centre is at p's position, 2.5 up.
    let a = std::f64::consts::TAU / 64.0;
    let rim = dvec3(30.0 + 2.0 * a.cos(), 2.0 * a.sin(), 2.5);
    let screen = proj.screen(to_setup(rim)).unwrap();
    let Some(Target::Point { point, setup }) = pick_from(view, &scene, screen, Accept::Points)
    else {
        unreachable!("no point");
    };
    assert_eq!(
        (point.model.as_str(), point.snap),
        ("p", Snap::CircleCenter)
    );
    assert!(
        DVec3::from(point.at).distance(dvec3(0.0, 0.0, 5.0)) < 1e-9,
        "{:?}",
        point.at
    );
    let centre = dvec3(30.0, 0.0, 2.5);
    assert!(setup.distance(to_setup(centre)) < 1e-9, "{setup}");
    let (found, _) = find_point(&p.body, &point, 0.01).unwrap();
    assert!(found.distance(centre) < 1e-9, "{found}");
}

/// Two copies of the plate, one where it is and one a quarter turn round and
/// moved: picking keeps the one index, and takes the ray into each copy's
/// place. A face, an edge and a rim's centre clicked on the moved copy are
/// found there, and saved where the body has them, as no copy stands.
#[test]
fn a_pick_on_a_copy_is_saved_on_the_body() {
    use camcraft_core::job::FeatureRef;
    use camcraft_core::job::stand::Stand;
    use camcraft_core::setup::features::{find_edge, find_face, find_point};
    use camcraft_geom::turn::Turn;
    let (_, model, _) = laid_out();
    let moved = Stand {
        turn: Turn::from_degrees(90.0).unwrap(),
        offset: dvec3(60.0, 0.0, 0.0),
    };
    let two = Arc::new((*model).clone());
    let stands = vec![Stand::NONE, moved];
    let mut j = Job::default();
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "p".into(),
        path: "p.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    held_by_top(&mut j, &["p"]);
    let bodies = Bodies::standing([("p", &two.body, stands.as_slice())]);
    let prepared = prepare(&j, 0, &bodies).unwrap();
    let bvh = Arc::new(MeshBvh::new(two.mesh()));
    let scene = PickScene::new(
        &prepared,
        [(
            "bed".to_string(),
            0,
            "p".to_string(),
            two.clone(),
            bvh,
            stands.clone(),
        )],
        Vec::new(),
    );
    assert_eq!(scene.models[0].copies.len(), 2);

    let mut c = Camera::framing(Vec3::new(30.0, 0.0, 2.5), Vec3::splat(64.0), 1.0);
    c.pitch = 1.5;
    c.yaw = -std::f32::consts::FRAC_PI_2;
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let aspect = 800.0 / 600.0;
    let proj = Projector::new(c.view_projection(aspect), rect);
    let view = (c, proj, aspect);

    // The moved copy's top, where the body has (12, -12, 5).
    let screen = proj.screen(dvec3(72.0, 12.0, 5.0)).unwrap();
    let Some(Target::Face { model, face, at }) = pick_from(view, &scene, screen, Accept::Faces)
    else {
        unreachable!("no face");
    };
    assert!(at.distance(dvec3(12.0, -12.0, 5.0)) < 0.05, "{at}");
    let saved = FeatureRef {
        model,
        index: face,
        at: at.to_array(),
    };
    assert_eq!(find_face(&two.body, &saved, 0.01).unwrap().index, face);
    // Over its hole the ray goes through, as it does over the other's.
    let hole = proj.screen(dvec3(60.0, 0.0, 5.0)).unwrap();
    assert_eq!(pick_from(view, &scene, hole, Accept::Faces), None);

    // Its rim, between two of its points: the edge, saved on the body's rim,
    // and its centre, where the copy has it.
    let a = std::f64::consts::TAU / 64.0;
    let rim = proj
        .screen(dvec3(60.0 + 4.0 * a.cos(), 4.0 * a.sin(), 5.0))
        .unwrap();
    let Some(Target::Edge { model, edge, at }) = pick_from(view, &scene, rim, Accept::Edges) else {
        unreachable!("no edge");
    };
    assert!((at.truncate().length() - 4.0).abs() < 0.05, "{at}");
    let saved = FeatureRef {
        model,
        index: edge,
        at: at.to_array(),
    };
    assert_eq!(find_edge(&two.body, &saved, 0.01).unwrap().index, edge);
    let Some(Target::Point { point, setup }) = pick_from(view, &scene, rim, Accept::Points) else {
        unreachable!("no point");
    };
    assert_eq!(point.snap, Snap::CircleCenter);
    assert!(setup.distance(dvec3(60.0, 0.0, 5.0)) < 1e-9, "{setup}");
    assert!(DVec3::from(point.at).distance(dvec3(0.0, 0.0, 5.0)) < 1e-9);
    let (found, _) = find_point(&two.body, &point, 0.01).unwrap();
    assert!(found.distance(dvec3(0.0, 0.0, 5.0)) < 1e-9, "{found}");
}

#[test]
fn a_ray_meets_a_box_where_it_enters() {
    let b = Aabb {
        min: dvec3(0.0, 0.0, 0.0),
        max: dvec3(1.0, 1.0, 1.0),
    };
    let down = dvec3(0.0, 0.0, -1.0);
    assert_eq!(ray_box(dvec3(0.5, 0.5, 5.0), down, &b), Some(4.0));
    assert_eq!(ray_box(dvec3(2.0, 0.5, 5.0), down, &b), None);
    assert_eq!(ray_box(dvec3(0.5, 0.5, 0.5), down, &b), Some(0.0));
    assert_eq!(ray_box(dvec3(0.5, 0.5, -1.0), down, &b), None);
}

/// What a slot does not take is not picked, even right under the pointer.
#[test]
fn only_what_is_accepted_is_picked() {
    let (scene, _) = scene();
    let (_, proj, _) = looking_down();
    let face = proj.screen(dvec3(12.0, 12.0, 5.0)).unwrap();
    assert!(pick_at(&scene, face, Accept::Edges).is_none());
    assert!(pick_at(&scene, face, Accept::Points).is_none());
    assert!(matches!(
        pick_at(&scene, face, Accept::Faces),
        Some(Target::Face { .. })
    ));
}

/// A 2D chamfer's click takes the loop an edge goes round, as a pocket's does,
/// where it closes one, and the edges running on smoothly from it, as a
/// trace's does, where it closes none.
#[test]
fn a_chamfer_takes_the_loop_or_else_the_chain() {
    use crate::picking::slots::{Slot, chamfer_run, edge_loop, smooth_chain, widen};
    let (scene, model) = scene();
    let t = model.body.topology();
    let (mut loops, mut chains) = (0, 0);
    for e in 0..u32::try_from(t.edges().len()).unwrap() {
        let (run, closed) = chamfer_run(&scene, "p", e);
        if closed {
            assert_eq!(run, edge_loop(&scene, "p", e), "edge {e}");
            loops += 1;
        } else {
            assert_eq!(run, smooth_chain(&scene, "p", e), "edge {e}");
            chains += 1;
        }
        let slot = Slot::Chains {
            setup: "top".into(),
            op: 0,
        };
        let at = t.edge_middle(model.mesh(), e).unwrap();
        let widened = widen(
            &scene,
            &slot,
            Target::Edge {
                model: "p".into(),
                edge: e,
                at,
            },
        );
        let Target::Loop { edges, .. } = widened else {
            unreachable!("edge {e} not widened");
        };
        assert_eq!(edges.iter().map(|(e, _)| *e).collect::<Vec<_>>(), run);
    }
    // The hole's rim and the outlines go round; the plate's upright corners
    // close no loop.
    assert!(loops > 0 && chains > 0, "{loops} loops, {chains} chains");
}

/// Placing a fixture picks where the ray meets the stock's box, its top
/// seen from above, or else the table round it; nothing far off the stock,
/// nor behind the eye.
#[test]
fn a_place_is_picked_on_the_stock_or_the_table_beside_it() {
    let (scene, _, prepared) = laid_out();
    let b = prepared.stock_bounds();
    let down = DVec3::NEG_Z;
    let above = |x: f64, y: f64| dvec3(x, y, b.max.z + 100.0);
    let Some(Target::OnStock { at, stock, .. }) = scene.on_stock(above(3.0, -4.0), down) else {
        unreachable!("no place on the stock");
    };
    assert!(at.distance(dvec3(3.0, -4.0, b.max.z)) < 1e-9, "{at}");
    assert_eq!(stock, b);
    // Beside the stock, on the table.
    let beside = dvec3(b.min.x - 10.0, 0.0, b.min.z);
    let Some(Target::OnStock { at, .. }) = scene.on_stock(above(beside.x, beside.y), down) else {
        unreachable!("no place on the table");
    };
    assert!(at.distance(beside) < 1e-9, "{at}");
    // Further from it than it is long: nothing.
    let far = b.min.x - 2.0 * b.extent().x.max(b.extent().y);
    assert_eq!(scene.on_stock(above(far, 0.0), down), None);
    // Under the table, beside the stock, looking down: the table is behind.
    let under = dvec3(b.min.x - 10.0, 0.0, b.min.z - 50.0);
    assert_eq!(scene.on_stock(under, down), None);
    // As the view asks, through the camera.
    let (_, proj, _) = looking_down();
    let on = proj.screen(dvec3(12.0, 12.0, 5.0)).unwrap();
    assert!(matches!(
        pick_at(&scene, on, Accept::Place),
        Some(Target::OnStock { .. })
    ));
}
