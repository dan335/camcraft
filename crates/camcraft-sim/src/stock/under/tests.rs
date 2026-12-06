use super::*;

/// One row of three columns, solid from 10 down to 0: the middle one with
/// voids at 2 to 4 and 6 to 8, the last one with its bottom at 5.
fn row() -> UnderBuilder {
    let mut b = UnderBuilder {
        nx: 3,
        floor: 0.0,
        rows: vec![RowBuilder::solid(&[10.0, 10.0, 10.0], 0.0)],
    };
    b.remove(1, 0, 6.0, 8.0);
    b.remove(1, 0, 2.0, 4.0);
    b.remove(2, 0, -1.0, 5.0);
    b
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
    let d = b.dense();
    let o = b.offsets().unwrap();
    let h = b.hybrid().unwrap();
    for ix in 0..3 {
        for top in [10.0, 7.0, 5.0, 3.0, 0.0] {
            let a: Vec<_> = d.material(ix, 0, top).collect();
            assert_eq!(a, o.material(ix, 0, top).collect::<Vec<_>>());
            assert_eq!(a, h.material(ix, 0, top).collect::<Vec<_>>());
        }
    }
    assert_eq!(
        d.material(1, 0, 10.0).collect::<Vec<_>>(),
        [(0.0, 2.0), (4.0, 6.0), (8.0, 10.0)]
    );
    // Cut to 7, the top is 6 and the material under it is what was there.
    assert_eq!(
        d.material(1, 0, 6.0).collect::<Vec<_>>(),
        [(0.0, 2.0), (4.0, 6.0)]
    );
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

/// A cut into a void leaves the top at the material under it, in both
/// layouts; under the bottom, nothing.
#[test]
fn the_top_snaps_through_a_void() {
    let b = row();
    let d = b.dense();
    let o = b.offsets().unwrap();
    let h = b.hybrid().unwrap();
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
        assert_eq!(d.top_at_or_below(1, 0, z), want, "{z}");
        assert_eq!(o.top_at_or_below(1, 0, z), want, "{z}");
        assert_eq!(h.top_at_or_below(1, 0, z), want, "{z}");
    }
    assert_eq!(h.top_at_or_below(2, 0, 4.0), None);
    assert_eq!(d.top_at_or_below(2, 0, 4.0), None);
    assert_eq!(o.top_at_or_below(2, 0, 4.0), None);
    assert_eq!(d.snap(2, 0, 4.0, 0.0), 0.0);
    assert_eq!(o.snap(2, 0, 4.9, 0.0), 0.0);
    assert_eq!(d.snap(2, 0, 5.0, 0.0), 5.0);
    assert_eq!(Solid.snap(2, 0, 4.0, 0.0), 4.0);
}

/// A column cut under its bottom empties to the floor and holds nothing.
#[test]
fn a_column_empties_to_the_floor() {
    let b = row();
    let d = b.dense();
    assert_eq!(d.snap(2, 0, 3.0, 0.0), 0.0);
    assert_eq!(d.material(2, 0, 0.0).count(), 0);
    let mut b = row();
    b.remove(2, 0, 4.0, 10.0);
    assert_eq!((b.rows[0].top[2], b.rows[0].bottom[2]), (0.0, 0.0));
}

#[test]
fn the_layouts_say_what_they_hold() {
    let b = row();
    // Three bottoms, one word of bits, two row starts, two voids.
    assert_eq!(b.dense().bytes(), 3 * 4 + 8 + 2 * 8 + 2 * 12);
    // Four offsets; the middle column's bottom and four ends, the last
    // column's bottom.
    assert_eq!(b.offsets().unwrap().bytes(), 4 * 4 + 6 * 4);
    // Three bottoms, four offsets, four ends.
    assert_eq!(b.hybrid().unwrap().bytes(), 3 * 4 + 4 * 4 + 4 * 4);
    // With no voids, the bottoms alone.
    let mut flat = b.clone();
    flat.rows[0].voids.clear();
    assert_eq!(flat.hybrid().unwrap().bytes(), 3 * 4);
}
