use glam::dvec2;

use super::*;
use crate::path::toolpath::Lay;

/// A square ring `side` across from `corner`, cut at each of `levels`, as a
/// profile emits it: a link to its corner, then round anticlockwise.
fn square_at(corner: DVec2, side: f64, levels: &[f64]) -> Toolpath {
    let mut p = Toolpath::new();
    let corners = [
        dvec2(0.0, 0.0),
        dvec2(side, 0.0),
        dvec2(side, side),
        dvec2(0.0, side),
        dvec2(0.0, 0.0),
    ];
    for &z in levels {
        let at = |c: DVec2| dvec3(corner.x + c.x, corner.y + c.y, z);
        p.feed_to(at(corners[0]), MoveRole::Link, 1000.0).unwrap();
        for c in &corners[1..] {
            p.feed_to(at(*c), MoveRole::Cut, 1000.0).unwrap();
        }
    }
    p
}

/// The outline of a square part `side` across from the origin, anticlockwise:
/// the part on its left.
fn outline(side: f64) -> Vec<DVec2> {
    vec![
        dvec2(0.0, 0.0),
        dvec2(side, 0.0),
        dvec2(side, side),
        dvec2(0.0, side),
    ]
}

fn tabs(shape: TabShape, spacing: f64) -> Tabs {
    Tabs {
        shape,
        width: 4.0,
        height: 2.0,
        spacing,
        openings: false,
    }
}

/// The tabs on the outline of a square part `side` across, standing from
/// `bottom`, each running 20 mm out.
fn bars_round(side: f64, t: &Tabs, bottom: f64) -> Vec<TabBar> {
    place_on_ring(&outline(side), t, bottom, |_, _| 20.0).unwrap()
}

fn lift(path: &Toolpath, bars: &[TabBar]) -> (Toolpath, u64) {
    lift_over(
        path,
        &LiftParams {
            bars,
            tool_radius: 1.0,
            plunge_feed: 300.0,
        },
    )
    .unwrap()
}

/// The highest the tool is anywhere within `r` of `c`, seen from above.
fn highest_near(path: &Toolpath, c: DVec2, r: f64) -> f64 {
    path.moves()
        .iter()
        .filter(|m| m.to.truncate().distance(c) <= r)
        .map(|m| m.to.z)
        .fold(f64::MIN, f64::max)
}

/// Tabs go evenly round an outline, the first half a gap from its start,
/// each square to it and running out from the part, starting half its width
/// inside it, from the stock's bottom to its height.
#[test]
fn tabs_go_evenly_round_an_outline_square_to_it() {
    let bars = bars_round(100.0, &tabs(TabShape::Rectangular, 150.0), -10.0);
    // 400 mm round, 150 apart: three, 400/3 apart from 200/3.
    assert_eq!(bars.len(), 3);
    let first = bars[0];
    assert!(
        first.foot.distance(dvec2(200.0 / 3.0, 0.0)) < 1e-9,
        "{first:?}"
    );
    assert!(
        first.out.distance(dvec2(0.0, -1.0)) < 1e-9,
        "out of the part"
    );
    assert_eq!(
        (first.back, first.half_width, first.length),
        (2.0, 2.0, 20.0)
    );
    assert_eq!((first.bottom, first.top), (-10.0, -8.0));
    // The third on the left side, 800/3 on from the first, running out
    // along -X.
    assert!(bars[2].foot.distance(dvec2(0.0, 200.0 / 3.0)) < 1e-9);
    assert!(bars[2].out.distance(dvec2(-1.0, 0.0)) < 1e-9);
    // At least two, however far apart they are asked to be.
    assert_eq!(
        bars_round(100.0, &tabs(TabShape::Rectangular, 1e6), 0.0).len(),
        2
    );
}

/// A tab on a corner leans as the outline does a width either side of it:
/// half way between the sides' outward ways.
#[test]
fn a_tab_on_a_corner_leans_between_the_sides() {
    // Two tabs round 400 mm: at 100 and 300 along, two opposite corners.
    let bars = bars_round(100.0, &tabs(TabShape::Rectangular, 1e6), 0.0);
    let way = dvec2(1.0, -1.0).normalize();
    assert!(bars[0].foot.distance(dvec2(100.0, 0.0)) < 1e-9);
    assert!(bars[0].out.distance(way) < 1e-9, "{:?}", bars[0].out);
}

/// An outline too short for one tab twice its width long gets none.
#[test]
fn an_outline_too_short_gets_none() {
    let t = tabs(TabShape::Rectangular, 10.0);
    assert!(place_on_ring(&outline(1.9), &t, 0.0, |_, _| 5.0).is_none());
    assert_eq!(
        place_on_ring(&outline(2.0), &t, 0.0, |_, _| 5.0).map(|b| b.len()),
        Some(1)
    );
}

/// A tab runs out until it meets another part, past its own wall, or leaves
/// its block, and is nothing long where its foot is off the block.
#[test]
fn a_tab_runs_until_it_meets_a_part_or_leaves_its_block() {
    let other: Vec<DVec2> = outline(10.0)
        .into_iter()
        .map(|p| p + dvec2(30.0, -5.0))
        .collect();
    let own = outline(20.0);
    let rings = [own.as_slice(), other.as_slice()];
    let from = dvec2(20.0, 0.0);
    // Out along +X from its own wall, to the other's at x = 30.
    assert!((ray_to_rings(from, DVec2::X, rings) - 10.0).abs() < 1e-12);
    assert_eq!(ray_to_rings(from, -DVec2::Y, rings), f64::INFINITY);
    let block = (dvec2(-5.0, -8.0), dvec2(50.0, 40.0));
    assert!((ray_out_of_box(from, -DVec2::Y, block) - 8.0).abs() < 1e-12);
    assert!((ray_out_of_box(from, DVec2::X, block) - 30.0).abs() < 1e-12);
    assert_eq!(ray_out_of_box(dvec2(60.0, 0.0), DVec2::X, block), 0.0);
}

/// How far a point is from a tab: nought on it, and from its nearest side or
/// corner off it.
#[test]
fn a_tab_is_a_rectangle_seen_from_above() {
    let bar = bars_round(100.0, &tabs(TabShape::Rectangular, 150.0), 0.0)[0];
    let x = bar.foot.x;
    assert_eq!(bar.distance(dvec2(x, -10.0)), 0.0);
    assert_eq!(
        bar.distance(dvec2(x + 1.9, 1.9)),
        0.0,
        "half its width inside the part"
    );
    assert!((bar.distance(dvec2(x + 5.0, -10.0)) - 3.0).abs() < 1e-9);
    assert!((bar.distance(dvec2(x, -23.0)) - 3.0).abs() < 1e-9);
    assert!((bar.distance(dvec2(x + 5.0, -24.0)) - 5.0).abs() < 1e-9);
    // Where what it holds is read: out by its width.
    assert!(bar.middle().distance(dvec2(x, -4.0)) < 1e-9);
}

/// A ring cut round the part is lifted over each tab below its top, the
/// tool's radius either side of it, stepping straight down off it at the
/// plunge feed; the levels above the tabs' tops are cut as they were.
#[test]
fn a_ring_round_the_part_is_lifted_over_its_tabs() {
    // The tool's centre a millimetre out from the part, at three levels; the
    // stock's bottom at -6, the tabs' tops at -4.
    let path = square_at(dvec2(-1.0, -1.0), 102.0, &[-2.0, -4.0, -6.0]);
    let bars = bars_round(100.0, &tabs(TabShape::Rectangular, 150.0), -6.0);
    let (out, lifted) = lift(&path, &bars);
    assert!(lifted > 0);
    let first = dvec2(200.0 / 3.0, -1.0);
    assert_eq!(highest_near(&out, first, 2.9), -4.0);
    // Down off each of the three: straight down, at the plunge feed.
    let plunges: Vec<&Move> = out
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Plunge)
        .collect();
    assert_eq!(plunges.len(), 3, "{plunges:?}");
    assert!(
        plunges
            .iter()
            .all(|m| (m.to.z - -6.0).abs() < 1e-9 && m.feed == Some(300.0)),
        "{plunges:?}"
    );
    // Over a tab, 3 mm each side of its middle: half its width and the tool.
    let on: Vec<f64> = out
        .moves()
        .iter()
        .filter(|m| m.to.z == -4.0 && (m.to.y - -1.0).abs() < 1e-9)
        .map(|m| m.to.x)
        .collect();
    for x in [first.x - 3.0, first.x + 3.0] {
        assert!(on.iter().any(|o| (o - x).abs() < 1e-6), "{x} not in {on:?}");
    }
    let above = |p: &Toolpath| {
        p.moves()
            .iter()
            .filter(|m| m.to.z > -4.0 + 1e-9)
            .map(|m| m.to)
            .collect::<Vec<_>>()
    };
    assert_eq!(above(&out), above(&path));
    // Nowhere does the tool come within its radius of a tab below its top.
    for (from, m) in out.steps() {
        let Some(from) = from else { continue };
        for k in 0..=20 {
            let p = m.point_at(from, f64::from(k) / 20.0);
            for bar in &bars {
                assert!(
                    p.z >= bar.top - 1e-9 || bar.distance(p.truncate()) >= 1.0 - 1e-6,
                    "{p} in tab {bar:?}"
                );
            }
        }
    }
}

/// A triangular tab is climbed and left at 45°, nothing steep.
#[test]
fn a_triangular_tab_is_ramped_over() {
    let path = square_at(dvec2(-1.0, -1.0), 102.0, &[-6.0]);
    let bars = bars_round(100.0, &tabs(TabShape::Triangular, 150.0), -6.0);
    let (out, _) = lift(&path, &bars);
    assert!(out.moves().iter().all(|m| m.role != MoveRole::Plunge));
    assert_eq!(out.steep_cut_descents(DVec3::ZERO, PLUNGE_RATIO).0, 0);
    let first = dvec2(200.0 / 3.0, -1.0);
    // Its top, 2 mm up, over half its width and the tool either side.
    assert!((highest_near(&out, first, 0.5) - -4.0).abs() < 1e-6);
    // Its flank runs down at 45° from there to the floor, 2 mm further out.
    let on_flank: Vec<DVec3> = out
        .moves()
        .iter()
        .map(|m| m.to)
        .filter(|p| p.y == -1.0 && (p.x - first.x).abs() > 3.0 + 1e-6)
        .filter(|p| (p.x - first.x).abs() < 5.0 - 1e-6)
        .collect();
    assert!(!on_flank.is_empty());
    for p in on_flank {
        let flank = -4.0 - ((p.x - first.x).abs() - 3.0);
        assert!((p.z - flank).abs() < 1e-6, "{p} off the flank at {flank}");
    }
    assert!((highest_near(&out, first + dvec2(5.0, 0.0), 1e-6) - -6.0).abs() < 1e-6);
}

/// An arc is lifted over a tab and stays an arc: the ring comes back as arcs
/// on the same circle, on the floor and over each tab, joined by steps
/// straight up and down, and goes all the way round.
#[test]
fn an_arc_is_lifted_over_a_tab_as_arcs() {
    let (radius, z) = (20.0, -2.0);
    let mut path = Toolpath::new();
    let start = dvec3(radius, 0.0, z);
    path.feed_to(start, MoveRole::Link, 1000.0).unwrap();
    let turn = Arc {
        centre: dvec3(0.0, 0.0, z),
        axis: DVec3::Z,
        sweep: std::f64::consts::TAU,
    };
    path.arc_to(start, turn, MoveRole::Cut, 1000.0).unwrap();
    // Three tabs round a round part 19 across, each running out from it.
    let bars: Vec<TabBar> = [1.0, 3.0, 5.0]
        .into_iter()
        .map(|k: f64| {
            let out = dvec2((k * 1.0).cos(), (k * 1.0).sin());
            TabBar {
                foot: out * 19.0,
                out,
                back: 2.0,
                length: 20.0,
                half_width: 2.0,
                bottom: z,
                top: z + 2.0,
                shape: TabShape::Rectangular,
            }
        })
        .collect();
    let (out, _) = lift(&path, &bars);
    let mut at = out.moves()[0].to;
    let mut turned = 0.0;
    let (mut floor, mut top) = (0, 0);
    for m in &out.moves()[1..] {
        match m.kind {
            MoveKind::Arc(a) => {
                assert!((a.radius(at) - radius).abs() < 1e-9, "{m:?}");
                assert!(a.centre.truncate().length() < 1e-9);
                assert!((m.to.z - at.z).abs() < 1e-9, "level over a rectangular tab");
                turned += a.sweep;
                if (m.to.z - z).abs() < 1e-9 {
                    floor += 1;
                } else {
                    assert!((m.to.z - (z + 2.0)).abs() < 1e-9, "{m:?}");
                    top += 1;
                }
            }
            MoveKind::Linear => {
                assert!(
                    m.to.truncate().distance(at.truncate()) < 1e-9,
                    "a step: {m:?}"
                );
            }
        }
        at = m.to;
    }
    assert!((turned - std::f64::consts::TAU).abs() < 1e-9, "{turned}");
    // Over each tab, in two halves either side of its nearest point.
    assert_eq!(top, 2 * bars.len());
    assert_eq!(floor, bars.len() + 1, "between them, and on to the end");
    assert!(at.distance(start) < 1e-9);
}

/// A lead running out from the ring towards a tab rides over it as the cut
/// does, rather than cutting into it.
#[test]
fn a_lead_rides_over_a_tab_as_the_cut_does() {
    let z = -2.0;
    let mut p = Toolpath::new();
    p.feed_to(dvec3(10.0, -1.0, z), MoveRole::Link, 1000.0)
        .unwrap();
    for c in [(14.2, -1.0), (14.2, -6.0)] {
        p.feed_to(dvec3(c.0, c.1, z), MoveRole::Lead, 1000.0)
            .unwrap();
    }
    let bar = TabBar {
        foot: dvec2(15.0, 0.0),
        out: dvec2(0.0, -1.0),
        back: 2.0,
        length: 20.0,
        half_width: 2.0,
        bottom: z,
        top: z + 2.0,
        shape: TabShape::Rectangular,
    };
    let (out, lifted) = lift(&p, &[bar]);
    assert_eq!(lifted, 2);
    for m in out.moves().iter().filter(|m| m.role == MoveRole::Lead) {
        if bar.distance(m.to.truncate()) < 1.0 - 1e-6 {
            assert!(
                m.to.z >= z + 2.0 - 1e-9,
                "a lead cuts into the tab at {}",
                m.to
            );
        }
    }
}

/// A tab too far from a move to reach it changes nothing about it, even a
/// triangular one, whose flank is some height everywhere; nor does one whose
/// top is below the move.
#[test]
fn a_tab_out_of_reach_changes_nothing() {
    let moves = square_at(dvec2(-1.0, -1.0), 22.0, &[-2.0, -4.0]);
    for shape in [TabShape::Rectangular, TabShape::Triangular] {
        let t = tabs(shape, 30.0);
        let near = bars_round(20.0, &t, -4.5);
        let mut with_far = near.clone();
        with_far.extend(bars_round(20.0, &t, -4.5).into_iter().map(|b| TabBar {
            foot: b.foot + dvec2(90.0, 70.0),
            ..b
        }));
        with_far.extend(near.iter().map(|b| TabBar {
            top: -5.0,
            bottom: -7.0,
            ..*b
        }));
        let lifted = lift(&moves, &near).0;
        assert!(lifted.len() > moves.len(), "{shape:?} lifted nothing");
        assert_eq!(lift(&moves, &with_far).0, lifted, "{shape:?}");
    }
}

/// A ring lifted over the tabs is the ring it was: each pass keeps all it
/// was told, and the cut is the one the same rings told nothing make.
#[test]
fn a_ring_over_the_tabs_keeps_what_it_is() {
    use crate::path::toolpath::Facts;
    use crate::testing::{all_told, facts_of, told_each};
    let rings = square_at(dvec2(-1.0, -1.0), 42.0, &[-1.0, -2.0]);
    let laid = told_each(&rings, |i| Facts {
        lay: Some(Lay::AtLevel([-1.0, -2.0][i])),
        ..all_told(i)
    });
    let bars = bars_round(40.0, &tabs(TabShape::Rectangular, 20.0), -2.0);
    let (lifted, _) = lift(&laid, &bars);
    let (untold, _) = lift(&rings, &bars);
    assert!(lifted.same_moves(&untold));
    assert_ne!(lifted.moves(), laid.moves());
    assert_eq!(facts_of(&lifted), facts_of(&laid));
    assert_eq!(lifted.check(), Ok(()));
}

/// A tab's solid stands from its bottom to its top over the rectangle it
/// covers; triangular, its long sides lean out at 45° to its bottom.
#[test]
fn a_tab_is_a_solid_for_a_clearing() {
    let bar = bars_round(100.0, &tabs(TabShape::Rectangular, 150.0), -6.0)[0];
    let b = bar.mesh().unwrap().bounds().unwrap();
    let x = bar.foot.x;
    assert!(b.min.distance(dvec3(x - 2.0, -20.0, -6.0)) < 1e-9, "{b:?}");
    assert!(b.max.distance(dvec3(x + 2.0, 2.0, -4.0)) < 1e-9, "{b:?}");
    let leaning = TabBar {
        shape: TabShape::Triangular,
        ..bar
    };
    let mesh = leaning.mesh().unwrap();
    let b = mesh.bounds().unwrap();
    assert!(
        (b.max.x - b.min.x - 8.0).abs() < 1e-9,
        "2 either side of 4 at its foot"
    );
    // Every face wound outward: the volume the triangles enclose is the
    // bar's, a trapezium 4 wide at its top and 8 at its foot, 2 tall.
    let volume: f64 = mesh
        .triangles()
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.vertices()[i as usize]);
            a.dot(b.cross(c)) / 6.0
        })
        .sum();
    assert!(
        (volume - 0.5 * (4.0 + 8.0) * 2.0 * 22.0).abs() < 1e-9,
        "{volume}"
    );
}

/// A tab's edges, as the view draws it, are its solid's: four round its
/// bottom, four round its top, four up its corners, each joining two of the
/// solid's corners, and every corner met by three.
#[test]
fn a_tab_is_drawn_by_its_solids_edges() {
    let bar = bars_round(100.0, &tabs(TabShape::Triangular, 150.0), -6.0)[0];
    let mesh = bar.mesh().unwrap();
    let edges = bar.edges();
    let corner = |p: DVec3| {
        mesh.vertices()
            .iter()
            .position(|v| v.distance(p) < 1e-12)
            .unwrap()
    };
    let mut met = [0_u32; 8];
    for (a, b) in edges {
        assert!(a.distance(b) > 1.0, "{a} {b}");
        met[corner(a)] += 1;
        met[corner(b)] += 1;
    }
    assert_eq!(met, [3; 8]);
    // Round the bottom at the bottom, round the top at the top.
    assert!(edges[..4].iter().all(|(a, b)| a.z == -6.0 && b.z == -6.0));
    assert!(edges[4..8].iter().all(|(a, b)| a.z == -4.0 && b.z == -4.0));
}
