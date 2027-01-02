use super::*;
use camcraft_geom::mesh::distance_to_segment;
use camcraft_toolpath::path::toolpath::MoveKind;
use glam::dvec2;

fn square(lo: f64, hi: f64) -> Contour {
    Contour::new(vec![
        dvec2(lo, lo),
        dvec2(hi, lo),
        dvec2(hi, hi),
        dvec2(lo, hi),
    ])
    .unwrap()
}

/// Levels as a 2D operation's are without a top or bottom asked for: from
/// zero down to the lowest pick, or to `fallback` with none.
fn floor(fallback: f64) -> impl Fn(Option<Picks>) -> (f64, f64) {
    move |p| (0.0, p.map_or(fallback, |p| p.lowest))
}

fn params() -> PlanarParams {
    PlanarParams {
        stepdown: Some(2.0),
        stepover: 2.0,
        arc: 0.01,
        radius: 1.5,
        kept_on_right: true,
        leads: None,
        spiral: None,
        finishing: None,
        walls: None,
    }
}

/// The cutting moves of a path, grouped into passes.
fn passes(path: &RatedPath) -> Vec<Vec<DVec3>> {
    let mut out: Vec<Vec<DVec3>> = Vec::new();
    for m in path.moves() {
        if m.role == MoveRole::Link {
            out.push(vec![m.to]);
        } else if let Some(p) = out.last_mut() {
            p.push(m.to);
        }
    }
    out
}

fn signed_area(pass: &[DVec3]) -> f64 {
    pass.iter()
        .zip(pass.iter().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        * 0.5
}

/// Whether `q` is within `d` of one of `region`'s rings.
fn rings_near(region: &Region, q: DVec2, d: f64) -> bool {
    region
        .rings()
        .iter()
        .any(|c| Ring::from_points(c.points()).is_some_and(|r| r.distance_to(q) <= d))
}

/// A profile with leads arrives on each ring along an arc in the waste,
/// tangent to the ring where it joins it, and leaves along another: outside
/// a part cut out, inside a hole. Where the waste has no room even for a
/// quarter of the arc, the ring goes without, and says so; a groove has none.
#[test]
fn leads_arc_on_and_off_in_the_waste() {
    let part = Region::new(vec![square(0.0, 40.0)]);
    let lead = LeadArc {
        radius: 4.0,
        sweep: 90f64.to_radians(),
        straight: 1.0,
    };
    let p = PlanarParams {
        leads: Some(lead),
        ..params()
    };
    for (side, offset) in [(ProfileSide::Outside, 1.5), (ProfileSide::Inside, -1.5)] {
        let areas = areas(&part, &[], offset, 0.01, &[], &floor(-1.0)).unwrap();
        let region = &areas[0].region;
        let (path, report) = profile(&areas, side, &p).unwrap();
        assert_eq!(report.no_room_to_lead, 0, "{side:?}");
        let moves = path.moves();
        let first_cut = moves.iter().position(|m| m.role == MoveRole::Cut).unwrap();
        // Link, then the lead in, a straight and a level arc, then the ring.
        assert_eq!(moves[0].role, MoveRole::Link);
        assert!(moves[1..first_cut].iter().all(|m| m.role == MoveRole::Lead));
        assert_eq!(first_cut, 3, "{side:?}");
        assert_eq!(moves[1].kind, MoveKind::Linear);
        assert!(
            matches!(moves[2].kind, MoveKind::Arc(a) if (a.radius(moves[1].to) - 4.0).abs() < 1e-9)
        );
        let mut at = moves[0].to;
        for m in moves.iter() {
            if m.role == MoveRole::Lead {
                for p in m.chords(at, 0.01) {
                    let q = p.truncate();
                    let ring = region.rings()[0].points();
                    let on_ring = ring.iter().zip(ring.iter().cycle().skip(1)).any(|(a, b)| {
                        let t = ((q - *a).dot(*b - *a) / b.distance_squared(*a)).clamp(0.0, 1.0);
                        q.distance(*a + (*b - *a) * t) < 1e-9
                    });
                    // The region is the clipping's, a hair outside the ring.
                    let on_ring = on_ring || rings_near(region, q, 0.03);
                    let inside = region.contains(q);
                    assert!(
                        on_ring || inside == (side == ProfileSide::Inside),
                        "{side:?}: a lead point at {q} is not in the waste"
                    );
                }
            }
            at = m.to;
        }
        // Joining the ring along it: the lead's arc ends heading the way the
        // ring's first cut starts.
        let join = moves[first_cut - 1];
        let along = moves[first_cut]
            .tangent_at(join.to, 0.0)
            .unwrap()
            .truncate()
            .normalize();
        let arriving = join
            .tangent_at(moves[first_cut - 2].to, 1.0)
            .unwrap()
            .truncate()
            .normalize();
        assert!(
            along.dot(arriving) > 1.0 - 1e-9,
            "{side:?}: {along} vs {arriving}"
        );
        // Left along a lead too, after the ring closes.
        assert_eq!(moves.last().unwrap().role, MoveRole::Lead);
    }

    // A 4 mm hole cut from inside: no room for even a 1 mm arc.
    let hole = Region::new(vec![square(0.0, 4.0)]);
    let small = areas(&hole, &[], -1.5, 0.01, &[], &floor(-1.0)).unwrap();
    let (path, report) = profile(&small, ProfileSide::Inside, &p).unwrap();
    assert_eq!(report.no_room_to_lead, 1);
    assert!(path.moves().iter().all(|m| m.role != MoveRole::Lead));

    let on = areas(&part, &[], 0.0, 0.01, &[], &floor(-1.0)).unwrap();
    let (path, report) = profile(&on, ProfileSide::On, &p).unwrap();
    assert_eq!(report.no_room_to_lead, 0);
    assert!(path.moves().iter().all(|m| m.role != MoveRole::Lead));
}

/// Ramped into, a ring is one pass: on along the lead at
/// the top, down along the ring the way it cuts, once round at each level
/// from where the ramp reached it, straight on down to the next, and off
/// along the lead at the end. Never up between.
#[test]
fn a_ramped_ring_is_one_spiral() {
    let part = Region::new(vec![square(0.0, 40.0)]);
    let areas = areas(&part, &[], 1.5, 0.01, &[], &floor(-6.0)).unwrap();
    let p = PlanarParams {
        stepdown: Some(2.0),
        leads: Some(LeadArc {
            radius: 1.0,
            sweep: 90f64.to_radians(),
            straight: 0.5,
        }),
        spiral: Some(Spiral {
            angle: 2f64.to_radians(),
            most: Some(2.0),
            above: 1.0,
        }),
        ..params()
    };
    let (path, report) = profile(&areas, ProfileSide::Outside, &p).unwrap();
    assert_eq!(report.passes, 3);
    let moves = path.moves();
    assert_eq!(
        moves.iter().filter(|m| m.role == MoveRole::Link).count(),
        1,
        "one pass"
    );
    assert!(
        (moves[0].to.z - 1.0).abs() < 1e-9,
        "on at the top, above it"
    );
    // Leads only at the very start and the very end.
    let first_ramp = moves.iter().position(|m| m.role == MoveRole::Ramp).unwrap();
    let last_cut = moves.iter().rposition(|m| m.role == MoveRole::Cut).unwrap();
    assert!(
        moves[1..first_ramp]
            .iter()
            .all(|m| m.role == MoveRole::Lead)
    );
    assert!(
        moves[first_ramp..=last_cut]
            .iter()
            .all(|m| m.role != MoveRole::Lead)
    );
    assert!(
        moves[last_cut + 1..]
            .iter()
            .all(|m| m.role == MoveRole::Lead)
    );
    // Never up, and every level's lap at its level, round and back.
    let mut z = f64::INFINITY;
    for m in moves.iter().skip(1) {
        assert!(m.to.z <= z + 1e-12, "up at {m:?}");
        z = m.to.z;
    }
    for level in [-2.0, -4.0, -6.0] {
        let laps = moves
            .iter()
            .filter(|m| m.role == MoveRole::Cut && (m.to.z - level).abs() < 1e-9)
            .count();
        assert!(laps > 0, "a lap at {level}");
    }
    // No steeper than two degrees, nor two millimetres a lap.
    let lap = 4.0 * 40.0 + std::f64::consts::TAU * 1.5;
    let mut at = moves[0].to;
    for m in moves {
        if m.role == MoveRole::Ramp {
            let drop = at.z - m.to.z;
            let run = m.length(at).max(1e-12);
            assert!(drop / run <= (2.0 / lap).min(2f64.to_radians().tan()) + 1e-9);
        }
        at = m.to;
    }
}

/// Cutting a part out: its hole first, then its outline, each all the way
/// down, climbing: clockwise round the outside, anticlockwise round the hole.
#[test]
fn a_profile_cuts_the_holes_before_the_outline() {
    let part = Region::new(vec![square(0.0, 40.0), square(15.0, 25.0)]);
    let areas = areas(&part, &[], 1.5, 0.01, &[], &floor(-3.0)).unwrap();
    assert_eq!(areas.len(), 1);
    let (path, report) = profile(&areas, ProfileSide::Outside, &params()).unwrap();
    assert_eq!(report.rings, 2);
    assert_eq!(report.levels, 2);
    assert_eq!(report.passes, 4);
    let passes = passes(&path);
    assert_eq!(passes.len(), 4);
    // The hole, at both levels, then the outline.
    for p in &passes[..2] {
        assert!(p.iter().all(|q| q.x > 10.0 && q.x < 30.0));
        assert!(signed_area(p) > 0.0, "the hole is climbed anticlockwise");
    }
    for p in &passes[2..] {
        assert!(p.iter().any(|q| q.x < 0.0));
        assert!(signed_area(p) < 0.0, "the outline is climbed clockwise");
    }
    assert_eq!(passes[0][0].z, -1.5);
    assert_eq!(passes[1][0].z, -3.0);
    // The tool's side on the part's edge, to the arc tolerance.
    let left = passes[2].iter().map(|q| q.x).fold(f64::MAX, f64::min);
    assert!((left + 1.5).abs() < 0.02, "{left}");
}

/// Conventional cutting goes the other way round.
#[test]
fn conventional_reverses_a_profile() {
    let part = Region::new(vec![square(0.0, 40.0)]);
    let areas = areas(&part, &[], 1.5, 0.01, &[], &floor(-1.0)).unwrap();
    let p = PlanarParams {
        kept_on_right: false,
        ..params()
    };
    let (path, _) = profile(&areas, ProfileSide::Outside, &p).unwrap();
    assert!(signed_area(&passes(&path)[0]) > 0.0);
    let (path, _) = profile(&areas, ProfileSide::Inside, &params()).unwrap();
    assert!(signed_area(&passes(&path)[0]) > 0.0);
}

/// Two finishing passes half a millimetre apart, the last fed at 400 and
/// cut twice.
fn two_finishing_passes() -> PlanarParams {
    PlanarParams {
        finishing: Some(WallFinish {
            passes: 2,
            stepover: 0.5,
            repeat: true,
        }),
        ..params()
    }
}

/// How far the passes of `path` keep from a 40 mm square at 0 to 40, outside
/// it or inside, each with how it is fed, in the order cut.
fn off_square(path: &RatedPath) -> Vec<(f64, f64, Option<Rate>)> {
    let mut out: Vec<(f64, f64, Option<Rate>)> = Vec::new();
    for m in path.moves() {
        let p = m.to;
        // Square off the nearest side, as a pass along it is.
        let off = [-p.x, p.x - 40.0, -p.y, p.y - 40.0]
            .into_iter()
            .fold(f64::MIN, f64::max)
            .abs();
        match m.role {
            MoveRole::Link => out.push((p.z, f64::NAN, None)),
            MoveRole::Cut => {
                if let Some(last) = out.last_mut() {
                    last.2 = m.feed;
                    // The furthest of any point: along the sides, rounding
                    // no corner, which is nearer each side than they are.
                    if last.1.is_nan() || off > last.1 {
                        last.1 = off;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A profile with finishing passes cuts, at each level, its ring all their
/// stepovers out into the waste, then each finishing pass in towards the
/// wall, the last at it at the finishing feed and, repeated, twice; outside
/// a part and inside a hole alike. On the line it has none.
#[test]
fn a_profile_finishes_its_wall_at_each_level() {
    let part = Region::new(vec![square(0.0, 40.0)]);
    for (side, offset) in [(ProfileSide::Outside, 1.5), (ProfileSide::Inside, -1.5)] {
        let areas = areas(&part, &[], offset, 0.01, &[], &floor(-4.0)).unwrap();
        let (path, report) = profile(&areas, side, &two_finishing_passes()).unwrap();
        let (plain, plain_report) = profile(&areas, side, &params()).unwrap();
        assert_eq!(plain_report.passes, 2);
        assert_eq!(report.passes, 8, "{side:?}: {report:?}");
        assert_eq!(report.levels, plain_report.levels);
        let cuts = off_square(&path);
        assert_eq!(cuts.len(), 8, "{side:?}: {cuts:?}");
        let (cut, finish) = (Some(Rate::CUT), Some(Rate::FINISHING));
        let want = [(2.5, cut), (2.0, cut), (1.5, finish), (1.5, finish)];
        for (level, z) in cuts.chunks(4).zip([-2.0, -4.0]) {
            for (&(at, off, feed), (want_off, want_feed)) in level.iter().zip(want) {
                assert_eq!(at, z, "{side:?}: {level:?}");
                // To the region's arcs, drawn as chords a hair inside them,
                // twice over: once for the area, once moved off its wall.
                assert!((off - want_off).abs() < 0.03, "{side:?}: {level:?}");
                assert_eq!(feed, want_feed, "{side:?}: {level:?}");
            }
        }
        // The passes go round the way the profile's do, the last where the
        // profile without finishing passes cuts.
        let finished = passes(&path);
        let alone = passes(&plain);
        for (k, pass) in finished.iter().enumerate() {
            assert_eq!(
                signed_area(pass).signum(),
                signed_area(&alone[0]).signum(),
                "{side:?}: pass {k}"
            );
        }
        let span = |p: &[DVec3]| p.iter().map(|q| q.x).fold(f64::MAX, f64::min);
        assert!(
            (span(&finished[2]) - span(&alone[0])).abs() < 0.02,
            "{side:?}"
        );
    }
    let part_on = areas(&part, &[], 0.0, 0.01, &[], &floor(-4.0)).unwrap();
    let (path, _) = profile(&part_on, ProfileSide::On, &two_finishing_passes()).unwrap();
    let (plain, _) = profile(&part_on, ProfileSide::On, &params()).unwrap();
    assert!(
        path.same_moves(&plain),
        "on the line it has no wall to finish"
    );
}

/// Ramped into, a profile with finishing passes goes down its ring out in
/// the waste in one spiral, then at each level round its finishing passes.
#[test]
fn a_ramped_profile_spirals_its_rough_ring_then_finishes() {
    let part = Region::new(vec![square(0.0, 40.0)]);
    let areas = areas(&part, &[], 1.5, 0.01, &[], &floor(-4.0)).unwrap();
    let p = PlanarParams {
        spiral: Some(Spiral {
            angle: 2f64.to_radians(),
            most: Some(2.0),
            above: 1.0,
        }),
        ..two_finishing_passes()
    };
    let (path, report) = profile(&areas, ProfileSide::Outside, &p).unwrap();
    // The spiral counts a pass a level; then three at each level.
    assert_eq!(report.passes, 2 + 2 * 3, "{report:?}");
    let first_link = path.moves().iter().position(|m| m.role == MoveRole::Link);
    assert_eq!(first_link, Some(0));
    let ramps = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Ramp)
        .count();
    assert!(ramps > 0);
    let cuts = off_square(&path);
    // The spiral, 2.5 off; then 2.0, 1.5 and 1.5 at each level.
    assert!((cuts[0].1 - 2.5).abs() < 0.02, "{cuts:?}");
    let offs: Vec<f64> = cuts[1..].iter().map(|c| c.1).collect();
    assert_eq!(offs.len(), 6, "{cuts:?}");
    for (off, want) in offs.iter().zip([2.0, 1.5, 1.5, 2.0, 1.5, 1.5]) {
        assert!((off - want).abs() < 0.02, "{cuts:?}");
    }
}

/// An area whose rings are its region's, straight lines all.
fn area(region: Region, top: f64, bottom: f64) -> Area {
    let rings = region
        .rings()
        .iter()
        .filter_map(|c| Ring::from_points(c.points()))
        .collect();
    Area {
        region,
        rings,
        top,
        bottom,
        under: None,
    }
}

/// In a hole hardly wider than the tool, whose centre goes round a ring a
/// tenth of a millimetre across, a lead that does not fit inside the ring is
/// left off: it does not go out past the ring, however little.
#[test]
fn a_lead_does_not_pass_the_ring_it_joins() {
    let hole = Region::new(vec![
        Contour::new(
            (0..40)
                .map(|k| DVec2::from_angle(f64::from(k) * std::f64::consts::TAU / 40.0) * 1.5875)
                .collect(),
        )
        .unwrap(),
    ]);
    let areas = areas(
        &hole,
        &[(DVec2::ZERO, 1.5875)],
        -1.5,
        0.005,
        &[],
        &floor(-1.0),
    )
    .unwrap();
    for k in 1..=40 {
        let size = f64::from(k) * 0.01;
        let p = PlanarParams {
            arc: 0.005,
            leads: Some(LeadArc {
                radius: size,
                sweep: 90f64.to_radians(),
                straight: size,
            }),
            ..params()
        };
        let (path, _) = profile(&areas, ProfileSide::Inside, &p).unwrap();
        for m in path.moves() {
            let out = m.to.truncate().length() - 0.0875;
            assert!(out < 0.006, "lead {size}: {out} past the ring at {}", m.to);
        }
    }
}

/// A pocket of two floors that touch is one area down to the higher, and
/// what lies lower an area under it, from there down to its own, cut after
/// it though it is nearer; a third pocket apart from them goes to its own.
/// Where a bottom asked for is the same for both, and where a floor of the
/// pocket is not picked, it is one area as before.
#[test]
fn floors_that_touch_are_each_cut_to_their_own() {
    let box_of =
        |x0: f64, x1: f64, y0: f64, y1: f64| Region::rectangle(dvec2(x0, y0), dvec2(x1, y1));
    let faces = [
        (box_of(0.0, 20.0, 0.0, 20.0), -4.0),
        (box_of(20.0, 40.0, 0.0, 20.0), -7.0),
        (box_of(60.0, 80.0, 0.0, 20.0), -7.0),
    ];
    let shape = Region::union_all(&faces.iter().map(|f| f.0.clone()).collect::<Vec<_>>()).unwrap();
    let picked: Vec<DVec3> = faces
        .iter()
        .flat_map(|(r, z)| {
            let corners: Vec<DVec3> = r
                .rings()
                .iter()
                .flat_map(|c| c.points().iter().map(|p| p.extend(*z)))
                .collect();
            corners
        })
        .collect();
    let part = box_of(-10.0, 90.0, -10.0, 30.0);
    let found = |faces: &[(Region, f64)], levels: &dyn Fn(Option<Picks>) -> (f64, f64)| {
        let floors = Floors { faces, part: &part };
        let open = |r: &Region| Ok(r.clone());
        floor_areas((&shape, &open), &[], -1.5, 0.01, &picked, floors, levels).unwrap()
    };
    let spans = |areas: &[Area]| -> Vec<(f64, f64, f64, Option<usize>)> {
        areas
            .iter()
            .map(|a| {
                let (lo, hi) = a.region.bounds().unwrap();
                ((hi.x - lo.x).round(), a.top, a.bottom, a.under)
            })
            .collect()
    };
    let stepped = found(&faces, &floor(-1.0));
    let own = spans(&stepped);
    assert_eq!(own.len(), 3, "{own:?}");
    let whole = own.iter().position(|a| a.0 == 37.0);
    for want in [
        (37.0, 0.0, -4.0, None),
        (17.0, 0.0, -7.0, None),
        (17.0, -4.0, -7.0, whole),
    ] {
        assert!(own.contains(&want), "{want:?} in {own:?}");
    }
    let (path, report) = pocket(&stepped, &[], &params()).unwrap();
    assert_eq!(report.areas, 3);
    let mut lowest = 0.0f64;
    for m in path.moves().iter().filter(|m| m.to.x < 50.0) {
        assert!(m.to.z > -4.1 || m.to.x > 21.4, "{}", m.to);
        // Cut from the top down, so nothing low comes before what is over it.
        assert!(m.to.z <= lowest + 1e-9, "{} after {lowest}", m.to);
        lowest = lowest.min(m.to.z);
    }
    assert_eq!(lowest, -7.0);

    let same = spans(&found(&faces, &|_| (0.0, -5.0)));
    assert_eq!(same.len(), 2, "{same:?}");
    let unpicked = spans(&found(&faces[1..], &floor(-1.0)));
    assert_eq!(unpicked.len(), 2, "{unpicked:?}");
}

/// Each floor's corners at its height, as they are picked, and the floors
/// joined seen from above.
fn picked_floors(faces: &[(Region, f64)]) -> (Region, Vec<DVec3>) {
    let shape = Region::union_all(&faces.iter().map(|f| f.0.clone()).collect::<Vec<_>>()).unwrap();
    let picked = faces
        .iter()
        .flat_map(|(r, z)| {
            let rings = r.rings().iter();
            rings.flat_map(|c| c.points().iter().map(|p| p.extend(*z)))
        })
        .collect();
    (shape, picked)
}

/// Floors that meet only at a corner are pockets apart: each goes to its own
/// height, the corner it shares with the other no pick of its own.
#[test]
fn floors_that_meet_at_a_corner_are_each_cut_to_their_own() {
    let faces = [
        (Region::rectangle(DVec2::ZERO, DVec2::splat(20.0)), -4.0),
        (
            Region::rectangle(DVec2::splat(20.0), DVec2::splat(40.0)),
            -7.0,
        ),
    ];
    let (shape, picked) = picked_floors(&faces);
    let part = Region::rectangle(DVec2::splat(-10.0), DVec2::splat(50.0));
    let floors = Floors {
        faces: &faces,
        part: &part,
    };
    let open = |r: &Region| Ok(r.clone());
    // From as high as the highest pick of each down to the lowest.
    let levels = |picks: Option<Picks>| picks.map_or((0.0, -1.0), |p| (p.highest + 1.0, p.lowest));
    let found = floor_areas((&shape, &open), &[], -3.0, 0.01, &picked, floors, &levels).unwrap();
    assert_eq!(found.len(), 2);
    for (own, (x, top, bottom)) in [(10.0, -3.0, -4.0), (30.0, -6.0, -7.0)]
        .into_iter()
        .enumerate()
    {
        let area = found
            .iter()
            .find(|a| a.region.contains(DVec2::splat(x)))
            .unwrap();
        assert_eq!((area.top, area.bottom), (top, bottom), "floor {own}");
    }
}

/// A floor the tool is too wide for, a channel between two it fits into, is
/// found out as one, and the lowest floor still goes on down from where the
/// area over it ends, not from the top.
#[test]
fn a_floor_narrower_than_the_tool_is_found_out() {
    let faces = [
        (Region::rectangle(DVec2::ZERO, DVec2::splat(20.0)), -4.0),
        (Region::rectangle(dvec2(20.0, 8.0), dvec2(30.0, 12.0)), -7.0),
        (
            Region::rectangle(dvec2(30.0, 0.0), dvec2(50.0, 20.0)),
            -10.0,
        ),
    ];
    let (shape, picked) = picked_floors(&faces);
    let part = Region::rectangle(DVec2::splat(-10.0), DVec2::splat(60.0));
    let floors = Floors {
        faces: &faces,
        part: &part,
    };
    let open = |r: &Region| Ok(r.clone());
    let found = floor_areas(
        (&shape, &open),
        &[],
        -3.0,
        0.01,
        &picked,
        floors,
        &floor(-1.0),
    )
    .unwrap();
    let fits: Vec<bool> = faces
        .iter()
        .map(|(r, z)| fits_floor(r, *z, &found, 3.0, 0.01).unwrap())
        .collect();
    assert_eq!(fits, [true, false, true]);
    let lowest = found.iter().find(|a| a.bottom == -10.0).unwrap();
    assert_eq!(lowest.top, -7.0);
    assert_eq!(found[lowest.under.unwrap()].bottom, -7.0);
}

/// A part inside another part's hole is cut out before that hole frees it.
#[test]
fn a_part_inside_a_hole_is_cut_first() {
    let rings = [square(0.0, 100.0), square(20.0, 80.0), square(40.0, 60.0)];
    let areas: Vec<Area> = rings
        .iter()
        .map(|r| area(Region::new(vec![r.clone()]), 0.0, -1.0))
        .collect();
    let (path, _) = profile(&areas, ProfileSide::On, &params()).unwrap();
    let widths: Vec<f64> = passes(&path)
        .iter()
        .map(|p| {
            let xs = p.iter().map(|q| q.x);
            xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min)
        })
        .collect();
    assert_eq!(widths, vec![20.0, 60.0, 100.0]);
}

/// A pocket goes from its middle out, its last ring along the wall, and
/// leaves nothing in the middle the tool does not reach.
#[test]
fn a_pocket_clears_from_the_middle_out() {
    let shape = Region::new(vec![square(0.0, 21.0)]);
    let areas = areas(&shape, &[], -1.5, 0.01, &[], &floor(-2.0)).unwrap();
    let (path, report) = pocket(&areas, &[], &params()).unwrap();
    assert_eq!(report.areas, 1);
    let passes = passes(&path);
    let widths: Vec<f64> = passes
        .iter()
        .map(|p| {
            let xs = p.iter().map(|q| q.x);
            xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min)
        })
        .collect();
    assert!(widths.windows(2).all(|w| w[0] < w[1]), "{widths:?}");
    // The wall ring, erring inward by the arc tolerance on each side.
    let last = widths.last().copied().unwrap();
    assert!(last <= 18.0 && last > 18.0 - 0.03, "{last}");
    // The innermost ring is within the tool's radius of the middle.
    let first = passes[0].iter().map(|q| q.x).fold(f64::MAX, f64::min);
    assert!(10.5 - first <= 1.5, "{first}");
    // Climbing: the wall on the right, anticlockwise.
    assert!(passes.iter().all(|p| signed_area(p) > 0.0));
    // Each ring starts where the last one came nearest: a stepover away, and
    // the arc tolerance the inner rings are shrunk by.
    for w in passes.windows(2) {
        let end = w[0].last().unwrap();
        let start = w[1][0];
        assert!(end.truncate().distance(start.truncate()) <= 2.0 + 0.02);
    }
}

/// With a stepover wider than the tool's radius, a pocket of more than one
/// width is cleared all over: the middle of an arm between two wider places,
/// of each of those, and of a place that narrows.
#[test]
fn a_pocket_of_several_widths_leaves_nothing_in_its_middles() {
    let p = PlanarParams {
        stepover: 1.8,
        ..params()
    };
    let rect = |lo: (f64, f64), hi: (f64, f64)| Region::rectangle(lo.into(), hi.into());
    // The arm 6.3 mm wide: where the tool's centre goes, 3.3.
    let arm = Region::union_all(&[
        rect((0.0, 0.0), (15.0, 24.0)),
        rect((10.0, 8.0), (40.0, 14.3)),
        rect((35.0, 2.0), (45.1, 22.0)),
    ])
    .unwrap();
    let narrowing = Region::new(vec![
        Contour::new(vec![
            dvec2(0.0, 0.0),
            dvec2(40.0, 2.0),
            dvec2(40.0, 6.0),
            dvec2(0.0, 6.5),
        ])
        .unwrap(),
    ]);
    for (name, shape) in [("arm", arm), ("narrowing", narrowing)] {
        let areas = areas(&shape, &[], -p.radius, 0.01, &[], &floor(-2.0)).unwrap();
        let (path, _) = pocket(&areas, &[], &p).unwrap();
        let passes = passes(&path);
        let (lo, hi) = shape.bounds().unwrap();
        let mut at = lo;
        while at.y <= hi.y {
            if areas.iter().any(|a| a.region.contains(at)) {
                let off = passes
                    .iter()
                    .flat_map(|p| p.iter().zip(p.iter().skip(1)))
                    .map(|(a, b)| distance_to_segment(at, a.truncate(), b.truncate()))
                    .fold(f64::INFINITY, f64::min);
                assert!(off <= p.radius, "{name}: {at} is {off} from any ring");
            }
            at.x += 0.1;
            if at.x > hi.x {
                at = dvec2(lo.x, at.y + 0.1);
            }
        }
    }
}

/// With finishing passes, the clearing stops their stepovers short of the
/// wall, and after each level is cleared they go round, the innermost first,
/// the last at the wall at the finishing feed and, repeated, twice; on along a
/// lead to the first and off along one from the last, in what is cleared.
#[test]
fn a_pocket_finishes_its_walls_after_each_level() {
    let shape = Region::new(vec![square(0.0, 21.0)]);
    let areas = areas(&shape, &[], -1.5, 0.01, &[], &floor(-4.0)).unwrap();
    let finished = PlanarParams {
        finishing: Some(WallFinish {
            passes: 2,
            stepover: 0.3,
            repeat: true,
        }),
        leads: Some(LeadArc {
            radius: 0.6,
            sweep: std::f64::consts::FRAC_PI_2,
            straight: 0.6,
        }),
        ..params()
    };
    let (path, _) = pocket(&areas, &[], &finished).unwrap();
    let width = |p: &[DVec3]| {
        let xs = p.iter().map(|q| q.x);
        xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min)
    };
    // Each level: the clearing, then the two finishing passes, the last twice.
    let levels: Vec<f64> = {
        let mut zs: Vec<f64> = path.moves().iter().map(|m| m.to.z).collect();
        zs.dedup();
        zs
    };
    assert_eq!(levels, [-2.0, -4.0]);
    let cuts: Vec<(f64, f64)> = passes(&path).iter().map(|p| (p[0].z, width(p))).collect();
    for z in [-2.0, -4.0] {
        let here: Vec<f64> = cuts.iter().filter(|c| c.0 == z).map(|c| c.1).collect();
        let n = here.len();
        assert!(n >= 4, "{here:?}");
        // The walls are 18 across: the clearing's last ring 0.6 in from each,
        // then 0.3, then at them, twice. The leads widen what the first
        // and last finishing passes span.
        let rough = here[n - 4];
        assert!(
            rough <= 18.0 - 1.2 + 0.03 && rough > 18.0 - 1.2 - 0.05,
            "{here:?}"
        );
        assert!(here[..n - 3].iter().all(|w| *w <= rough + 1e-9), "{here:?}");
    }
    // The finishing feed on the last pass, its leads, and the clearing feed
    // before it.
    let feeds: Vec<Rate> = path.moves().iter().filter_map(|m| m.feed).collect();
    assert!(feeds.contains(&Rate::FINISHING) && feeds.contains(&Rate::CUT));
    assert!(path.moves().iter().any(|m| m.role == MoveRole::Lead));
    // Each lead is in the cleared pocket, clear of the wall.
    for m in path.moves().iter().filter(|m| m.role == MoveRole::Lead) {
        assert!(areas[0].region.contains(m.to.truncate()), "{m:?}");
    }
}

/// Where a setup's fixture keeps the tool out of some of a pocket, across a
/// wall, the clearing goes round it, up to its edge, and the finishing passes
/// are the stretches of the walls outside it, open, none along its edge;
/// leads stay out of it. A fixture that takes none of the pocket changes
/// nothing.
#[test]
fn a_pocket_goes_round_a_fixture_and_finishes_only_its_walls() {
    let shape = Region::new(vec![square(0.0, 21.0)]);
    let areas = areas(&shape, &[], -1.5, 0.01, &[], &floor(-4.0)).unwrap();
    let finished = PlanarParams {
        finishing: Some(WallFinish {
            passes: 2,
            stepover: 0.3,
            repeat: true,
        }),
        leads: Some(LeadArc {
            radius: 0.6,
            sweep: std::f64::consts::FRAC_PI_2,
            straight: 0.6,
        }),
        ..params()
    };
    let kept = Region::rectangle(dvec2(15.0, 8.0), dvec2(30.0, 13.0));
    let (path, _) = pocket(&areas, std::slice::from_ref(&kept), &finished).unwrap();
    let inside = kept.offset(-1e-3, 1e-4);
    let mut at_edge = false;
    for (from, m) in path.steps() {
        let Some(from) = from else { continue };
        if m.feed.is_none() || m.role == MoveRole::Link {
            continue;
        }
        for k in 0..=10 {
            let p = from.lerp(m.to, f64::from(k) / 10.0).truncate();
            assert!(!inside.contains(p), "{m:?} goes into the fixture at {p}");
        }
        let on_edge = |p: DVec3| (p.x - 15.0).abs() < 0.05 && p.y > 7.95 && p.y < 13.05;
        if m.feed == Some(Rate::FINISHING) {
            // The last finishing pass is along the walls, 1.5 in from the
            // shape, and nowhere along the fixture.
            let wall = |p: DVec3| {
                [p.x - 1.5, p.x - 19.5, p.y - 1.5, p.y - 19.5]
                    .iter()
                    .any(|d| d.abs() < 0.03)
            };
            assert!(wall(from) && wall(m.to), "{m:?} is not along a wall");
            assert!(
                !(on_edge(from) && on_edge(m.to)),
                "{m:?} is along the fixture"
            );
        } else if m.role == MoveRole::Cut && on_edge(from) && on_edge(m.to) {
            at_edge = true;
        }
    }
    assert!(at_edge, "the clearing did not go up to the fixture's edge");
    // The walls the fixture breaks are cut open; those it does not, closed.
    assert!(path.pass_list().any(|p| p.facts.closed == Some(false)));
    assert!(path.pass_list().any(|p| p.facts.closed == Some(true)));
    // Far off, a fixture changes nothing.
    let far = Region::rectangle(dvec2(100.0, 100.0), dvec2(110.0, 110.0));
    let (plain, _) = pocket(&areas, &[], &finished).unwrap();
    let (beside, _) = pocket(&areas, &[far], &finished).unwrap();
    assert_eq!(plain.moves(), beside.moves());
}

/// Pockets picked at different depths are each cut to their own floor.
#[test]
fn each_area_goes_to_its_own_floor() {
    let shape = Region::new(vec![square(0.0, 10.0), square(20.0, 30.0)]);
    let floors = [dvec3(0.0, 0.0, -3.0), dvec3(25.0, 25.0, -6.0)];
    let areas = areas(&shape, &[], -1.5, 0.01, &floors, &floor(-1.0)).unwrap();
    let mut bottoms: Vec<f64> = areas.iter().map(|a| a.bottom).collect();
    bottoms.sort_by(f64::total_cmp);
    assert_eq!(bottoms, vec![-6.0, -3.0]);
}

/// Two outlines closer together than the tool is wide make one ring round
/// both, cut to the lower of their floors.
#[test]
fn outlines_the_tool_cannot_pass_between_merge() {
    let shape = Region::new(vec![square(0.0, 10.0), square(11.0, 21.0)]);
    let shape = Region::union_of(shape.rings()).unwrap();
    let floors = [dvec3(0.0, 0.0, -2.0), dvec3(21.0, 21.0, -4.0)];
    let areas = areas(&shape, &[], 1.5, 0.01, &floors, &floor(0.0)).unwrap();
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].bottom, -4.0);
}

#[test]
fn a_floor_above_the_top_cuts_nothing() {
    let shape = Region::new(vec![square(0.0, 10.0)]);
    let areas = areas(&shape, &[], 1.5, 0.01, &[], &floor(1.0)).unwrap();
    let (path, report) = profile(&areas, ProfileSide::Outside, &params()).unwrap();
    assert!(path.is_empty());
    assert_eq!(report.too_shallow, 1);
}

/// Each ring of a profile says what it is: closed, at its level, in its area,
/// with what it keeps on its right climbing; on the outline it keeps both
/// sides, and says neither.
#[test]
fn a_ring_says_its_level_area_and_side() {
    let areas = [area(Region::new(vec![square(0.0, 20.0)]), 10.0, 4.0)];
    for (side, hand) in [
        (ProfileSide::Outside, Some(Hand::Right)),
        (ProfileSide::Inside, Some(Hand::Right)),
        (ProfileSide::On, None),
    ] {
        let (path, _) = profile(&areas, side, &params()).unwrap();
        assert!(path.pass_list().count() >= 3, "{side:?}");
        for pass in path.pass_list() {
            let z = pass.join_moves.first().unwrap().to.z;
            let told = Facts {
                closed: Some(true),
                lay: Some(Lay::AtLevel(z)),
                hand,
                target: Some(0),
                starts_clear: None,
                held_to_way: None,
                hop_onto: None,
            };
            assert_eq!(pass.facts, told, "{side:?}");
        }
    }
}

/// A profile round a block 40 by 20, its long sides along the grain, X,
/// read against the grain: at each level its two weak corners first, each
/// open from past the corner along its end a diameter on, then a millimetre
/// off the wall into the waste; then the ring from halfway along a long
/// side. A hole in the same block, inside, has only inside corners: nothing
/// first.
#[test]
fn read_against_the_grain_a_profile_cuts_its_ends_first_and_starts_on_long_grain() {
    let part = Region::new(vec![
        Contour::new(vec![
            dvec2(0.0, 0.0),
            dvec2(40.0, 0.0),
            dvec2(40.0, 20.0),
            dvec2(0.0, 20.0),
        ])
        .unwrap(),
    ]);
    let p = PlanarParams {
        walls: Some(WallGrain {
            grain: DVec2::X,
            clockwise: true,
        }),
        ..params()
    };
    let areas = areas(&part, &[], 1.5, 0.01, &[], &floor(-4.0)).unwrap();
    let (path, report) = profile(&areas, ProfileSide::Outside, &p).unwrap();
    assert_eq!(
        (report.walls.weak, report.walls.first),
        (4, 4),
        "{report:?}"
    );
    let passes = passes(&path);
    // Two levels, each two ends and the ring.
    assert_eq!(passes.len(), 6);
    for level in passes.chunks(3) {
        for end in &level[..2] {
            let x = end[0].x;
            assert!((x + 1.5).abs() < 1e-6 || (x - 41.5).abs() < 1e-6, "{end:?}");
            let (wall, off) = end.split_at(end.len() - 1);
            assert!(wall.iter().all(|q| (q.x - x).abs() < 1e-6), "{end:?}");
            // From past a corner, the tool's radius and a millimetre on, to
            // a diameter along the end; then out, away from the block.
            let past = 1.5 + camcraft_toolpath::path::walls::PAST;
            let on = camcraft_toolpath::path::walls::FIRST_RUN * 1.5;
            let along = wall[wall.len() - 1];
            if x > 20.0 {
                assert!((end[0].y - (20.0 + past)).abs() < 1e-6, "{end:?}");
                assert!((along.y - (20.0 - on)).abs() < 1e-6, "{along}");
            } else {
                assert!((end[0].y + past).abs() < 1e-6, "{end:?}");
                assert!((along.y - on).abs() < 1e-6, "{along}");
            }
            let out = (off[0] - along).truncate();
            assert!(
                (out - dvec2(x.signum() * camcraft_toolpath::path::walls::PAST, 0.0)).length()
                    < 1e-6,
                "{out}"
            );
        }
        let start = level[2][0];
        assert!((start.x - 20.0).abs() < 0.5, "{start}");
        assert!(
            (start.y + 1.5).abs() < 1e-6 || (start.y - 21.5).abs() < 1e-6,
            "{start}"
        );
    }
    let (_, inside) = profile(&areas_inside(&part), ProfileSide::Inside, &p).unwrap();
    assert_eq!(
        (inside.walls.weak, inside.walls.first),
        (0, 0),
        "{inside:?}"
    );
}

/// `part`'s areas for a profile inside it.
fn areas_inside(part: &Region) -> Vec<Area> {
    areas(part, &[], -1.5, 0.01, &[], &floor(-4.0)).unwrap()
}
