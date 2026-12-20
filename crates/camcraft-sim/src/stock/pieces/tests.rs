use glam::dvec2;

use super::*;
use crate::stock::CellRect;

/// A block 20 mm square and 10 thick on a millimetre grid, its bottom at
/// zero and its columns reaching a millimetre under it.
fn block() -> Stock {
    Stock::block(dvec2(0.0, 0.0), dvec2(20.0, 20.0), 10.0, -1.0, 1.0).unwrap()
}

/// `stock` with the columns of the square ring from `lo` to `hi`, cell
/// indices, cut down to `z`.
fn ring(stock: &mut Stock, lo: u32, hi: u32, z: f32) {
    for i in lo..=hi {
        for (ix, iy) in [(i, lo), (i, hi), (lo, i), (hi, i)] {
            stock.write_cells(CellRect::cell(ix, iy), &[z]);
        }
    }
}

/// The piece of column `(ix, iy)`'s lowest span.
fn piece(p: &Pieces, ix: u32, iy: u32) -> Option<usize> {
    p.at(ix, iy).next().map(|(k, _)| k)
}

#[test]
fn an_uncut_block_is_one_piece() {
    let p = block().joined(0.0, 0.01);
    assert_eq!(p.count(), 1);
    assert_eq!(p.size(), (21, 21));
    let (_, (a, b)) = p.at(3, 4).next().unwrap();
    assert_eq!(
        (a, b),
        (0.0, 10.0),
        "counted from the bottom asked, not the floor"
    );
}

#[test]
fn a_ring_cut_through_parts_what_is_inside() {
    let mut s = block();
    ring(&mut s, 5, 15, 0.0);
    let p = s.joined(0.0, 0.01);
    assert_eq!(p.count(), 2);
    assert_ne!(piece(&p, 10, 10), piece(&p, 1, 1));
    assert_eq!(piece(&p, 5, 10), None, "nothing counted in the slot");
}

#[test]
fn a_tab_or_a_web_left_in_the_ring_joins() {
    // A web a millimetre thick all round: one piece.
    let mut s = block();
    ring(&mut s, 5, 15, 1.0);
    assert_eq!(s.joined(0.0, 0.01).count(), 1);
    // A web thinner than counts: two.
    let mut s = block();
    ring(&mut s, 5, 15, 0.005);
    assert_eq!(s.joined(0.0, 0.01).count(), 2);
    // Through, but for one column left standing: one.
    let mut s = block();
    ring(&mut s, 5, 15, 0.0);
    s.write_cells(CellRect::cell(15, 10), &[4.0]);
    assert_eq!(s.joined(0.0, 0.01).count(), 1);
}

#[test]
fn columns_touching_across_a_corner_are_joined() {
    // A diagonal wall a cell wide, cut round on every side but its corners.
    let mut s = Stock::block(dvec2(0.0, 0.0), dvec2(6.0, 6.0), 5.0, -1.0, 1.0).unwrap();
    for iy in 0..7 {
        for ix in 0..7 {
            if ix != iy {
                s.write_cells(CellRect::cell(ix, iy), &[0.0]);
            }
        }
    }
    let p = s.joined(0.0, 0.01);
    assert_eq!(p.count(), 1, "a wall across the grid is one piece");
}

#[test]
fn pieces_are_numbered_the_same_however_the_rows_are_worked() {
    let mut s = block();
    ring(&mut s, 3, 8, 0.0);
    ring(&mut s, 11, 17, 0.0);
    let a = s.joined(0.0, 0.01);
    let b = s.joined(0.0, 0.01);
    assert_eq!(a.count(), 3);
    assert_eq!(a.piece, b.piece);
    assert_eq!(piece(&a, 0, 0), Some(0), "the first met is the first");
}

#[test]
fn material_over_a_void_is_its_own_piece_unless_a_column_joins_it() {
    // A void from 4 to 6 mm up through every column: two layers, which
    // overlap nowhere.
    let layers = |keep: Option<(u32, u32)>| {
        let mut b = crate::stock::UnderBuilder::new(block());
        for iy in 0..21 {
            for ix in 0..21 {
                if keep != Some((ix, iy)) {
                    b.remove(ix, iy, 4.0, 6.0);
                }
            }
        }
        b.build().unwrap()
    };
    let p = layers(None).joined(0.0, 0.01);
    assert_eq!(p.count(), 2);
    let spans: Vec<_> = p.at(7, 7).collect();
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert_ne!(spans[0].0, spans[1].0);
    // One column left whole reaches both, and joins them.
    assert_eq!(layers(Some((7, 7))).joined(0.0, 0.01).count(), 1);
}

#[test]
fn bands_of_rows_are_joined_where_they_meet() {
    // Enough rows to be joined in several bands: a ring across all of them
    // still parts what is inside, and a wall a cell wide running across them
    // diagonally is still one piece.
    let big = || Stock::block(dvec2(0.0, 0.0), dvec2(200.0, 200.0), 10.0, -1.0, 1.0).unwrap();
    let mut s = big();
    ring(&mut s, 20, 180, 0.0);
    let p = s.joined(0.0, 0.01);
    assert_eq!(p.count(), 2);
    assert_ne!(piece(&p, 100, 100), piece(&p, 1, 1));
    let mut s = big();
    for iy in 0..201 {
        for ix in 0..201 {
            if ix != iy {
                s.write_cells(CellRect::cell(ix, iy), &[0.0]);
            }
        }
    }
    let p = s.joined(0.0, 0.01);
    assert_eq!(p.count(), 1);
    let (of, spans) = p.column(5 * 201 + 5);
    assert_eq!((of, spans), (&[0_u32][..], &[(0.0_f32, 10.0_f32)][..]));
}
