use super::*;
use crate::cutter::assembly::Assembly;
use crate::cutter::tool::{Ball, ToolProfile};
use crate::job::{Holder, HolderSegment, ToolKind, ToolSpec};
use crate::path::toolpath::{Arc as ArcMove, MoveKind, MoveRole};
use camcraft_geom::synthetic::cuboid;
use glam::{DVec2, dvec2, dvec3};

/// The slack the tests ask to: a twentieth of a millimetre.
const SLACK: f64 = 0.05;

/// A box column of `clearance` from the table at -20 up to `top`, its
/// footprint from `lo` to `hi`.
fn column(name: &str, (lo, hi): (DVec2, DVec2), top: f64, clearance: f64) -> PlacedFixture {
    PlacedFixture {
        name: name.into(),
        clearance,
        mesh: cuboid(lo.extend(-20.0), hi.extend(top)),
    }
}

/// A straight move to `to`.
fn to(to: DVec3) -> Move {
    Move {
        to,
        kind: MoveKind::Linear,
        role: MoveRole::Rapid,
        feed: None,
    }
}

/// A 6 mm flat end mill, alone: no shank wider than it, nothing holding it.
fn flat() -> Cutter {
    Flat::new(3.0).unwrap().into()
}

/// What holds nothing.
fn bare() -> Body {
    Assembly::of(
        &ToolSpec {
            kind: ToolKind::Flat,
            diameter: 6.0,
            ..ToolSpec::default()
        },
        None,
    )
    .body(0.0, 0.0)
}

/// A 6 mm tool on a 6 mm shank sticking 20 mm out of a holder 30 mm across
/// and 40 long.
fn held_in_holder(kind: ToolKind, angle: Option<f64>) -> (Cutter, Body) {
    let spec = ToolSpec {
        kind,
        diameter: 6.0,
        angle,
        flute_length: Some(12.0),
        shank_diameter: Some(6.0),
        stickout: Some(20.0),
        holder: Some(Holder {
            name: "holder".into(),
            segments: vec![HolderSegment::cylinder(40.0, 30.0)],
        }),
        ..ToolSpec::default()
    };
    (
        spec.build().unwrap(),
        Assembly::of(&spec, None).body(0.0, 0.0),
    )
}

/// A clamp 20 mm across, its top at 30 and 5 mm clear, is gone over: a rapid
/// across it at 25 is 10 mm in, less the slack, and one at 36 is clear; the
/// lowest across it is its top and clearance.
#[test]
fn a_rapid_over_a_tall_clamp_is_in() {
    let clamp = column("clamp", (dvec2(40.0, -10.0), dvec2(60.0, 10.0)), 30.0, 5.0);
    let fixtures = Fixtures::of(&[clamp]);
    assert_eq!(fixtures.above_all(), Some(35.0));
    let held = fixtures.held(&flat(), &bare(), SLACK, SLACK).unwrap();
    let low = held
        .along(dvec3(0.0, 0.0, 25.0), &to(dvec3(100.0, 0.0, 25.0)))
        .unwrap();
    assert_eq!(low.fixture, 0);
    assert!((low.depth - (10.0 - SLACK)).abs() < 1e-6, "{low:?}");
    assert!(held.keeps_out(dvec3(0.0, 0.0, 36.0), &to(dvec3(100.0, 0.0, 36.0))));
    // Beside it, by more than the cutter and the clearance, it is not.
    assert!(held.clear(dvec3(0.0, 20.0, 0.0), dvec3(100.0, 20.0, 0.0)));
    // Planned to all of it: across no lower than its top and clearance.
    let planned = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
    let z = planned.across(dvec2(0.0, 0.0), dvec2(100.0, 0.0)).unwrap();
    assert!((z - 35.0).abs() < 1e-6, "{z}");
    assert_eq!(planned.across(dvec2(0.0, 30.0), dvec2(100.0, 30.0)), None);
}

/// Beside a clamp, a cutter 6 mm clear of it keeps its 5 mm clearance, but
/// the holder above, 15 mm in radius at 20 mm up, is within it: the tool is
/// in where the cutter alone is not.
#[test]
fn a_holder_beside_a_clamp_is_in_where_the_cutter_is_clear() {
    let clamp = column("clamp", (dvec2(-50.0, -40.0), dvec2(50.0, 10.0)), 30.0, 5.0);
    let fixtures = Fixtures::of(&[clamp]);
    let (cutter, body) = held_in_holder(ToolKind::Flat, None);
    let (a, b) = (dvec3(-20.0, 19.0, 5.0), dvec3(20.0, 19.0, 5.0));
    let alone = fixtures.held(&cutter, &bare(), SLACK, SLACK).unwrap();
    assert!(alone.clear(a, b));
    let whole = fixtures.held(&cutter, &body, SLACK, SLACK).unwrap();
    let inside = whole.along(a, &to(b)).unwrap();
    // The holder's bottom, 25 above the tip, grown, comes to rest on the top.
    assert!(
        (inside.depth - (30.0 + 5.0 - SLACK - 20.0 - 5.0)).abs() < 1e-6,
        "{inside:?}"
    );
    assert!(whole.inside_at(a).is_some());
}

/// A hair under the clearance is in and a hair over it is clear, above a
/// clamp and beside it, for a flat, a ball and a V-bit.
#[test]
fn a_hair_inside_the_clearance_is_in_and_a_hair_out_is_not() {
    let clamp = column("clamp", (dvec2(40.0, -10.0), dvec2(60.0, 10.0)), 30.0, 5.0);
    let fixtures = Fixtures::of(&[clamp]);
    let hair = 1e-4;
    let tools: [Cutter; 3] = [
        flat(),
        Ball::new(3.0).unwrap().into(),
        Cone::new(3.0, 0.0, std::f64::consts::FRAC_PI_4)
            .unwrap()
            .into(),
    ];
    for tool in tools {
        let held = fixtures.held(&tool, &bare(), 0.0, SLACK).unwrap();
        // Over its middle, every tool's tip is lowest: 5 above the top.
        let over = |z: f64| held.inside_at(dvec3(50.0, 0.0, z));
        assert!(over(35.0 - hair).is_some(), "{tool:?}");
        assert!(over(35.0 + hair).is_none(), "{tool:?}");
        // Beside its side, low, the widest of it 5 from the side.
        let beside = |x: f64| held.clear(dvec3(x, -30.0, 0.0), dvec3(x, 30.0, 0.0));
        assert!(!beside(40.0 - 8.0 + hair), "{tool:?}");
        assert!(beside(40.0 - 8.0 - hair), "{tool:?}");
    }
}

/// A vise of two jaws 20 mm apart, a model fixture: a 6 mm cutter with a
/// 2 mm clearance passes between them at any height, and one 20 mm across
/// does not; nor does the 6 mm one between jaws 9 mm apart.
#[test]
fn a_gap_between_two_jaws_is_passed_where_it_is_wide_enough() {
    let jaws = |gap: f64| {
        let left = cuboid(dvec3(-40.0, -30.0, 0.0), dvec3(-gap / 2.0, 30.0, 30.0));
        let right = cuboid(dvec3(gap / 2.0, -30.0, 0.0), dvec3(40.0, 30.0, 30.0));
        Fixtures::of(&[PlacedFixture {
            name: "vise".into(),
            clearance: 2.0,
            mesh: TriMesh::merged(&[&left, &right]).unwrap(),
        }])
    };
    let (a, b) = (dvec3(0.0, -50.0, 5.0), dvec3(0.0, 50.0, 5.0));
    let wide = jaws(20.0);
    assert!(
        wide.held(&flat(), &bare(), SLACK, SLACK)
            .unwrap()
            .clear(a, b)
    );
    let big: Cutter = Flat::new(10.0).unwrap().into();
    assert!(!wide.held(&big, &bare(), SLACK, SLACK).unwrap().clear(a, b));
    let narrow = jaws(9.0);
    assert!(
        !narrow
            .held(&flat(), &bare(), SLACK, SLACK)
            .unwrap()
            .clear(a, b)
    );
    // Over the jaws it goes no lower than their top and clearance.
    let held = wide.held(&flat(), &bare(), 0.0, SLACK).unwrap();
    let z = held.across(dvec2(-50.0, 0.0), dvec2(50.0, 0.0)).unwrap();
    assert!((z - 32.0).abs() < 1e-6, "{z}");
}

/// An arc round a clamp's corner, inside its clearance, is found; the same
/// arc further out is not.
#[test]
fn an_arc_is_asked_as_the_part_asks_one() {
    let clamp = column("clamp", (dvec2(-10.0, -10.0), dvec2(10.0, 10.0)), 30.0, 5.0);
    let fixtures = Fixtures::of(&[clamp]);
    let held = fixtures.held(&flat(), &bare(), SLACK, SLACK).unwrap();
    let round = |r: f64| {
        let from = dvec3(r, 0.0, 5.0);
        let m = Move {
            to: dvec3(0.0, r, 5.0),
            kind: MoveKind::Arc(ArcMove {
                centre: dvec3(0.0, 0.0, 5.0),
                axis: DVec3::Z,
                sweep: std::f64::consts::FRAC_PI_2,
            }),
            role: MoveRole::Cut,
            feed: Some(1000.0),
        };
        held.along(from, &m)
    };
    // The corner is 14.14 from the middle; the tool's edge and clearance 8.
    assert!(round(21.0).is_some());
    assert!(round(23.0).is_none());
}

/// No fixtures: nothing in, nothing to go over.
#[test]
fn none_hold_nothing() {
    let fixtures = Fixtures::of(&[]);
    assert!(fixtures.is_empty());
    assert_eq!(fixtures.above_all(), None);
    let held = fixtures.held(&flat(), &bare(), SLACK, SLACK).unwrap();
    assert!(held.clear(DVec3::ZERO, dvec3(10.0, 0.0, -5.0)));
    assert_eq!(held.across(DVec2::ZERO, dvec2(10.0, 0.0)), None);
}

/// A column's footprint, a convex polygon seen from above, its corners in
/// order, and its top.
struct Footprint {
    corners: Vec<DVec2>,
    top: f64,
}

impl Footprint {
    /// How far `p` is from it, seen from above: nothing inside it.
    fn distance(&self, p: DVec2) -> f64 {
        let n = self.corners.len();
        let edges = (0..n).map(|i| (self.corners[i], self.corners[(i + 1) % n]));
        let inside = edges.clone().all(|(a, b)| (b - a).perp_dot(p - a) >= 0.0);
        if inside {
            return 0.0;
        }
        edges
            .map(|(a, b)| camcraft_geom::mesh::distance_to_segment(p, a, b))
            .fold(f64::INFINITY, f64::min)
    }
}

/// A stream of numbers in `[0, 1)`, the same every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        f64::from(u32::try_from(self.0 >> 40).unwrap()) / f64::from(1u32 << 24)
    }
}

/// The least of `f`, convex on `lo` to `hi`, by golden section.
fn least(f: impl Fn(f64) -> f64, (lo, hi): (f64, f64)) -> f64 {
    let g = 0.5 * (5.0_f64.sqrt() - 1.0);
    let (mut p, mut q) = (lo, hi);
    for _ in 0..200 {
        let (m1, m2) = (q - g * (q - p), p + g * (q - p));
        if f(m1) > f(m2) {
            p = m1;
        } else {
            q = m2;
        }
    }
    f(0.5 * (p + q)).min(f(lo)).min(f(hi))
}

/// The lowest a solid of revolution whose profile is `f`, its height above
/// its own tip at each distance from its axis out to `radius`, standing as a
/// column above it, comes to `d` from its axis once grown by a ball of
/// `grow`: the lowest of every ball round a point of its profile within
/// `grow` of `d`. Worked out from the profile alone, by golden section along
/// it, the sum being convex there.
fn grown_lowest(f: &dyn Fn(f64) -> f64, radius: f64, grow: f64, d: f64) -> Option<f64> {
    let (lo, hi) = ((d - grow).max(0.0), (d + grow).min(radius));
    if lo > hi {
        return None;
    }
    let ball = |u: f64| f(u) - (grow * grow - (u - d) * (u - d)).max(0.0).sqrt();
    Some(least(ball, (lo, hi)))
}

/// Each piece of the tool as a profile, its widest radius and how high its
/// tip is: the cutter's own, from its shape, and each of the body's
/// cylinders, flat at its bottom.
type Profile = (Box<dyn Fn(f64) -> f64>, f64, f64);

fn profiles(cutter: Cutter, body: &Body) -> Vec<Profile> {
    let mut out: Vec<Profile> = vec![(
        Box::new(move |u| cutter.height_at(u).unwrap_or(f64::INFINITY)),
        cutter.max_radius(),
        0.0,
    )];
    for (r, bottom) in body.cylinders(1.0) {
        out.push((Box::new(|_| 0.0), r, bottom));
    }
    out
}

/// How far the tool with its tip moved straight from `a` to `b` goes into
/// a column with `foot`, worked out apart: seen from above, a column's
/// nearest point to the tool's axis is on its top's edge, or under the
/// axis, so where each piece of the tool, grown, comes to rest on it is the
/// top less how low the piece grown reaches that far from its axis, which is
/// worked out from its profile alone. Along the move, how far it is in is
/// concave on one column for one piece, where finite: the greatest is found
/// by golden section over where it is finite, found by halving from a fine
/// scan. `None` where the tool reaches it nowhere.
fn in_apart(
    pieces: &[Profile],
    foot: &Footprint,
    grow: f64,
    (a, b): (DVec3, DVec3),
) -> Option<f64> {
    let mut best: Option<f64> = None;
    for (f, radius, above) in pieces {
        let at = |t: f64| {
            let p = a.lerp(b, t);
            let d = foot.distance(p.truncate());
            grown_lowest(f, *radius, grow, d)
                .map_or(f64::NEG_INFINITY, |h| foot.top - h - above - p.z)
        };
        const SCAN: u32 = 400;
        let ts: Vec<f64> = (0..=SCAN).map(|k| f64::from(k) / f64::from(SCAN)).collect();
        let finite: Vec<usize> = (0..ts.len()).filter(|&k| at(ts[k]).is_finite()).collect();
        let (Some(&first), Some(&last)) = (finite.first(), finite.last()) else {
            continue;
        };
        let edge = |inside: f64, outside: f64| {
            let (mut i, mut o) = (inside, outside);
            for _ in 0..80 {
                let m = 0.5 * (i + o);
                if at(m).is_finite() {
                    i = m;
                } else {
                    o = m;
                }
            }
            i
        };
        let l = if first > 0 {
            edge(ts[first], ts[first - 1])
        } else {
            0.0
        };
        let h = if last + 1 < ts.len() {
            edge(ts[last], ts[last + 1])
        } else {
            1.0
        };
        let g = 0.5 * (5.0_f64.sqrt() - 1.0);
        let (mut p, mut q) = (l, h);
        for _ in 0..200 {
            let (m1, m2) = (q - g * (q - p), p + g * (q - p));
            if at(m1) < at(m2) {
                p = m1;
            } else {
                q = m2;
            }
        }
        let peak = at(0.5 * (p + q)).max(at(l)).max(at(h));
        best = Some(best.map_or(peak, |x: f64| x.max(peak)));
    }
    best
}

/// Held to an answer worked out apart, on random moves past and over three
/// columns: a box, a box turned 30°, and a screw, a prism round a circle;
/// with a flat, a ball and a V-bit, each held in a holder on a shank, so the
/// cutter, its grown V-bit's three pieces and the body's cylinders are all
/// asked. Where the tool goes in by more than rounding, the answer is as deep
/// as it goes; where it is clear by as much, it says so.
#[test]
fn the_answer_is_held_to_one_worked_out_apart() {
    let turned = |c: DVec2, half: DVec2, angle: f64| -> Vec<DVec2> {
        let (s, k) = angle.to_radians().sin_cos();
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| {
                let v = dvec2(x * half.x, y * half.y);
                c + dvec2(v.x * k - v.y * s, v.x * s + v.y * k)
            })
            .to_vec()
    };
    let column_of = |corners: &[DVec2], top: f64| -> TriMesh {
        // A box from its footprint: corners turned into place.
        let (c, half, angle) = (
            (corners[0] + corners[2]) / 2.0,
            dvec2(
                corners[0].distance(corners[1]) / 2.0,
                corners[1].distance(corners[2]) / 2.0,
            ),
            (corners[1] - corners[0]).to_angle(),
        );
        let (s, k) = angle.sin_cos();
        cuboid((-half).extend(-20.0), half.extend(top))
            .mapped(|p| dvec3(c.x + p.x * k - p.y * s, c.y + p.x * s + p.y * k, p.z))
            .unwrap()
    };
    let screw_mesh =
        camcraft_geom::synthetic::prism_round_circle(dvec2(0.0, 30.0), 6.0, -20.0, 12.0, 0.01);
    // The screw's footprint, its top ring's corners in order round it.
    let mut ring: Vec<DVec2> = screw_mesh
        .vertices()
        .iter()
        .filter(|v| v.z > 0.0 && v.truncate().distance(dvec2(0.0, 30.0)) > 1e-6)
        .map(|v| v.truncate())
        .collect();
    ring.sort_by(|p, q| {
        (p - dvec2(0.0, 30.0))
            .to_angle()
            .total_cmp(&(q - dvec2(0.0, 30.0)).to_angle())
    });
    ring.dedup_by(|p, q| p.distance(*q) < 1e-9);
    let shapes = [
        (turned(dvec2(0.0, 0.0), dvec2(10.0, 6.0), 0.0), 18.0),
        (turned(dvec2(25.0, -5.0), dvec2(8.0, 4.0), 30.0), 25.0),
    ];
    let mut columns: Vec<(PlacedFixture, Footprint)> = shapes
        .iter()
        .map(|(corners, top)| {
            (
                PlacedFixture {
                    name: "box".into(),
                    clearance: 3.0,
                    mesh: column_of(corners, *top),
                },
                Footprint {
                    corners: corners.clone(),
                    top: *top,
                },
            )
        })
        .collect();
    columns.push((
        PlacedFixture {
            name: "screw".into(),
            clearance: 3.0,
            mesh: screw_mesh,
        },
        Footprint {
            corners: ring,
            top: 12.0,
        },
    ));
    let tools = [
        held_in_holder(ToolKind::Flat, None),
        held_in_holder(ToolKind::Ball, None),
        held_in_holder(ToolKind::Cone, Some(90.0)),
        held_in_holder(ToolKind::Cone, Some(60.0)),
    ];
    let mut random = Seeded(7);
    let (mut deep, mut clear) = (0, 0);
    for (fixture, foot) in &columns {
        let fixtures = Fixtures::of(std::slice::from_ref(fixture));
        let centre = foot.corners.iter().copied().sum::<DVec2>()
            / f64::from(u32::try_from(foot.corners.len()).unwrap());
        for (cutter, body) in &tools {
            let held = fixtures.held(cutter, body, SLACK, SLACK).unwrap();
            let pieces = profiles(*cutter, body);
            for _ in 0..40 {
                let a = centre + dvec2(random.next() * 60.0 - 30.0, random.next() * 60.0 - 30.0);
                let way = DVec2::from_angle(random.next() * std::f64::consts::TAU);
                let b = a + way * (1.0 + random.next() * 30.0);
                let z = |r: &mut Seeded| foot.top - 30.0 + r.next() * 36.0;
                let (a3, b3) = (a.extend(z(&mut random)), b.extend(z(&mut random)));
                let apart = in_apart(&pieces, foot, 3.0 - SLACK, (a3, b3));
                let found = held.along(a3, &to(b3)).map(|i| i.depth);
                match apart {
                    Some(e) if e > 1e-6 => {
                        deep += 1;
                        assert!(
                            found.is_some_and(|f| (f - e).abs() <= 1e-5),
                            "{cutter:?} {a3} {b3}: found {found:?}, apart {e}"
                        );
                    }
                    _ if apart.is_none_or(|e| e < -1e-6) => {
                        clear += 1;
                        assert!(
                            found.is_none(),
                            "{cutter:?} {a3} {b3}: found {found:?}, apart {apart:?}"
                        );
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(deep > 100 && clear > 100, "{deep} in, {clear} clear");
}

/// Two jaws of a vise, a model fixture, each a low lip 8 high reaching in to
/// 10 from the middle and a block 30 high to 18 from it: met from above, the
/// tool may go lower between the blocks than between the lips.
fn stepped_jaws(clearance: f64) -> PlacedFixture {
    let jaw = |s: f64| {
        let lip = cuboid(dvec3(-40.0, -30.0, -20.0), dvec3(-10.0, 30.0, 8.0));
        let block = cuboid(dvec3(-40.0, -30.0, -20.0), dvec3(-18.0, 30.0, 30.0));
        let flip = |m: TriMesh| m.mapped(|p| dvec3(s * p.x, p.y, p.z)).unwrap();
        (flip(lip), flip(block))
    };
    let ((a, b), (c, d)) = (jaw(1.0), jaw(-1.0));
    PlacedFixture {
        name: "vise".into(),
        clearance,
        mesh: TriMesh::merged(&[&a, &b, &c, &d]).unwrap(),
    }
}

/// Where at a level the tool may not be for a fixture
/// ([`Fixtures::reach`]) is where the check finds it in: at random places
/// round a box, a turned box, a screw and a vise's stepped jaws, at levels
/// over their tops, beside them and below, with a flat, a ball and two
/// V-bits held in a holder and a flat alone, every place outside the region
/// is clear of the clearance, all of it, and every place inside it by more
/// than it may overstate is in. So a path planned to its edge passes CC117,
/// which grows each clearance less the tolerance.
#[test]
fn the_region_at_a_level_is_where_the_check_finds_the_tool_in() {
    let turned_box = cuboid(dvec3(-8.0, -4.0, -20.0), dvec3(8.0, 4.0, 25.0))
        .mapped(|p| {
            let (s, k) = 30f64.to_radians().sin_cos();
            dvec3(p.x * k - p.y * s, p.x * s + p.y * k, p.z)
        })
        .unwrap();
    let fixtures = [
        column("box", (dvec2(-10.0, -6.0), dvec2(10.0, 6.0)), 18.0, 3.0),
        PlacedFixture {
            name: "turned".into(),
            clearance: 3.0,
            mesh: turned_box,
        },
        PlacedFixture {
            name: "screw".into(),
            clearance: 5.0,
            mesh: camcraft_geom::synthetic::prism_round_circle(DVec2::ZERO, 6.0, -20.0, 12.0, 0.01),
        },
        stepped_jaws(2.0),
    ];
    let mut tools = vec![
        held_in_holder(ToolKind::Flat, None),
        held_in_holder(ToolKind::Ball, None),
        held_in_holder(ToolKind::Cone, Some(90.0)),
        held_in_holder(ToolKind::Cone, Some(60.0)),
    ];
    tools.push((flat(), bare()));
    let levels = [-15.0, -2.0, 0.0, 6.0, 7.5, 12.0, 17.0, 20.0, 29.0, 33.0];
    let mut random = Seeded(11);
    let (mut inside, mut outside) = (0, 0);
    for fixture in &fixtures {
        let fixtures = Fixtures::of(std::slice::from_ref(fixture));
        for (cutter, body) in &tools {
            let mut reach = fixtures.reach(cutter, body, SLACK).unwrap().unwrap();
            let over = reach.overstates() + 1e-6;
            let held = fixtures.held(cutter, body, 0.0, SLACK).unwrap();
            let regions = reach.forbidden_all(&levels).unwrap();
            for (&z, region) in levels.iter().zip(&regions) {
                let deep = region.offset(-over, 0.1 * SLACK);
                for _ in 0..60 {
                    let p = dvec2(random.next() * 120.0 - 60.0, random.next() * 120.0 - 60.0);
                    let found = held.inside_at(p.extend(z));
                    if !region.contains(p) {
                        outside += 1;
                        assert!(
                            found.is_none(),
                            "{} {cutter:?} at {p} z {z}: outside the region, in by {found:?}",
                            fixture.name
                        );
                    } else if deep.contains(p) {
                        inside += 1;
                        assert!(
                            found.is_some(),
                            "{} {cutter:?} at {p} z {z}: inside the region, clear",
                            fixture.name
                        );
                    }
                }
            }
        }
    }
    assert!(
        inside > 1000 && outside > 1000,
        "{inside} in, {outside} out"
    );
}

/// The region at a level is planned to the edge of the clearance: beside a
/// clamp's long side, low down, a flat 6 mm across keeps its centre out of
/// the side grown by its radius and the clearance, and no further than the
/// region may overstate; over the clamp, past its top and clearance, there is
/// nothing.
#[test]
fn the_region_beside_a_clamp_is_its_side_grown_by_the_tool_and_clearance() {
    let clamp = column("clamp", (dvec2(-10.0, -6.0), dvec2(10.0, 6.0)), 18.0, 5.0);
    let fixtures = Fixtures::of(&[clamp]);
    let mut reach = fixtures.reach(&flat(), &bare(), 0.01).unwrap().unwrap();
    let regions = reach.forbidden_all(&[0.0, 23.5]).unwrap();
    let edge = |x: f64| regions[0].contains(dvec2(x, 0.0));
    assert!(edge(10.0 + 8.0 - 1e-6));
    assert!(!edge(10.0 + 8.0 + reach.overstates() + 1e-6));
    assert!(regions[1].is_empty(), "{:?}", regions[1]);
    assert!(
        Fixtures::of(&[])
            .reach(&flat(), &bare(), 0.01)
            .unwrap()
            .is_none()
    );
}

mod linking {
    use super::*;
    use crate::path::linker::{
        Air, Clearance, ClearancePlane, LinkParams, LinkReport, NoPart, Ramp, StayDown, link,
    };
    use crate::path::toolpath::Toolpath;

    /// Cuts 10 mm long along X at `z`, one starting at each of `starts`, each
    /// come to by a link, as a strategy leaves them.
    fn cuts(starts: &[f64], z: f64) -> Toolpath {
        let mut t = Toolpath::new();
        for &x in starts {
            t.feed_to(dvec3(x, 0.0, z), MoveRole::Link, 1000.0).unwrap();
            t.feed_to(dvec3(x + 10.0, 0.0, z), MoveRole::Cut, 1000.0)
                .unwrap();
        }
        t
    }

    /// Links as an operation does: coming and going at `arrive`, staying
    /// down as `stay_down` lets it.
    fn params(stay_down: StayDown, arrive: f64) -> LinkParams {
        LinkParams {
            stay_down,
            start_z: Some(arrive),
            end_z: Some(arrive),
            tolerance: SLACK,
            ..LinkParams::plain(800.0, 300.0, 3.0)
        }
    }

    /// `path` linked over `fixtures`, as an operation links it: the tool held
    /// over them to all of each clearance, coming and going no lower than
    /// the clearance height or the tallest fixture and its clearance.
    fn linked(fixtures: &Fixtures, path: &Toolpath, stay_down: StayDown) -> (Toolpath, LinkReport) {
        let plane = ClearancePlane::new(10.0).unwrap();
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        let held = (!fixtures.is_empty()).then_some(&held);
        let clear = ClearOfFixtures {
            inner: &plane,
            held,
        };
        let arrive = fixtures.above_all().map_or(10.0, |z| z.max(10.0));
        link(path, &clear, &mut Air, &NoPart, &params(stay_down, arrive)).unwrap()
    }

    /// Every move of `path`, the first and the last gone across from and to
    /// anywhere at their height, keeps each fixture's clearance less the
    /// slack, as CC117 asks it.
    fn kept_clear(fixtures: &Fixtures, path: &Toolpath) {
        let held = fixtures.held(&flat(), &bare(), SLACK, SLACK).unwrap();
        for (from, m) in path.steps() {
            if let Some(from) = from {
                assert_eq!(held.along(from, m), None, "{from} to {m:?}");
            }
        }
        let low = fixtures.above_all().unwrap() - SLACK;
        let moves = path.moves();
        assert!(moves[0].to.z >= low && moves.last().unwrap().to.z >= low);
    }

    /// The highest a move ending between `from` and `to` along X, both
    /// included, goes.
    fn highest_between(path: &Toolpath, from: f64, to: f64) -> f64 {
        path.moves()
            .iter()
            .filter(|m| m.to.x >= from && m.to.x <= to)
            .map(|m| m.to.z)
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Two cuts either side of a clamp 30 mm high, taller than the 10 mm
    /// clearance height: the link between them rises over it, to its top and
    /// clearance, the program comes and goes no lower, and every move keeps
    /// clear of it.
    #[test]
    fn a_link_lifts_over_a_clamp_between_two_cuts() {
        let clamp = column("clamp", (dvec2(40.0, -10.0), dvec2(60.0, 10.0)), 30.0, 5.0);
        let fixtures = Fixtures::of(&[clamp]);
        let (path, report) = linked(&fixtures, &cuts(&[0.0, 90.0], 0.0), StayDown::Never);
        assert_eq!(report.stayed_down, 0);
        let over = path
            .moves()
            .iter()
            .map(|m| m.to.z)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((over - 35.0).abs() < 1e-6, "{over}");
        kept_clear(&fixtures, &path);
        // Without it, across at the clearance height, through where it is.
        let (plain, _) = linked(
            &Fixtures::default(),
            &cuts(&[0.0, 90.0], 0.0),
            StayDown::Never,
        );
        assert!((highest_between(&plain, 10.0, 90.0) - 10.0).abs() < 1e-9);
    }

    /// A link that stays down is kept where the clamp is not between the
    /// cuts, move for move as it is made without it; where a fence low
    /// enough to pass over at the cuts' height stands between them, within
    /// its clearance there, it is lifted over the fence's clearance instead.
    #[test]
    fn a_link_stays_down_unless_a_clearance_is_in_its_way() {
        let path = cuts(&[0.0, 30.0], 0.0);
        let level = StayDown::Level { max: 50.0 };
        let (plain, report) = linked(&Fixtures::default(), &path, level);
        assert_eq!(report.stayed_down, 1);

        let aside = column("clamp", (dvec2(0.0, 40.0), dvec2(40.0, 60.0)), 8.0, 5.0);
        let far = Fixtures::of(&[aside]);
        let (kept, report) = linked(&far, &path, level);
        assert_eq!(report.stayed_down, 1);
        // The same from the first cut to the last, coming and going higher,
        // over the clamp's top and clearance.
        let body = |p: &Toolpath| {
            let m = p.moves();
            let cut = |m: &&Move| m.role == MoveRole::Cut;
            let first = m.iter().position(|m| cut(&m)).unwrap();
            let last = m.iter().rposition(|m| cut(&m)).unwrap();
            m[first..=last].to_vec()
        };
        assert_eq!(body(&kept), body(&plain));
        kept_clear(&far, &kept);

        // A fence 3 mm under the cuts, between them, 9 mm from each: its
        // clearance reaches 2 mm over them.
        let fence = column("fence", (dvec2(19.0, -10.0), dvec2(21.0, 10.0)), -3.0, 5.0);
        let between = Fixtures::of(&[fence]);
        let (lifted, report) = linked(&between, &path, level);
        assert_eq!(report.stayed_down, 0);
        assert!(highest_between(&lifted, 10.0, 30.0) >= 2.0);
        kept_clear(&between, &lifted);
    }

    /// With no fixtures, the clearance wrapped round another links exactly
    /// as that one does, move for move, staying down, ramping and leading in
    /// and out as it would; and so with fixtures held where there are none.
    #[test]
    fn without_fixtures_links_are_as_they_were() {
        let mut path = cuts(&[0.0, 14.0, 40.0], -2.0);
        path.feed_to(dvec3(40.0, 5.0, -4.0), MoveRole::Link, 1000.0)
            .unwrap();
        path.feed_to(dvec3(20.0, 5.0, -4.0), MoveRole::Cut, 1000.0)
            .unwrap();
        let plane = ClearancePlane::new(10.0).unwrap();
        let none = Fixtures::default();
        let held = none.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        for stay_down in [
            StayDown::Never,
            StayDown::Level { max: 20.0 },
            StayDown::OverPart { max: 20.0 },
        ] {
            let p = LinkParams {
                lead_radius: 2.0,
                ramp: Some(Ramp {
                    angle: 10f64.to_radians(),
                    feed: 400.0,
                }),
                ..params(stay_down, 10.0)
            };
            let (before, report) = link(&path, &plane, &mut Air, &NoPart, &p).unwrap();
            for held in [None, Some(&held)] {
                let clear = ClearOfFixtures {
                    inner: &plane,
                    held,
                };
                let (after, again) = link(&path, &clear, &mut Air, &NoPart, &p).unwrap();
                assert!(after.same_moves(&before), "{stay_down:?}");
                assert_eq!(again, report);
            }
        }
        // And asked anything, it answers as the plane does.
        let clear = ClearOfFixtures {
            inner: &plane,
            held: Some(&held),
        };
        assert_eq!(clear.safe_z(DVec2::ZERO, dvec2(50.0, 0.0), 3.0), 10.0);
        assert!(clear.keeps_clear(DVec3::ZERO, &[dvec3(50.0, 0.0, -9.0)]));
    }
}

/// The one trim of the passes that neither plan round the fixtures nor cut a
/// feature whole ([`crate::path::held::clear_of_fixtures`], decision 0080,
/// stage 5).
mod trimming {
    use super::*;
    use crate::path::held::clear_of_fixtures;
    use crate::path::toolpath::Toolpath;

    /// Passes along X at `ys`, from X-40 to X40 at Z0, each come to by a
    /// link.
    fn rows(ys: &[f64]) -> Toolpath {
        let mut t = Toolpath::new();
        for &y in ys {
            t.feed_to(dvec3(-40.0, y, 0.0), MoveRole::Link, 1000.0)
                .unwrap();
            t.feed_to(dvec3(40.0, y, 0.0), MoveRole::Cut, 1000.0)
                .unwrap();
        }
        t
    }

    /// Every move of `path` but each pass's link to its start, from where the
    /// one before it ended, is shown clear by the tool held over `fixtures`
    /// to all of each clearance: what the check asks with its slack taken
    /// off, so it passes.
    fn every_cut_clear(fixtures: &Fixtures, path: &Toolpath) {
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        for pass in path.pass_list() {
            let mut moves = pass.join_moves.iter().chain(pass.body);
            let mut at = moves.next().unwrap().to;
            assert!(held.inside_at(at).is_none(), "starts in at {at:?}");
            for m in moves {
                assert!(held.keeps_out(at, m), "from {at:?} along {m:?}");
                at = m.to;
            }
        }
    }

    /// A clamp 20 mm across X standing over the passes at Y0, 5 mm clear: a
    /// pass across it is cut in two, each piece ending with the tool's edge
    /// on its clearance, 3 + 5 mm from its side, to within the tolerance;
    /// one beside it clear of it is kept whole; and what was left out is the
    /// width between, put down to the clamp.
    #[test]
    fn a_pass_across_a_clamp_is_cut_where_the_tool_comes_within_its_clearance() {
        let fixtures = Fixtures::of(&[column(
            "clamp",
            (dvec2(-10.0, -10.0), dvec2(10.0, 10.0)),
            30.0,
            5.0,
        )]);
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        let path = rows(&[0.0, 30.0]);
        let (cut, kept, lengths) = clear_of_fixtures(&path, &held, (1.5, 0.0), SLACK).unwrap();
        assert_eq!((kept.before, kept.after, kept.stretches), (2, 3, 1));
        every_cut_clear(&fixtures, &cut);
        let ends: Vec<f64> = cut
            .pass_list()
            .map(|p| p.body.last().unwrap().to.x)
            .collect();
        let starts: Vec<f64> = cut.pass_list().map(|p| p.join_moves[0].to.x).collect();
        // The first piece ends short of the clamp, the second starts past it
        // and runs on to the end; the row beside it is as it was.
        assert!((ends[0] + 18.0).abs() <= SLACK, "{ends:?}");
        assert!((starts[1] - 18.0).abs() <= SLACK, "{starts:?}");
        assert_eq!((starts[2], ends[2]), (-40.0, 40.0));
        assert!((lengths[0] - 36.0).abs() <= 2.0 * SLACK, "{lengths:?}");
        assert_eq!(cut.check(), Ok(()));
    }

    /// A pass that only grazes a screw, its prism round a circle, is kept
    /// only where every move kept is shown clear, though the places it is
    /// looked at are further apart than the graze is long: where between two
    /// places clear the tool goes in is found by halving.
    #[test]
    fn a_pass_grazing_a_screw_keeps_only_what_is_shown_clear() {
        let screw = PlacedFixture {
            name: "screw".into(),
            clearance: 2.0,
            mesh: camcraft_geom::synthetic::prism_round_circle(
                DVec2::ZERO,
                3.0,
                -20.0,
                10.0,
                SLACK,
            ),
        };
        let fixtures = Fixtures::of(&[screw]);
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        // 3 + 2 + 3 = 8 from the axis: a row at 7.9 just in, one at 8.5
        // out, and one across the middle.
        let path = rows(&[7.9, 8.5, 0.0]);
        let (cut, kept, _) = clear_of_fixtures(&path, &held, (30.0, 0.0), SLACK).unwrap();
        every_cut_clear(&fixtures, &cut);
        assert_eq!((kept.after, kept.stretches), (5, 2), "{kept:?}");
        assert_eq!(cut.check(), Ok(()));
    }

    /// With no fixture in reach, the path is the one given, move for move,
    /// and all it was told.
    #[test]
    fn a_path_no_fixture_reaches_is_as_it_was() {
        let fixtures = Fixtures::of(&[column(
            "far",
            (dvec2(100.0, 100.0), dvec2(120.0, 120.0)),
            30.0,
            5.0,
        )]);
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        let path = rows(&[0.0, 10.0, 20.0]);
        let (cut, kept, lengths) = clear_of_fixtures(&path, &held, (1.5, 0.0), SLACK).unwrap();
        assert_eq!(cut, path);
        assert_eq!((kept.stretches, lengths), (0, vec![0.0]));
    }

    /// A ring round past a clamp's corner, cut where it passes it, is one
    /// piece from where the cut ends round to where it begins.
    #[test]
    fn a_ring_cut_by_a_clamp_is_one_piece() {
        let fixtures = Fixtures::of(&[column(
            "clamp",
            (dvec2(15.0, 15.0), dvec2(40.0, 40.0)),
            30.0,
            2.0,
        )]);
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        let mut ring = Toolpath::new();
        ring.feed_to(dvec3(-20.0, -20.0, 0.0), MoveRole::Link, 1000.0)
            .unwrap();
        for c in [(20.0, -20.0), (20.0, 20.0), (-20.0, 20.0), (-20.0, -20.0)] {
            ring.feed_to(dvec3(c.0, c.1, 0.0), MoveRole::Cut, 1000.0)
                .unwrap();
        }
        let (cut, kept, _) = clear_of_fixtures(&ring, &held, (1.5, 0.0), SLACK).unwrap();
        assert_eq!((kept.after, kept.stretches), (1, 1));
        every_cut_clear(&fixtures, &cut);
    }

    /// Rows back and forth 5 mm apart, one pass, across a clamp: cut in
    /// order, its pieces go from one side of the clamp to the other and back.
    /// Given a reach of the tool's width, each piece is followed by the
    /// first later one starting beside where it ended, so the rows on the
    /// left are cut one after another and then those on the right; with
    /// none, they are in the pass's order. A row of another pass, beside the
    /// last, is not taken into this one.
    #[test]
    fn the_pieces_of_rows_across_a_clamp_go_on_beside_it() {
        let fixtures = Fixtures::of(&[column(
            "clamp",
            (dvec2(-10.0, -10.0), dvec2(10.0, 30.0)),
            30.0,
            5.0,
        )]);
        let held = fixtures.held(&flat(), &bare(), 0.0, SLACK).unwrap();
        let mut path = Toolpath::new();
        path.feed_to(dvec3(-40.0, 0.0, 0.0), MoveRole::Link, 1000.0)
            .unwrap();
        for (x, y) in [
            (40.0, 0.0),
            (40.0, 5.0),
            (-40.0, 5.0),
            (-40.0, 10.0),
            (40.0, 10.0),
            (40.0, 15.0),
            (-40.0, 15.0),
        ] {
            path.feed_to(dvec3(x, y, 0.0), MoveRole::Cut, 1000.0)
                .unwrap();
        }
        // Beside where the last piece on the left ends.
        path.feed_to(dvec3(-40.0, 20.0, 0.0), MoveRole::Link, 1000.0)
            .unwrap();
        path.feed_to(dvec3(-30.0, 20.0, 0.0), MoveRole::Cut, 1000.0)
            .unwrap();
        let starts = |reach: f64| {
            let (cut, kept, _) = clear_of_fixtures(&path, &held, (1.5, reach), SLACK).unwrap();
            assert_eq!((kept.before, kept.after), (2, 6));
            every_cut_clear(&fixtures, &cut);
            assert_eq!(cut.check(), Ok(()));
            cut.pass_list()
                .map(|p| {
                    let s = p.join_moves[0].to;
                    (s.x.signum(), s.y)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            starts(0.0),
            [
                (-1.0, 0.0),
                (1.0, 0.0),
                (-1.0, 5.0),
                (1.0, 10.0),
                (-1.0, 15.0),
                (-1.0, 20.0)
            ]
        );
        assert_eq!(
            starts(6.0),
            [
                (-1.0, 0.0),
                (-1.0, 5.0),
                (-1.0, 15.0),
                (1.0, 0.0),
                (1.0, 10.0),
                (-1.0, 20.0)
            ]
        );
    }
}
