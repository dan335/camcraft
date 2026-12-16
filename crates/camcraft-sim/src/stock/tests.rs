use super::part::column_height;
use super::under::Solid;
use super::*;
use camcraft_geom::heightmap::narrow;
use camcraft_geom::mesh::distance_to_segment;
use camcraft_geom::synthetic;
use glam::{dvec2, dvec3};

/// A ball of radius r, standing in for the real cutter.
struct Ball(f64);
impl SweptTool for Ball {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then(|| self.0 - (self.0 * self.0 - d * d).max(0.0).sqrt())
    }
}

/// A flat mill of radius r.
struct Flat(f64);
impl SweptTool for Flat {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then_some(0.0)
    }
}

fn block() -> Stock {
    Stock::block(dvec2(-10.0, -10.0), dvec2(10.0, 10.0), 5.0, -5.0, 0.5).unwrap()
}

/// One block through `from_boxes` is the same stock as `block`, cell for cell.
#[test]
fn one_box_is_a_block() {
    for (min, max, pitch) in [
        (dvec2(-10.0, -10.0), dvec2(10.0, 10.0), 0.5),
        (dvec2(-3.3, 1.7), dvec2(12.1, 9.05), 0.37),
    ] {
        let a = Stock::block(min, max, 5.0, -5.0, pitch).unwrap();
        let b = Stock::from_boxes(&[(min, max, 5.0)], -5.0, pitch).unwrap();
        assert_eq!(a, b);
    }
}

/// Two blocks apart: material over each at its own top, none between, and the
/// volumes add up.
#[test]
fn two_boxes_are_their_union() {
    let a = (dvec2(0.0, 0.0), dvec2(10.0, 10.0), 5.0);
    let b = (dvec2(20.0, 0.0), dvec2(30.0, 10.0), 8.0);
    let s = Stock::from_boxes(&[a, b], 0.0, 0.5).unwrap();
    assert_eq!(s.height_at(5.0, 5.0), Some(5.0));
    assert_eq!(s.height_at(25.0, 5.0), Some(8.0));
    assert_eq!(s.height_at(15.0, 5.0), Some(0.0), "the gap is empty");
    let alone = |(lo, hi, top)| Stock::block(lo, hi, top, 0.0, 0.5).unwrap().volume();
    assert!((s.volume() - (alone(a) + alone(b))).abs() < 1e-6);
    // Overlapping, the taller one wins where they meet.
    let c = (dvec2(5.0, 0.0), dvec2(15.0, 10.0), 9.0);
    let s = Stock::from_boxes(&[a, c], 0.0, 0.5).unwrap();
    assert_eq!(s.height_at(7.0, 5.0), Some(9.0));
    assert_eq!(s.height_at(2.0, 5.0), Some(5.0));
    assert!(matches!(
        Stock::from_boxes(&[], 0.0, 0.5),
        Err(StockError::NoBlocks)
    ));
}

/// A floor no single-precision height is, as a run's, a millimetre under a
/// block whose bottom is not a round number: a column between two blocks
/// holds no material at all, not a sliver of the difference, and neither
/// does one cut down to the floor; the material counted is the blocks'.
#[test]
fn nothing_stands_where_no_block_is() {
    let floor = -21.137_254_901_960_7;
    assert_ne!(
        f64::from(narrow(floor)),
        floor,
        "a floor single precision rounds"
    );
    let a = (dvec2(0.0, 0.0), dvec2(10.0, 10.0), 5.0);
    let b = (dvec2(20.0, 0.0), dvec2(30.0, 10.0), 5.0);
    let mut s = Stock::from_boxes(&[a, b], floor, 0.5).unwrap();
    // Cells 0.5 mm apart from the first block's corner: (30, 10) is 15, 5.
    assert_eq!(s.intervals(30, 10).count(), 0, "the gap holds nothing");
    let alone = |(lo, hi, top)| Stock::block(lo, hi, top, floor, 0.5).unwrap().volume();
    assert!(
        (s.volume() - (alone(a) + alone(b))).abs() < 1e-6,
        "{}",
        s.volume()
    );
    // Cut right through the first block, to under the floor.
    let moves = [
        (dvec3(5.0, -5.0, floor - 2.0), MoveClass::Rapid),
        (dvec3(5.0, 15.0, floor - 2.0), MoveClass::MayCut),
    ]
    .map(|(to, class)| SimMove {
        to,
        class,
        arc: None,
    });
    s.apply(&moves, &Flat(2.0));
    assert_eq!(s.intervals(10, 10).count(), 0, "cut through holds nothing");
}

#[test]
fn rejects_an_inverted_block() {
    let e = Stock::block(dvec2(0.0, 0.0), dvec2(1.0, 1.0), 0.0, 5.0, 0.5);
    assert!(matches!(e, Err(StockError::Inverted { .. })));
}

#[test]
fn a_fresh_block_is_full() {
    let s = block();
    assert_eq!(s.height_at(0.0, 0.0), Some(5.0));
    // 20 x 20 x 10, within a cell of rounding on the grown grid.
    assert!((s.volume() - 4000.0).abs() < 400.0, "got {}", s.volume());
}

/// The defining behaviour: cutting removes material down to the tool underside.
#[test]
fn a_flat_cut_leaves_a_flat_floor() {
    let mut s = block();
    let moves = vec![
        SimMove {
            to: dvec3(-8.0, 0.0, 1.0),
            class: MoveClass::MayCut,
            arc: None,
        },
        SimMove {
            to: dvec3(8.0, 0.0, 1.0),
            class: MoveClass::MayCut,
            arc: None,
        },
    ];
    let r = s.apply(&moves, &Flat(2.0));
    assert!(r.is_clean());
    assert!(r.removed_mm3 > 0.0);
    assert_eq!(
        s.height_at(0.0, 0.0),
        Some(1.0),
        "floor should be at the tip"
    );
    assert_eq!(
        s.height_at(0.0, 9.0),
        Some(5.0),
        "away from the cut, untouched"
    );
}

/// A ball leaves its own radius behind, not a flat floor.
#[test]
fn a_ball_leaves_a_round_bottom() {
    let mut s = Stock::block(dvec2(-6.0, -6.0), dvec2(6.0, 6.0), 5.0, -5.0, 0.1).unwrap();
    let moves = vec![
        SimMove {
            to: dvec3(0.0, 0.0, 0.0),
            class: MoveClass::MayCut,
            arc: None,
        },
        SimMove {
            to: dvec3(0.0, 0.0, 0.0),
            class: MoveClass::MayCut,
            arc: None,
        },
    ];
    s.apply(&moves, &Ball(3.0));
    assert!(
        (s.height_at(0.0, 0.0).unwrap() - 0.0).abs() < 0.05,
        "tip touches bottom"
    );
    // One radius out, the ball surface is a full radius up.
    let side = s.height_at(3.0, 0.0).unwrap();
    assert!(
        (side - 3.0).abs() < 0.2,
        "expected ~3.0 at the equator, got {side}"
    );
}

/// The check the plan singles out: a rapid through material, a defect CAM
/// programs have shipped with.
#[test]
fn a_rapid_through_material_is_caught() {
    let mut s = block();
    let moves = vec![
        SimMove {
            to: dvec3(-8.0, 0.0, 1.0),
            class: MoveClass::Rapid,
            arc: None,
        },
        SimMove {
            to: dvec3(8.0, 0.0, 1.0),
            class: MoveClass::Rapid,
            arc: None,
        },
    ];
    let r = s.apply(&moves, &Flat(2.0));
    assert!(
        !r.is_clean(),
        "a rapid ploughing through stock must not pass"
    );
    assert_eq!(r.rapid_contacts, 1);
    assert!(
        r.deepest_rapid_contact_mm > 3.0,
        "got {}",
        r.deepest_rapid_contact_mm
    );
}

/// And the same move above the block is fine, or the check would be useless.
#[test]
fn a_rapid_above_the_stock_is_fine() {
    let mut s = block();
    let moves = vec![
        SimMove {
            to: dvec3(-8.0, 0.0, 20.0),
            class: MoveClass::Rapid,
            arc: None,
        },
        SimMove {
            to: dvec3(8.0, 0.0, 20.0),
            class: MoveClass::Rapid,
            arc: None,
        },
    ];
    let r = s.apply(&moves, &Flat(2.0));
    assert!(r.is_clean());
    assert_eq!(r.removed_mm3, 0.0);
}

#[test]
fn part_surface_reads_a_plane() {
    let mesh = synthetic::plane(2.0, 10.0);
    let p = PartSurface::from_mesh(&mesh, dvec2(-5.0, -5.0), dvec2(5.0, 5.0), 0.5).unwrap();
    assert!((p.height_at(0.0, 0.0).unwrap() - 2.0).abs() < 1e-9);
    assert!((p.height_at(3.3, -2.1).unwrap() - 2.0).abs() < 1e-9);
}

/// Rasterising triangle by triangle gives every column exactly the height
/// that looking at every triangle does, NaN where there is none.
#[test]
fn part_surface_is_the_highest_triangle_over_each_column() {
    for (mesh, pitch) in [
        (synthetic::uv_sphere(8.0, 40, 60), 0.37),
        (synthetic::step(4.0, 10.0), 0.25),
    ] {
        let (lo, hi) = (dvec2(-9.0, -9.0), dvec2(9.0, 9.0));
        let p = PartSurface::from_mesh(&mesh, lo, hi, pitch).unwrap();
        let grid = HeightMap::covering(lo, hi, pitch, 0.0).unwrap();
        let (mut hit, mut miss) = (0, 0);
        for iy in 0..grid.ny() {
            for ix in 0..grid.nx() {
                let at = grid.position(ix, iy).unwrap();
                assert_eq!(p.position(ix, iy), at);
                let want = column_height(&mesh, at.x, at.y).map(narrow);
                let got = p
                    .at_cell(i64::from(ix), i64::from(iy))
                    .map_or(f32::NAN, narrow);
                match want {
                    Some(w) => {
                        assert_eq!(got.to_bits(), w.to_bits(), "({ix}, {iy})");
                        hit += 1;
                    }
                    None => {
                        assert!(got.is_nan(), "({ix}, {iy}) has {got}");
                        miss += 1;
                    }
                }
            }
        }
        assert!(hit > 100, "{hit} {miss}");
    }
}

#[test]
fn part_surface_reads_a_step() {
    let mesh = synthetic::step(4.0, 10.0);
    let p = PartSurface::from_mesh(&mesh, dvec2(-5.0, -5.0), dvec2(5.0, 5.0), 0.25).unwrap();
    assert!(
        (p.height_at(-3.0, 0.0).unwrap() - 4.0).abs() < 1e-9,
        "plateau"
    );
    assert!(p.height_at(3.0, 0.0).unwrap().abs() < 1e-9, "shelf");
}

/// Cutting too deep must be detected, and cutting to the right depth must not.
#[test]
fn verify_distinguishes_a_gouge_from_a_good_cut() {
    let mesh = synthetic::plane(0.0, 12.0);
    let part = PartSurface::from_mesh(&mesh, dvec2(-6.0, -6.0), dvec2(6.0, 6.0), 0.5).unwrap();

    let sweep = |z: f64| {
        let mut s = Stock::block(dvec2(-6.0, -6.0), dvec2(6.0, 6.0), 5.0, -5.0, 0.5).unwrap();
        let mut moves = Vec::new();
        let mut y = -5.0;
        while y <= 5.0 {
            moves.push(SimMove {
                to: dvec3(-5.0, y, z),
                class: MoveClass::MayCut,
                arc: None,
            });
            moves.push(SimMove {
                to: dvec3(5.0, y, z),
                class: MoveClass::MayCut,
                arc: None,
            });
            y += 1.0;
        }
        s.apply(&moves, &Flat(1.5));
        s
    };

    let good = sweep(0.0).verify(&part, 0.01, 0.5);
    assert!(
        good.is_clean(),
        "cutting to the surface is not a gouge: {good:?}"
    );
    assert!(good.compared > 100);

    let bad = sweep(-1.0).verify(&part, 0.01, 0.5);
    assert!(!bad.is_clean(), "cutting 1 mm under the part is a gouge");
    assert!(
        (bad.deepest_gouge_mm - 1.0).abs() < 0.05,
        "got {}",
        bad.deepest_gouge_mm
    );
}

/// Beside a vertical wall, material a hair past the wall is not a gouge the
/// wall's height deep once the part is given a reach across; a cut well into
/// the wall still is.
#[test]
fn a_wall_is_judged_across_as_well_as_down() {
    // Plateau at 4 for x < 0, shelf at 0 beyond: a 4 mm wall at x = 0.
    let mesh = synthetic::step(4.0, 10.0);
    let (lo, hi, pitch) = (dvec2(-5.0, -5.0), dvec2(5.0, 5.0), 0.1);
    let column = PartSurface::from_mesh(&mesh, lo, hi, pitch).unwrap();
    let across = column.clone().reaching(0.25);
    // Clear the shelf with a flat whose edge runs `into` past the wall.
    let cut = |into: f64| {
        let mut s = Stock::block(lo, hi, 5.0, -5.0, pitch).unwrap();
        let mut moves = Vec::new();
        for y in [-4.0, -2.0, 0.0, 2.0, 4.0] {
            for x in [1.0 - into, 4.0] {
                moves.push(SimMove {
                    to: dvec3(x, y, 0.0),
                    class: MoveClass::MayCut,
                    arc: None,
                });
            }
        }
        s.sweep(&moves, &Flat(1.0));
        s
    };
    let shaved = cut(0.15);
    assert!(
        shaved.verify(&column, 0.1, 50.0).gouged > 0,
        "by columns alone"
    );
    let v = shaved.verify(&across, 0.1, 50.0);
    assert_eq!(v.gouged, 0, "{v:?}");
    let v = cut(1.0).verify(&across, 0.1, 50.0);
    assert!(v.gouged > 0 && v.deepest_gouge_mm > 3.9, "{v:?}");
    // Where nothing is near a wall, the floor is the column's own height.
    assert_eq!(across.floor_near(-3.0, 0.0), column.height_at(-3.0, 0.0));
    // Past the grid's edge there is no part: a column at the edge, where a
    // part's edge meets a stock with no margin, may be cut down past it.
    assert_eq!(across.floor_near(-5.0, 0.0), Some(f64::NEG_INFINITY));
}

/// A flat rim at `h` over `x <= 0`, its edge sharp, a wall falling from it to
/// a floor at 0 over `run` across, and the floor beyond, spanning `[-half,
/// half]` in both axes.
fn rim_over_wall(h: f64, run: f64, half: f64) -> camcraft_geom::mesh::TriMesh {
    let v = vec![
        dvec3(-half, -half, h),
        dvec3(0.0, -half, h),
        dvec3(0.0, half, h),
        dvec3(-half, half, h),
        dvec3(run, -half, 0.0),
        dvec3(half, -half, 0.0),
        dvec3(half, half, 0.0),
        dvec3(run, half, 0.0),
    ];
    let t = vec![
        [0, 1, 2],
        [0, 2, 3],
        [4, 5, 6],
        [4, 6, 7],
        [1, 4, 7],
        [1, 7, 2],
    ];
    camcraft_geom::mesh::TriMesh::new(v, t).unwrap()
}

/// The finished part on `part`'s grid, from `lo` to `hi` at `pitch`, with
/// each column `at` gives a height for raised to it.
fn finished(
    part: &PartSurface,
    (lo, hi, pitch): (glam::DVec2, glam::DVec2, f64),
    at: impl Fn(f64, f64, f64) -> Option<f64>,
) -> Stock {
    let mut s = Stock::block(lo, hi, 20.0, -5.0, pitch).unwrap();
    let all = CellRect::all(s.top().nx(), s.top().ny());
    let mut cells = s.read_cells(all);
    let nx = s.top().nx();
    for (i, c) in cells.iter_mut().enumerate() {
        let i = u32::try_from(i).unwrap();
        let (ix, iy) = (i % nx, i / nx);
        let own = part.top_at(ix, iy).unwrap();
        let p = s.top().position(ix, iy).unwrap();
        *c = narrow(at(p.x, p.y, own).unwrap_or(own));
    }
    s.write_cells(all, &cells);
    s
}

/// A column straddling the sharp top of a steep wall holds the rim's height,
/// though what stands in it is less than a cell wide: judged across, as a gouge
/// beside a wall is, it is not left over. Material standing above the rim
/// there is, by what it stands above the rim.
#[test]
fn the_top_of_a_steep_wall_is_not_leftover_on_its_face() {
    // An 88° wall, 4 tall, under a sharp rim; the grid's columns at x = 0
    // (the rim's edge), 0.1 (down the face, at 1.14) and 0.2 (the floor).
    let mesh = rim_over_wall(4.0, 0.14, 10.0);
    let grid = (dvec2(-5.0, -5.0), dvec2(5.0, 5.0), 0.1);
    let column = PartSurface::from_mesh(&mesh, grid.0, grid.1, grid.2).unwrap();
    let across = column.clone().reaching(0.25);
    let on_face = |x: f64| (x - 0.1).abs() < 0.01;
    // The cut part, but the column on the face left at the rim's height.
    let sliver = finished(&across, grid, |x, _, _| on_face(x).then_some(4.0));
    let v = sliver.verify(&column, 0.25, 1.0);
    assert!(
        v.leftover > 0 && v.tallest_leftover_mm > 2.8,
        "by columns alone: {v:?}"
    );
    let v = sliver.verify(&across, 0.25, 1.0);
    assert_eq!((v.leftover, v.gouged), (0, 0), "{v:?}");
    // Two millimetres above the rim, there: counted, from the rim.
    let above = finished(&across, grid, |x, _, _| on_face(x).then_some(6.0));
    let v = above.verify(&across, 0.25, 1.0);
    let rows = above.top().ny();
    assert_eq!(v.leftover, u64::from(rows), "{v:?}");
    assert!((v.tallest_leftover_mm - 2.0).abs() < 1e-5, "{v:?}");
}

/// Judging across hides nothing wider than its reach, and on flat or gentle
/// ground, or away from a wall, leftover is measured as by the column alone.
#[test]
fn leftover_wider_than_the_reach_is_measured_as_before() {
    let grid = (dvec2(-5.0, -5.0), dvec2(5.0, 5.0), 0.1);
    let judged = |mesh: &camcraft_geom::mesh::TriMesh,
                  left: &dyn Fn(f64, f64, f64) -> Option<f64>| {
        let column = PartSurface::from_mesh(mesh, grid.0, grid.1, grid.2).unwrap();
        let across = column.clone().reaching(0.25);
        let s = finished(&column, grid, left);
        (s.verify(&column, 0.25, 1.0), s.verify(&across, 0.25, 1.0))
    };
    // An island 3 tall on a flat, and a band 1.5 thick over a 30° slope.
    let island = |x: f64, y: f64, own: f64| (x.abs() < 1.0 && y.abs() < 1.0).then_some(own + 3.0);
    let (alone, across) = judged(&synthetic::plane(0.0, 10.0), &island);
    assert_eq!(across, alone);
    assert!(
        across.leftover > 300 && (across.tallest_leftover_mm - 3.0).abs() < 1e-5,
        "{across:?}"
    );
    let band = |x: f64, _: f64, own: f64| (x.abs() < 2.0).then_some(own + 1.5);
    let slope = 30f64.to_radians().tan();
    let (alone, across) = judged(&synthetic::inclined_plane(slope, 0.0, 5.0, 10.0), &band);
    assert_eq!(across, alone);
    assert!(
        across.leftover > 3000 && (across.tallest_leftover_mm - 1.5).abs() < 1e-5,
        "{across:?}"
    );
    // A ridge 3 tall on the floor beside a steep wall, 0.2 to 1.2 from its
    // rim: only the columns within the reach of the wall's face are judged
    // across, and the ridge is still found, as tall as it is.
    let ridge = |x: f64, _: f64, own: f64| (0.15..1.25).contains(&x).then_some(own + 3.0);
    let (alone, across) = judged(&rim_over_wall(4.0, 0.14, 10.0), &ridge);
    let rows = u64::from(grid_rows(grid));
    assert_eq!(alone.leftover, 11 * rows, "{alone:?}");
    // The column at 0.2, a cell from the face, is the wall's; at 0.3, two
    // cells out, the face at 1.14 is within the reach; from 0.4 the floor.
    assert_eq!(across.leftover, 10 * rows, "{across:?}");
    assert!(
        (across.tallest_leftover_mm - 3.0).abs() < 1e-5,
        "{across:?}"
    );
}

/// Rows of a grid from `lo` to `hi` at `pitch`.
fn grid_rows((lo, hi, pitch): (glam::DVec2, glam::DVec2, f64)) -> u32 {
    Stock::block(lo, hi, 1.0, 0.0, pitch).unwrap().top().ny()
}

/// Uncut material is reported as leftover, not as an error.
#[test]
fn untouched_stock_is_leftover_not_a_gouge() {
    let mesh = synthetic::plane(0.0, 12.0);
    let part = PartSurface::from_mesh(&mesh, dvec2(-6.0, -6.0), dvec2(6.0, 6.0), 0.5).unwrap();
    let s = Stock::block(dvec2(-6.0, -6.0), dvec2(6.0, 6.0), 5.0, -5.0, 0.5).unwrap();
    let r = s.verify(&part, 0.01, 0.5);
    assert!(r.is_clean(), "leftover is unfinished, not ruined");
    assert!(r.leftover > 100);
    assert!((r.tallest_leftover_mm - 5.0).abs() < 1e-6);
}

/// Leftover is told place by place: columns that touch are one place, the
/// largest first, each with how much of the part it covers, where and how
/// tall; together they are every column counted.
#[test]
fn leftover_is_told_place_by_place() {
    let mesh = synthetic::plane(0.0, 12.0);
    let part = PartSurface::from_mesh(&mesh, dvec2(-6.0, -6.0), dvec2(6.0, 6.0), 0.5).unwrap();
    let s = Stock::from_boxes(
        &[
            (dvec2(-6.0, -6.0), dvec2(-1.0, 6.0), 5.0),
            (dvec2(2.0, -6.0), dvec2(6.0, -2.0), 3.0),
        ],
        -5.0,
        0.5,
    )
    .unwrap();
    let r = s.verify(&part, 0.01, 0.5);
    let places = s.leftover_places(&part, 0.01, 0.5);
    assert_eq!(places.len(), 2, "{places:?}");
    let (big, small) = (places.first().unwrap(), places.get(1).unwrap());
    assert!((big.tallest_mm - 5.0).abs() < 1e-6 && (small.tallest_mm - 3.0).abs() < 1e-6);
    assert!(big.area_mm2 > small.area_mm2);
    assert!(
        big.hi.x < 0.0 && small.lo.x > 1.0 && small.hi.y < -1.0,
        "{places:?}"
    );
    let cells: f64 = places.iter().map(|p| p.area_mm2 / 0.25).sum();
    assert!(
        (cells - f64::from(u32::try_from(r.leftover).unwrap())).abs() < 1e-6,
        "{cells} {}",
        r.leftover
    );
}

#[test]
fn writes_a_readable_pgm() {
    let s = block();
    let p = s.to_pgm();
    assert!(p.starts_with("P2\n"));
    assert!(p.lines().count() > 3);
}

/// A zigzag with a rapid and a ramp in it, over the whole block.
fn zigzag() -> Vec<SimMove> {
    let mut moves = vec![SimMove {
        to: dvec3(-9.0, -9.0, 8.0),
        class: MoveClass::Rapid,
        arc: None,
    }];
    let (mut y, mut z, mut sign) = (-7.0, 3.0, 1.0);
    while y <= 7.0 {
        for x in [-7.0, 6.5] {
            moves.push(SimMove {
                to: dvec3(x * sign, y, z),
                class: MoveClass::MayCut,
                arc: None,
            });
        }
        y += 2.3;
        z -= 0.4;
        sign = -sign;
    }
    moves
}

/// Every cell a sweep lowers is inside the rectangle it reports, and it lowers
/// exactly what `apply` does.
#[test]
fn a_sweep_says_where_it_cut() {
    let moves = zigzag();
    for cut in [1..4, 3..9, 0..moves.len(), 7..8] {
        let slice = moves.get(cut).unwrap();
        let mut applied = block();
        applied.apply(slice, &Ball(1.7));
        let mut swept = block();
        let before = swept.clone();
        let touched = swept.sweep(slice, &Ball(1.7)).touched;
        assert_eq!(swept, applied, "sweep and apply must leave the same stock");
        let f = swept.top();
        let mut changed = 0;
        for iy in 0..f.ny() {
            for ix in 0..f.nx() {
                if f.get(ix, iy) != before.top().get(ix, iy) {
                    changed += 1;
                    assert!(
                        touched.is_some_and(|r| r.contains(ix, iy)),
                        "cell ({ix}, {iy}) changed outside {touched:?}"
                    );
                }
            }
        }
        assert_eq!(touched.is_some(), changed > 0);
    }
}

/// Each move of a sweep is said to take what the material's volume falls by
/// as it cuts, and what they take together is what the whole sweep takes:
/// level moves, sloping ones, a plunge straight down and an arc; and a move
/// over air takes nothing.
#[test]
fn each_move_takes_what_the_volume_falls_by() {
    struct Took(Vec<MoveCut>);
    impl Watcher for Took {
        fn before(&mut self, _: &Stock, _: usize) {}
        fn cut(&mut self, _: usize, cut: MoveCut) {
            self.0.push(cut);
        }
    }
    let mut moves = zigzag();
    moves.push(SimMove {
        to: dvec3(0.0, 0.0, 8.0),
        class: MoveClass::Rapid,
        arc: None,
    });
    moves.push(SimMove {
        to: dvec3(0.0, 0.0, 0.5),
        class: MoveClass::MayCut,
        arc: None,
    });
    moves.push(SimMove {
        to: dvec3(4.0, 0.0, 0.5),
        class: MoveClass::MayCut,
        arc: Some(Arc {
            centre: dvec3(2.0, 0.0, 0.5),
            axis: DVec3::Z,
            sweep: std::f64::consts::PI,
        }),
    });
    let tool = Ball(1.7);
    let mut whole = block();
    let start = whole.volume();
    let mut took = Took(Vec::new());
    whole.sweep_watched(&moves, &tool, &mut took);
    assert_eq!(took.0.len(), moves.len() - 1, "every move after the first");
    let all: f64 = took.0.iter().map(|c| c.removed).sum();
    let fell = start - whole.volume();
    assert!(fell > 100.0, "{fell}");
    assert!((all - fell).abs() < 1e-9 * fell, "{all} against {fell}");
    // Move by move, against the volume before and after each alone.
    let mut one = block();
    for (i, cut) in took.0.iter().enumerate() {
        let before = one.volume();
        one.sweep(moves.get(i..=i + 1).unwrap(), &tool);
        let fell = before - one.volume();
        assert!(
            (cut.removed - fell).abs() < 1e-9 * fell.max(1.0),
            "move {}: {} against {fell}",
            i + 1,
            cut.removed
        );
        assert_eq!(cut.removed > 0.0, cut.deepest > 0.0, "move {}", i + 1);
    }
    // The rapid up and over to the plunge cuts nothing.
    assert_eq!(took.0.get(moves.len() - 4).map(|c| c.removed), Some(0.0));
}

/// Asked of a cell before a move, whether its pieces lower it is what
/// sweeping the move does to it, cell for cell: level, sloping, straight
/// down and round an arc, over material cut unevenly first.
#[test]
fn whether_a_move_lowers_a_cell_is_what_the_sweep_does() {
    let mut moves = zigzag();
    moves.push(SimMove {
        to: dvec3(0.0, 0.0, 8.0),
        class: MoveClass::Rapid,
        arc: None,
    });
    moves.push(SimMove {
        to: dvec3(0.0, 0.0, 0.5),
        class: MoveClass::MayCut,
        arc: None,
    });
    moves.push(SimMove {
        to: dvec3(4.0, 0.0, 1.5),
        class: MoveClass::MayCut,
        arc: Some(Arc {
            centre: dvec3(2.0, 0.0, 0.5),
            axis: DVec3::Z,
            sweep: std::f64::consts::PI,
        }),
    });
    let tool = Ball(1.7);
    let mut s = block();
    let mut lowered = 0;
    for (i, pair) in moves.windows(2).enumerate() {
        let [from, m] = pair else { continue };
        let before = s.clone();
        let pieces = before.pieces(from.to, m);
        s.sweep(pair, &tool);
        let f = before.top();
        for iy in 0..f.ny() {
            for ix in 0..f.nx() {
                let height = f.get(ix, iy).unwrap();
                let cell = f.position(ix, iy).unwrap();
                let said = pieces
                    .iter()
                    .any(|&p| before.lowers(p, &tool, cell, height));
                let done = s.top().get(ix, iy).unwrap() < f.get(ix, iy).unwrap();
                assert_eq!(said, done, "move {}, cell ({ix}, {iy})", i + 1);
                lowered += usize::from(done);
            }
        }
    }
    assert!(lowered > 1000, "{lowered}");
}

/// A level move is swept exactly: every cell ends at the tool's underside at
/// its distance from the move's line, checked cell by cell against a brute
/// force over the whole grid, at every angle; and sampling finely along the
/// move never cuts deeper.
#[test]
fn a_level_move_is_swept_exactly() {
    let ball = Ball(1.7);
    for (a, b) in [
        ((-8.0, -3.0), (7.5, 2.2)),
        ((0.3, -9.0), (0.3, 9.0)),
        ((-9.0, 4.1), (9.0, 4.1)),
        ((5.0, 5.0), (-6.0, -7.0)),
        ((1.1, 1.3), (1.1, 1.3)),
    ] {
        let (from, to) = (dvec3(a.0, a.1, 2.0), dvec3(b.0, b.1, 2.0));
        let moves = [
            SimMove {
                to: from,
                class: MoveClass::MayCut,
                arc: None,
            },
            SimMove {
                to,
                class: MoveClass::MayCut,
                arc: None,
            },
        ];
        let mut exact = block();
        exact.sweep(&moves, &ball);
        let mut sampled = block();
        sampled.stamp_along((from, to), &ball, &Solid, 0.01, true);
        let f = exact.top();
        for iy in 0..f.ny() {
            for ix in 0..f.nx() {
                let p = f.position(ix, iy).unwrap();
                let d = distance_to_segment(p, from.truncate(), to.truncate());
                let want = ball.height_at(d).map_or(5.0, |h| (2.0 + h).min(5.0));
                let got = f.get(ix, iy).unwrap();
                assert!((got - want).abs() < 1e-5, "({ix}, {iy}): {got} for {want}");
                let s = sampled.top().get(ix, iy).unwrap();
                assert!(s + 1e-6 >= got, "sampling cut deeper at ({ix}, {iy})");
                assert!(s - got < 0.01, "sampling left {} at ({ix}, {iy})", s - got);
            }
        }
    }
}

/// Straight down is the tool at the bottom, whatever the pitch.
#[test]
fn a_plunge_is_the_tool_at_its_lowest() {
    let mut plunged = block();
    let down = [
        SimMove {
            to: dvec3(1.0, 1.0, 8.0),
            class: MoveClass::MayCut,
            arc: None,
        },
        SimMove {
            to: dvec3(1.0, 1.0, 0.5),
            class: MoveClass::MayCut,
            arc: None,
        },
    ];
    plunged.sweep(&down, &Ball(2.0));
    let mut stamped = block();
    stamped.stamp(dvec3(1.0, 1.0, 0.5), &Ball(2.0), &Solid);
    assert_eq!(plunged, stamped);
}

/// A packed stock is the stock it came from, bit for bit, small when the
/// stock is flat; and restoring it in place says which cells changed.
#[test]
fn a_packed_stock_is_the_stock_bit_for_bit() {
    let fresh = block();
    let mut cut = block();
    cut.sweep(&zigzag(), &Ball(1.7));
    for s in [&fresh, &cut] {
        let p = PackedStock::pack(s);
        assert_eq!(&p.unpack().unwrap(), s);
    }
    let flat = PackedStock::pack(&fresh);
    assert!(
        flat.bytes() < 64,
        "a flat block is one run: {}",
        flat.bytes()
    );
    // Restoring the fresh block over the cut one changes exactly the cut cells.
    let mut back = cut.clone();
    let touched = block().sweep(&zigzag(), &Ball(1.7)).touched;
    assert_eq!(flat.restore(&mut back), Some(touched));
    assert_eq!(back, fresh);
}

/// Cells read out and written back are the same bits, and only those move.
#[test]
fn cells_read_and_written_back_are_exact() {
    let mut s = block();
    let rect = CellRect {
        x0: 3,
        y0: 5,
        x1: 17,
        y1: 9,
    };
    let saved = s.read_cells(rect);
    assert_eq!(saved.len(), (rect.width() * rect.height()) as usize);
    let before = s.clone();
    s.sweep(&zigzag(), &Flat(2.0));
    let after = s.clone();
    s.write_cells(rect, &saved);
    let f = s.top();
    for iy in 0..f.ny() {
        for ix in 0..f.nx() {
            let want = if rect.contains(ix, iy) {
                &before
            } else {
                &after
            };
            assert_eq!(f.get(ix, iy), want.top().get(ix, iy));
        }
    }
}

#[test]
fn a_footprint_covers_the_rim_and_stays_in_the_grid() {
    let s = block();
    // Pitch 0.5 from -10: a radius-1 tool at the origin reaches cells 18..=22.
    let r = s.footprint(dvec3(0.0, 0.0, 0.0), 1.0).unwrap();
    assert_eq!((r.x0, r.x1, r.y0, r.y1), (18, 22, 18, 22));
    let edge = s.footprint(dvec3(-10.0, 30.0, 0.0), 1.0).unwrap();
    assert_eq!((edge.x0, edge.y1), (0, s.top().ny() - 1));
    assert!(s.footprint(dvec3(f64::NAN, 0.0, 0.0), 1.0).is_none());
}

#[test]
fn survives_non_finite_positions_without_panicking() {
    let mut s = block();
    let moves = vec![
        SimMove {
            to: dvec3(0.0, 0.0, 0.0),
            class: MoveClass::MayCut,
            arc: None,
        },
        SimMove {
            to: dvec3(f64::NAN, 0.0, 0.0),
            class: MoveClass::MayCut,
            arc: None,
        },
    ];
    let _ = s.apply(&moves, &Flat(1.0));
}

/// Cutting past the part as asked is no gouge where the operation that asked
/// for it cut, and still one everywhere else; and walls cut back by the radial
/// amount leave no part beside them.
#[test]
fn cutting_past_the_part_as_asked_is_no_gouge_only_where_asked() {
    let (lo, hi) = (dvec2(-5.0, -5.0), dvec2(5.0, 5.0));
    let pitch = 0.25;
    let mesh = synthetic::plane(0.0, 5.0);
    // Material everywhere half a millimetre under the part.
    let stock = Stock::block(lo, hi, -0.5, -5.0, pitch).unwrap();
    let part = PartSurface::from_mesh(&mesh, lo, hi, pitch).unwrap();
    let half = stock.top().nx() / 2;
    let all = stock.verify(&part, 0.01, 1.0);
    assert!(all.gouged > 0);
    let past = part.cut_past(0.0, 0.5, |ix, _| ix < half);
    let v = stock.verify(&past, 0.01, 1.0);
    assert!(
        v.gouged > 0 && v.gouged < all.gouged / 2 + 50,
        "{v:?} against {all:?}"
    );
    // Cut back a millimetre sideways, the part goes from within a millimetre
    // of its edge, and stays where it is further in.
    let back = PartSurface::from_mesh(&mesh, lo, hi, pitch)
        .unwrap()
        .cut_past(1.0, 0.0, |_, _| true);
    assert_eq!(back.height_at(4.8, 0.0), None);
    assert_eq!(back.height_at(0.0, 0.0), Some(0.0));
}

/// A part lowered to what an operation meant to cut, as a chamfer is: no gouge
/// where it cut and meant to, as deep as it meant; still one deeper than that,
/// where it means nothing, and where it did not cut.
#[test]
fn lowered_to_what_was_meant_only_where_it_cut() {
    let (lo, hi) = (dvec2(-5.0, -5.0), dvec2(5.0, 5.0));
    let pitch = 0.25;
    let mesh = synthetic::plane(0.0, 5.0);
    let part = || PartSurface::from_mesh(&mesh, lo, hi, pitch).unwrap();
    // Material everywhere half a millimetre under the part.
    let stock = Stock::block(lo, hi, -0.5, -5.0, pitch).unwrap();
    let half = stock.top().nx() / 2;
    let all = stock.verify(&part(), 0.01, 1.0);
    assert!(all.gouged > 0);
    // Meant half a millimetre down on the left, where it cut.
    let meant = |p: DVec2| (p.x < 0.0).then_some(-0.5);
    let lowered = part().lowered(meant, |_, _| true);
    let v = stock.verify(&lowered, 0.01, 1.0);
    assert!(
        v.gouged > 0 && v.gouged < all.gouged / 2 + 50,
        "{v:?} against {all:?}"
    );
    assert_eq!(lowered.height_at(-2.0, 0.0), Some(-0.5));
    assert_eq!(lowered.height_at(2.0, 0.0), Some(0.0));
    // Meant only a quarter down: still a gouge everywhere.
    let shallow = part().lowered(|_| Some(-0.25), |_, _| true);
    assert_eq!(stock.verify(&shallow, 0.01, 1.0).gouged, all.gouged);
    // Meant all over, but cut only on the right: the left still a gouge.
    let right = part().lowered(|_| Some(-0.5), |ix, _| ix > half);
    let v = stock.verify(&right, 0.01, 1.0);
    assert!(v.gouged > 0 && v.gouged < all.gouged / 2 + 50, "{v:?}");
    // Never raised.
    let above = part().lowered(|_| Some(1.0), |_, _| true);
    assert_eq!(above.height_at(0.0, 0.0), Some(0.0));
}

/// An arc is swept along itself, not along its chord: a level half turn clears a
/// curved trench, and leaves standing the middle it turns round.
#[test]
fn an_arc_is_swept_along_itself() {
    let mut s = block();
    let (from, to) = (dvec3(-6.0, 0.0, 1.0), dvec3(6.0, 0.0, 1.0));
    // Clockwise from -X, over +Y, to +X.
    let arc = Arc {
        centre: dvec3(0.0, 0.0, 1.0),
        axis: DVec3::Z,
        sweep: -std::f64::consts::PI,
    };
    let moves = [
        SimMove {
            to: from,
            class: MoveClass::MayCut,
            arc: None,
        },
        SimMove {
            to,
            class: MoveClass::MayCut,
            arc: Some(arc),
        },
    ];
    s.sweep(&moves, &Flat(1.0));
    for deg in [30.0f64, 90.0, 150.0] {
        let (y, x) = deg.to_radians().sin_cos();
        let h = s.height_at(6.0 * x, 6.0 * y).unwrap();
        assert!((h - 1.0).abs() < 1e-6, "on the arc at {deg}: {h}");
    }
    assert_eq!(s.height_at(0.0, 0.0), Some(5.0), "the chord is not cut");
    assert_eq!(s.height_at(0.0, -3.0), Some(5.0));
    // Half of it, as playback sweeps a move in pieces, stops at its quarter.
    let mut half = block();
    let part = moves[1].part(from, 0.5);
    assert!(
        part.to.distance(dvec3(0.0, 6.0, 1.0)) < 1e-9,
        "{:?}",
        part.to
    );
    half.sweep(&[moves[0], part], &Flat(1.0));
    assert_eq!(half.height_at(4.2, 4.2), Some(5.0));
    assert!((half.height_at(-4.2, 4.2).unwrap() - 1.0).abs() < 1e-6);
}

/// The volume is the same to the bit however many threads add it up.
#[test]
fn the_volume_does_not_depend_on_the_thread_count() {
    // A floor with no short binary form, so no sum of heights over it is exact.
    let mut s = Stock::block(dvec2(-10.0, -10.0), dvec2(10.0, 10.0), 5.0, -4.9, 0.03).unwrap();
    s.sweep(&zigzag(), &Ball(1.7));
    let on = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| s.volume())
    };
    let one = on(1);
    for threads in [2, 3, 8, 13] {
        assert_eq!(on(threads).to_bits(), one.to_bits(), "{threads} threads");
    }
}

/// A reach a rounding error short of a whole number of cells still reaches the
/// cells that far across. At a pitch of 0.05 a tolerance of 0.25 makes a budget
/// of 0.3, which is 5.999999999999999 cells: the foot of a wall six cells away
/// is within it, and seven away is not.
#[test]
fn a_reach_a_rounding_error_short_of_whole_cells_still_reaches_them() {
    let (tolerance, pitch) = (0.25, 0.05);
    let budget = tolerance + pitch;
    assert!(budget / pitch < 6.0, "the case this is about");
    // Plateau at 4 for x < 0, shelf at 0 beyond.
    let mesh = synthetic::step(4.0, 10.0);
    let (lo, hi) = (dvec2(-5.0, -5.0), dvec2(5.0, 5.0));
    let part = PartSurface::from_mesh(&mesh, lo, hi, pitch)
        .unwrap()
        .reaching(budget);
    let iy = 100u32;
    let row = i64::from(iy);
    let shelf = (0..)
        .find(|&ix| part.at_cell(ix, row) == Some(0.0))
        .unwrap();
    assert_eq!(
        part.at_cell(shelf - 1, row),
        Some(4.0),
        "the wall's top edge"
    );
    let cell = |ix: i64| CellRect::cell(u32::try_from(ix).unwrap(), iy);
    // Material cut down to the shelf six cells from it is the wall's height
    // under its own column, but level with the part within the reach.
    let mut stock = Stock::block(lo, hi, 5.0, -5.0, pitch).unwrap();
    stock.write_cells(cell(shelf - 6), &[0.0]);
    let v = stock.verify(&part, budget, 50.0);
    assert_eq!(v.gouged, 0, "{v:?}");
    stock.write_cells(cell(shelf - 7), &[0.0]);
    let v = stock.verify(&part, budget, 50.0);
    assert_eq!(v.gouged, 1, "{v:?}");
}

/// The cells that differ between two stocks, by their bits.
fn differing(a: &Stock, b: &Stock) -> Option<CellRect> {
    let nx = a.top().nx() as usize;
    a.top()
        .data()
        .iter()
        .zip(b.top().data())
        .enumerate()
        .filter(|(_, (x, y))| x.to_bits() != y.to_bits())
        .map(|(i, _)| {
            let (ix, iy) = (i % nx, i / nx);
            CellRect::cell(u32::try_from(ix).unwrap(), u32::try_from(iy).unwrap())
        })
        .fold(None, |r, c| CellRect::join(r, Some(c)))
}

/// Restoring says exactly which cells changed, whether the packed stock is kept
/// as runs or, too rough for runs, as every height.
#[test]
fn restoring_says_exactly_which_cells_changed() {
    let mut rough = block();
    let (nx, ny) = (rough.top().nx(), rough.top().ny());
    let noise: Vec<f32> = (0..nx * ny)
        .map(|i| f32::from(u8::try_from(i % 97).unwrap()) * 0.01)
        .collect();
    rough.write_cells(CellRect::all(nx, ny), &noise);
    assert_eq!(
        PackedStock::pack(&rough).bytes(),
        noise.len() * 4,
        "kept as every height"
    );
    let mut cut = block();
    cut.sweep(&zigzag(), &Ball(1.7));
    let mut dented = block();
    dented.write_cells(CellRect::cell(7, 3), &[1.0]);
    dented.write_cells(CellRect::cell(2, 30), &[1.0]);
    let fresh = block();
    for (from, over) in [
        (&rough, &cut),
        (&cut, &rough),
        (&rough, &rough),
        (&cut, &dented),
        (&dented, &cut),
        (&dented, &fresh),
        (&fresh, &dented),
    ] {
        let mut back = over.clone();
        let want = differing(from, over);
        assert_eq!(PackedStock::pack(from).restore(&mut back), Some(want));
        assert_eq!(&back, from);
    }
}

/// A packed stock is restored only onto its own grid: the same cells and pitch
/// somewhere else is another grid, and is left as it was.
#[test]
fn a_packed_stock_restores_only_onto_its_own_grid() {
    let packed = PackedStock::pack(&block());
    let mut shifted = Stock::block(dvec2(-9.0, -10.0), dvec2(11.0, 10.0), 5.0, -5.0, 0.5).unwrap();
    assert_eq!(shifted.top().nx(), block().top().nx());
    shifted.sweep(&zigzag(), &Ball(1.7));
    let before = shifted.clone();
    assert_eq!(packed.restore(&mut shifted), None);
    assert_eq!(shifted, before);
}

/// Below the part by more than the budget is a gouge, whatever else; well above
/// it is leftover; no part is off it.
#[test]
fn a_column_is_classified_by_the_verifiers_rule() {
    assert_eq!(classify(0.0, None, 0.1, 0.5), Class::OffPart);
    assert_eq!(classify(1.0, Some((1.2, 0.2)), 0.1, 0.5), Class::Gouge);
    assert_eq!(classify(1.05, Some((1.0, -0.05)), 0.1, 0.5), Class::OnPart);
    assert_eq!(classify(1.6, Some((1.0, -0.6)), 0.1, 0.5), Class::Leftover);
}

/// The tool at `tips` in turn, lowering every cell of `stock` it reaches,
/// the plain way: each cell worked out for every tip, nothing left out.
/// Returns how deep the deepest cut was and the cells it lowered.
fn stamped_plainly(
    stock: &mut Stock,
    tips: &[DVec3],
    tool: &impl SweptTool,
) -> (f64, Option<CellRect>) {
    let (nx, ny) = (stock.field.nx(), stock.field.ny());
    let mut worst = 0.0f64;
    let mut touched = None;
    for tip in tips {
        for iy in 0..ny {
            for ix in 0..nx {
                let p = stock.field.position(ix, iy).unwrap();
                let Some(h) = tool.height_at((p - tip.truncate()).length()) else {
                    continue;
                };
                let depth = (tip.z + h).max(stock.floor);
                let Some(cur) = stock.field.get(ix, iy) else {
                    continue;
                };
                if depth < cur {
                    stock.field.set(ix, iy, depth);
                    worst = worst.max(cur - depth);
                    touched = CellRect::join(touched, Some(CellRect::cell(ix, iy)));
                }
            }
        }
    }
    (worst, touched)
}

/// A sloping move is its samples stamped one after another, every cell
/// worked out for every one: the same material, bit for bit, the same deepest
/// cut and the same cells said to be lowered. Over material cut unevenly
/// first, so the order the samples lower a cell in shows; climbing and
/// descending, steep and shallow, running off the block, and with its start
/// stamped or not; with a ball and a flat.
#[test]
fn a_sloping_move_is_its_samples_stamped_in_turn() {
    fn check(tool: &impl SweptTool) {
        let moves = [
            (dvec3(-6.0, -4.0, 1.0), dvec3(5.0, 3.5, 3.5)),
            (dvec3(4.0, 6.0, 4.5), dvec3(-3.0, -5.5, 0.2)),
            (dvec3(-2.0, 1.0, 2.0), dvec3(-1.2, 1.3, 2.4)),
            (dvec3(7.0, -2.0, 3.0), dvec3(12.0, -2.5, 1.0)),
        ];
        let step = 0.05;
        let bits = |s: &Stock| -> Vec<u32> { s.top().data().iter().map(|v| v.to_bits()).collect() };
        for (a, b) in moves {
            for first in [true, false] {
                let mut along = block();
                along.sweep(&zigzag(), &Ball(1.3));
                let mut plain = along.clone();
                let got = along.stamp_along((a, b), tool, &Solid, step, first);
                let steps = camcraft_geom::steps::bounded_count(((b - a).length() / step).ceil());
                let tips: Vec<DVec3> = (u32::from(!first)..=steps)
                    .map(|k| a + (b - a) * (f64::from(k) / f64::from(steps)))
                    .collect();
                let want = stamped_plainly(&mut plain, &tips, tool);
                assert_eq!((got.deepest, got.touched), want, "{a} to {b}");
                assert!(bits(&along) == bits(&plain), "{a} to {b}");
            }
        }
    }
    check(&Ball(1.7));
    check(&Flat(1.2));
}

/// What stands of a block (decision 0108): uncut, its box is the block's;
/// with a slot cut down its middle to 2 mm above its bottom, the box is
/// as high as before, its top still reaches the level it was at outside
/// the slot, and the slot's columns do not; cut off whole at one end, the
/// box stops where the stock does, within a cell.
#[test]
fn what_stands_of_a_block_is_measured() {
    let (lo, hi, top, floor) = (dvec2(0.0, 0.0), dvec2(20.0, 10.0), 6.0, -1.0);
    let mut s = Stock::from_boxes(&[(lo, hi, top)], floor, 0.5).unwrap();
    let (min, max) = s.material_within(lo, hi, 0.0).unwrap();
    assert_eq!((min, max), (dvec3(0.0, 0.0, 0.0), dvec3(20.0, 10.0, 6.0)));
    let (reach, of) = s.reaching(lo, hi, top - 0.05);
    assert!(reach == of && of > 0, "{reach} of {of}");

    let cut = |s: &mut Stock, from: glam::DVec3, to: glam::DVec3| {
        let moves =
            [(from, MoveClass::Rapid), (to, MoveClass::MayCut)].map(|(to, class)| SimMove {
                to,
                class,
                arc: None,
            });
        s.apply(&moves, &Flat(2.0));
    };
    cut(&mut s, dvec3(10.0, -5.0, 2.0), dvec3(10.0, 15.0, 2.0));
    let (min, max) = s.material_within(lo, hi, 0.0).unwrap();
    assert_eq!((min, max), (dvec3(0.0, 0.0, 0.0), dvec3(20.0, 10.0, 6.0)));
    let (reach, of) = s.reaching(lo, hi, top - 0.05);
    assert!(reach < of && reach > of / 2, "{reach} of {of}");
    assert_eq!(
        s.reaching(dvec2(9.5, 0.0), dvec2(10.5, 10.0), top - 0.05).0,
        0
    );

    // The right end cut away to under the floor, from X16 on.
    for x in [18.0, 20.0, 22.0] {
        cut(
            &mut s,
            dvec3(x, -5.0, floor - 2.0),
            dvec3(x, 15.0, floor - 2.0),
        );
    }
    let (_, max) = s.material_within(lo, hi, 0.0).unwrap();
    assert!((max.x - 16.0).abs() <= 0.5 + 1e-9, "{max}");
}
