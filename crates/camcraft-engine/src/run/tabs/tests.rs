use camcraft_job::tool_shape::Flat;
use camcraft_job::{TabShape, Tabs};
use camcraft_sim::stock::{MoveClass, SimMove};
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use glam::dvec3;

use super::*;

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

/// What a tab holds is the stock standing at its middle between its bottom
/// and its top: all its height in an uncut block, and an outline too short
/// for a tab is counted.
#[test]
fn a_tab_holds_the_stock_standing_under_its_top() {
    let bars = camcraft_toolpath::path::tabs::place_on_ring(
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
        in_stock: bars.iter().map(|b| b.length).collect(),
        bars,
        too_short: 1,
        solids: Fixtures::default(),
    };
    let mut stock = Stock::from_boxes(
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

    // Three of the first one's four millimetres cut away from its side,
    // nearer the part than its middle, to its bottom: it holds a quarter there,
    // and the other is as it was.
    let bar = tabs.bars()[0];
    let beside = bar.foot + bar.out * 2.0 + bar.out.perp() * (1.0 - bar.half_width + 1.5);
    let tool = EffectiveTool::new(&Flat::new(1.5).unwrap(), Allowance::none()).unwrap();
    let down = [1.0, -5.0].map(|z| SimMove {
        to: beside.extend(z),
        class: MoveClass::MayCut,
        arc: None,
    });
    stock.sweep(&down, &tool);
    let held = tabs.held(&stock).unwrap();
    let cut = held.tabs[0];
    assert!(cut.held < 0.9, "{cut:?}");
    assert!(
        glam::DVec2::from(cut.at).distance(bar.foot + bar.out * 2.0) < 1.6,
        "{cut:?}"
    );
    assert!((held.tabs[1].held - 2.0).abs() < 1e-9, "{held:?}");
}
