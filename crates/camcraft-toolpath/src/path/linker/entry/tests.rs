use std::f64::consts::FRAC_PI_2;

use camcraft_geom::heightmap::HeightMap;
use glam::dvec2;

use super::*;
use crate::path::linker::tests::{FlatPart, level_material, params, roles, zigzag};
use crate::path::linker::{Air, ClearancePlane, LinkParams, NoPart, StayDown, Unchanging, link};
use crate::path::toolpath::Toolpath;

/// A vertical lead: a quarter turn of the lead radius from straight
/// down to the pass, in the pass's vertical plane, ending on it level.
#[test]
fn a_lead_in_arcs_down_onto_the_pass() {
    let r = 0.6;
    let to = dvec3(1.0, 2.0, 3.0);
    let (top, arc) = lead_in(to, DVec3::X, r).unwrap();
    assert!(
        (top - dvec3(1.0 - r, 2.0, 3.0 + r)).length() < 1e-12,
        "{top:?}"
    );
    assert!(arc.ends_at(top, to, 1e-12));
    assert!((arc.centre - dvec3(1.0, 2.0, 3.0 + r)).length() < 1e-12);
    assert!((arc.sweep.abs() - FRAC_PI_2).abs() < 1e-12);
    // In the pass's plane: about Y, so every point keeps its Y.
    assert_eq!(arc.axis, DVec3::Y);
    // Straight down at the top, level as the pass runs at the bottom.
    assert!((arc.tangent_at(top, to, 0.0) + DVec3::Z).length() < 1e-9);
    assert!((arc.tangent_at(top, to, 1.0) - DVec3::X).length() < 1e-9);

    let (end, out) = lead_out(to, DVec3::X, r).unwrap();
    assert!((end - dvec3(1.0 + r, 2.0, 3.0 + r)).length() < 1e-12);
    assert!((out.tangent_at(to, end, 0.0) - DVec3::X).length() < 1e-9);
    assert!((out.tangent_at(to, end, 1.0) - DVec3::Z).length() < 1e-9);
}

/// Entered along a lead where one fits; straight down where the part rises
/// behind the pass's start.
#[test]
fn a_lead_is_used_only_where_it_fits() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let leading = LinkParams {
        lead_radius: 0.5,
        ..params()
    };
    let (out, _) = link(&zigzag(60.0), &plane, &mut Air, &FlatPart(0.0), &leading).unwrap();
    let r = roles(&out);
    assert!(r.contains(&MoveRole::Lead));
    // In, then out of the first pass and into the second.
    assert_eq!(r.iter().filter(|x| **x == MoveRole::Plunge).count(), 2);

    // A part a millimetre above the start of the pass, behind it: no lead in.
    struct Behind;
    impl Surface for Behind {
        fn at(&self, p: DVec2) -> Option<f64> {
            Some(if p.x < -0.01 { 1.0 } else { 0.0 })
        }
        fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
            vec![from.extend(0.0), to.extend(0.0)]
        }
    }
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Link, 1000.0)
        .unwrap();
    t.feed_to(dvec3(5.0, 0.0, 0.0), MoveRole::Cut, 1000.0)
        .unwrap();
    let (out, _) = link(&t, &plane, &mut Air, &Behind, &leading).unwrap();
    assert_eq!(
        roles(&out)[..3],
        [MoveRole::Rapid, MoveRole::Rapid, MoveRole::Plunge]
    );
    assert_eq!(
        out.moves()[2].to,
        dvec3(0.0, 0.0, 0.0),
        "plunged to the pass"
    );
}

/// A pass on a part at -2, under material up to 0, entered with no ramp. With
/// leads that may go through material, as a profile's, the tool rapids down
/// to the safe distance above the material, plunges onto the lead's top and
/// goes down the lead through the rest; with leads kept out of material, as a
/// finish over the part's, it plunges onto the pass itself.
#[test]
fn a_lead_goes_down_through_material_only_where_it_may() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    t.feed_to(dvec3(5.0, 0.0, -2.0), MoveRole::Cut, 1000.0)
        .unwrap();
    let through = LinkParams {
        lead_radius: 0.5,
        lead_in_material: true,
        ..params()
    };
    let (out, report) = link(&t, &plane, &mut level_material(), &FlatPart(-2.0), &through).unwrap();
    assert_eq!(report.ramps, 0);
    let m = out.moves();
    assert_eq!(
        roles(&out)[..4],
        [
            MoveRole::Rapid,
            MoveRole::Rapid,
            MoveRole::Plunge,
            MoveRole::Lead
        ],
        "{m:?}"
    );
    assert!((m[1].to - dvec3(-0.5, 0.0, 2.0)).length() < 1e-9, "{m:?}");
    assert!((m[2].to - dvec3(-0.5, 0.0, -1.5)).length() < 1e-9, "{m:?}");
    assert_eq!(m[2].feed, Some(300.0));
    // Down the lead at the pass's feed, onto its start.
    let lead: Vec<&Move> = m[3..]
        .iter()
        .take_while(|x| x.role == MoveRole::Lead)
        .collect();
    assert!(lead.iter().all(|x| x.feed == Some(1000.0)));
    assert!((lead.last().unwrap().to - dvec3(0.0, 0.0, -2.0)).length() < 1e-9);

    let kept_out = LinkParams {
        lead_in_material: false,
        ..through
    };
    let (out, _) = link(
        &t,
        &plane,
        &mut level_material(),
        &FlatPart(-2.0),
        &kept_out,
    )
    .unwrap();
    assert_eq!(
        roles(&out)[..4],
        [
            MoveRole::Rapid,
            MoveRole::Rapid,
            MoveRole::Plunge,
            MoveRole::Cut
        ]
    );
    assert_eq!(
        out.moves()[2].to,
        dvec3(0.0, 0.0, -2.0),
        "plunged to the pass"
    );
}

/// A ring at -2 in material up to 0.
fn ring() -> Toolpath {
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    for p in [(10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)] {
        t.feed_to(dvec3(p.0, p.1, -2.0), MoveRole::Cut, 1000.0)
            .unwrap();
    }
    t
}

fn entering(entry: EntryKind) -> LinkParams {
    LinkParams {
        ramp: Some(Ramp {
            angle: 2f64.to_radians(),
            feed: 250.0,
        }),
        entry,
        helix_radius: 2.0,
        ..params()
    }
}

/// Into material down a helix beside where the pass starts, off to the side
/// it climbs from and touching its line there: turns about Z, each at most a
/// whole one, ramp role and feed, from the safe distance above the material,
/// ending on the pass heading the way it runs.
#[test]
fn a_helix_goes_down_beside_the_pass() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Helix);
    let (out, report) = link(&ring(), &plane, &mut level_material(), &NoPart, &p).unwrap();
    assert_eq!(report.helixes, 1);
    let moves = out.moves();
    let first = moves.iter().position(|m| m.role == MoveRole::Ramp).unwrap();
    let start = moves[first - 1].to;
    assert!(
        (start.z - 2.0).abs() < 1e-9,
        "from the safe distance: {start}"
    );
    let helix: Vec<&Move> = moves[first..]
        .iter()
        .take_while(|m| m.role == MoveRole::Ramp)
        .collect();
    let (bottom, down) = helix.split_last().unwrap();
    let mut at = start;
    let mut turned = 0.0;
    let mut before = start;
    for m in down {
        let MoveKind::Arc(a) = m.kind else {
            panic!("a helix is arcs: {m:?}");
        };
        assert!((a.centre.truncate() - dvec2(0.0, 2.0)).length() < 1e-9);
        assert!(a.sweep.abs() <= TAU + 1e-9);
        assert!(m.to.z < at.z);
        assert_eq!(m.feed, Some(250.0));
        turned += a.sweep.abs();
        before = at;
        at = m.to;
    }
    assert_eq!(at, dvec3(0.0, 0.0, -2.0), "it ends on the pass");
    let last = down.last().unwrap();
    let heading = last.tangent_at(before, 1.0).unwrap().truncate().normalize();
    assert!((heading - dvec2(1.0, 0.0)).length() < 1e-6, "{heading}");
    // Then once round level, clearing its circle to the depth.
    let MoveKind::Arc(a) = bottom.kind else {
        panic!("{bottom:?}");
    };
    assert_eq!(bottom.to, at);
    assert!((a.sweep.abs() - TAU).abs() < 1e-12);
    // Four millimetres down at two degrees round a circle of radius two.
    let expected = 4.0 / (2.0 * 2f64.to_radians().tan());
    assert!((turned - expected).abs() < 1e-6, "{turned} vs {expected}");

    // No steeper than the most a lap may go down.
    let shallow = LinkParams {
        ramp_stepdown: Some(0.1),
        ..p
    };
    let (out, _) = link(&ring(), &plane, &mut level_material(), &NoPart, &shallow).unwrap();
    let mut at = out.moves()[0].to;
    for m in out.moves() {
        if let (MoveKind::Arc(a), MoveRole::Ramp) = (m.kind, m.role) {
            let per_turn = (at.z - m.to.z) / (a.sweep.abs() / TAU);
            assert!(per_turn <= 0.1 + 1e-9, "{per_turn}");
        }
        at = m.to;
    }
}

/// The helix goes into the waste, the side the cut climbs from, never over
/// the part it is cutting beside, however low the part is there.
#[test]
fn a_helix_is_in_the_waste() {
    // The part is beside the ring, on its right as it runs along X, below
    // the pass: a helix over it would not touch it at this depth, but
    // would at the next.
    struct Right;
    impl Surface for Right {
        fn at(&self, p: DVec2) -> Option<f64> {
            (p.y < -0.01).then_some(-3.0)
        }
        fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
            vec![from.extend(-3.0), to.extend(-3.0)]
        }
    }
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Helix);
    let (out, report) = link(&ring(), &plane, &mut level_material(), &Right, &p).unwrap();
    assert_eq!(report.helixes, 1);
    for m in out.moves() {
        if let (MoveKind::Arc(a), MoveRole::Ramp) = (m.kind, m.role) {
            assert!(a.centre.y > 0.0, "the helix is off the waste side: {a:?}");
        }
    }
}

/// A pass starting in air beside the material is gone straight down to, though
/// a helix round there would reach into it: it would only go round in air.
#[test]
fn no_helix_goes_round_in_air_beside_the_material() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Helix);
    // From 4 up along Y: clear of the tool, 3 in radius, at the start, not of
    // its helix.
    let mut beside = Unchanging(HeightMap::filled(dvec2(-20.0, 4.0), 0.5, 81, 33, 0.0).unwrap());
    let (out, report) = link(&ring(), &plane, &mut beside, &NoPart, &p).unwrap();
    assert_eq!(report.helixes, 0);
    assert!(out.moves().iter().all(|m| m.role != MoveRole::Ramp));
    // A millimetre nearer, and it goes into the material.
    let mut under = Unchanging(HeightMap::filled(dvec2(-20.0, 2.5), 0.5, 81, 36, 0.0).unwrap());
    let (_, report) = link(&ring(), &plane, &mut under, &NoPart, &p).unwrap();
    assert_eq!(report.helixes, 1);
}

/// Where the tool only touches the stock's side, as where a pass comes in from
/// beside it, it goes straight down, though the grid has material there; but
/// not where as little is left on a wall within the stock, which it would go
/// down through all along itself.
#[test]
fn a_helix_is_gone_down_through_a_film_but_not_beside_the_stock() {
    /// A film within reach of the tool, all along X, and where the stock is.
    struct Film {
        tops: Unchanging,
        beside: bool,
    }
    impl Material for Film {
        fn highest(&self, from: DVec2, to: DVec2, radius: f64) -> Option<f64> {
            self.tops.highest(from, to, radius)
        }
        fn beside_the_stock(&self, _: DVec2, _: f64) -> bool {
            self.beside
        }
        fn cut<F: FeedKind>(&mut self, _: &[Move<F>]) {}
    }
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Helix);
    for (beside, helixes) in [(true, 0), (false, 1)] {
        let tops = HeightMap::filled(dvec2(-20.0, 2.9), 0.5, 81, 35, 0.0).unwrap();
        let mut film = Film {
            tops: Unchanging(tops),
            beside,
        };
        let (_, report) = link(&ring(), &plane, &mut film, &NoPart, &p).unwrap();
        assert_eq!(report.helixes, helixes, "beside the stock: {beside}");
    }
}

/// Where the part leaves no room for a helix beside the pass, even a quarter
/// the size, the tool goes straight down instead.
#[test]
fn no_room_for_a_helix_is_a_plunge() {
    struct Behind;
    impl Surface for Behind {
        fn at(&self, p: DVec2) -> Option<f64> {
            Some(if p.x < -0.01 { 1.0 } else { -5.0 })
        }
        fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
            vec![from.extend(-5.0), to.extend(-5.0)]
        }
    }
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Helix);
    let (out, report) = link(&ring(), &plane, &mut level_material(), &Behind, &p).unwrap();
    assert_eq!(report.helixes, 0);
    let plunge = out
        .moves()
        .iter()
        .find(|m| m.role == MoveRole::Plunge)
        .unwrap();
    assert_eq!(plunge.to, dvec3(0.0, 0.0, -2.0));
}

/// A ring with leads ramped into goes down along the ring itself, in the
/// direction it cuts, onto its start, and is entered there without its
/// lead-in: never back along it, against the cut.
#[test]
fn a_ring_with_leads_is_ramped_along_the_way_it_cuts() {
    let mut t = Toolpath::new();
    t.feed_to(dvec3(-1.0, -1.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    t.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Lead, 1000.0)
        .unwrap();
    for p in [(10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)] {
        t.feed_to(dvec3(p.0, p.1, -2.0), MoveRole::Cut, 1000.0)
            .unwrap();
    }
    t.feed_to(dvec3(-1.0, 1.0, -2.0), MoveRole::Lead, 1000.0)
        .unwrap();
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Ramp);
    let (out, report) = link(&t, &plane, &mut level_material(), &NoPart, &p).unwrap();
    assert_eq!(report.ramps, 1);
    let moves = out.moves();
    let first_cut = moves.iter().position(|m| m.role == MoveRole::Cut).unwrap();
    assert!(
        moves[..first_cut].iter().all(|m| m.role != MoveRole::Lead),
        "the lead-in is left out: {moves:?}"
    );
    // Down onto the ring's start along its last side, as the ring runs.
    let last = moves[first_cut - 1];
    let before = moves[first_cut - 2].to;
    assert_eq!(last.to, dvec3(0.0, 0.0, -2.0));
    assert!(before.x.abs() < 1e-9 && before.y > 0.0, "{before}");
    let mut z = f64::INFINITY;
    for m in &moves[..first_cut] {
        if m.role == MoveRole::Ramp {
            assert!(m.to.z <= z + 1e-12);
            z = m.to.z;
        }
    }
    // Round a lap of 40 mm, no more than the most a lap may go down.
    let lapped = LinkParams {
        ramp_stepdown: Some(0.5),
        ..p
    };
    let (out, _) = link(&t, &plane, &mut level_material(), &NoPart, &lapped).unwrap();
    let mut at = out.moves()[0].to;
    for m in out.moves() {
        if m.role == MoveRole::Ramp {
            let flat = (m.to - at).truncate().length();
            assert!(at.z - m.to.z <= flat * 0.5 / 40.0 + 1e-9);
        }
        at = m.to;
    }
}

/// A ring that is one arc all the way about, as a round pocket's is, is ramped
/// into round itself like any other: each lap of the way down an arc at the
/// ramp feed, none of them a plunge for ending over where it starts.
#[test]
fn one_arc_all_the_way_about_is_ramped_along() {
    use crate::path::toolpath::Arc;
    let mut t = Toolpath::new();
    t.feed_to(dvec3(5.0, 0.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    t.arc_to(
        dvec3(5.0, 0.0, -2.0),
        Arc {
            centre: dvec3(0.0, 0.0, -2.0),
            axis: DVec3::Z,
            sweep: std::f64::consts::TAU,
        },
        MoveRole::Cut,
        1000.0,
    )
    .unwrap();
    let plane = ClearancePlane::new(10.0).unwrap();
    let p = entering(EntryKind::Ramp);
    let (out, report) = link(&t, &plane, &mut level_material(), &NoPart, &p).unwrap();
    assert_eq!(report.ramps, 1);
    assert!(
        !roles(&out).contains(&MoveRole::Plunge),
        "{:?}",
        out.moves()
    );
    let ramp: Vec<&Move> = out
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Ramp)
        .collect();
    // Four millimetres down at two degrees, round a circle of radius five:
    // more than three laps.
    assert!(ramp.len() >= 4, "{ramp:?}");
    let mut turned = 0.0;
    for m in &ramp {
        assert_eq!(m.feed, Some(250.0));
        let MoveKind::Arc(a) = m.kind else {
            panic!("a ramp round an arc is arcs: {m:?}");
        };
        turned += a.sweep.abs();
    }
    let run = 4.0 / 2f64.to_radians().tan();
    assert!((turned * 5.0 - run).abs() < 1e-6, "turned {turned}");
    assert_eq!(ramp.last().unwrap().to, dvec3(5.0, 0.0, -2.0));
}

/// Into material along the pass itself, at the ramp angle and feed, from the
/// safe distance above the material: no plunge, and never off the pass's path.
#[test]
fn a_pass_in_material_is_ramped_into_along_itself() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let angle = 2f64.to_radians();
    let ramping = LinkParams {
        ramp: Some(Ramp { angle, feed: 250.0 }),
        ..params()
    };
    let (out, report) = link(&ring(), &plane, &mut level_material(), &NoPart, &ramping).unwrap();
    assert_eq!(report.ramps, 1);
    assert!(!roles(&out).contains(&MoveRole::Plunge));
    let ramp: Vec<&Move> = out
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Ramp)
        .collect();
    assert!(ramp.iter().all(|m| m.feed == Some(250.0)));
    assert_eq!(ramp.last().unwrap().to, dvec3(0.0, 0.0, -2.0));
    // It starts the safe distance above the material, so runs 4 mm down.
    let start = out
        .moves()
        .iter()
        .take_while(|m| m.role != MoveRole::Ramp)
        .last()
        .unwrap()
        .to;
    assert!((start.z - 2.0).abs() < 1e-9, "{start:?}");
    let mut at = start;
    let mut run = 0.0;
    for m in &ramp {
        let flat = (m.to.truncate() - at.truncate()).length();
        assert!(m.to.z <= at.z + 1e-12, "a ramp only descends");
        run += flat;
        let on_ring = [m.to.x, m.to.y]
            .iter()
            .any(|v| v.abs() < 1e-9 || (v - 10.0).abs() < 1e-9);
        assert!(on_ring, "{:?} is off the ring", m.to);
        at = m.to;
    }
    assert!((run - 4.0 / angle.tan()).abs() < 1e-6, "ran {run}");

    // In air, nothing to ramp into.
    let (out, report) = link(&ring(), &plane, &mut Air, &NoPart, &ramping).unwrap();
    assert_eq!(report.ramps, 0);
    assert!(roles(&out).contains(&MoveRole::Plunge));
}

/// A finishing pass up a slope, starting under material left over it, as a
/// roughing's terraces are: entered down along itself, never straight down
/// into the material, and never below the pass, though the slope rises far
/// faster than the ramp falls.
#[test]
fn a_pass_up_a_slope_is_ramped_into_never_below_itself() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let rise = |x: f64| -2.0 + 0.3 * x;
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, rise(0.0)), MoveRole::Link, 1000.0)
        .unwrap();
    for k in 1..=40 {
        let x = f64::from(k) * 0.5;
        t.feed_to(dvec3(x, 0.0, rise(x)), MoveRole::Cut, 1000.0)
            .unwrap();
    }
    let ramping = LinkParams {
        ramp: Some(Ramp {
            angle: 2f64.to_radians(),
            feed: 250.0,
        }),
        stay_down: StayDown::OverPart { max: 30.0 },
        lead_radius: 0.5,
        ..params()
    };
    let (out, report) = link(&t, &plane, &mut level_material(), &NoPart, &ramping).unwrap();
    assert_eq!(report.ramps, 1);
    let moves = out.moves();
    let first_cut = moves.iter().position(|m| m.role == MoveRole::Cut).unwrap();
    assert!(
        !moves[..first_cut]
            .iter()
            .any(|m| m.role == MoveRole::Plunge && m.to.z < 0.0),
        "plunged into the material: {:?}",
        &moves[..first_cut]
    );
    for m in moves[..first_cut]
        .iter()
        .filter(|m| m.role == MoveRole::Ramp)
    {
        assert!(
            m.to.z >= rise(m.to.x) - 1e-9,
            "{:?} is below the pass",
            m.to
        );
    }
    assert_eq!(
        moves[first_cut - 1].to,
        dvec3(0.0, 0.0, -2.0),
        "onto its start"
    );
}

/// A pass far shorter than the ramp it needs, under material left over it, as
/// a scallop's top-up on a crest under a roughing's terrace: gone back and
/// forth along, each way lower, never below the pass and never straight down
/// into the material.
#[test]
fn a_short_pass_under_material_is_ramped_back_and_forth_along() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    t.feed_to(dvec3(1.2, 0.0, -2.0), MoveRole::Cut, 1000.0)
        .unwrap();
    let ramping = LinkParams {
        ramp: Some(Ramp {
            angle: 4f64.to_radians(),
            feed: 250.0,
        }),
        stay_down: StayDown::OverPart { max: 30.0 },
        ..params()
    };
    let (out, report) = link(&t, &plane, &mut level_material(), &NoPart, &ramping).unwrap();
    assert_eq!(report.ramps, 1, "{:?}", out.moves());
    let moves = out.moves();
    let first_cut = moves.iter().position(|m| m.role == MoveRole::Cut).unwrap();
    let ramp: Vec<_> = moves[..first_cut]
        .iter()
        .filter(|m| m.role == MoveRole::Ramp)
        .collect();
    assert!(ramp.len() > 10, "back and forth: {ramp:?}");
    assert!(
        !moves[..first_cut]
            .iter()
            .any(|m| m.role == MoveRole::Plunge && m.to.z < 0.0),
        "plunged into the material"
    );
    for m in &ramp {
        assert!(m.to.z >= -2.0 - 1e-9, "{:?} is below the pass", m.to);
        assert!(
            (-1e-9..=1.2 + 1e-9).contains(&m.to.x),
            "{:?} is off it",
            m.to
        );
    }
}

/// An open pass is ramped into back and forth along, however short, while
/// that takes the program no more than a thousand moves; one shorter still is
/// gone straight down into.
#[test]
fn a_pass_too_short_to_go_back_and_forth_along_is_plunged() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let ramping = LinkParams {
        ramp: Some(Ramp {
            angle: 2f64.to_radians(),
            feed: 250.0,
        }),
        stay_down: StayDown::OverPart { max: 30.0 },
        ..params()
    };
    for (length, ramps) in [(0.05, 0), (0.3, 1)] {
        let mut t = Toolpath::new();
        t.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Link, 1000.0)
            .unwrap();
        t.feed_to(dvec3(length, 0.0, -2.0), MoveRole::Cut, 1000.0)
            .unwrap();
        let (out, report) = link(&t, &plane, &mut level_material(), &NoPart, &ramping).unwrap();
        assert_eq!(report.ramps, ramps, "{length} mm long");
        let legs = out
            .moves()
            .iter()
            .filter(|m| m.role == MoveRole::Ramp)
            .count();
        assert!(legs <= 1001, "{legs} legs");
    }
}

/// A ramp rides over a tab on the pass, as the pass does, and comes straight
/// down off it as the pass does: at the plunge feed, not the ramp's.
#[test]
fn a_ramp_comes_down_off_a_tab_at_the_plunge_feed() {
    let mut t = Toolpath::new();
    t.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    for p in [
        (10.0, 0.0, -2.0),
        (10.0, 4.0, -2.0),
        (10.0, 4.0, -0.5),
        (10.0, 6.0, -0.5),
        (10.0, 6.0, -2.0),
        (10.0, 10.0, -2.0),
        (0.0, 10.0, -2.0),
        (0.0, 0.0, -2.0),
    ] {
        t.feed_to(dvec3(p.0, p.1, p.2), MoveRole::Cut, 1000.0)
            .unwrap();
    }
    let plane = ClearancePlane::new(10.0).unwrap();
    let ramping = LinkParams {
        ramp: Some(Ramp {
            angle: 2f64.to_radians(),
            feed: 250.0,
        }),
        ..params()
    };
    let (out, report) = link(&t, &plane, &mut level_material(), &NoPart, &ramping).unwrap();
    assert_eq!(report.ramps, 1);
    let entry: Vec<&Move> = out
        .moves()
        .iter()
        .take_while(|m| m.role != MoveRole::Cut)
        .collect();
    let mut downs = 0;
    for w in entry.windows(2) {
        let (a, b) = (w[0].to, w[1].to);
        if b.z < a.z - 1e-9
            && a.truncate().distance(b.truncate()) < 1e-9
            && w[1].role != MoveRole::Rapid
        {
            downs += 1;
            assert_eq!(
                w[1].role,
                MoveRole::Plunge,
                "straight down in a ramp at {b}"
            );
            assert_eq!(w[1].feed, Some(ramping.plunge_feed));
        }
    }
    assert!(downs > 0, "the ramp never came down off the tab");
}

/// Entered down a helix, or ramped into along its ring and in without its
/// lead, which the ramp takes the place of, a pass keeps all it was told:
/// its ring is whole, and cut as the same pass told nothing is.
#[test]
fn a_pass_entered_any_way_keeps_what_it_is() {
    use crate::path::toolpath::{Entry, Join, Linked};
    use crate::testing::{all_told, facts_of, told_each};
    let mut led = Toolpath::new();
    led.feed_to(dvec3(-1.0, -1.0, -2.0), MoveRole::Link, 1000.0)
        .unwrap();
    led.feed_to(dvec3(0.0, 0.0, -2.0), MoveRole::Lead, 1000.0)
        .unwrap();
    for p in [(10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)] {
        led.feed_to(dvec3(p.0, p.1, -2.0), MoveRole::Cut, 1000.0)
            .unwrap();
    }
    led.feed_to(dvec3(-1.0, 1.0, -2.0), MoveRole::Lead, 1000.0)
        .unwrap();
    let plane = ClearancePlane::new(10.0).unwrap();
    for (path, entry, way) in [
        (ring(), EntryKind::Helix, Entry::Helix),
        (led, EntryKind::Ramp, Entry::Ramp),
    ] {
        // The material on its right, as the operation's helix turns for.
        let laid = told_each(&path, |i| crate::path::toolpath::Facts {
            hand: Some(crate::path::toolpath::Hand::Right),
            ..all_told(i)
        });
        let p = entering(entry);
        let (out, _) = link(&laid, &plane, &mut level_material(), &NoPart, &p).unwrap();
        let (untold, _) = link(&path, &plane, &mut level_material(), &NoPart, &p).unwrap();
        assert!(out.same_moves(&untold));
        assert_eq!(facts_of(&out), facts_of(&laid));
        assert_eq!(out.check(), Ok(()));
        let first = out.pass_list().next().unwrap();
        assert_eq!(first.way_in, Join::Linked(Linked::Lifted(way)));
        assert!(
            first
                .body
                .iter()
                .all(|m| m.role == MoveRole::Cut || m.role == MoveRole::Lead)
        );
    }
}

/// The side a pass is told its material is on is read for which way its
/// helix turns and which side of the pass it goes down, and the operation's
/// way only where the pass is not told: told its material is on its left,
/// the helix is off its right and turns clockwise, as the pass climbs with
/// it there, whatever way the operation turns them; told on its right, off
/// its left and anticlockwise.
#[test]
fn a_helix_climbs_the_side_its_pass_is_told() {
    use crate::path::toolpath::{Facts, Hand};
    use crate::testing::told_each;
    let plane = ClearancePlane::new(10.0).unwrap();
    // Where each helix is, off the pass's start at the origin running along
    // X, and which way round it turns.
    let helixes = |path: &Toolpath, p: &LinkParams| -> Vec<(f64, f64)> {
        let (out, report) = link(path, &plane, &mut level_material(), &NoPart, p).unwrap();
        assert_eq!(report.helixes, 1);
        out.moves()
            .iter()
            .filter_map(|m| match (m.kind, m.role) {
                (MoveKind::Arc(a), MoveRole::Ramp) => Some((a.centre.y, a.sweep.signum())),
                _ => None,
            })
            .collect()
    };
    let told = |hand| {
        told_each(&ring(), |_| Facts {
            hand: Some(hand),
            ..Facts::none()
        })
    };
    for ccw in [true, false] {
        let p = LinkParams {
            helix_ccw: ccw,
            ..entering(EntryKind::Helix)
        };
        let way = if ccw { (2.0, 1.0) } else { (-2.0, -1.0) };
        assert!(
            helixes(&ring(), &p).iter().all(|&h| h == way),
            "told nothing, {ccw}"
        );
        assert!(
            helixes(&told(Hand::Right), &p)
                .iter()
                .all(|&h| h == (2.0, 1.0))
        );
        assert!(
            helixes(&told(Hand::Left), &p)
                .iter()
                .all(|&h| h == (-2.0, -1.0))
        );
    }
}
