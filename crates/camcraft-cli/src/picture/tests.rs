use camcraft_sim::stock::UnderBuilder;
use glam::{DVec2, dvec2};

use super::*;

/// `scene` drawn as `options` ask, which leave room to draw in.
fn draw(scene: &Scene<'_>, options: &Options) -> Canvas {
    super::draw(scene, options).unwrap()
}

/// A box from `lo` to `hi` as twelve triangles.
fn cube(lo: DVec3, hi: DVec3) -> TriMesh {
    let c = corners(&Aabb { min: lo, max: hi });
    let quads: [[u32; 4]; 6] = [
        [0, 1, 3, 2],
        [4, 6, 7, 5],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 5, 7, 3],
    ];
    let triangles = quads
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .collect();
    TriMesh::new(c.to_vec(), triangles).unwrap()
}

/// The stock's box: 100 mm square, 20 high, about the origin.
fn block() -> Aabb {
    Aabb {
        min: dvec3(-50.0, -50.0, 0.0),
        max: dvec3(50.0, 50.0, 20.0),
    }
}

fn options(view: View, below: bool, shown: Shown) -> Options {
    Options {
        view,
        below,
        shown,
        width: 400,
        height: None,
        fit: Fit::All,
        color_by: ColorBy::Kind,
    }
}

/// The middle of the pixels drawn in the drawing's area, other than the
/// background, as shares of its width and height from its top left.
fn middle(canvas: &Canvas) -> DVec2 {
    let drawing = canvas.height() - legend_height(canvas.width());
    let (mut sum, mut n) = (DVec2::ZERO, 0.0);
    for y in 0..drawing {
        for x in 0..canvas.width() {
            if canvas.pixel(x, y) != Some(BACKGROUND) {
                sum += dvec2(f64::from(x), f64::from(y));
                n += 1.0;
            }
        }
    }
    assert!(n > 0.0, "nothing drawn");
    sum / n / dvec2(f64::from(canvas.width()), f64::from(drawing))
}

/// A part standing in the stock's +X +Y corner is drawn on the side each
/// view puts that corner: right and up from above, right from the front and
/// the right and from above the front right, left from the back and the
/// left; and from below, left.
#[test]
fn each_view_puts_a_corner_where_it_should() {
    let part = cube(dvec3(30.0, 30.0, 0.0), dvec3(45.0, 45.0, 20.0));
    let surface =
        PartSurface::from_mesh(&part, dvec2(-50.0, -50.0), dvec2(50.0, 50.0), 1.0).unwrap();
    let scene = Scene {
        material: None,
        part: &part,
        surface: &surface,
        budget: 0.05,
        leftover: camcraft_engine::run::LEFTOVER_LIMIT,
        openings: None,
        paths: &[],
        stock_boxes: &[block()],
        fixtures: &[],
        pins: None,
        caption: "corner",
        grain: None,
    };
    let shown = Shown {
        part: true,
        ..Shown::default()
    };
    let at = |view, below| middle(&draw(&scene, &options(view, below, shown)));
    let top = at(View::Top, false);
    assert!(top.x > 0.6 && top.y < 0.4, "{top}");
    assert!(at(View::Front, false).x > 0.6);
    assert!(at(View::Right, false).x > 0.6);
    assert!(at(View::Iso, false).x > 0.6);
    assert!(at(View::Back, false).x < 0.4);
    assert!(at(View::Left, false).x < 0.4);
    let bottom = at(View::Top, true);
    assert!(bottom.x < 0.4 && bottom.y < 0.4, "{bottom}");
    assert!(at(View::Iso, true).x > 0.6);
}

/// The camera's right, up and the way it looks are square to each other,
/// and up is up wherever it can be.
#[test]
fn every_camera_is_square() {
    for view in [
        View::Top,
        View::Front,
        View::Back,
        View::Left,
        View::Right,
        View::Iso,
    ] {
        for below in [false, true] {
            let c = Camera::of(view, below);
            assert!(c.d.dot(c.r).abs() < 1e-12 && c.d.dot(c.u).abs() < 1e-12);
            assert!(c.r.dot(c.u).abs() < 1e-12);
            if view != View::Top {
                assert!(c.u.z > 0.0, "{view:?}");
            }
        }
    }
}

/// What a column holds that the one beside it does not.
#[test]
fn a_side_shows_what_its_neighbour_does_not_cover() {
    assert_eq!(uncovered(&[(0.0, 10.0)], &[]), vec![(0.0, 10.0)]);
    assert_eq!(uncovered(&[(0.0, 10.0)], &[(0.0, 4.0)]), vec![(4.0, 10.0)]);
    assert_eq!(
        uncovered(&[(0.0, 10.0)], &[(2.0, 3.0), (5.0, 12.0)]),
        vec![(0.0, 2.0), (3.0, 5.0)]
    );
    assert!(uncovered(&[(0.0, 10.0)], &[(-1.0, 11.0)]).is_empty());
}

/// A block whose middle is hollowed from below, 5 mm short of its top.
fn hollowed() -> Stock {
    let stock = Stock::block(dvec2(-50.0, -50.0), dvec2(50.0, 50.0), 20.0, 0.0, 1.0).unwrap();
    let field = stock.top().clone();
    let mut under = UnderBuilder::new(stock);
    for iy in 0..field.ny() {
        for ix in 0..field.nx() {
            let p = field.position(ix, iy).unwrap();
            if p.x.abs() < 20.0 && p.y.abs() < 20.0 {
                under.remove(ix, iy, 0.0, 15.0);
            }
        }
    }
    under.build().unwrap()
}

/// The material, the part judged against it and paths over it, drawn twice,
/// are the same bytes; material left well above the part is in the
/// leftover's colours; and a hollow cut from below shows from below, darker
/// than the block's floor round it.
#[test]
fn material_is_drawn_as_the_verifier_judges_it() {
    let part = cube(dvec3(-40.0, -40.0, 0.0), dvec3(40.0, 40.0, 10.0));
    let surface =
        PartSurface::from_mesh(&part, dvec2(-50.0, -50.0), dvec2(50.0, 50.0), 1.0).unwrap();
    let stock = hollowed();
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-45.0, -45.0, 30.0)).unwrap();
    path.feed_to(dvec3(-45.0, -45.0, 20.0), MoveRole::Plunge, 300.0)
        .unwrap();
    path.feed_to(dvec3(45.0, 45.0, 20.0), MoveRole::Cut, 1000.0)
        .unwrap();
    let paths = [&path];
    let scene = Scene {
        material: Some(&stock),
        part: &part,
        surface: &surface,
        budget: 0.05,
        leftover: camcraft_engine::run::LEFTOVER_LIMIT,
        openings: None,
        paths: &paths,
        stock_boxes: &[block()],
        fixtures: &[],
        pins: None,
        caption: "hollow",
        grain: None,
    };
    let all = Shown::of(&[Show::Stock, Show::Paths, Show::Outline, Show::Part]);
    let iso = draw(&scene, &options(View::Iso, false, all));
    assert_eq!(
        iso.bytes(),
        draw(&scene, &options(View::Iso, false, all)).bytes()
    );
    let yellow = (0..iso.height())
        .flat_map(|y| (0..iso.width()).map(move |x| (x, y)))
        .filter_map(|(x, y)| iso.pixel(x, y))
        .filter(|[r, g, b]| r > g && g > b && *r > 120 && *b < 60)
        .count();
    assert!(yellow > 1000, "{yellow} yellow pixels");
    let cut = ROLES[0].0;
    assert!(
        (0..iso.height()).any(|y| (0..iso.width()).any(|x| iso.pixel(x, y) == Some(cut))),
        "no cut drawn"
    );

    let below = draw(&scene, &options(View::Top, true, Shown::of(&[Show::Stock])));
    let (w, h) = (below.width(), below.height() - legend_height(below.width()));
    let middle = below.pixel(w / 2, h / 2).unwrap();
    let edge = below.pixel(w / 2, h / 2 + h * 2 / 5).unwrap();
    assert!(middle[0] < edge[0], "{middle:?} not darker than {edge:?}");
}

/// A clamp over the stock's edge is drawn solid in the fixture's colour, and
/// its clearance round it at its top, from above where nothing stands over
/// it; behind a block taller than it, seen from the front, neither is seen;
/// not asked for, neither is drawn.
#[test]
fn a_fixture_is_drawn_with_its_clearance_where_it_is_seen() {
    let part = cube(dvec3(-40.0, -40.0, 0.0), dvec3(40.0, 40.0, 30.0));
    let surface =
        PartSurface::from_mesh(&part, dvec2(-50.0, -50.0), dvec2(50.0, 50.0), 1.0).unwrap();
    let clamp = PlacedFixture {
        name: "clamp".into(),
        clearance: 5.0,
        mesh: cube(dvec3(-10.0, 45.0, 0.0), dvec3(10.0, 60.0, 25.0)),
    };
    let fixtures = [clamp];
    let scene = Scene {
        material: None,
        part: &part,
        surface: &surface,
        budget: 0.05,
        leftover: camcraft_engine::run::LEFTOVER_LIMIT,
        openings: None,
        paths: &[],
        stock_boxes: &[block()],
        fixtures: &fixtures,
        pins: None,
        caption: "clamp",
        grain: None,
    };
    // In the drawing, the legend's swatches left out.
    let count = |c: &Canvas, f: &dyn Fn([u8; 3]) -> bool| {
        (0..c.height() - legend_height(c.width()))
            .flat_map(|y| (0..c.width()).map(move |x| (x, y)))
            .filter_map(|(x, y)| c.pixel(x, y))
            .filter(|p| f(*p))
            .count()
    };
    // Violet: blue the most, red over green.
    let violet = |[r, g, b]: [u8; 3]| b > r && r > g && b > 100;
    let shown = Shown::of(&[Show::Part, Show::Fixtures]);
    let top = draw(&scene, &options(View::Top, false, shown));
    assert!(count(&top, &violet) > 500, "the clamp is drawn");
    // Its clearance: the outline's own colour, beyond the clamp's sides.
    let drawing = top.height() - legend_height(top.width());
    let outline = (0..drawing)
        .flat_map(|y| (0..top.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| top.pixel(x, y) == Some(FIXTURE))
        .count();
    assert!(outline > 50, "{outline} pixels of the clearance");
    let front = draw(&scene, &options(View::Front, false, shown));
    assert_eq!(count(&front, &violet), 0, "hidden behind the part");
    let none = draw(&scene, &options(View::Top, false, Shown::of(&[Show::Part])));
    assert_eq!(count(&none, &violet), 0, "not asked for");
}

/// The light comes from above the eye's right in every view: a face turned
/// to the picture's right is lit more than one turned to its left, and one
/// turned up more than one turned down.
#[test]
fn the_light_is_above_the_eyes_right() {
    for view in [
        View::Top,
        View::Front,
        View::Back,
        View::Left,
        View::Right,
        View::Iso,
    ] {
        for below in [false, true] {
            let c = Camera::of(view, below);
            let light = c.light();
            assert!(c.r.dot(light) > -c.r.dot(light), "{view:?} {below}");
            assert!(c.u.dot(light) > -c.u.dot(light), "{view:?} {below}");
        }
    }
}

/// A height that leaves no room to draw in above the legend is refused,
/// saying the least there is at that width, rather than drawn upside down or
/// never finished; the least is drawn.
#[test]
fn a_picture_too_low_to_draw_in_is_refused() {
    let part = cube(dvec3(10.0, 10.0, 0.0), dvec3(40.0, 40.0, 10.0));
    let surface =
        PartSurface::from_mesh(&part, dvec2(-50.0, -50.0), dvec2(50.0, 50.0), 1.0).unwrap();
    let scene = Scene {
        material: None,
        part: &part,
        surface: &surface,
        budget: 0.1,
        leftover: 1.0,
        openings: None,
        paths: &[],
        stock_boxes: &[block()],
        fixtures: &[],
        pins: None,
        caption: "low",
        grain: None,
    };
    let shown = Shown::of(&[Show::Part]);
    let least = least_height(1600);
    for height in [100, 190, least - 1] {
        let asked = Options {
            width: 1600,
            height: Some(height),
            ..options(View::Iso, false, shown)
        };
        let refused = super::draw(&scene, &asked).unwrap_err();
        assert!(
            refused.contains(&format!("1600 pixels wide is at least {least} high")),
            "{refused}"
        );
    }
    let asked = Options {
        width: 1600,
        height: Some(least),
        ..options(View::Iso, false, shown)
    };
    assert_eq!(draw(&scene, &asked).height(), least);
}

/// A PNG written from a picture reads back as the same pixels.
#[test]
fn a_png_holds_the_picture() {
    let mut canvas = Canvas::new(7, 5, BACKGROUND);
    canvas.rect(1, 1, 3, 2, GOUGE);
    let bytes = png(&canvas).unwrap();
    let decoder = ::png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (7, 5));
    assert_eq!(&buf[..info.buffer_size()], canvas.bytes().as_slice());
}
