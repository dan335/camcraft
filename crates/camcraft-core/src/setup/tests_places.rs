//! A setup that holds its layouts at several places (decision 0091, stage
//! 3): each place stands its layout its own way up, where its position puts
//! it on the bed, and the setup's one work zero is measured from there.

use super::*;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_job::{
    Along, BoxOf, LayoutPart, LayoutPlace, ModelDef, PointRef, Repeat, Snap, StockDef,
};
use glam::{DVec2, dvec3};

/// A job of model `m`, a part of layout `l` with a block round it 2 mm
/// wider each side and 1 mm higher, and a setup holding the layout at each
/// of `places`: a position and a way up.
fn job_at(places: &[([f64; 3], Orientation)]) -> Job {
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
        spec: StockSpec::AroundModels {
            models: vec![],
            margin: [2.0, 2.0, 1.0],
            below: 0.0,
        },
    });
    j.layouts.push(layout);
    let mut setup = Setup::new("top");
    setup.places = places
        .iter()
        .map(|&(position, orientation)| LayoutPlace {
            position,
            orientation,
            ..LayoutPlace::of("l")
        })
        .collect();
    j.setups.push(setup);
    j
}

/// A closed box from (0, 0, 0) to (10, 20, 5).
fn brick() -> TriMesh {
    camcraft_geom::synthetic::cuboid(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 20.0, 5.0))
}

const UP: Orientation = Orientation {
    z: Axis::PosZ,
    x: Axis::PosX,
};

/// Turned a quarter about Z: the layout's X along the setup's Y.
const QUARTER: Orientation = Orientation {
    z: Axis::PosZ,
    x: Axis::PosY,
};

/// One layout at four places: four copies of its part and four blocks, each
/// exactly the first place's moved by its place's position; each place's
/// frame the setup's work zero less its position, and the grain one way in
/// all of them.
#[test]
fn a_layout_at_four_places_is_laid_four_times() {
    let body = Body::derived(brick());
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    let at = [
        [0.0, 0.0, 0.0],
        [100.0, 0.0, 0.0],
        [0.0, 100.0, 0.0],
        [100.0, 100.0, 0.0],
    ];
    let j = job_at(&at.map(|p| (p, UP)));
    let p = prepare(&j, 0, &bodies).unwrap();
    assert_eq!(p.places.len(), 4);
    assert_eq!(p.pieces.len(), 4);
    assert_eq!(p.stocks.len(), 4);
    let one = prepare(&job_at(&[(at[0], UP)]), 0, &bodies).unwrap();
    let n = one.part.len();
    for (k, by) in at.iter().map(|&a| DVec3::from_array(a)).enumerate() {
        let piece = &p.pieces[k];
        assert_eq!((piece.place, piece.copy), (k, k));
        let place = &p.places[k];
        assert_eq!(place.blocks, k..k + 1);
        assert_eq!(place.frame.origin, -by);
        assert_eq!(place.position, by);
        assert_eq!(p.stocks[k], one.stocks[0].translated(by));
        for t in 0..n {
            let want = one.part.triangle(t).unwrap().map(|v| v + by);
            assert_eq!(p.part.triangle(k * n + t).unwrap(), want, "place {k}");
        }
    }
    // Every copy is found where its place stands it.
    let seats = p.seats(&bodies, "m").unwrap();
    assert_eq!(seats.len(), 4);
    assert!(seats.iter().zip(&p.places).all(|(s, q)| s.frame == q.frame));
    assert_eq!(p.level(DVec2::X), Level::One(Some(DVec2::X)));
    // One place where it is lays out as a setup did before places.
    assert_eq!(one.places[0].frame, Frame::default());
}

/// Places turned different ways stand their layouts each its own way: a
/// quarter turned and a face down place beside one as drawn. Each copy is
/// its layout's part taken into the setup by its own place's frame, and the
/// grain is laid two ways, so it is read block by block.
#[test]
fn places_turned_differently_stand_each_its_own_way() {
    let body = Body::derived(brick());
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    let places = [
        ([0.0, 0.0, 0.0], UP),
        ([100.0, 0.0, 0.0], QUARTER),
        ([200.0, 0.0, 0.0], UP.flipped()),
    ];
    let p = prepare(&job_at(&places), 0, &bodies).unwrap();
    let n = brick().len();
    for (k, (at, o)) in places.iter().enumerate() {
        let frame = Frame {
            orientation: *o,
            origin: -DVec3::from_array(*at),
        };
        assert_eq!(p.places[k].frame, frame);
        for t in 0..n {
            let want = brick().triangle(t).unwrap().map(|v| frame.to_setup(v));
            let got = p.part.triangle(k * n + t).unwrap();
            for (a, b) in got.iter().zip(&want) {
                assert!(a.distance(*b) < 1e-12, "place {k}: {a} not {b}");
            }
        }
        // Its block is round its own copy, as it stands.
        let block = p.stocks[k];
        let copy = brick()
            .mapped(|v| frame.to_setup(v))
            .unwrap()
            .bounds()
            .unwrap();
        assert!(
            block.min.x <= copy.min.x - 2.0 + 1e-9 && block.max.x >= copy.max.x + 2.0 - 1e-9,
            "place {k}: {block:?} round {copy:?}"
        );
    }
    assert_eq!(p.level(DVec2::X), Level::Differs);
    let grains = grains(&p.places, &p.stocks, Some(DVec2::X));
    let middle = |k: usize| ((p.stocks[k].min + p.stocks[k].max) / 2.0).truncate();
    assert_eq!(grains.at(middle(0)), Some(DVec2::X));
    let turned = grains.at(middle(1)).unwrap();
    assert!(turned.x.abs() < 1e-12 && (turned.y.abs() - 1.0).abs() < 1e-12);
}

/// Two places whose blocks overlap seen from above are refused, naming
/// both; blocks that only touch are apart.
#[test]
fn places_whose_blocks_overlap_are_refused() {
    let body = Body::derived(brick());
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    // The block is 14 mm across X: -2 to 12.
    let e = prepare(
        &job_at(&[([0.0; 3], UP), ([13.0, 0.0, 0.0], UP)]),
        0,
        &bodies,
    )
    .unwrap_err();
    assert!(
        matches!(&e, PrepareError::PlacesOverlap { setup, first, second }
            if setup == "top" && first == "place 1 (layout 'l')" && second == "place 2 (layout 'l')"),
        "{e:?}"
    );
    assert!(e.to_string().contains("move one of them"), "{e}");
    prepare(
        &job_at(&[([0.0; 3], UP), ([14.0, 0.0, 0.0], UP)]),
        0,
        &bodies,
    )
    .unwrap();
}

/// The work zero is one for the setup: from the model's own zero it is
/// where place positions are measured from, at a box's point the box round
/// every place's blocks, and picked on a model only where the model stands
/// once, as it does not at two places.
#[test]
fn the_work_zero_is_one_for_every_place() {
    let body = Body::derived(brick());
    let bodies: Bodies<'_> = [("m", &body)].into_iter().collect();
    let mut j = job_at(&[([0.0; 3], UP), ([100.0, 50.0, 0.0], UP)]);
    j.setups[0].origin = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Min,
        y: Along::Min,
        z: Along::Max,
        offset: [0.0; 3],
    };
    let p = prepare(&j, 0, &bodies).unwrap();
    // The blocks: -2..12 by -2..22 by 0..6, and the same 100, 50 along.
    assert_eq!(p.origin, dvec3(-2.0, -2.0, 6.0));
    let all = Aabb::union_all(&p.stocks).unwrap();
    assert_eq!(all.min.truncate(), DVec2::ZERO);
    assert_eq!(all.max, dvec3(114.0, 74.0, 0.0));

    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "m".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    let e = prepare(&j, 0, &bodies).unwrap_err();
    assert!(
        matches!(e, PrepareError::NotOnce { ref model, copies: 2 } if model == "m"),
        "{e:?}"
    );
    j.setups[0].places.pop();
    prepare(&j, 0, &bodies).unwrap();
}

/// Two layouts in one setup: each place machines its own layout's parts,
/// each body as its layout gives it, and the copies are numbered across
/// the places.
#[test]
fn two_layouts_in_one_setup_each_stand_their_own_parts() {
    let body = Body::derived(brick());
    let wide = Body::derived(camcraft_geom::synthetic::cuboid(
        dvec3(0.0, 0.0, 0.0),
        dvec3(30.0, 10.0, 5.0),
    ));
    let mut j = job_at(&[([0.0; 3], UP)]);
    j.models.push(ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "w".into(),
        path: "w.stl".into(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let mut other = j.layouts[0].clone();
    other.name = "other".into();
    other.parts = vec![LayoutPart::of("w"), LayoutPart::of("m")];
    j.layouts.push(other);
    j.setups[0].places.push(LayoutPlace {
        position: [0.0, 100.0, 0.0],
        ..LayoutPlace::of("other")
    });
    let one = [Stand::NONE];
    let bodies = Bodies::default()
        .and_standing("l", [(0, "m", &body, Cow::Borrowed(&one[..]))])
        .and_standing(
            "other",
            [
                (0, "w", &wide, Cow::Borrowed(&one[..])),
                (1, "m", &body, Cow::Borrowed(&one[..])),
            ],
        );
    let p = prepare(&j, 0, &bodies).unwrap();
    let said: Vec<(&str, usize, usize)> = p
        .pieces
        .iter()
        .map(|q| (q.model.as_str(), q.copy, q.place))
        .collect();
    assert_eq!(said, [("m", 0, 0), ("w", 0, 1), ("m", 1, 1)]);
    let w = p.seat(&bodies, "w", 0).unwrap();
    assert_eq!(w.to_setup(dvec3(30.0, 10.0, 5.0)), dvec3(30.0, 110.0, 5.0));
    // Narrowed to one model, it machines that one wherever it stands.
    j.setups[0].models = vec!["w".into()];
    let p = prepare(&j, 0, &bodies).unwrap();
    assert_eq!(p.pieces.len(), 1);
    assert_eq!(p.pieces[0].place, 1);
}

/// One model laid twice in one layout (decision 0114): each part its own
/// body where its transform puts it, the model's copies numbered across its
/// parts in the layout's order, a block round both, and a pick on the model
/// found on each. Two that overlap seen from above are refused, naming both
/// as the app does; and a work zero picked on the model, which stands twice,
/// is no one place.
#[test]
fn a_model_laid_twice_in_a_layout_stands_twice() {
    let body = Body::derived(brick());
    let moved = Body::derived(camcraft_geom::synthetic::cuboid(
        dvec3(100.0, 0.0, 0.0),
        dvec3(110.0, 20.0, 5.0),
    ));
    let mut j = job_at(&[([0.0; 3], UP)]);
    let mut second = LayoutPart::of("m");
    second.transform.position = [100.0, 0.0, 0.0];
    j.layouts[0].parts.push(second);
    assert_eq!(j.layouts[0].models().collect::<Vec<_>>(), ["m"]);
    assert_eq!(j.layouts[0].copies("m"), (2, None));
    let one = [Stand::NONE];
    let bodies = Bodies::default().and_standing(
        "l",
        [
            (0, "m", &body, Cow::Borrowed(&one[..])),
            (1, "m", &moved, Cow::Borrowed(&one[..])),
        ],
    );
    let p = prepare(&j, 0, &bodies).unwrap();
    let said: Vec<(usize, usize)> = p.pieces.iter().map(|q| (q.part, q.copy)).collect();
    assert_eq!(said, [(0, 0), (1, 1)]);
    assert_eq!(p.stocks[0].min, dvec3(-2.0, -2.0, 0.0));
    assert_eq!(p.stocks[0].max, dvec3(112.0, 22.0, 6.0));
    let seats = p.seats(&bodies, "m").unwrap();
    assert_eq!(seats.len(), 2);
    assert_eq!(
        seats[1].to_setup(dvec3(110.0, 20.0, 5.0)),
        dvec3(110.0, 20.0, 5.0)
    );
    assert_eq!(
        p.seat_of(&bodies, &p.pieces[1])
            .unwrap()
            .body
            .mesh()
            .bounds(),
        moved.mesh().bounds()
    );

    // Its second part over its first, seen from above.
    let over = Body::derived(camcraft_geom::synthetic::cuboid(
        dvec3(5.0, 0.0, 10.0),
        dvec3(15.0, 20.0, 15.0),
    ));
    let bodies = Bodies::default().and_standing(
        "l",
        [
            (0, "m", &body, Cow::Borrowed(&one[..])),
            (1, "m", &over, Cow::Borrowed(&one[..])),
        ],
    );
    let e = prepare(&j, 0, &bodies).unwrap_err();
    assert!(
        matches!(
            &e,
            PrepareError::PartsOverlap {
                first: 1,
                second: 2,
                ..
            }
        ),
        "{e}"
    );
    assert!(e.to_string().contains("'m' and 'm (2)'"), "{e}");

    // A work zero on a point of it is no one place.
    let bodies = Bodies::default().and_standing(
        "l",
        [
            (0, "m", &body, Cow::Borrowed(&one[..])),
            (1, "m", &moved, Cow::Borrowed(&one[..])),
        ],
    );
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "m".into(),
            at: [0.0, 0.0, 5.0],
            snap: Snap::Vertex,
            index: 0,
        },
        offset: [0.0; 3],
    };
    let e = prepare(&j, 0, &bodies).unwrap_err();
    assert!(
        matches!(e, PrepareError::NotOnce { ref model, copies: 2 } if model == "m"),
        "{e:?}"
    );
}

/// A part repeated in a grid (decision 0114) stands a copy at each place of
/// it, row by row along Y and each row along X, each copy its size and the
/// gap from the one before; the stock round the models is round them all.
/// Repeated once each way, it stands as a part not repeated does, where it
/// is.
#[test]
fn a_part_repeated_in_a_grid_stands_a_copy_at_each_place_of_it() {
    let body = Body::derived(brick());
    let mut j = job_at(&[([0.0; 3], UP)]);
    j.layouts[0].parts[0].repeat = Repeat {
        across: 3,
        down: 2,
        gap: 5.0,
    };
    let arrangement = Arrangement::default();
    let bodies = Bodies::arranged([(0, "m", &body, &j.layouts[0].parts[0])], &arrangement, "l");
    let p = prepare(&j, 0, &bodies).unwrap();
    let at: Vec<(usize, DVec3)> = p.pieces.iter().map(|q| (q.copy, q.stand.offset)).collect();
    assert_eq!(
        at,
        [
            (0, dvec3(0.0, 0.0, 0.0)),
            (1, dvec3(15.0, 0.0, 0.0)),
            (2, dvec3(30.0, 0.0, 0.0)),
            (3, dvec3(0.0, 25.0, 0.0)),
            (4, dvec3(15.0, 25.0, 0.0)),
            (5, dvec3(30.0, 25.0, 0.0)),
        ]
    );
    assert_eq!(p.pieces[0].stand, Stand::NONE);
    assert_eq!(p.stocks[0].min, dvec3(-2.0, -2.0, 0.0));
    assert_eq!(p.stocks[0].max, dvec3(42.0, 47.0, 6.0));
    assert_eq!(p.part.len(), 6 * brick().len());

    j.layouts[0].parts[0].repeat = Repeat::default();
    let bodies = Bodies::arranged([(0, "m", &body, &j.layouts[0].parts[0])], &arrangement, "l");
    let copies = bodies.part("l", 0, "m").unwrap();
    assert!(matches!(copies.stands, Cow::Borrowed(s) if s == WHERE_IT_IS));
}
