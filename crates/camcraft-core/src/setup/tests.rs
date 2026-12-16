use super::*;
use crate::job::{Along, FixedBox, Layout, LayoutPart, ModelDef, Place, StockDef};
use crate::setup::frame::{Axis, Orientation};
use glam::dvec3;

/// A job of model `m`, a part of layout `l` with stock `s`, and a setup
/// holding it.
fn job(stock: StockSpec) -> Job {
    let mut j = Job::default();
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "m".into(),
        path: "m.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let mut layout = Layout::new("l");
    layout.parts.push(LayoutPart::of("m"));
    layout.stocks.push(StockDef {
        expressions: Default::default(),
        name: "s".into(),
        material: None,
        spec: stock,
    });
    j.layouts.push(layout);
    j.setups.push(Setup::holding("top", "l"));
    j
}

/// A box from (0, 0, 0) to (10, 20, 5).
fn brick() -> TriMesh {
    TriMesh::new(
        vec![
            dvec3(0.0, 0.0, 0.0),
            dvec3(10.0, 20.0, 5.0),
            dvec3(10.0, 0.0, 0.0),
        ],
        vec![[0, 1, 2]],
    )
    .unwrap()
}

/// As modelled, with the model's own zero, nothing moves: the path the old
/// single-setup job took.
#[test]
fn the_default_setup_is_the_model_as_drawn() {
    let mesh = brick();
    let body = Body::derived(mesh.clone());
    let meshes: Bodies<'_> = [("m", &body)].into_iter().collect();
    let j = job(StockSpec::AroundModels {
        models: vec![],
        margin: [2.0, 2.0, 3.0],
        below: 0.0,
    });
    let p = prepare(&j, 0, &meshes).unwrap();
    assert_eq!(p.part, mesh);
    assert_eq!(p.stocks[0].min, dvec3(-2.0, -2.0, 0.0));
    assert_eq!(p.stocks[0].max, dvec3(12.0, 22.0, 8.0));
}

/// A fixed box sits against the models' box on each axis:
/// centred, beyond a low or high side, or at a coordinate.
#[test]
fn a_fixed_box_is_placed_against_the_models() {
    let mesh = brick();
    let body = Body::derived(mesh.clone());
    let meshes: Bodies<'_> = [("m", &body)].into_iter().collect();
    let block = |place: [Place; 3]| {
        let spec = StockSpec::FixedBox(FixedBox {
            size: [14.0, 30.0, 8.0],
            models: vec![],
            place,
        });
        prepare(&job(spec), 0, &meshes).unwrap().stocks[0]
    };
    // The brick is (0, 0, 0) to (10, 20, 5).
    let b = block([
        Place::Center {},
        Place::Center {},
        Place::Max { offset: 0.0 },
    ]);
    assert_eq!(b.min, dvec3(-2.0, -5.0, -3.0));
    assert_eq!(b.max, dvec3(12.0, 25.0, 5.0));
    let b = block([
        Place::Min { offset: 1.0 },
        Place::Max { offset: 2.0 },
        Place::Min { offset: 0.5 },
    ]);
    assert_eq!(b.min, dvec3(-1.0, -8.0, -0.5));
    assert_eq!(b.max, dvec3(13.0, 22.0, 7.5));
    let b = block([
        Place::At { coordinate: 7.0 },
        Place::Min { offset: -1.0 },
        Place::Center {},
    ]);
    assert_eq!(b.min, dvec3(7.0, 1.0, -1.5));
    assert_eq!(b.max, dvec3(21.0, 31.0, 6.5));
}

/// One placed against named models is placed against them, not those the
/// setup machines.
#[test]
fn a_fixed_box_can_be_placed_against_named_models() {
    let body = Body::derived(brick());
    let other = Body::derived(brick().mapped(|p| p + dvec3(100.0, 0.0, 0.0)).unwrap());
    let meshes: Bodies<'_> = [("m", &body), ("n", &other)].into_iter().collect();
    // Its top flush with theirs, as the expected block says.
    let mut j = job(StockSpec::FixedBox(FixedBox {
        models: vec!["n".into()],
        place: [
            Place::Center {},
            Place::Center {},
            Place::Max { offset: 0.0 },
        ],
        ..FixedBox::centred([10.0, 20.0, 6.0])
    }));
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "n".into(),
        path: "n.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.layouts[0].parts.push(LayoutPart::of("n"));
    j.setups[0].models = vec!["m".into()];
    let b = prepare(&j, 0, &meshes).unwrap().stocks[0];
    assert_eq!(b.min, dvec3(100.0, 0.0, -1.0));
    assert_eq!(b.max, dvec3(110.0, 20.0, 5.0));
    assert_eq!(
        stock_block(&j.layouts[0], &j.layouts[0].stocks[0], &meshes).unwrap(),
        b
    );
}

/// Turned over, the underside is on top, and a work zero at the stock's top
/// centre puts the top of the block at Z = 0.
#[test]
fn a_flipped_setup_sees_the_underside() {
    let mesh = brick();
    let body = Body::derived(mesh.clone());
    let meshes: Bodies<'_> = [("m", &body)].into_iter().collect();
    let mut j = job(StockSpec::FixedBox(FixedBox::at(
        [-1.0, -1.0, -1.0],
        [12.0, 22.0, 7.0],
    )));
    j.setups[0].places[0].orientation = Orientation::default().flipped();
    j.setups[0].origin = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Center,
        y: Along::Center,
        z: Along::Max,
        offset: [0.0; 3],
    };
    let p = prepare(&j, 0, &meshes).unwrap();
    let s = p.stocks[0];
    assert_eq!(s.max.z, 0.0);
    assert_eq!(s.min.z, -7.0);
    assert_eq!((s.min.x + s.max.x) / 2.0, 0.0);
    assert_eq!((s.min.y + s.max.y) / 2.0, 0.0);
    // The model's bottom (z = 0) is now 1 mm under the stock top.
    assert_eq!(p.model_bounds.max.z, -1.0);
    // And the frame takes a model point to where it now is.
    assert_eq!(p.places[0].frame.to_setup(dvec3(0.0, 0.0, 0.0)).z, -1.0);
}

/// One block serves a top and a bottom setup: the same material, seen from
/// each side.
#[test]
fn two_setups_share_one_block() {
    let mesh = brick();
    let body = Body::derived(mesh.clone());
    let meshes: Bodies<'_> = [("m", &body)].into_iter().collect();
    let mut j = job(StockSpec::AroundModels {
        models: vec![],
        margin: [1.0, 1.0, 1.0],
        below: 2.0,
    });
    let mut bottom = j.setups[0].clone();
    bottom.name = "bottom".into();
    bottom.places[0].orientation = Orientation {
        z: Axis::NegZ,
        x: Axis::PosX,
    };
    j.setups.push(bottom);
    let top = prepare(&j, 0, &meshes).unwrap();
    let under = prepare(&j, 1, &meshes).unwrap();
    let (a, b) = (top.stocks[0], under.stocks[0]);
    assert_eq!(a.extent(), b.extent());
    // Model zero stays zero, so the block's top is the top's 6 and the
    // bottom's 2.
    assert_eq!(a.max.z, 6.0);
    assert_eq!(b.max.z, 2.0);
}

/// A stock placed in a setup's frame from outside it lands where the setup
/// would put it, were it the setup's own.
#[test]
fn a_stock_in_frame_is_where_prepare_puts_it() {
    let mesh = brick();
    let body = Body::derived(mesh.clone());
    let meshes: Bodies<'_> = [("m", &body)].into_iter().collect();
    for spec in [
        StockSpec::AroundModels {
            models: vec![],
            margin: [1.0, 2.0, 3.0],
            below: 4.0,
        },
        StockSpec::FixedBox(FixedBox::at([-5.0, -5.0, -1.0], [30.0, 40.0, 9.0])),
    ] {
        let mut j = job(spec.clone());
        j.setups[0].places[0].orientation = Orientation {
            z: Axis::NegZ,
            x: Axis::PosX,
        };
        j.setups[0].origin = Origin::BoxPoint {
            of: BoxOf::Stock,
            x: Along::Max,
            y: Along::Center,
            z: Along::Min,
            offset: [1.0, 0.0, 0.5],
        };
        let p = prepare(&j, 0, &meshes).unwrap();
        let layout = &j.layouts[0];
        let placed =
            stock_in_frame(layout, &layout.stocks[0], &p.places[0].frame, &meshes).unwrap();
        assert_eq!(placed, p.stocks[0]);
    }
}

#[test]
fn a_missing_mesh_is_named() {
    let meshes = Bodies::default();
    let j = job(StockSpec::default());
    assert!(matches!(
        prepare(&j, 0, &meshes),
        Err(PrepareError::NotLoaded(n)) if n == "m"
    ));
}

/// A work zero on a hole's centre puts the hole's centre at the setup's
/// origin, however the part sits.
#[test]
fn a_work_zero_on_a_picked_point() {
    use crate::job::{PointRef, Snap};
    use camcraft_geom::synthetic;
    use camcraft_geom::topology::EdgeKind;
    let body = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let rim = body
        .topology()
        .edges()
        .iter()
        .position(|e| matches!(e.kind, EdgeKind::Circle(c) if c.center.z > 2.5))
        .unwrap();
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    let mut j = job(StockSpec::default());
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "m".into(),
            snap: Snap::CircleCenter,
            index: u32::try_from(rim).unwrap(),
            at: [0.0, 0.0, 5.0],
        },
        offset: [0.0; 3],
    };
    for flipped in [false, true] {
        if flipped {
            j.setups[0].places[0].orientation = Orientation::default().flipped();
        }
        let p = prepare(&j, 0, &bodies).unwrap();
        let centre = p.places[0].frame.to_setup(dvec3(0.0, 0.0, 5.0));
        assert!(centre.length() < 1e-9, "flipped {flipped}: {centre}");
    }
    // Picked on something that is not there: the setup is not laid out.
    if let Origin::Point { point, .. } = &mut j.setups[0].origin {
        point.at = [7.0, 7.0, 7.0];
    }
    assert!(matches!(
        prepare(&j, 0, &bodies),
        Err(PrepareError::Feature(_))
    ));
}

/// Two models merged: the part is both, and names them in the setup's order.
#[test]
fn pieces_name_the_models_merged_in_order() {
    let a = Body::derived(brick());
    let two = TriMesh::new(
        vec![
            dvec3(0.0, 0.0, 0.0),
            dvec3(1.0, 0.0, 0.0),
            dvec3(0.0, 1.0, 0.0),
            dvec3(1.0, 1.0, 0.0),
        ],
        vec![[0, 1, 2], [1, 3, 2]],
    )
    .unwrap();
    let b = Body::derived(two);
    let bodies: Bodies<'_> = [("m", &a), ("n", &b)].into_iter().collect();
    let mut j = job(StockSpec::default());
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "n".into(),
        path: "n.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.layouts[0].parts.push(LayoutPart::of("n"));
    j.setups[0].models = vec!["n".into(), "m".into()];
    let p = prepare(&j, 0, &bodies).unwrap();
    assert_eq!(p.part.len(), 3);
    let names: Vec<&str> = p.pieces.iter().map(|p| p.model.as_str()).collect();
    assert_eq!(names, ["n", "m"]);
    assert!(p.machines("m"));
    assert!(!p.machines("o"));
    assert!(p.pieces.iter().all(|p| p.copy == 0 && p.stand.is_none()));
}

/// The part's shadow is cast once and kept, and is the part seen from above.
#[test]
fn the_shadow_is_cast_once() {
    let body = Body::derived(camcraft_geom::synthetic::step(5.0, 10.0));
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    let p = prepare(&job(StockSpec::default()), 0, &bodies).unwrap();
    let first = p.shadow().unwrap();
    assert!(std::ptr::eq(first, p.shadow().unwrap()));
    assert!(
        (first.area().area() - 400.0).abs() < 1e-6,
        "{}",
        first.area().area()
    );
    let heights = p.heights();
    assert_eq!((heights.model_bottom, heights.model_top), (0.0, 5.0));
    assert_eq!(heights.picked, None);
}

/// A shadow kept in the turned frame serves a setup laid out from another work
/// zero, and another stock: moved there, it is the shadow that setup casts
/// itself; and a setup that has one already keeps it.
#[test]
fn a_turned_shadow_serves_any_work_zero() {
    let body = Body::derived(camcraft_geom::synthetic::step(5.0, 10.0));
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    let first = prepare(&job(StockSpec::default()), 0, &bodies).unwrap();
    first.shadow().unwrap();
    let turned = first.turned_shadow().unwrap();

    let mut moved = job(StockSpec::default());
    moved.setups[0].origin = Origin::ModelOrigin {
        offset: [3.0, -7.5, 2.0],
    };
    let other = prepare(&moved, 0, &bodies).unwrap();
    assert!(other.adopt_shadow(&turned));
    let own = prepare(&moved, 0, &bodies).unwrap();
    let cast = own.shadow().unwrap();
    let given = other.cast_shadow().unwrap();
    assert!((cast.area().area() - 400.0).abs() < 1e-6);
    for (a, b) in [(given, cast), (cast, given)] {
        assert!(a.area().difference(b.area()).unwrap().area() < 1e-9);
    }
    assert!(!other.adopt_shadow(&turned), "one it has is kept");
}

/// A turn about Z by `degrees`, then a move by `by`.
fn stand(degrees: f64, by: DVec3) -> Stand {
    Stand {
        turn: camcraft_geom::turn::Turn::from_degrees(degrees).unwrap(),
        offset: by,
    }
}

/// The box around `mesh`'s points where the copy at `stand` has them.
fn stood_box(mesh: &TriMesh, stand: &Stand) -> Aabb {
    let moved = mesh.mapped(|p| stand.point(p)).unwrap();
    moved.bounds().unwrap()
}

/// A model collected from its name and body stands once, where it is, and is
/// laid out bit for bit as one given that stand outright.
#[test]
fn a_model_collected_from_its_body_stands_once_where_it_is() {
    let body = Body::derived(brick());
    let collected: Bodies<'_> = [("m", &body)].into_iter().collect();
    let copies = collected.part("l", 0, "m").unwrap();
    assert_eq!(*copies.stands, [Stand::NONE]);
    let stood = Bodies::standing([("m", &body, &[Stand::NONE][..])]);
    let j = job(StockSpec::default());
    let (a, b) = (
        prepare(&j, 0, &collected).unwrap(),
        prepare(&j, 0, &stood).unwrap(),
    );
    assert_eq!(a.part, b.part);
    assert_eq!(a.part, brick());
    assert_eq!(a.model_bounds, b.model_bounds);
    assert_eq!(a.stocks, b.stocks);
    assert_eq!(a.pieces, b.pieces);
}

/// Three copies of the brick, where it is, a quarter turn round and moved,
/// and turned by a free angle and moved: the part is all three, each where
/// its stand puts it; the box holds them all, the free angle's by its turned
/// points; and the pieces name each copy in order.
#[test]
fn every_copy_is_merged_into_the_part() {
    let body = Body::derived(brick());
    let stands = [
        Stand::NONE,
        stand(90.0, dvec3(100.0, 0.0, 0.0)),
        stand(30.0, dvec3(0.0, 100.0, 0.0)),
    ];
    let bodies = Bodies::standing([("m", &body, &stands[..])]);
    let j = job(StockSpec::default());
    let p = prepare(&j, 0, &bodies).unwrap();
    assert_eq!(p.part.len(), 3);
    let copies: Vec<(usize, Stand)> = p.pieces.iter().map(|q| (q.copy, q.stand)).collect();
    assert_eq!(copies, [(0, stands[0]), (1, stands[1]), (2, stands[2])]);
    assert!(p.pieces.iter().all(|q| q.model == "m"));
    // Each copy's triangle is where its stand puts the brick's.
    for (k, s) in stands.iter().enumerate() {
        let want = brick()
            .triangle(0)
            .unwrap()
            .map(|v| p.places[0].frame.to_setup_as(s, v));
        assert_eq!(p.part.triangle(k).unwrap(), want, "copy {k}");
    }
    // The quarter turn takes (10, 20) to (-20, 10), exactly.
    assert_eq!(p.part.triangle(1).unwrap()[1], dvec3(80.0, 10.0, 5.0));
    let all = stands
        .iter()
        .map(|s| stood_box(&brick(), s))
        .reduce(|a, b| a.union(&b))
        .unwrap();
    assert_eq!(p.model_bounds, all);
    assert_eq!(bodies.part("l", 0, "m").unwrap().bounds(), Some(all));
    assert_eq!(
        bounds_of(&j.layouts[0], &["m".into()], &bodies).unwrap(),
        all
    );
    // The stock, around the models, is around every copy.
    let s = p.stocks[0];
    assert!(
        s.min.cmple(all.min).all() && s.max.cmpge(all.max).all(),
        "{s:?}"
    );
}

/// A model with no copy standing, as one its sheet had no room for, adds
/// nothing to the part, its box or its stock; a setup or a stock with no copy
/// of anything is refused, never laid out around nothing.
#[test]
fn a_model_with_no_copy_adds_nothing() {
    let body = Body::derived(brick());
    let far = Body::derived(brick().mapped(|p| p + dvec3(500.0, 0.0, 0.0)).unwrap());
    let one = [Stand::NONE];
    let bodies = Bodies::standing([("m", &body, &one[..]), ("n", &far, &[][..])]);
    let mut j = job(StockSpec::default());
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "n".into(),
        path: "n.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.layouts[0].parts.push(LayoutPart::of("n"));
    j.setups[0].models = vec!["m".into(), "n".into()];
    let p = prepare(&j, 0, &bodies).unwrap();
    assert_eq!(p.part, brick());
    assert!(p.machines("m") && !p.machines("n"));
    assert_eq!(p.model_bounds, brick().bounds().unwrap());
    assert!(p.stocks[0].max.x < 100.0, "{:?}", p.stocks[0]);
    let n = j.layouts[0].parts_of("n").next().unwrap().0;
    assert_eq!(bodies.part("l", n, "n").unwrap().bounds(), None);

    j.setups[0].models = vec!["n".into()];
    let err = prepare(&j, 0, &bodies).unwrap_err();
    assert!(
        matches!(&err, PrepareError::NoCopies(m) if m == "'n'"),
        "{err}"
    );
    assert_eq!(err.to_string(), "no copy of 'n' stands anywhere");
    let around_n = StockDef {
        expressions: Default::default(),
        name: "around n".into(),
        material: None,
        spec: StockSpec::AroundModels {
            models: vec!["n".into()],
            margin: [1.0; 3],
            below: 0.0,
        },
    };
    assert!(matches!(
        stock_block(&j.layouts[0], &around_n, &bodies),
        Err(PrepareError::NoCopies(_))
    ));
}

/// A work zero picked on a model is where the model's one stand puts it; on a
/// model with no copy, or several, it is no one place, and is refused.
#[test]
fn a_work_zero_is_picked_on_a_model_that_stands_once() {
    use crate::job::{PointRef, Snap};
    use camcraft_geom::synthetic;
    use camcraft_geom::topology::EdgeKind;
    let body = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
    let rim = body
        .topology()
        .edges()
        .iter()
        .position(|e| matches!(e.kind, EdgeKind::Circle(c) if c.center.z > 2.5))
        .unwrap();
    let mut j = job(StockSpec::default());
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "m".into(),
            snap: Snap::CircleCenter,
            index: u32::try_from(rim).unwrap(),
            at: [0.0, 0.0, 5.0],
        },
        offset: [0.0; 3],
    };
    let moved = [stand(90.0, dvec3(60.0, -10.0, 0.0))];
    let once = Bodies::standing([("m", &body, &moved[..])]);
    let p = prepare(&j, 0, &once).unwrap();
    let centre = p.places[0]
        .frame
        .to_setup_as(&moved[0], dvec3(0.0, 0.0, 5.0));
    assert!(centre.length() < 1e-9, "{centre}");
    assert_eq!(p.places[0].frame.origin, dvec3(60.0, -10.0, 5.0));

    // With no copy of it, another model is what the setup machines.
    let other = Body::derived(brick());
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "n".into(),
        path: "n.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    j.layouts[0].parts.push(LayoutPart::of("n"));
    let two = [Stand::NONE, moved[0]];
    let one = [Stand::NONE];
    for (stands, copies) in [(&[][..], 0), (&two[..], 2)] {
        let bodies = Bodies::standing([("m", &body, stands), ("n", &other, &one[..])]);
        let err = prepare(&j, 0, &bodies).unwrap_err();
        assert!(
            matches!(&err, PrepareError::NotOnce { model, copies: c } if model == "m" && *c == copies),
            "{err}"
        );
    }
    for (stands, says) in [
        (&[][..], "has no copy placed"),
        (&two[..], "stands 2 times"),
    ] {
        let bodies = Bodies::standing([("m", &body, stands), ("n", &other, &one[..])]);
        assert_eq!(
            prepare(&j, 0, &bodies).unwrap_err().to_string(),
            format!(
                "the work zero is picked on 'm', which {says}: pick it on the stock, or on a \
                 model that stands once"
            )
        );
    }
}

/// A setup on an arranged sheet: its stock is the sheet, where it is however
/// its parts stand; it machines its layout's parts, each where the
/// arrangement stands it, and a part with no room on the sheet adds
/// nothing. A part no sheet lays stands where it is beside them.
#[test]
fn a_setup_on_a_sheet_machines_its_parts_where_they_stand() {
    use crate::arrange::{Outlines, arrange};
    use crate::control::Watch;
    use crate::job::Arranged;
    use camcraft_geom::synthetic::cuboid;

    let mut sheet = Arranged::new([200.0, 100.0, 18.0]);
    sheet.corner = [100.0, 50.0, -18.0];
    let mut j = job(StockSpec::Arranged(sheet));
    j.layouts[0].parts = vec![
        LayoutPart::on_sheet("m", "s"),
        LayoutPart::on_sheet("big", "s"),
        LayoutPart::of("loose"),
    ];
    for name in ["big", "loose"] {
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
    }
    let m = Body::derived(cuboid(DVec3::ZERO, dvec3(40.0, 30.0, 10.0)));
    let big = Body::derived(cuboid(DVec3::ZERO, dvec3(500.0, 30.0, 10.0)));
    let loose = Body::derived(cuboid(dvec3(-50.0, -50.0, -5.0), dvec3(-40.0, -40.0, 0.0)));
    let loaded = [("m", &m), ("big", &big), ("loose", &loose)];
    let arrangement = arrange(
        &j,
        &loaded.iter().map(|&(n, b)| (("l", n), b)).collect(),
        &mut Outlines::default(),
        &Watch::default(),
    )
    .unwrap();
    assert_eq!(arrangement.stands("l", "big"), Some(&[][..]), "too large");
    let layout = &j.layouts[0];
    let at = |n: &str| layout.parts_of(n).next().unwrap().0;
    let bodies = Bodies::arranged(
        loaded.map(|(n, b)| (at(n), n, b, &layout.parts[at(n)])),
        &arrangement,
        "l",
    );
    let p = prepare(&j, 0, &bodies).unwrap();

    assert_eq!(p.stocks[0].min, dvec3(100.0, 50.0, -18.0));
    assert_eq!(p.stocks[0].max, dvec3(300.0, 150.0, 0.0));
    assert!(p.machines("m") && !p.machines("big") && p.machines("loose"));
    let stood = &p.pieces[0];
    assert_eq!(stood.model, "m");
    assert_eq!(Some(&[stood.stand][..]), arrangement.stands("l", "m"));
    // The part is the sheet's part where it stands, and the loose model where
    // it is.
    let on_sheet = bodies.part("l", at("m"), "m").unwrap().bounds().unwrap();
    assert!(
        on_sheet.min.x >= 110.0 - 1e-6 && on_sheet.max.x <= 290.0 + 1e-6,
        "{on_sheet:?}"
    );
    assert_eq!(on_sheet.min.z, -18.0);
    assert_eq!(
        p.model_bounds,
        on_sheet.union(&loose.mesh().bounds().unwrap())
    );
}

/// The job of [`job`], its model a block beside which a vise stands as a
/// model of the job, and three fixtures: a clamp turned 30° on the stock's
/// left edge 18 mm above its top, a screw 15 mm past its right side halfway
/// along, 4 mm above the work zero, and the vise.
fn fixtured(stock: StockSpec) -> Job {
    use crate::job::{FixtureDef, FixturePlace, FixtureShape, Height, HeightRef};
    let mut j = job(stock);
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "vise".into(),
        path: "vise.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let top = |reference, offset| Height { reference, offset };
    j.setups[0].fixtures = vec![
        FixtureDef {
            name: "clamp".into(),
            shape: FixtureShape::Box {
                size: [40.0, 25.0],
                angle: 30.0,
                x: FixturePlace::Min { offset: -10.0 },
                y: FixturePlace::At { coordinate: 30.0 },
                top: top(HeightRef::StockTop, 18.0),
            },
            clearance: 5.0,
        },
        FixtureDef {
            name: "screw".into(),
            shape: FixtureShape::Cylinder {
                diameter: 12.0,
                x: FixturePlace::Max { offset: 15.0 },
                y: FixturePlace::Center {},
                top: top(HeightRef::Absolute, 4.0),
            },
            clearance: 2.0,
        },
        FixtureDef {
            name: "vise".into(),
            shape: FixtureShape::Model {
                model: "vise".into(),
                transform: Default::default(),
            },
            clearance: 0.0,
        },
    ];
    j
}

/// A closed block for the part, and one for the vise beside it.
fn part_and_vise() -> (Body, Body) {
    use camcraft_geom::synthetic::cuboid;
    (
        Body::derived(cuboid(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 20.0, 5.0))),
        Body::derived(cuboid(dvec3(-40.0, 2.0, -3.0), dvec3(-25.0, 18.0, 9.0))),
    )
}

/// Every way a setup may turn the part: each axis up, and each axis square
/// to it along X.
fn every_orientation() -> Vec<Orientation> {
    let all: Vec<Orientation> = Axis::ALL
        .iter()
        .flat_map(|&z| Axis::ALL.iter().map(move |&x| Orientation { z, x }))
        .filter(|o| o.check().is_ok())
        .collect();
    assert_eq!(all.len(), 24);
    all
}

/// However the part sits, of the 24 ways, and wherever its work zero is: the
/// clamp is a block standing from the stock's bottom to 18 mm over its top,
/// turned 30° about its middle, which is 10 mm inside the stock's left side
/// and at Y30 from the work zero; the screw a prism round its 6 mm circle,
/// 15 mm past the stock's right side and halfway along it, from the stock's
/// bottom to Z4, never inside the circle and within the job's tolerance
/// outside it; and the vise the model, standing on the bed where its own
/// transform puts it, the work zero taken off, whichever way the part is
/// turned: as drawn with none, and with the setup's way up as its transform,
/// as a file of format 3 is read, where the frame puts the model's.
#[test]
fn fixtures_stand_where_the_frame_says() {
    let (part, vise) = part_and_vise();
    let bodies: Bodies<'_> = [("m", &part), ("vise", &vise)].into_iter().collect();
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for o in every_orientation() {
        for origin in [Origin::default(), Origin::stock_corner()] {
            let mut j = fixtured(StockSpec::AroundModels {
                models: vec![],
                margin: [3.0, 4.0, 2.0],
                below: 1.0,
            });
            j.setups[0].places[0].orientation = o;
            j.setups[0].origin = origin.clone();
            let p = prepare(&j, 0, &bodies).unwrap();
            let s = p.stock_bounds();
            let at = format!("{o:?} {origin:?}");
            let [clamp, screw, vise_f] = &p.fixtures[..] else {
                panic!("three fixtures: {:?}", p.fixtures);
            };

            // The clamp: eight corners about its middle, turned.
            assert_eq!((clamp.name.as_str(), clamp.clearance), ("clamp", 5.0));
            let b = clamp.mesh.bounds().unwrap();
            assert_eq!(b.min.z, s.min.z, "{at}");
            assert!(close(b.max.z, s.max.z + 18.0), "{at}");
            let middle = DVec2::new(s.min.x + 10.0, 30.0);
            let (sin, cos) = 30f64.to_radians().sin_cos();
            assert_eq!(clamp.mesh.vertices().len(), 8);
            for v in clamp.mesh.vertices() {
                let d = v.truncate() - middle;
                // Turned back by 30°, a corner of the 40 by 25 block.
                let back = DVec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);
                assert!(
                    close(back.x.abs(), 20.0) && close(back.y.abs(), 12.5),
                    "{at}: {back}"
                );
            }

            // The screw: round its circle, from the table to Z4.
            assert_eq!((screw.name.as_str(), screw.clearance), ("screw", 2.0));
            let b = screw.mesh.bounds().unwrap();
            assert_eq!((b.min.z, b.max.z), (s.min.z, 4.0), "{at}");
            let centre = DVec2::new(s.max.x + 15.0, (s.min.y + s.max.y) * 0.5);
            let n = camcraft_geom::synthetic::prism_sides(6.0, j.tolerance) as usize;
            let ring = &screw.mesh.vertices()[..2 * n];
            for (k, v) in ring.iter().enumerate() {
                let out = (v.truncate() - centre).length() - 6.0;
                assert!(
                    (-1e-9..=j.tolerance + 1e-9).contains(&out),
                    "{at}: corner {k} {out}"
                );
                let next = ring[(k / n) * n + (k + 1) % n];
                let side = ((v.truncate() + next.truncate()) * 0.5 - centre).length() - 6.0;
                assert!(side.abs() < 1e-9, "{at}: side {k} {side}");
            }

            // The vise: the model's own points, on the bed as drawn.
            assert_eq!((vise_f.name.as_str(), vise_f.clearance), ("vise", 0.0));
            let drawn: Vec<DVec3> = vise
                .mesh()
                .vertices()
                .iter()
                .map(|&q| q - p.places[0].frame.origin)
                .collect();
            assert_eq!(vise_f.mesh.vertices(), &drawn[..], "{at}");
            assert_eq!(vise_f.mesh.triangles(), vise.mesh().triangles());
            // Turned as the setup is, where the frame has the model's.
            if let crate::job::FixtureShape::Model { transform, .. } =
                &mut j.setups[0].fixtures[2].shape
            {
                *transform = crate::job::Transform::default().turned(o);
            }
            let p = prepare(&j, 0, &bodies).unwrap();
            let turned = &p.fixtures[2].mesh;
            for (v, &q) in turned.vertices().iter().zip(vise.mesh().vertices()) {
                let want = p.places[0].frame.to_setup(q);
                assert!(v.distance(want) < 1e-6, "{at}: {v} for {want}");
            }
            assert_eq!(turned.triangles(), vise.mesh().triangles());
        }
    }
}

/// A fixture of a model its job reads turned and scaled stands turned and
/// scaled: its file's points by the fixture's transform on top of the
/// model's own, placed once from the file, the work zero taken off.
#[test]
fn a_fixture_of_a_turned_model_stands_turned() {
    let (part, vise) = part_and_vise();
    let bodies: Bodies<'_> = [("m", &part), ("vise", &vise)].into_iter().collect();
    let mut j = fixtured(StockSpec::AroundModels {
        models: vec![],
        margin: [3.0, 4.0, 2.0],
        below: 1.0,
    });
    let model = j.models.iter_mut().find(|m| m.name == "vise").unwrap();
    model.rotation = [0.0, 0.0, 90.0];
    model.scale = 2.0;
    let own = model.matrix();
    let transform = crate::job::Transform {
        position: [-60.0, 0.0, 0.0],
        ..Default::default()
    };
    if let crate::job::FixtureShape::Model { transform: t, .. } = &mut j.setups[0].fixtures[2].shape
    {
        *t = transform;
    }
    let p = prepare(&j, 0, &bodies).unwrap();
    let whole = transform.matrix() * own;
    let placed = &p.fixtures[2].mesh;
    for (v, &q) in placed.vertices().iter().zip(vise.mesh().vertices()) {
        let want = whole.transform_point3(q) - p.places[0].frame.origin;
        assert!(v.distance(want) < 1e-9, "{v} for {want}");
    }
    let (b, drawn) = (placed.bounds().unwrap(), vise.mesh().bounds().unwrap());
    assert!(
        (b.extent().x - 2.0 * drawn.extent().y).abs() < 1e-9,
        "turned and doubled"
    );
    assert!(
        (b.extent().y - 2.0 * drawn.extent().x).abs() < 1e-9,
        "turned and doubled"
    );
}

/// Fixtures stand beside the part, never in it: the same setup with and
/// without them has the same part, pieces, faces, bounds, stock, frame,
/// heights and shadow, however the part sits; and the vise is not machined.
#[test]
fn fixtures_change_nothing_of_the_part() {
    let (part, vise) = part_and_vise();
    let bodies: Bodies<'_> = [("m", &part), ("vise", &vise)].into_iter().collect();
    for o in every_orientation() {
        let mut with = fixtured(StockSpec::FixedBox(FixedBox::centred([30.0, 40.0, 9.0])));
        with.setups[0].places[0].orientation = o;
        with.setups[0].origin = Origin::stock_corner();
        let mut without = with.clone();
        without.setups[0].fixtures.clear();
        let (a, b) = (
            prepare(&with, 0, &bodies).unwrap(),
            prepare(&without, 0, &bodies).unwrap(),
        );
        assert_eq!(a.fixtures.len(), 3);
        assert!(b.fixtures.is_empty());
        assert_eq!(a.part, b.part, "{o:?}");
        assert_eq!(a.pieces, b.pieces);
        assert_eq!(a.faces(), b.faces());
        assert_eq!(a.model_bounds, b.model_bounds);
        assert_eq!(a.stocks, b.stocks);
        assert_eq!(a.stock_bounds(), b.stock_bounds());
        assert_eq!(a.places, b.places);
        assert_eq!(a.heights(), b.heights());
        assert_eq!(a.shadow().unwrap(), b.shadow().unwrap(), "{o:?}");
        assert!(!a.machines("vise"));
    }
}

/// A fixture's model not loaded is the error a part's is; a box or cylinder
/// whose top is not above the table is refused, saying where both are.
#[test]
fn a_fixture_that_cannot_stand_is_refused() {
    use crate::job::{FixtureShape, HeightRef};
    let (part, _) = part_and_vise();
    let bodies: Bodies<'_> = [("m", &part)].into_iter().collect();
    let j = fixtured(StockSpec::default());
    assert!(matches!(
        prepare(&j, 0, &bodies),
        Err(PrepareError::NotLoaded(n)) if n == "vise"
    ));

    let mut j = fixtured(StockSpec::default());
    j.setups[0].fixtures.truncate(2);
    if let FixtureShape::Cylinder { top, .. } = &mut j.setups[0].fixtures[1].shape {
        top.reference = HeightRef::StockBottom;
        top.offset = -2.0;
    }
    let err = prepare(&j, 0, &bodies).unwrap_err();
    assert_eq!(
        err.to_string(),
        "fixture 'screw' stands no higher than the table, the stock's bottom: its top is \
         -2.000 mm above it; give it a top above the table"
    );
}

/// A fixture's model with corners but no triangles is nothing to keep clear
/// of, and is refused as a part's model with no geometry is, wherever it is
/// in the setup's order: never left out, which would move every fixture
/// after it to another's place.
#[test]
fn a_fixture_with_no_triangles_is_refused() {
    let (part, _) = part_and_vise();
    let corners = vec![dvec3(-40.0, 2.0, -3.0), dvec3(-25.0, 18.0, 9.0)];
    let vise = Body::derived(TriMesh::new(corners, Vec::new()).unwrap());
    let bodies: Bodies<'_> = [("m", &part), ("vise", &vise)].into_iter().collect();
    let mut j = fixtured(StockSpec::default());
    j.setups[0].fixtures.rotate_right(1);
    assert_eq!(j.setups[0].fixtures[0].name, "vise");
    assert!(matches!(
        prepare(&j, 0, &bodies),
        Err(PrepareError::EmptyModel(n)) if n == "vise"
    ));
}
