//! The ray rule on stocks built by hand, against hits worked out by hand, and
//! what is laid out for it.
//!
//! Every stock here is a block at 1 mm, its floor at 0 and its top at 10,
//! cell `i`'s centre at `i` mm, so cell `i` spans `i - 0.5` to `i + 0.5`.

use camcraft_geom::heightmap::narrow;
use camcraft_sim::stock::{MoveClass, SimMove, Stock, SweptTool, UnderBuilder};
use glam::{IVec2, Vec2, Vec3, dvec2, dvec3};

use super::trace::{Face, Hit, STEPS, TileView};
use super::*;
use crate::stock::gpu_tiles::APRON;
use crate::stock::pyramid::Pyramid;

/// A block `nx` by `ny` cells, solid from 10 down to 0.
fn block(nx: u32, ny: u32) -> Stock {
    let max = dvec2(f64::from(nx - 1), f64::from(ny - 1));
    Stock::block(dvec2(0.0, 0.0), max, 10.0, 0.0, 1.0).unwrap()
}

/// `stock` less what lies strictly between `lo` and `hi` in every column of
/// `xs` by `ys`.
fn remove(
    stock: Stock,
    cuts: &[(
        std::ops::RangeInclusive<u32>,
        std::ops::RangeInclusive<u32>,
        f32,
        f32,
    )],
) -> Stock {
    let mut b = UnderBuilder::new(stock);
    for (xs, ys, lo, hi) in cuts {
        for iy in ys.clone() {
            for ix in xs.clone() {
                b.remove(ix, iy, *lo, *hi);
            }
        }
    }
    b.build().unwrap()
}

/// A stock turned over after a pocket (bottom raised to 4 under cells 5 to 9
/// each way) and a hole through (cells 12 to 14) were cut from its other side.
fn flipped() -> Stock {
    remove(
        block(20, 20),
        &[(5..=9, 5..=9, -1.0, 4.0), (12..=14, 12..=14, -1.0, 11.0)],
    )
}

/// A stock stood on its side after a slot was cut along it: no material
/// between 4 and 6 in rows 8 to 11.
fn slotted() -> Stock {
    remove(block(20, 20), &[(0..=19, 8..=11, 4.0, 6.0)])
}

/// One tile's textures, as uploaded, and what traces through them.
struct Drawn {
    tile: Tile,
    tops: Vec<f32>,
    pyramid: Pyramid,
    beneath: BeneathImage,
    origin: Vec2,
    floor: f32,
}

impl Drawn {
    fn of(stock: &Stock) -> Self {
        let field = stock.top();
        let (nx, ny) = (field.nx(), field.ny());
        let tiles = gpu_tiles::tiles(nx, ny);
        assert_eq!(tiles.len(), 1, "one tile");
        let tile = tiles[0];
        let floor = narrow(stock.floor());
        let mut tops = vec![floor; tile.tex_w as usize * tile.tex_h as usize];
        for y in 0..tile.h {
            for x in 0..tile.w {
                if let Some((gx, gy)) = tile.global(x, y, nx, ny) {
                    tops[(y * tile.tex_w + x) as usize] = field.get(gx, gy).unwrap() as f32;
                }
            }
        }
        let pyramid = Pyramid::new(tile.tex_w, tile.tex_h, |x, y| {
            tops[(y * tile.tex_w + x) as usize]
        });
        let o = field.origin();
        Self {
            tile,
            origin: Vec2::new(
                narrow(o.x + tile.x0 as f64 * field.pitch()),
                narrow(o.y + tile.y0 as f64 * field.pitch()),
            ),
            tops,
            pyramid,
            beneath: BeneathImage::of(stock).unwrap(),
            floor,
        }
    }

    fn view(&self) -> TileView<'_> {
        TileView {
            tile: self.tile,
            tops: &self.tops,
            pyramid: &self.pyramid,
            beneath: &self.beneath.tiles[0],
            origin: self.origin,
            pitch: 1.0,
            floor: self.floor,
        }
    }

    /// The ray from `eye` toward `dir`.
    fn trace(&self, eye: [f32; 3], dir: [f32; 3]) -> (Option<Hit>, u32) {
        self.view()
            .trace(Vec3::from(eye), Vec3::from(dir).normalize())
    }

    /// The stock column of a tile's cell.
    fn column(&self, cell: IVec2) -> (i32, i32) {
        (cell.x - APRON as i32, cell.y - APRON as i32)
    }
}

/// Where a ray from `eye` toward `dir` stops: the point, what it met, and the
/// stock column.
fn hit(d: &Drawn, eye: [f32; 3], dir: [f32; 3]) -> Option<([f32; 3], Face, (i32, i32))> {
    let (h, steps) = d.trace(eye, dir);
    assert!(steps < STEPS, "{steps} steps from {eye:?} toward {dir:?}");
    h.map(|h| (h.at.to_array(), h.face, d.column(h.cell)))
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

/// Assert a ray stops at `at`, on `face`, in `column`.
#[track_caller]
fn stops(d: &Drawn, eye: [f32; 3], dir: [f32; 3], at: [f32; 3], face: Face, column: (i32, i32)) {
    let got = hit(d, eye, dir);
    match got {
        Some((p, f, c)) if near(p, at) && f == face && c == column => {}
        _ => panic!("from {eye:?} toward {dir:?}: {got:?}, not {at:?} {face:?} {column:?}"),
    }
}

/// Assert a ray passes through.
#[track_caller]
fn passes(d: &Drawn, eye: [f32; 3], dir: [f32; 3]) {
    let got = hit(d, eye, dir);
    assert!(got.is_none(), "from {eye:?} toward {dir:?}: {got:?}");
}

const UP: [f32; 3] = [0.0, 0.0, 1.0];
const DOWN: [f32; 3] = [0.0, 0.0, -1.0];

/// Turned over: from below, the pocket's raised bottom and the hole through;
/// from above, the top over both; from below at a slant, the pocket's side
/// and the hole's.
#[test]
fn a_stock_turned_over_shows_its_pocket_and_its_hole_from_below() {
    let d = Drawn::of(&flipped());
    assert!(d.beneath.tiles[0].voids.is_none(), "a flip has no voids");
    assert_eq!((d.beneath.voided, d.beneath.filled), (0, 0));
    // From below.
    stops(
        &d,
        [7.0, 7.0, -50.0],
        UP,
        [7.0, 7.0, 4.0],
        Face::Bottom,
        (7, 7),
    );
    stops(
        &d,
        [2.0, 2.0, -50.0],
        UP,
        [2.0, 2.0, 0.0],
        Face::Bottom,
        (2, 2),
    );
    passes(&d, [13.0, 13.0, -50.0], UP);
    // From above, the top over the pocket; the hole is through.
    stops(
        &d,
        [7.0, 7.0, 50.0],
        DOWN,
        [7.0, 7.0, 10.0],
        Face::Top,
        (7, 7),
    );
    passes(&d, [13.0, 13.0, 50.0], DOWN);
    // Up into the pocket at 45 degrees along +X: its side at x = 9.5, 2.5 up.
    stops(
        &d,
        [6.0, 7.0, -1.0],
        [1.0, 0.0, 1.0],
        [9.5, 7.0, 2.5],
        Face::Wall,
        (10, 7),
    );
    // Up through the hole along +X: its side at x = 14.5, half a millimetre up.
    stops(
        &d,
        [13.0, 13.0, -1.0],
        [1.0, 0.0, 1.0],
        [14.5, 13.0, 0.5],
        Face::Wall,
        (15, 13),
    );
    // Steeply up into the pocket, 4 up for 1 along: in at x = 6.25 and onto
    // its bottom at 4, at x = 7.25.
    stops(
        &d,
        [6.0, 7.0, -1.0],
        [1.0, 0.0, 4.0],
        [7.25, 7.0, 4.0],
        Face::Bottom,
        (7, 7),
    );
}

/// A ray through a corner comes in by the side with no material beside it,
/// and one a hair short of a corner meets the column beside it, not the one
/// past it. Level inside the hole through, 5 up, from the middle of column (14, 13)
/// along the diagonal: it crosses the corner at (14.5, 13.5), which column
/// (15, 13) beside it and column (14, 14) of the hole share, and leans into
/// column (15, 14), the hole's side. It crossed the line along X last (the
/// two are crossed at once, and the trace takes Y's then), but column
/// (15, 13) across that side is material: it came in from the hole, across
/// the side that faces -X.
#[test]
fn a_ray_through_a_corner_comes_in_by_the_open_side() {
    let d = Drawn::of(&flipped());
    let (hit, _) = d.trace([14.0, 13.0, 5.0], [1.0, 1.0, 0.0]);
    let hit = hit.unwrap();
    assert!(near(hit.at.to_array(), [14.5, 13.5, 5.0]), "{hit:?}");
    assert_eq!((hit.face, d.column(hit.cell)), (Face::Wall, (15, 14)));
    assert_eq!(hit.n, Vec3::NEG_X, "the side facing the hole");
    let beside = |x: i32, y: i32| IVec2::new(x, y) + APRON as i32;
    assert!(d.view().solid_at(beside(15, 13), 5.0));
    assert!(!d.view().solid_at(beside(14, 14), 5.0));
    // A hair short of the corner, 0.0004 under it: into column (15, 13),
    // the hole's side beside it, not past it into column (15, 14).
    let (hit, _) = d.trace([14.0, 12.9996, 5.0], [1.0, 1.0, 0.0]);
    let hit = hit.unwrap();
    assert!(near(hit.at.to_array(), [14.5, 13.4996, 5.0]), "{hit:?}");
    assert_eq!((d.column(hit.cell), hit.n), ((15, 13), Vec3::NEG_X));
    // Off the corner, by the side it crosses.
    let (hit, _) = d.trace([14.0, 13.2, 5.0], [1.0, 1.0, 0.0]);
    assert_eq!(hit.unwrap().n, Vec3::NEG_X);
    let (hit, _) = d.trace([14.0, 12.8, 5.0], [1.0, 1.0, 0.0]);
    let hit = hit.unwrap();
    assert_eq!((d.column(hit.cell), hit.n), ((15, 13), Vec3::NEG_X));
}

/// On its side: a ray along the slot passes through it; one over or under it
/// meets the end; one sloping down inside it meets its floor; one turning
/// inside it meets its side; from above and below, the top and the bottom.
#[test]
fn a_stock_on_its_side_shows_its_slot_from_each_side() {
    let d = Drawn::of(&slotted());
    assert!(d.beneath.tiles[0].voids.is_some());
    assert_eq!((d.beneath.voided, d.beneath.filled), (80, 0));
    passes(&d, [-30.0, 9.2, 5.0], [1.0, 0.0, 0.0]);
    passes(&d, [40.0, 9.2, 5.0], [-1.0, 0.0, 0.0]);
    stops(
        &d,
        [-30.0, 9.2, 7.0],
        [1.0, 0.0, 0.0],
        [-0.5, 9.2, 7.0],
        Face::Wall,
        (0, 9),
    );
    stops(
        &d,
        [-30.0, 9.2, 3.0],
        [1.0, 0.0, 0.0],
        [-0.5, 9.2, 3.0],
        Face::Wall,
        (0, 9),
    );
    // Down 1 in 10 from 5.45 at its end: its floor, at 4, 14.5 mm in.
    stops(
        &d,
        [-10.5, 9.2, 6.45],
        [1.0, 0.0, -0.1],
        [14.0, 9.2, 4.0],
        Face::VoidFloor,
        (14, 9),
    );
    // Up 1 in 10 from 4.55 at its other end: its ceiling, at 6, 14.5 mm in.
    stops(
        &d,
        [29.5, 9.2, 3.55],
        [-1.0, 0.0, 0.1],
        [5.0, 9.2, 6.0],
        Face::VoidCeiling,
        (5, 9),
    );
    // Turning 1 in 2 toward +Y from y = 9.2 at its end: its side at y = 11.5.
    stops(
        &d,
        [-2.5, 8.2, 5.0],
        [1.0, 0.5, 0.0],
        [4.1, 11.5, 5.0],
        Face::Wall,
        (4, 12),
    );
    stops(
        &d,
        [3.0, 9.0, 50.0],
        DOWN,
        [3.0, 9.0, 10.0],
        Face::Top,
        (3, 9),
    );
    stops(
        &d,
        [3.0, 9.0, -50.0],
        UP,
        [3.0, 9.0, 0.0],
        Face::Bottom,
        (3, 9),
    );
}

/// A flat end mill of radius `0`.
struct Flat(f64);

impl SweptTool for Flat {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then_some(0.0)
    }
}

/// Cut `stock` along Y at `x`, from y = 0 to y = 19, `z` deep, by `tool`.
fn cut(stock: &mut Stock, x: f64, z: f64, tool: &Flat) {
    let moves = [0.0, 19.0].map(|y| SimMove {
        to: dvec3(x, y, z),
        class: MoveClass::MayCut,
        arc: None,
    });
    stock.sweep(&moves, tool);
}

/// Played back, a cut lowers the top into a void, and the top stands on the
/// material under it; one through a raised bottom empties its columns.
#[test]
fn a_top_cut_into_what_is_beneath_is_drawn_as_it_falls() {
    let mut stock = remove(
        block(20, 20),
        &[(8..=11, 0..=19, 4.0, 6.0), (14..=16, 0..=19, -1.0, 4.0)],
    );
    let d = Drawn::of(&stock);
    stops(
        &d,
        [9.0, 10.0, 50.0],
        DOWN,
        [9.0, 10.0, 10.0],
        Face::Top,
        (9, 10),
    );
    cut(&mut stock, 9.5, 5.0, &Flat(2.0));
    cut(&mut stock, 15.0, 3.0, &Flat(1.2));
    assert_eq!(
        stock.top().get(9, 10),
        Some(4.0),
        "down into the void, onto its floor"
    );
    assert_eq!(stock.top().get(15, 10), Some(0.0), "through, to the floor");
    // What is beneath is as it was: the tops alone have changed.
    let before = d.beneath;
    let d = Drawn::of(&stock);
    assert_eq!(d.beneath, before);
    stops(
        &d,
        [9.0, 10.0, 50.0],
        DOWN,
        [9.0, 10.0, 4.0],
        Face::Top,
        (9, 10),
    );
    stops(
        &d,
        [9.0, 10.0, -50.0],
        UP,
        [9.0, 10.0, 0.0],
        Face::Bottom,
        (9, 10),
    );
    passes(&d, [15.0, 10.0, 50.0], DOWN);
    passes(&d, [15.0, 10.0, -50.0], UP);
    // From inside the cut, at 5, where the void was and the top now is not:
    // either way, the columns either side, which still stand to 10.
    stops(
        &d,
        [10.0, 10.2, 5.0],
        [-1.0, 0.0, 0.0],
        [7.5, 10.2, 5.0],
        Face::Wall,
        (7, 10),
    );
    stops(
        &d,
        [10.0, 10.2, 5.0],
        [1.0, 0.0, 0.0],
        [11.5, 10.2, 5.0],
        Face::Wall,
        (12, 10),
    );
    // Down at a slant onto the cut's floor at 4, a millimetre along.
    stops(
        &d,
        [9.0, 10.2, 5.0],
        [1.0, 0.0, -1.0],
        [10.0, 10.2, 4.0],
        Face::Top,
        (10, 10),
    );
}

/// A column with more voids than are kept is drawn with those above filled:
/// material where the third void is, never missing material.
#[test]
fn voids_past_the_layers_are_drawn_filled() {
    let stock = remove(
        block(20, 20),
        &[
            (0..=19, 5..=6, 1.0, 2.0),
            (0..=19, 5..=6, 3.0, 4.0),
            (0..=19, 5..=6, 6.0, 7.0),
        ],
    );
    let d = Drawn::of(&stock);
    assert_eq!((d.beneath.voided, d.beneath.filled), (40, 40));
    passes(&d, [-30.0, 5.2, 1.5], [1.0, 0.0, 0.0]);
    passes(&d, [-30.0, 5.2, 3.5], [1.0, 0.0, 0.0]);
    stops(
        &d,
        [-30.0, 5.2, 6.5],
        [1.0, 0.0, 0.0],
        [-0.5, 5.2, 6.5],
        Face::Wall,
        (0, 5),
    );
}

/// Each level's bottom is the lowest under it, and each void a level holds is
/// a void in every column under it.
#[test]
fn every_level_holds_only_what_is_true_of_every_column_under_it() {
    let stock = remove(
        block(37, 21),
        &[
            (0..=36, 3..=12, 4.0, 6.0),
            (5..=20, 0..=20, 2.0, 5.0),
            (10..=30, 6..=9, 7.0, 8.5),
            (25..=36, 15..=20, -1.0, 3.0),
            (2..=4, 2..=4, -1.0, 11.0),
        ],
    );
    let d = Drawn::of(&stock);
    let b = &d.beneath.tiles[0];
    let voids = b.voids.as_ref().unwrap();
    for (l, (bl, vl)) in b.bottoms.iter().zip(voids).enumerate().skip(1) {
        let s = 1u32 << l;
        for y in 0..bl.h {
            for x in 0..bl.w {
                // A level a texel across covers all the rest.
                let xs = if bl.w == 1 {
                    0..d.tile.tex_w
                } else {
                    x * s..(x + 1) * s
                };
                let ys = if bl.h == 1 {
                    0..d.tile.tex_h
                } else {
                    y * s..(y + 1) * s
                };
                let mut lowest = NONE;
                let v = vl.get(x, y).unwrap();
                for cy in ys {
                    for cx in xs.clone() {
                        let bottom = b.bottoms[0].get(cx, cy).unwrap();
                        lowest = lowest.min(bottom);
                        // The column's material under no top at all: the tops
                        // change, what is beneath them does not.
                        let w = voids[0].get(cx, cy).unwrap();
                        let pieces = [(bottom, w[0]), (w[1], w[2]), (w[3], NONE)];
                        for (lo, hi) in [(v[0], v[1]), (v[2], v[3])] {
                            for (a, bb) in pieces {
                                assert!(
                                    !(lo < hi && a < bb) || bb <= lo || a >= hi,
                                    "level {l} ({x}, {y}): void {lo}..{hi}, material {a}..{bb} in ({cx}, {cy})"
                                );
                            }
                        }
                    }
                }
                assert_eq!(bl.get(x, y), Some(lowest), "level {l} ({x}, {y})");
            }
        }
    }
    assert!(
        voids
            .iter()
            .skip(1)
            .any(|m| m.data.iter().any(|v| v[0] < v[1])),
        "some squares share a void"
    );
}

/// The bottoms are shaded as tops are, upside down: a bottom raised into a
/// pocket sees less of the room below it by the pocket's walls, the flat
/// underside round it all of it, beside the pocket too, and so does the
/// side of the hole through: an empty column shades nothing beside it.
#[test]
fn a_raised_bottom_is_shaded_by_the_walls_round_it() {
    let d = Drawn::of(&flipped());
    let sky = &d.beneath.tiles[0].sky;
    let at = |x: u32, y: u32| sky.get(x + APRON, y + APRON).unwrap();
    let open = stock_ao::OPEN;
    assert!(at(5, 7) < open, "by the pocket's wall: {}", at(5, 7));
    assert!(at(5, 5) < at(5, 7), "in its corner: {}", at(5, 5));
    for (x, y) in [(2, 2), (4, 7), (10, 7), (11, 13), (15, 13), (19, 19)] {
        assert_eq!(at(x, y), open, "({x}, {y})");
    }
    // Past the stock, none is read; it is open.
    assert_eq!(sky.get(0, 0), Some(open));
}

/// A stock with nothing beneath lays out nothing, and is drawn as always.
#[test]
fn nothing_beneath_lays_out_nothing() {
    let stock = block(20, 20);
    assert!(BeneathImage::of(&stock).is_none());
    assert!(Kept::default().of(&stock).is_none());
    let same = remove(block(20, 20), &[]);
    assert!(same.under().is_none());
}

/// Laid out once while the stocks share what is beneath, again when not.
#[test]
fn what_is_beneath_is_laid_out_once_for_a_run() {
    let mut kept = Kept::default();
    let a = slotted();
    let first = kept.of(&a).unwrap();
    let mut b = a.clone();
    cut(&mut b, 9.5, 5.0, &Flat(2.0));
    assert!(
        Arc::ptr_eq(&first, &kept.of(&b).unwrap()),
        "a cut shares it"
    );
    let other = flipped();
    let second = kept.of(&other).unwrap();
    assert!(!Arc::ptr_eq(&first, &second));
    drop(a);
}

/// Known by the `Under` the stocks share, not by what it holds or where it
/// lies: the same one, from any stock that shares it, is not laid out again;
/// another holding the same is, and so is the first once another came
/// between; and the one kept is held, so none made after it is taken for it.
#[test]
fn what_is_kept_is_known_by_the_under_it_was_laid_out_from() {
    let mut kept = Kept::default();
    let a = flipped();
    let first = kept.of(&a).unwrap();
    let shared = a.clone();
    assert!(Arc::ptr_eq(
        shared.under_shared().unwrap(),
        a.under_shared().unwrap()
    ));
    assert!(Arc::ptr_eq(&first, &kept.of(&shared).unwrap()), "shared");
    let twin = flipped();
    assert_eq!(twin.under(), a.under(), "the same material beneath");
    let again = kept.of(&twin).unwrap();
    assert!(!Arc::ptr_eq(&first, &again), "another Under, laid out anew");
    assert_eq!(*first, *again, "to the same image");
    assert!(!Arc::ptr_eq(&again, &kept.of(&a).unwrap()), "and back");
    // The stocks gone, what is kept still holds its own Under: a stock made
    // now cannot have it.
    let held = Arc::downgrade(a.under_shared().unwrap());
    drop((a, shared, twin));
    assert!(held.upgrade().is_some(), "kept holds it");
    let later = slotted();
    assert!(!Arc::ptr_eq(&first, &kept.of(&later).unwrap()));
}

/// A ray inside a slot as long as a tile, along it, passes through in few
/// steps: the squares every column of which has the slot's void are passed
/// whole. Without them it would visit each column of it.
#[test]
fn a_ray_along_a_long_slot_passes_squares_of_it_whole() {
    let n = gpu_tiles::CORE;
    let stock = remove(
        block(n, 40),
        &[
            (0..=n - 1, 12..=27, 4.0, 6.0),
            (0..=n - 1, 0..=39, -1.0, 1.0),
        ],
    );
    let d = Drawn::of(&stock);
    let along = |d: &Drawn, eye: [f32; 3], dir: [f32; 3]| d.trace(eye, dir);
    let mut most = 0;
    for (eye, dir) in [
        // End on, down its middle and near a wall, level and a little down.
        ([-100.0, 19.7, 5.0], [1.0, 0.0, 0.0]),
        ([-100.0, 12.0, 5.3], [1.0, 0.0, 0.0]),
        ([-100.0, 19.7, 5.9], [1.0, 0.003, -0.0008]),
        // Under the raised bottom, the whole way.
        ([-100.0, 3.3, 0.5], [1.0, 0.0, 0.0]),
    ] {
        let (h, steps) = along(&d, eye, dir);
        println!("{eye:?} toward {dir:?}: {steps} steps");
        assert!(h.is_none(), "{h:?}");
        most = most.max(steps);
    }
    assert!(most < STEPS / 2, "{most} steps");

    // The same with no void shared by any square: what the voids' levels save.
    let mut flat = Drawn::of(&stock);
    if let Some(v) = &mut flat.beneath.tiles[0].voids {
        for m in v.iter_mut().skip(1) {
            m.data.fill([NONE; 4]);
        }
    }
    let (_, steps) = along(&flat, [-100.0, 19.7, 5.0], [1.0, 0.0, 0.0]);
    println!("without the voids' levels: {steps} steps");
    assert!(steps >= STEPS, "it would run out of steps: {steps}");
}

/// What is laid out, by layout, for the record: run by hand.
///
/// `cargo test -p camcraft-gui --release --bin camcraft-gui stock::beneath::tests::at_the_cap -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run by hand: see scripts/by-hand.txt"]
fn at_the_cap() {
    use std::time::Instant;
    // 8001 by 8001 at 0.05 mm, as decision 0079 measured: a flip, a raised
    // bottom under 94 % of the columns; and a side carry, two voids in most.
    let n = 8001u32;
    let base = || {
        let max = dvec2(400.0, 400.0);
        Stock::block(dvec2(0.0, 0.0), max, 64.0, 0.0, 0.05).unwrap()
    };
    // And a flip as a part is cut: square pockets 20 mm deep, 400 cells
    // across, in a checkerboard. The first flip's bottoms change height at
    // every cell, a wall everywhere, the worst for the shading beneath.
    for (name, voids) in [
        ("flip", 0),
        ("flip, pockets", 3),
        ("side, one void", 1),
        ("side, two voids", 2),
    ] {
        let t = Instant::now();
        let mut b = UnderBuilder::new(base());
        for iy in 0..n {
            for ix in 0..n {
                if voids == 3 {
                    if (ix / 400 + iy / 400) % 2 == 0 {
                        b.remove(ix, iy, -1.0, 20.0);
                    }
                } else if (ix * 97 + iy * 31) % 100 < 94 {
                    let h = 2.0 + ((ix ^ iy) % 50) as f32;
                    match voids {
                        0 => b.remove(ix, iy, -1.0, h),
                        _ => {
                            b.remove(ix, iy, h, h + 3.0);
                            if voids > 1 {
                                b.remove(ix, iy, h - 1.5, h - 0.5);
                            }
                        }
                    }
                }
            }
        }
        let stock = b.build().unwrap();
        let built = t.elapsed();
        let t = Instant::now();
        let image = BeneathImage::of(&stock).unwrap();
        let laid = t.elapsed();
        let t = Instant::now();
        let shaded = sky_below(&stock, stock.under().unwrap()).len();
        let shading = t.elapsed();
        assert_eq!(shaded, n as usize * n as usize);
        let under = stock.under().unwrap().bytes();
        let cells = f64::from(n) * f64::from(n);
        println!(
            "{name}: {} tiles, under {} MB; laid out in {:.2} s, of which the shading beneath {:.2} s (stock built in {:.1} s): {} MB, {:.2} B a cell, {} columns with voids, {} with more than kept",
            image.tiles.len(),
            under >> 20,
            laid.as_secs_f64(),
            shading.as_secs_f64(),
            built.as_secs_f64(),
            image.bytes() >> 20,
            image.bytes() as f64 / cells,
            image.voided,
            image.filled,
        );
    }
}

/// No ray meets a column's side from within material: the column across the
/// side it comes in by never holds material where it meets it. Rays up
/// through a round hole, 16 cells across its radius, from beneath at three
/// slants and from above at one, 160,000 each, none through a corner
/// exactly. Before a ray leaned past only the side it had crossed, 21 of
/// some 74,000 that met a side came in by one with material across it, each
/// drawn as a speck: a ray that crossed a side within a thousandth of a cell
/// of a corner was taken to be past the corner, in the column across both
/// sides.
#[test]
fn no_ray_meets_a_side_from_within_material() {
    let mut b = UnderBuilder::new(block(80, 80));
    for iy in 0..80u32 {
        for ix in 0..80u32 {
            if (f64::from(ix) - 40.0).hypot(f64::from(iy) - 40.0) <= 16.0 {
                b.remove(ix, iy, -1.0, 11.0);
            }
            // Something beneath the tops, so the stock has an `Under`.
            if ix < 5 && iy < 5 {
                b.remove(ix, iy, -1.0, 3.0);
            }
        }
    }
    let d = Drawn::of(&b.build().unwrap());
    let v = d.view();
    let (mut walls, mut odd) = (0, Vec::new());
    for dir in [
        [0.31_f32, 0.47, 1.0],
        [-0.2, 0.6, 1.0],
        [0.5, -0.13, 1.0],
        [0.31, 0.47, -1.0],
    ] {
        for j in 0..400 {
            for i in 0..400 {
                // Through 5 up, at spacings that meet no corner exactly.
                let at = [20.013 + i as f32 * 0.10037, 20.029 + j as f32 * 0.09973];
                let from = [
                    at[0] - dir[0] * 30.0,
                    at[1] - dir[1] * 30.0,
                    5.0 - dir[2] * 30.0,
                ];
                let Some(h) = d.trace(from, dir).0.filter(|h| h.face == Face::Wall) else {
                    continue;
                };
                walls += 1;
                let behind = h.cell + IVec2::new(h.n.x as i32, h.n.y as i32);
                if v.solid_at(behind, h.at.z) {
                    odd.push((from, dir, h));
                }
            }
        }
    }
    assert!(walls > 50_000, "{walls} met a side");
    assert!(
        odd.is_empty(),
        "{} of {walls}: {:?}",
        odd.len(),
        odd.first()
    );
}
