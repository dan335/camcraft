use glam::{DVec2, dvec2, dvec3};

use super::*;
use crate::path::linker::entry::{lead_in, lead_out};
use crate::path::linker::tests::{FlatPart, params, roles};
use crate::path::linker::{Air, ClearancePlane, LinkParams, LinkReport, Unchanging, link};
use crate::path::toolpath::{Move, MoveKind, MoveRole, Toolpath};
use camcraft_geom::heightmap::HeightMap;

const R: f64 = 0.6;

/// Leaving along `Z` from a pass running level, or up or down a slope, is
/// the vertical lead, in and out.
#[test]
fn a_lead_turned_to_straight_up_is_the_vertical_one() {
    let p = dvec3(1.0, 2.0, 3.0);
    for t in [
        DVec3::X,
        dvec3(1.0, 1.0, 0.5).normalize(),
        dvec3(-0.3, 1.0, -0.8).normalize(),
    ] {
        let (end, arc) = lead_off_along(p, t, DVec3::Z, R).unwrap();
        let (was, old) = lead_out(p, t, R).unwrap();
        assert!(end.distance(was) < 1e-12, "{t}: {end} / {was}");
        assert!(arc.ends_at(p, end, 1e-12));
        assert!((arc.tangent_at(p, end, 0.0) - t).length() < 1e-9);
        assert!((arc.tangent_at(p, end, 1.0) - DVec3::Z).length() < 1e-9);
        assert!((arc.centre - old.centre).length() < 1e-12);

        let (top, onto) = lead_onto_along(p, t, DVec3::Z, R).unwrap();
        let (was, _) = lead_in(p, t, R).unwrap();
        assert!(top.distance(was) < 1e-12, "{t}: {top} / {was}");
        assert!(onto.ends_at(top, p, 1e-12));
        assert!((onto.tangent_at(top, p, 0.0) + DVec3::Z).length() < 1e-9);
        assert!((onto.tangent_at(top, p, 1.0) - t).length() < 1e-9);
    }
    // Nothing to turn: along the pass, or straight back along it.
    assert!(lead_off_along(p, DVec3::X, DVec3::X, R).is_none());
    assert!(lead_off_along(p, DVec3::X, -DVec3::X, R).is_none());
    assert!(lead_off_along(p, DVec3::X, DVec3::Z, 0.0).is_none());
}

/// A wall standing at `x` > 0, 10 mm tall, and nothing at all beside it: a
/// tool running along it at `x` = 0 has its side against it and nothing
/// under it, as at the foot of a part's outside wall below its bottom.
struct Wall;

impl Surface for Wall {
    fn at(&self, p: DVec2) -> Option<f64> {
        (p.x > 0.0).then_some(10.0)
    }
    fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
        [from, to]
            .into_iter()
            .filter_map(|p| self.at(p).map(|z| p.extend(z)))
            .collect()
    }
}

/// A slope falling towards +X at 30°, through the origin.
struct Slope;

impl Surface for Slope {
    fn at(&self, p: DVec2) -> Option<f64> {
        Some(-p.x * 30f64.to_radians().tan())
    }
    fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
        [from, to]
            .into_iter()
            .filter_map(|p| self.at(p).map(|z| p.extend(z)))
            .collect()
    }
}

/// One pass from `a` to `b`, with its link.
fn pass(a: DVec3, b: DVec3) -> Toolpath {
    let mut t = Toolpath::new();
    t.feed_to(a, MoveRole::Link, 1000.0).unwrap();
    t.feed_to(b, MoveRole::Cut, 1000.0).unwrap();
    t
}

/// Leads off the part, of radius `R`, ending at 10 mm.
fn leading() -> LinkParams {
    LinkParams {
        lead_radius: R,
        leads_off_the_part: true,
        end_z: Some(10.0),
        ..params()
    }
}

/// The moves of `out` of `role`, each with where it starts.
fn of_role(out: &Toolpath, role: MoveRole) -> Vec<(DVec3, Move)> {
    out.steps()
        .filter(|(_, m)| m.role == role)
        .map(|(from, m)| (from.unwrap(), *m))
        .collect()
}

/// Off a floor the lead is straight up, the vertical lead, as it always
/// was: the same program with leads off the part as without.
#[test]
fn off_a_floor_a_lead_goes_straight_up() {
    let plane = ClearancePlane::new(10.0).unwrap();
    let t = pass(dvec3(0.0, 0.0, 0.0), dvec3(5.0, 0.0, 0.0));
    let (off, report) = link(&t, &plane, &mut Air, &FlatPart(0.0), &leading()).unwrap();
    let upright = LinkParams {
        leads_off_the_part: false,
        ..leading()
    };
    let (was, _) = link(&t, &plane, &mut Air, &FlatPart(0.0), &upright).unwrap();
    assert!(off.same_moves(&was));
    assert_eq!(report.leads_off_the_part, 0);
    assert_eq!(report.leads_without_room, 0);
    let leads = of_role(&off, MoveRole::Lead);
    let (_, out) = leads.last().unwrap();
    assert!(out.to.distance(dvec3(5.0 + R, 0.0, R)) < 1e-9, "{leads:?}");
}

/// Off a wall the lead is sideways, level, away from it, and the tool
/// rises with room beside it: in along the same way, the lead turned round.
/// Without leads off the part, as a 2D operation's, it is the vertical one
/// up along the wall, as before.
#[test]
fn off_a_wall_a_lead_goes_sideways() {
    let plane = ClearancePlane::new(20.0).unwrap();
    let t = pass(dvec3(0.0, 0.0, 0.0), dvec3(0.0, 5.0, 0.0));
    let (out, report) = link(&t, &plane, &mut Air, &Wall, &leading()).unwrap();
    assert_eq!(report.leads_off_the_part, 2, "{report:?}");
    assert_eq!(report.leads_without_room, 0);
    let leads = of_role(&out, MoveRole::Lead);
    // Nearly level: the wall is seen as the line to where the tool rests on
    // its top a lead radius in, 10 mm up, so the normal leans up from level
    // by half the angle that line is short of upright, and the arc, in a
    // plane square to none of the axes, goes as chords. Never into the wall,
    // never below the pass.
    let lean = 0.5 * (R / 10.0).atan();
    for (from, m) in &leads {
        assert!(from.x <= 1e-12 && m.to.x <= 1e-12, "{m:?}");
        assert!(from.z >= -1e-12 && m.to.z <= R * lean.sin() + 1e-9, "{m:?}");
    }
    let normal = dvec3(-lean.cos(), 0.0, lean.sin());
    // In from the side away from the wall, a radius back along the pass.
    let (top, _) = leads[0];
    let want = dvec3(0.0, -R, 0.0) + normal * R;
    assert!(top.distance(want) < 1e-9, "{top} / {want}");
    // Out the same way, a radius on, and straight up from there.
    let (_, off) = *leads.last().unwrap();
    let want = dvec3(0.0, 5.0 + R, 0.0) + normal * R;
    assert!(off.to.distance(want) < 1e-9, "{off:?} / {want}");
    let k = out.moves().iter().position(|m| *m == off).unwrap();
    let up = out.moves()[k + 1];
    assert_eq!(up.role, MoveRole::Retract);
    assert_eq!(up.to.truncate(), off.to.truncate());

    let upright = LinkParams {
        leads_off_the_part: false,
        ..leading()
    };
    let (out, report) = link(&t, &plane, &mut Air, &Wall, &upright).unwrap();
    assert_eq!(
        report,
        LinkReport {
            links_resolved: 1,
            ..LinkReport::default()
        }
    );
    let (_, off) = *of_role(&out, MoveRole::Lead).last().unwrap();
    assert!(off.to.distance(dvec3(0.0, 5.0 + R, R)) < 1e-9, "{off:?}");
}

/// Off a slope the lead leaves along its normal, between up and sideways:
/// a quarter turn from the pass to the normal, ending a radius on along the
/// pass and a radius off the slope.
#[test]
fn off_a_slope_a_lead_leaves_along_its_normal() {
    let plane = ClearancePlane::new(20.0).unwrap();
    let t = pass(dvec3(0.0, 0.0, 0.0), dvec3(0.0, 5.0, 0.0));
    let (out, report) = link(&t, &plane, &mut Air, &Slope, &leading()).unwrap();
    assert_eq!(report.leads_off_the_part, 2, "{report:?}");
    let a = 30f64.to_radians();
    let normal = dvec3(a.sin(), 0.0, a.cos());
    let (_, off) = *of_role(&out, MoveRole::Lead).last().unwrap();
    let want = dvec3(0.0, 5.0 + R, 0.0) + normal * R;
    assert!(off.to.distance(want) < 1e-9, "{off:?} / {want}");
    // Every point of it above the slope.
    for (from, m) in of_role(&out, MoveRole::Lead) {
        let MoveKind::Arc(arc) = m.kind else {
            // An arc in a plane square to none of the axes goes as chords.
            assert!(m.to.z >= Slope.at(m.to.truncate()).unwrap() - 1e-9);
            continue;
        };
        for p in arc.chords(from, m.to, 1e-3) {
            assert!(p.z >= Slope.at(p.truncate()).unwrap() - 1e-9, "{p}");
        }
    }
}

/// Where the lead off the part would cut the material, or reach the part,
/// it has no room: the vertical lead is taken instead, where it fits, and
/// none where it does not, and each is counted.
#[test]
fn a_lead_with_no_room_is_the_vertical_one() {
    let plane = ClearancePlane::new(20.0).unwrap();
    let t = pass(dvec3(0.0, 0.0, 0.0), dvec3(0.0, 5.0, 0.0));
    // Stock standing 5 mm tall off the wall's other side, from a tool's
    // width away: a sideways lead would go into it.
    let mut field = HeightMap::filled(dvec2(-20.0, -20.0), 0.25, 161, 161, -1.0).unwrap();
    for ix in 0..field.nx() {
        for iy in 0..field.ny() {
            if field.position(ix, iy).is_some_and(|p| p.x < -3.0) {
                field.set(ix, iy, 5.0);
            }
        }
    }
    let mut stock = Unchanging(field);
    let (out, report) = link(&t, &plane, &mut stock, &Wall, &leading()).unwrap();
    assert_eq!(report.leads_off_the_part, 0, "{report:?}");
    assert_eq!(report.leads_without_room, 2, "{report:?}");
    let (_, off) = *of_role(&out, MoveRole::Lead).last().unwrap();
    assert!(off.to.distance(dvec3(0.0, 5.0 + R, R)) < 1e-9, "{off:?}");

    // The part rising across the pass's end, as a wall it ran up to: the
    // lead off it would go into that wall as it turns, and so would the
    // vertical lead, so it leaves straight up.
    struct Corner;
    impl Surface for Corner {
        fn at(&self, p: DVec2) -> Option<f64> {
            (p.x > 0.0 || p.y > 5.0 + 1e-6).then_some(10.0)
        }
        fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
            [from, to]
                .into_iter()
                .filter_map(|p| self.at(p).map(|z| p.extend(z)))
                .collect()
        }
    }
    let (out, report) = link(&t, &plane, &mut Air, &Corner, &leading()).unwrap();
    assert_eq!(report.leads_without_room, 1, "{report:?}");
    assert_eq!(report.leads_off_the_part, 1, "{report:?}");
    let r = roles(&out);
    let last_cut = r.iter().rposition(|x| *x == MoveRole::Cut).unwrap();
    assert_eq!(r[last_cut + 1], MoveRole::Retract, "{r:?}");
    assert_eq!(out.moves()[last_cut + 1].to.truncate(), dvec2(0.0, 5.0));
}
