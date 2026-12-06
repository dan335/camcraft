use glam::{dvec2, dvec3};

use super::*;

/// One row of three columns a millimetre apart, solid from 10 down to 0.
fn block() -> Stock {
    Stock::block(dvec2(0.0, 0.0), dvec2(2.0, 0.0), 10.0, 0.0, 1.0).unwrap()
}

/// [`block`] taken out of: the middle column with voids at 2 to 4 and 6 to 8,
/// the last one with its bottom at 5.
fn row() -> UnderBuilder {
    let mut b = UnderBuilder::new(block());
    b.remove(1, 0, 6.0, 8.0);
    b.remove(1, 0, 2.0, 4.0);
    b.remove(2, 0, -1.0, 5.0);
    b
}

/// [`row`], built.
fn carried() -> Stock {
    row().build().unwrap()
}

#[test]
fn removing_makes_voids_and_bottoms() {
    let b = row();
    let r = &b.rows[0];
    assert_eq!(r.top, [10.0, 10.0, 10.0]);
    assert_eq!(r.bottom, [0.0, 0.0, 5.0]);
    assert_eq!(
        r.voids,
        [
            Void {
                ix: 1,
                lo: 2.0,
                hi: 4.0
            },
            Void {
                ix: 1,
                lo: 6.0,
                hi: 8.0
            }
        ]
    );
    let u = b.under().unwrap();
    assert_eq!(
        u.material(1, 0, 10.0).collect::<Vec<_>>(),
        [(0.0, 2.0), (4.0, 6.0), (8.0, 10.0)]
    );
    // Cut to 7, the top is 6 and the material under it is what was there.
    assert_eq!(
        u.material(1, 0, 6.0).collect::<Vec<_>>(),
        [(0.0, 2.0), (4.0, 6.0)]
    );
    assert_eq!(u.material(2, 0, 10.0).collect::<Vec<_>>(), [(5.0, 10.0)]);
    assert_eq!(u.material(0, 0, 10.0).collect::<Vec<_>>(), [(0.0, 10.0)]);
    // Off the grid, or under a top that is not a height, nothing.
    assert_eq!(u.material(3, 0, 10.0).count(), 0);
    assert_eq!(u.material(0, 1, 10.0).count(), 0);
    assert_eq!(u.material(0, 0, f32::NAN).count(), 0);
}

/// Cuts carved out of a row in one pass leave what removing them one at a
/// time leaves: over columns with voids already, a column with nothing,
/// cuts overlapping, touching, inside one another, through the top and the
/// bottom, with no length and not heights.
#[test]
fn carving_in_one_pass_is_removing_one_at_a_time() {
    let n = 40_u16;
    let mut tops: Vec<f32> = (0..n).map(|i| 6.0 + f32::from(i % 5)).collect();
    tops[7] = 0.0;
    let mut start = RowBuilder::solid(&tops, 0.0);
    start.remove(3, 2.0, 3.5);
    start.remove(3, 4.0, 5.0);
    start.remove(11, 1.0, 2.0);
    start.remove(u32::from(n) - 1, 0.5, 1.5);
    // A fixed sequence of cuts, made up from a linear congruence.
    let mut seed = 12_345_u64;
    let mut next = |most: u16| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        u16::try_from((seed >> 40) % u64::from(most)).unwrap()
    };
    let mut cuts = Vec::new();
    for _ in 0..400 {
        let ix = u32::from(next(n));
        let lo = f32::from(next(48)) * 0.25 - 1.0;
        let hi = lo + f32::from(next(16)) * 0.25;
        cuts.push((ix, lo, hi));
    }
    cuts.push((5, f32::NAN, 3.0));
    cuts.push((5, 4.0, 2.0));
    let mut one = start.clone();
    for &(ix, lo, hi) in &cuts {
        one.remove(ix, lo, hi);
    }
    let mut all = start.clone();
    cuts.sort_by_key(|c| c.0);
    all.carve(&mut cuts, &mut Vec::new());
    assert_eq!(all.top, one.top);
    assert_eq!(all.bottom, one.bottom);
    assert_eq!(all.voids, one.voids);
    assert!(one.voids.len() > 20);
}

#[test]
fn removing_through_the_top_lowers_it_and_merges_nothing_twice() {
    let mut b = row();
    // From 7 up: the top drops to the top of the material under the cut.
    b.remove(1, 0, 7.0, 11.0);
    assert_eq!(b.rows[0].top[1], 6.0);
    assert_eq!(
        b.rows[0].voids,
        [Void {
            ix: 1,
            lo: 2.0,
            hi: 4.0
        }]
    );
    // Bridging the last void and the bottom empties the column.
    b.remove(1, 0, -1.0, 6.5);
    assert_eq!((b.rows[0].top[1], b.rows[0].bottom[1]), (0.0, 0.0));
    assert!(b.rows[0].voids.is_empty());
}

/// A cut into a void leaves the top at the material under it; under the
/// bottom, nothing.
#[test]
fn the_top_snaps_through_a_void() {
    let u = row().under().unwrap();
    for (z, want) in [
        (9.0, Some(9.0)),
        (8.0, Some(8.0)),
        (7.0, Some(6.0)),
        (6.0, Some(6.0)),
        (5.0, Some(5.0)),
        (3.0, Some(2.0)),
        (1.0, Some(1.0)),
        (0.0, Some(0.0)),
    ] {
        assert_eq!(u.top_at_or_below(1, 0, z), want, "{z}");
    }
    assert_eq!(u.top_at_or_below(2, 0, 4.0), None);
    assert_eq!(u.top_at_or_below(2, 0, 5.0), Some(5.0));
    assert_eq!(u.top_at_or_below(3, 0, 5.0), None, "off the grid");
}

/// A column cut through to under its bottom holds nothing.
#[test]
fn a_column_empties_to_the_floor() {
    let mut b = row();
    b.remove(2, 0, 4.0, 10.0);
    assert_eq!((b.rows[0].top[2], b.rows[0].bottom[2]), (0.0, 0.0));
    let s = b.build().unwrap();
    assert_eq!(s.intervals(2, 0).count(), 0);
    assert_eq!(s.top().get(2, 0), Some(0.0));
}

#[test]
fn it_says_what_it_holds() {
    let b = row();
    // Three bottoms, four offsets, four ends.
    assert_eq!(b.under().unwrap().bytes(), 3 * 4 + 4 * 4 + 4 * 4);
    // With no voids, the bottoms alone.
    let mut flat = b.clone();
    flat.rows[0].voids.clear();
    assert_eq!(flat.under().unwrap().bytes(), 3 * 4);
}

/// Built with nothing taken from beneath, a stock holds nothing beneath: it
/// is the stock it was begun from, as every stock not carried.
#[test]
fn nothing_taken_from_beneath_is_nothing_beneath() {
    assert_eq!(UnderBuilder::new(block()).build().unwrap(), block());
    // Taken from the top only, the tops fall and still nothing is beneath.
    let mut b = UnderBuilder::new(block());
    b.remove(0, 0, 7.0, 11.0);
    let s = b.build().unwrap();
    assert!(s.under().is_none());
    assert_eq!(s.top().get(0, 0), Some(7.0));
    // Begun from a stock with something beneath, it keeps it.
    let again = UnderBuilder::new(carried()).build().unwrap();
    assert_eq!(again, carried());
}

/// The stock's own questions, against the columns worked by hand.
#[test]
fn a_stock_says_what_stands_in_each_column() {
    let s = carried();
    assert!(s.under().is_some());
    let pieces = |ix| s.intervals(ix, 0).collect::<Vec<_>>();
    assert_eq!(pieces(0), [(0.0, 10.0)]);
    assert_eq!(pieces(1), [(0.0, 2.0), (4.0, 6.0), (8.0, 10.0)]);
    assert_eq!(pieces(2), [(5.0, 10.0)]);
    assert_eq!(s.intervals(3, 0).count(), 0, "off the grid");

    // Standing between two heights: the material, not the air.
    assert_eq!(s.standing(0, 0, 1.0, 9.0), 8.0);
    assert_eq!(s.standing(1, 0, 1.0, 9.0), 1.0 + 2.0 + 1.0);
    assert_eq!(s.standing(1, 0, 2.5, 3.5), 0.0, "inside a void");
    assert_eq!(s.standing(2, 0, -3.0, 20.0), 5.0);
    assert_eq!(s.standing(2, 0, 0.0, 5.0), 0.0, "under the bottom");

    // At a height: the ends of material are material.
    for (z, want) in [
        (-0.5, false),
        (0.0, true),
        (2.0, true),
        (3.0, false),
        (4.0, true),
        (7.0, false),
        (10.0, true),
        (10.5, false),
    ] {
        assert_eq!(s.stands_at(1, 0, z), want, "{z}");
    }
    assert!(!s.stands_at(2, 0, 4.0));
    assert!(s.stands_at(2, 0, 5.0));

    // At a point: the nearest column, nothing off the grid.
    assert!(s.has_material(dvec3(1.2, 0.3, 5.0)));
    assert!(!s.has_material(dvec3(0.8, -0.2, 7.0)));
    assert!(s.has_material(dvec3(-0.4, 0.0, 7.0)));
    assert!(
        !s.has_material(dvec3(-0.6, 0.0, 7.0)),
        "past the first column"
    );
    assert!(
        !s.has_material(dvec3(2.6, 0.0, 7.0)),
        "past the last column"
    );
    assert!(
        !s.has_material(dvec3(1.6, 0.0, 4.0)),
        "under the last bottom"
    );

    // The volume is the material: 10, 6 and 5 millimetres of a 1 mm cell.
    assert_eq!(s.volume(), 21.0);
}

/// Nothing beneath: a column is solid from its top down to the floor, and
/// the questions say so.
#[test]
fn a_stock_with_nothing_beneath_is_solid_to_its_floor() {
    let s = block();
    assert!(s.under().is_none());
    assert_eq!(s.intervals(1, 0).collect::<Vec<_>>(), [(0.0, 10.0)]);
    assert_eq!(s.standing(1, 0, 2.0, 3.5), 1.5);
    assert!(s.stands_at(1, 0, 0.0) && !s.stands_at(1, 0, -0.1));
    assert!(s.has_material(dvec3(1.0, 0.0, 9.9)));
    assert_eq!(s.volume(), 30.0);
}

/// How much stands above a height, and which columns have material in a
/// slab: on the carried row, the material worked by hand; with nothing
/// beneath, the top less the height, none past the top, and every column
/// whose top reaches the slab, as the readers worked them out before.
#[test]
fn a_stock_says_what_stands_above_a_height_and_in_a_slab() {
    let s = carried();
    assert_eq!(s.above(0, 0, 3.0), Some(7.0));
    assert_eq!(s.above(1, 0, 3.0), Some(2.0 + 2.0), "past both voids");
    assert_eq!(s.above(1, 0, 1.0), Some(1.0 + 2.0 + 2.0));
    assert_eq!(s.above(2, 0, 1.0), Some(5.0), "from the raised bottom");
    assert_eq!(s.above(2, 0, 11.0), Some(0.0));
    assert_eq!(s.above(3, 0, 1.0), None, "off the grid");

    let set = |m: &camcraft_geom::heightmap::HeightMap| {
        (0..3).map(|ix| m.get(ix, 0).is_some()).collect::<Vec<_>>()
    };
    // From 2.5 to 3.5, inside the middle column's void, under the last
    // column's bottom.
    assert_eq!(set(&s.tops_within(2.5, 3.5)), [true, false, false]);
    // From 3 to 5, through the void's top end; the bottom at 5 is not in it.
    assert_eq!(set(&s.tops_within(3.0, 5.0)), [true, true, false]);
    assert_eq!(set(&s.tops_within(3.0, 5.5)), [true, true, true]);
    // Each column kept holds its own top.
    assert_eq!(s.tops_within(3.0, 5.5).get(2, 0), Some(10.0));
    assert_eq!(set(&s.tops_within(10.5, f64::INFINITY)), [false; 3]);

    let solid = block();
    assert_eq!(solid.above(1, 0, 3.0), Some(7.0));
    assert_eq!(solid.above(1, 0, 12.0), Some(0.0));
    assert_eq!(
        solid.above(1, 0, -4.0),
        Some(14.0),
        "the top less the height"
    );
    assert_eq!(set(&solid.tops_within(2.5, 3.5)), [true; 3]);
    assert_eq!(set(&solid.tops_within(10.0, f64::INFINITY)), [true; 3]);
    assert_eq!(set(&solid.tops_within(10.1, f64::INFINITY)), [false; 3]);
}

/// Packed, a stock keeps what lies beneath it, the very one, not a copy.
/// Restored in place, a packed stock puts its heights back only into a stock
/// with that same one beneath: another, however alike, or none, is refused
/// and left as it was.
#[test]
fn packing_keeps_what_lies_beneath() {
    use crate::stock::{CellRect, PackedStock};
    let s = carried();
    let p = PackedStock::pack(&s);
    let back = p.unpack().unwrap();
    assert_eq!(back, s);
    assert!(std::ptr::eq(back.under().unwrap(), s.under().unwrap()));

    // Cut, then put back.
    let mut cut = s.clone();
    cut.write_cells(CellRect::cell(1, 0), &[1.0]);
    assert_ne!(cut, s);
    assert_eq!(p.restore(&mut cut), Some(Some(CellRect::cell(1, 0))));
    assert_eq!(cut, s);
    assert!(std::ptr::eq(cut.under().unwrap(), s.under().unwrap()));

    // The same material built again is another: refused.
    let mut alike = carried();
    alike.write_cells(CellRect::cell(1, 0), &[1.0]);
    let before = alike.clone();
    assert_eq!(p.restore(&mut alike), None);
    assert_eq!(alike, before);
    // Nothing beneath, either way round.
    let mut plain = block();
    assert_eq!(p.restore(&mut plain), None);
    assert_eq!(plain, block());
    let mut beneath = s.clone();
    assert_eq!(PackedStock::pack(&block()).restore(&mut beneath), None);
    assert_eq!(beneath, s);
}
