use glam::{DVec2, dvec3};

use super::*;
use camcraft_geom::mesh::TriMesh;

/// The tops of rectangles `(x0, y0, x1, y1)`, all at `h`: a part as the
/// grid sees it from above.
fn tops(rects: &[(f64, f64, f64, f64)], h: f64) -> TriMesh {
    let mut v = Vec::new();
    let mut t = Vec::new();
    for &(x0, y0, x1, y1) in rects {
        let k = u32::try_from(v.len()).unwrap();
        v.extend([
            dvec3(x0, y0, h),
            dvec3(x1, y0, h),
            dvec3(x1, y1, h),
            dvec3(x0, y1, h),
        ]);
        t.extend([[k, k + 1, k + 2], [k, k + 2, k + 3]]);
    }
    TriMesh::new(v, t).unwrap()
}

/// The grid the tests judge on: 60 mm square about the origin, 0.1 apart.
const LO: DVec2 = DVec2::new(-30.0, -30.0);
const HI: DVec2 = DVec2::new(30.0, 30.0);
const PITCH: f64 = 0.1;

fn surface(rects: &[(f64, f64, f64, f64)]) -> PartSurface {
    PartSurface::from_mesh(&tops(rects, 20.0), LO, HI, PITCH).unwrap()
}

/// The grid's cell nearest `(x, y)`.
fn cell(x: f64, y: f64) -> (u32, u32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = |v: f64, o: f64| ((v - o) / PITCH).round() as u32;
    (at(x, LO.x), at(y, LO.y))
}

fn holds(o: &Openings, x: f64, y: f64) -> bool {
    let (ix, iy) = cell(x, y);
    o.holds(ix, iy)
}

/// A block 40 mm square with a square hole `side` across through its middle.
fn holed(side: f64) -> PartSurface {
    let s = side / 2.0;
    surface(&[
        (-20.0, -20.0, 20.0, -s),
        (-20.0, s, 20.0, 20.0),
        (-20.0, -s, -s, s),
        (s, -s, 20.0, s),
    ])
}

/// A hole through the part that the tool does not fit into is an opening;
/// one it fits into is not, whatever is left in it.
#[test]
fn a_hole_narrower_than_the_tool_is_an_opening() {
    let part = holed(4.0);
    let six = part.openings(3.0, 0.2, 0.0);
    assert!(holds(&six, 0.0, 0.0), "a 4 mm hole, a 6 mm tool");
    assert!(holds(&six, 1.5, -1.5), "most of it");
    assert!(!holds(&six, 1.95, 0.0), "not within the reach of its wall");
    assert!(!holds(&six, 10.0, 0.0), "not the part");
    assert!(!holds(&six, 25.0, 0.0), "not round it");
    let three = part.openings(1.5, 0.2, 0.0);
    assert!(three.is_empty(), "a 3 mm tool fits: {three:?}");
    // A 20 mm window a 6 mm tool fits into: what is left in it, as the slug
    // a cut-out frees, is not counted; nor are its corners.
    assert!(holed(20.0).openings(3.0, 0.2, 0.0).is_empty());
}

/// A gap between two pieces of the part, narrower than the tool, is an
/// opening; one wider is not.
#[test]
fn a_gap_narrower_than_the_tool_is_an_opening() {
    let gap = |w: f64| surface(&[(-20.0, -10.0, -w / 2.0, 10.0), (w / 2.0, -10.0, 20.0, 10.0)]);
    let narrow = gap(4.0).openings(3.0, 0.2, 0.0);
    assert!(holds(&narrow, 0.0, 0.0));
    assert!(holds(&narrow, 0.0, 9.0), "all along it");
    assert!(!holds(&narrow, 0.0, 14.0), "not past its end");
    assert!(gap(8.0).openings(3.0, 0.2, 0.0).is_empty());
}

/// A tool smaller than the margin round the part still reaches where its
/// centre stands: what is between two pieces far apart is no opening, where
/// all of it was one.
#[test]
fn what_a_very_small_tool_reaches_is_no_opening() {
    let apart = surface(&[(-20.0, -10.0, -10.0, 10.0), (10.0, -10.0, 20.0, 10.0)]);
    assert!(apart.openings(0.2, 0.23, 0.0).is_empty());
}

/// The fillet a round tool leaves in an inner corner is no opening, nor is
/// a shallow notch; a notch deeper than the tool's radius past where it
/// reaches is.
#[test]
fn a_corner_is_no_opening_and_a_deep_notch_is() {
    let ell = surface(&[(-20.0, -20.0, 20.0, 0.0), (-20.0, 0.0, 0.0, 20.0)]);
    assert!(ell.openings(3.0, 0.2, 0.0).is_empty(), "an inner corner");
    // A notch 4 mm wide into the block's side, `depth` deep.
    let notch = |depth: f64| {
        surface(&[
            (-20.0, -20.0, 20.0, 20.0 - depth),
            (-20.0, 20.0 - depth, -2.0, 20.0),
            (2.0, 20.0 - depth, 20.0, 20.0),
        ])
    };
    let deep = notch(15.0).openings(3.0, 0.2, 0.0);
    assert!(holds(&deep, 0.0, 10.0), "a deep notch");
    assert!(
        notch(1.0).openings(3.0, 0.2, 0.0).is_empty(),
        "a shallow one"
    );
}

/// Stock standing in an opening more than the limit above its floor is
/// left there, place by place; cut through, nothing is.
#[test]
fn stock_standing_in_an_opening_is_left() {
    let part = holed(4.0);
    let openings = part.openings(3.0, 0.2, 0.0);
    let mut stock = Stock::block(LO, HI, 22.0, -1.0, PITCH).unwrap();
    let places = stock.left_in(&openings, 1.0);
    assert_eq!(places.len(), 1, "{places:?}");
    let place = places[0];
    assert!((place.tallest_mm - 22.0).abs() < 1e-6, "{place:?}");
    // The hole less the reach of its walls: 3.6 mm square, give or take a
    // cell.
    assert!(
        (place.area_mm2 - 3.6 * 3.6).abs() < 1.6,
        "{} mm²",
        place.area_mm2
    );
    assert!(place.lo.x > -2.0 && place.hi.x < 2.0, "{place:?}");
    // Cut through: every column of the hole down to the floor.
    let all = CellRect::all(stock.top().nx(), stock.top().ny());
    let mut cells = stock.read_cells(all);
    let nx = stock.top().nx();
    for (i, c) in cells.iter_mut().enumerate() {
        let i = u32::try_from(i).unwrap();
        let p = stock.top().position(i % nx, i / nx).unwrap();
        if p.x.abs() < 2.0 && p.y.abs() < 2.0 {
            *c = -1.0;
        }
    }
    stock.write_cells(all, &cells);
    assert!(stock.left_in(&openings, 1.0).is_empty());
}

/// Worked out on cells several of the grid's across where the grid is
/// large, the opening is still found where it is.
#[test]
fn on_coarser_cells_the_opening_is_found() {
    let mesh = tops(
        &[(-20.0, -10.0, -2.0, 10.0), (2.0, -10.0, 20.0, 10.0)],
        20.0,
    );
    // 0.01 apart: 6000 cells across.
    let fine = PartSurface::from_mesh(&mesh, LO, HI, 0.01).unwrap();
    let o = fine.openings(3.0, 0.05, 0.0);
    let at = |x: f64, y: f64| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let c = |v: f64, lo: f64| ((v - lo) / 0.01).round() as u32;
        o.holds(c(x, LO.x), c(y, LO.y))
    };
    assert!(at(0.0, 0.0));
    assert!(!at(5.0, 0.0));
}
