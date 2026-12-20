use glam::dvec3;

use super::*;
use crate::job::{TabShape, Tabs};

/// A block from `min` to `max`.
fn block(min: [f64; 3], max: [f64; 3]) -> Aabb {
    Aabb {
        min: dvec3(min[0], min[1], min[2]),
        max: dvec3(max[0], max[1], max[2]),
    }
}

/// A point is on a block's footprint up to a micron past its edge.
#[test]
fn an_outline_is_on_the_block_under_it() {
    let b = block([0.0, 0.0, -5.0], [10.0, 10.0, 0.0]);
    assert!(on_footprint(&b, glam::dvec2(10.0, 5.0)));
    assert!(on_footprint(&b, glam::dvec2(-1e-7, 5.0)));
    assert!(!on_footprint(&b, glam::dvec2(-1e-3, 5.0)));
}

/// No tabs asked, none placed, and nothing said of what they hold.
#[test]
fn no_tabs_none_held() {
    let none = SetupTabs::default();
    assert!(none.is_empty());
    assert!(none.meshes().is_empty());
    let stock = Stock::from_boxes(
        &[(glam::DVec2::ZERO, glam::DVec2::splat(10.0), 0.0)],
        -6.0,
        1.0,
    )
    .unwrap();
    assert_eq!(none.held(&stock), None);
}

/// What a tab holds is the stock standing at its middle between its bottom
/// and its top: all its height in an uncut block, and an outline too short
/// for a tab is counted.
#[test]
fn a_tab_holds_the_stock_standing_under_its_top() {
    let bars = crate::path::tabs::place_on_ring(
        &[
            glam::dvec2(0.0, 0.0),
            glam::dvec2(20.0, 0.0),
            glam::dvec2(20.0, 20.0),
            glam::dvec2(0.0, 20.0),
        ],
        &Tabs {
            shape: TabShape::Rectangular,
            width: 4.0,
            height: 2.0,
            spacing: 100.0,
            openings: false,
        },
        -5.0,
        |_, _| 10.0,
    )
    .unwrap();
    let tabs = SetupTabs {
        meshes: bars.iter().map(|b| b.mesh().unwrap()).collect(),
        bars,
        too_short: 1,
    };
    let stock = Stock::from_boxes(
        &[(glam::DVec2::splat(-20.0), glam::DVec2::splat(40.0), 0.0)],
        -6.0,
        0.5,
    )
    .unwrap();
    // The block stands from -6 here: from the tabs' bottom at -5 to their
    // top at -3, all of it.
    let held = tabs.held(&stock).unwrap();
    assert_eq!(held.too_short, 1);
    assert_eq!(held.tabs.len(), 2);
    for t in &held.tabs {
        assert!((t.held - 2.0).abs() < 1e-9, "{t:?}");
        assert_eq!(t.asked, 2.0);
    }
}
