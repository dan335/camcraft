use camcraft_sim::stock::{Stock, UnderBuilder};
use glam::dvec2;

use super::difference;

/// A block 10 mm square, its top at 10 and its floor at 0, on a 1 mm grid.
fn block() -> Stock {
    Stock::block(dvec2(0.0, 0.0), dvec2(10.0, 10.0), 10.0, 0.0, 1.0).unwrap()
}

/// `stock` with everything between `lo` and `hi` taken out of every column.
fn less(stock: &Stock, lo: f32, hi: f32) -> Stock {
    let (nx, ny) = (stock.top().nx(), stock.top().ny());
    let mut b = UnderBuilder::new(stock.clone());
    for iy in 0..ny {
        for ix in 0..nx {
            b.remove(ix, iy, lo, hi);
        }
    }
    b.build().unwrap()
}

/// From a start with a void in it, from 2 to 6 in every column, what each
/// program removed and left above the part is the material that stands: one
/// cut to 8 took 2 mm a column and left 1.5 under its 2 over a part at 0.5;
/// one cut to 1 took the 2 to 1 and the 6 to 10, 5 mm, and left 0.5. From
/// the same block with nothing beneath, the tops less the heights.
#[test]
fn what_was_removed_and_left_is_what_stands() {
    let solid = block();
    let start = less(&solid, 2.0, 6.0);
    assert!(start.under().is_some());
    let cells = f64::from(solid.top().nx() * solid.top().ny());
    let close = |got: f64, want: f64| (got - want * cells).abs() < 1e-6 * cells;
    let part = |_: f64, _: f64| Some(0.5);

    let d = difference(
        &start,
        &less(&start, 8.0, 11.0),
        &less(&start, 1.0, 11.0),
        part,
        0.01,
        10,
    );
    assert!(close(d.removed.0, 2.0) && close(d.removed.1, 5.0), "{d:?}");
    assert!(close(d.left.0, 3.5) && close(d.left.1, 0.5), "{d:?}");

    let d = difference(
        &solid,
        &less(&solid, 8.0, 11.0),
        &less(&solid, 1.0, 11.0),
        part,
        0.01,
        10,
    );
    assert!(close(d.removed.0, 2.0) && close(d.removed.1, 9.0), "{d:?}");
    assert!(close(d.left.0, 7.5) && close(d.left.1, 0.5), "{d:?}");
}
