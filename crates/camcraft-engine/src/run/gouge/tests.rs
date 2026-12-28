use super::*;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_job::tool_shape::{Ball, Cone, Cutter, Flat, ToolProfile};
use camcraft_toolpath::cutter::dropcutter::{DropCutter, DropTest};
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::path::toolpath::{MoveKind, Toolpath};
use glam::{DVec2, dvec3};

const SLACK: f64 = 0.05;

/// A cutting move to `to`.
fn cut(to: DVec3) -> Move {
    Move {
        to,
        kind: MoveKind::Linear,
        role: MoveRole::Cut,
        feed: Some(1000.0),
    }
}

/// `tool` shrunk all round by `by`.
fn shrunk(tool: Cutter, by: f64) -> EffectiveTool {
    EffectiveTool::of(&tool, Allowance::isotropic(-by).unwrap()).unwrap()
}

/// The three cutters the checks are held to: a 6 mm flat, a 6 mm ball and a
/// 6 mm 90° V-bit.
fn cutters() -> [Cutter; 3] {
    [
        Flat::new(3.0).unwrap().into(),
        Ball::new(3.0).unwrap().into(),
        Cone::new(3.0, 0.0, std::f64::consts::FRAC_PI_4)
            .unwrap()
            .into(),
    ]
}

/// The moves from `from` along `moves`, checked with `tool` shrunk by the
/// slack over `mesh`.
fn checked(mesh: &TriMesh, tool: Cutter, from: DVec3, moves: &[Move]) -> Incursion {
    let whole = PartSurfaces::whole(DropCutter::new(mesh));
    let bare = EffectiveTool::of(&tool, Allowance::none()).unwrap();
    let seat = whole.under(&bare).unwrap();
    let mut path = vec![Move {
        to: from,
        kind: MoveKind::Linear,
        role: MoveRole::Rapid,
        feed: None,
    }];
    path.extend_from_slice(moves);
    incursion(&path, |s| KeepOut::new(&seat, s), SLACK)
}

/// A pass along a floor just on it is clear; a pass a slack and more into it
/// is found, as deep as it is past the slack, and so is a dip into it and out
/// again within a fifth of a millimetre.
#[test]
fn a_cut_into_a_floor_is_found_and_one_on_it_is_not() {
    let floor = synthetic::plane(0.0, 50.0);
    for tool in cutters() {
        let on = checked(
            &floor,
            tool,
            dvec3(-20.0, 0.0, 0.0),
            &[cut(dvec3(20.0, 0.0, 0.0))],
        );
        assert!(!on.found(), "{tool:?}: {on:?}");
        let into = checked(
            &floor,
            tool,
            dvec3(-20.0, 0.0, -0.2),
            &[cut(dvec3(20.0, 0.0, -0.2))],
        );
        assert!(into.found(), "{tool:?}: {into:?}");
        assert_eq!(into.first.map(|(i, _)| i), Some(1));
        assert!(into.deepest > 0.1, "{tool:?}: {into:?}");
        // Down and up again.
        let dip = checked(
            &floor,
            tool,
            dvec3(-0.1, 0.0, 0.0),
            &[cut(dvec3(0.0, 0.0, -0.3)), cut(dvec3(0.1, 0.0, 0.0))],
        );
        assert!(dip.found(), "{tool:?}: {dip:?}");
    }
}

/// A flat mill running beside a wall a hair off it is clear; cut into it by
/// twice the slack, it is found, and so is the move straight down beside it.
#[test]
fn a_cut_into_a_wall_is_found_and_one_beside_it_is_not() {
    // A 4 mm wall at X0, the plateau on the left.
    let step = synthetic::step(4.0, 20.0);
    let flat: Cutter = Flat::new(3.0).unwrap().into();
    let beside = checked(
        &step,
        flat,
        dvec3(3.01, -5.0, 1.0),
        &[cut(dvec3(3.01, 5.0, 1.0))],
    );
    assert!(!beside.found(), "{beside:?}");
    let into = checked(
        &step,
        flat,
        dvec3(2.9, -5.0, 1.0),
        &[cut(dvec3(2.9, 5.0, 1.0))],
    );
    assert!(into.found(), "{into:?}");
    // 0.1 mm into it sideways, half of that past the slack: from above, the
    // plateau's height over the tip, less the slack.
    assert!((into.all_round - (0.1 - SLACK)).abs() < 2e-4, "{into:?}");
    assert!((into.deepest - (3.0 - SLACK)).abs() < 1e-6, "{into:?}");
    let down = checked(
        &step,
        flat,
        dvec3(2.9, 0.0, 8.0),
        &[cut(dvec3(2.9, 0.0, 1.0))],
    );
    assert!(down.found(), "{down:?}");
    // Its lowest, 1 high, under the plateau's 4, which the tool shrunk by
    // the slack rests on.
    assert!((down.deepest - (3.0 - SLACK)).abs() < 1e-6, "{down:?}");
    assert!((down.all_round - (0.1 - SLACK)).abs() < 2e-4, "{down:?}");
}

/// How far, at most, the tool shrunk by `by` goes into `mesh` anywhere along
/// the straight from `a` to `b`, worked out triangle by triangle: each
/// triangle, by a fine scan and golden section about the best of it, with
/// nothing pruned but triangles further than the tool's radius from the
/// move seen from above, and no bound: apart from what it checks.
/// `None` where it touches nothing.
fn deepest_exactly(mesh: &TriMesh, tool: Cutter, by: f64, (a, b): (DVec3, DVec3)) -> Option<f64> {
    let tool = shrunk(tool, by);
    let r = tool.max_radius();
    let (lo, hi) = (
        a.truncate().min(b.truncate()),
        a.truncate().max(b.truncate()),
    );
    let over = |tri: &[DVec3; 3], t: f64| {
        let p = a.lerp(b, t);
        tool.drop_triangle(p.x, p.y, tri).map(|z| z - p.z)
    };
    let mut best: Option<f64> = None;
    for i in 0..mesh.len() {
        let tri = mesh.triangle(i).unwrap();
        let (tl, th) = tri.iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(l, h), v| (l.min(v.truncate()), h.max(v.truncate())),
        );
        if tl.x > hi.x + r || th.x < lo.x - r || tl.y > hi.y + r || th.y < lo.y - r {
            continue;
        }
        const SCAN: u32 = 512;
        let ts: Vec<f64> = (0..=SCAN).map(|k| f64::from(k) / f64::from(SCAN)).collect();
        let finite: Vec<usize> = (0..ts.len())
            .filter(|&k| over(&tri, ts[k]).is_some())
            .collect();
        let (Some(&first), Some(&last)) = (finite.first(), finite.last()) else {
            continue;
        };
        let at = |t: f64| over(&tri, t).unwrap_or(f64::NEG_INFINITY);
        // The edges of where it is finite, by halving between a scan point
        // where it is and the one before or after where it is not.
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
        let h = if last < ts.len() - 1 {
            edge(ts[last], ts[last + 1])
        } else {
            1.0
        };
        // Golden section over where it is finite.
        let (mut p, mut q) = (l, h);
        let g = 0.5 * (5.0_f64.sqrt() - 1.0);
        for _ in 0..120 {
            let (m1, m2) = (q - g * (q - p), p + g * (q - p));
            if at(m1) < at(m2) {
                p = m1;
            } else {
                q = m2;
            }
        }
        let peak = at(0.5 * (p + q)).max(at(l)).max(at(h));
        best = Some(best.map_or(peak, |b: f64| b.max(peak)));
    }
    best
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

/// Held to the exact answer, triangle by triangle, on random moves over a
/// dome, a wall and a plate with a hole, with a flat, a ball and a V-bit, as
/// both its callers ask: the check, from nothing known, finds a move the tool
/// shrunk by the slack goes into anywhere, as deep as it goes; and what lays
/// moves on the part, from its ends where the tool rests and the drop below
/// its middle, is shown clear only where the tool so shrunk goes in nowhere.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_check_and_the_makers_are_held_to_the_exact_answer() {
    let shapes = [
        synthetic::uv_sphere(8.0, 24, 32),
        synthetic::step(4.0, 12.0),
        synthetic::plate_with_hole(12.0, 5.0, 4.0, 32),
    ];
    // Each shape with each cutter by itself, at places of its own.
    let cases: Vec<_> = shapes
        .iter()
        .flat_map(|mesh| cutters().into_iter().map(move |tool| (mesh, tool)))
        .collect();
    let (deep, refused) = cases
        .into_par_iter()
        .enumerate()
        .map(|(n, (mesh, tool))| {
            let on = DropCutter::new(mesh);
            let whole = PartSurfaces::whole(DropCutter::new(mesh));
            let bare = EffectiveTool::of(&tool, Allowance::none()).unwrap();
            let keep = KeepOut::new(&whole.under(&bare).unwrap(), SLACK);
            let rest = |p: DVec2| on.drop_at(&bare, p.x, p.y);
            let places = (0..60).into_par_iter().map(|k| {
                let mut random =
                    Seeded((60 * n as u64 + k + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                let (mut deep, mut refused) = (0, 0);
                let a = DVec2::new(random.next() * 20.0 - 10.0, random.next() * 20.0 - 10.0);
                let way = DVec2::from_angle(random.next() * std::f64::consts::TAU);
                let b = a + way * (0.2 + random.next() * 6.0);
                let height =
                    |p: DVec2, r: &mut Seeded| rest(p).unwrap_or(0.0) - 0.3 + r.next() * 0.45;
                let (a3, b3) = (
                    a.extend(height(a, &mut random)),
                    b.extend(height(b, &mut random)),
                );
                let found = checked(mesh, tool, a3, &[cut(b3)]);
                let exact = deepest_exactly(mesh, tool, SLACK, (a3, b3));
                if found.found() {
                    assert!(
                        exact.is_some_and(|e| (e - found.deepest).abs() <= 1e-6),
                        "{tool:?} {a3} {b3}: found {found:?}, exactly {exact:?}"
                    );
                }
                if exact.is_some_and(|e| e > 1e-6) {
                    deep += 1;
                    assert!(
                        found.found(),
                        "{tool:?} {a3} {b3}: in, not found: {found:?}"
                    );
                }
                // A span laid on the part: its ends where the tool rests, and
                // the drop below its middle.
                let (Some(za), Some(zb)) = (rest(a), rest(b)) else {
                    return (deep, refused);
                };
                let (a3, b3) = (a.extend(za), b.extend(zb));
                let middle = rest(a.lerp(b, 0.5)).map(|z| a.lerp(b, 0.5).extend(z));
                let exact = deepest_exactly(mesh, tool, SLACK, (a3, b3));
                if keep.clear_between(a3, b3, middle) {
                    assert!(
                        exact.is_none_or(|e| e <= 1e-6),
                        "{tool:?} {a3} {b3}: shown clear, but in by {exact:?}"
                    );
                } else {
                    refused += 1;
                }
                (deep, refused)
            });
            places.reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
        })
        .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(
        deep > 100 && refused > 20,
        "{deep} found, {refused} refused"
    );
}
/// A path's moves, checked, as a whole program is: a rapid is passed over,
/// and each move's answer counts once.
#[test]
fn a_program_is_checked_move_by_move() {
    let floor = synthetic::plane(0.0, 50.0);
    let mut path = Toolpath::new();
    for m in [
        Move {
            to: dvec3(-10.0, 0.0, 5.0),
            kind: MoveKind::Linear,
            role: MoveRole::Rapid,
            feed: None,
        },
        cut(dvec3(-10.0, 0.0, -1.0)),
        cut(dvec3(10.0, 0.0, -1.0)),
        cut(dvec3(10.0, 0.0, 5.0)),
        Move {
            to: dvec3(-10.0, 5.0, -3.0),
            kind: MoveKind::Linear,
            role: MoveRole::Rapid,
            feed: None,
        },
    ] {
        path.push(m).unwrap();
    }
    let whole = PartSurfaces::whole(DropCutter::new(&floor));
    let flat = EffectiveTool::of(&Flat::new(3.0).unwrap().into(), Allowance::none()).unwrap();
    let seat = whole.under(&flat).unwrap();
    let found = incursion(path.moves(), |s| KeepOut::new(&seat, s), SLACK);
    assert_eq!(found.moves, 3, "{found:?}");
    assert_eq!(found.first.map(|(i, _)| i), Some(1));
    assert!((found.deepest - (1.0 - SLACK)).abs() < 1e-9, "{found:?}");
    // Into a floor, the shortest way out is up.
    assert!((found.all_round - found.deepest).abs() < 2e-4, "{found:?}");
}

/// A mesh of four-cornered faces, each two triangles.
fn quads(quads: &[[DVec3; 4]]) -> TriMesh {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (k, q) in quads.iter().enumerate() {
        let o = u32::try_from(4 * k).unwrap();
        vertices.extend_from_slice(q);
        triangles.push([o, o + 1, o + 2]);
        triangles.push([o, o + 2, o + 3]);
    }
    TriMesh::new(vertices, triangles).unwrap()
}

/// A rib with no thickness, standing between the two ends of a move a
/// millimetre long that the tool at neither reaches, is found, as deep as
/// it is, with nothing sampled along the move: the tool reaches it only
/// between them.
#[test]
fn a_thin_rib_between_two_points_is_found() {
    // 1 high, in the plane X = 0.3.
    let rib = quads(&[[
        dvec3(0.3, -5.0, 0.0),
        dvec3(0.3, 5.0, 0.0),
        dvec3(0.3, 5.0, 1.0),
        dvec3(0.3, -5.0, 1.0),
    ]]);
    let ball: Cutter = Ball::new(0.4).unwrap().into();
    let over = checked(
        &rib,
        ball,
        dvec3(-0.25, 0.0, 0.5),
        &[cut(dvec3(0.75, 0.0, 0.5))],
    );
    // The ball shrunk by the slack rests on the rib's top at its middle.
    assert!(over.found(), "{over:?}");
    assert!((over.deepest - (0.5 - SLACK)).abs() < 1e-6, "{over:?}");
    let above = checked(
        &rib,
        ball,
        dvec3(-0.25, 0.0, 1.0 - SLACK + 1e-6),
        &[cut(dvec3(0.75, 0.0, 1.0 - SLACK + 1e-6))],
    );
    assert!(!above.found(), "{above:?}");
}

/// A move that grazes a face's corner, the tool over it only for a stretch
/// in the middle, not at either end nor half way, is found; a hair further
/// off, it is clear.
#[test]
fn a_move_grazing_a_corner_is_found() {
    // A level face 1 high, its corner at the origin pointing +Y.
    let face = TriMesh::new(
        vec![
            dvec3(0.0, 0.0, 1.0),
            dvec3(-10.0, -10.0, 1.0),
            dvec3(10.0, -10.0, 1.0),
        ],
        vec![[0, 1, 2]],
    )
    .unwrap();
    let flat: Cutter = Flat::new(3.0).unwrap().into();
    let at = |y: f64| checked(&face, flat, dvec3(-5.0, y, 0.8), &[cut(dvec3(7.0, y, 0.8))]);
    let grazed = at(3.0 - SLACK - 0.01);
    assert!(grazed.found(), "{grazed:?}");
    assert!((grazed.deepest - (0.2 - SLACK)).abs() < 1e-6, "{grazed:?}");
    let off = at(3.0 - SLACK + 0.01);
    assert!(!off.found(), "{off:?}");
}

/// A flat mill passing the end of a short wall, the drop leaping from
/// nothing under the tool to the wall's top as it comes within reach, is
/// found there; a hair further off, it is clear.
#[test]
fn a_flat_mill_passing_a_wall_is_found() {
    // 2 high, from X 0 to 0.2 in the plane Y = 0.
    let wall = quads(&[[
        dvec3(0.0, 0.0, 0.0),
        dvec3(0.2, 0.0, 0.0),
        dvec3(0.2, 0.0, 2.0),
        dvec3(0.0, 0.0, 2.0),
    ]]);
    let flat: Cutter = Flat::new(3.0).unwrap().into();
    let at = |y: f64| {
        checked(
            &wall,
            flat,
            dvec3(-10.0, y, 1.0),
            &[cut(dvec3(14.0, y, 1.0))],
        )
    };
    let passing = at(2.9);
    assert!(passing.found(), "{passing:?}");
    assert!(
        (passing.deepest - (1.0 - SLACK)).abs() < 1e-6,
        "{passing:?}"
    );
    assert!(!at(3.0 - SLACK + 0.01).found());
}

/// A group of faces machined with stock of its own to leave is met by the
/// tool grown by it: a move into what it was to leave is found, as deep as
/// it goes, and one just clear of it is not.
#[test]
fn the_tool_grown_by_a_groups_stock_is_held_to_it() {
    use camcraft_toolpath::cutter::surfaces::Group;
    let floor = Group::new(
        synthetic::plane(0.0, 50.0),
        Allowance::new(0.5, 0.5).unwrap(),
        true,
    );
    let part = PartSurfaces::grouped(vec![floor]);
    let ball = EffectiveTool::of(&Ball::new(3.0).unwrap().into(), Allowance::none()).unwrap();
    let seat = part.under(&ball).unwrap();
    let keep = |s| KeepOut::machined(&seat, s);
    let at = |z: f64| {
        let path = [
            Move {
                to: dvec3(-10.0, 0.0, z),
                kind: MoveKind::Linear,
                role: MoveRole::Rapid,
                feed: None,
            },
            cut(dvec3(10.0, 1.0, z)),
        ];
        incursion(&path, keep, SLACK)
    };
    let into = at(0.3);
    assert!(into.found(), "{into:?}");
    assert!((into.deepest - (0.2 - SLACK)).abs() < 1e-6, "{into:?}");
    assert!(!at(0.5 - SLACK + 1e-6).found());
}

/// An arc is held to the slack along its chords: one into the floor is
/// found, to within a 256th of the slack, and one on it is not.
#[test]
fn an_arc_into_the_floor_is_found() {
    let floor = synthetic::plane(0.0, 50.0);
    let arc = |z: f64| {
        let (from, to) = (dvec3(5.0, 0.0, z), dvec3(-5.0, 0.0, z));
        let a = camcraft_toolpath::path::toolpath::Arc::about(
            dvec3(0.0, 0.0, z),
            DVec3::Z,
            from,
            to,
            true,
            1e-9,
        )
        .unwrap();
        (
            from,
            Move {
                to,
                kind: MoveKind::Arc(a),
                role: MoveRole::Cut,
                feed: Some(1000.0),
            },
        )
    };
    for tool in cutters() {
        let (from, on) = arc(0.0);
        assert!(!checked(&floor, tool, from, &[on]).found(), "{tool:?}");
        let (from, into) = arc(-0.2);
        let found = checked(&floor, tool, from, &[into]);
        // As deep as a straight move as low, to the 256th of the slack the
        // chords are held short of it, a V-bit's tip raised more for it.
        let straight = checked(&floor, tool, from, &[cut(dvec3(-5.0, 0.0, -0.2))]);
        assert!(found.found() && straight.found(), "{tool:?}");
        let more = found.deepest - straight.deepest;
        assert!(
            (-1e-9..=1.5 * SLACK / 256.0).contains(&more),
            "{tool:?}: {found:?} against {straight:?}"
        );
    }
}

/// A ball whose rim only just reaches a face as it passes, the face under it
/// for a stretch too short to narrow, where its drop is not even found at
/// every point between two where it is, is held by how high the face can
/// hold it so far from its axis, and is clear: as on a jig's rail.
#[test]
fn a_ball_whose_rim_only_reaches_a_face_is_clear() {
    let face = TriMesh::new(
        vec![
            dvec3(216.686_115_397_126_23, 18.925_518_231_781_457, 76.2),
            dvec3(216.68, 19.05, 76.2),
            dvec3(
                216.542_239_294_704_4,
                18.955_271_687_656_005,
                76.198_435_612_054_14,
            ),
        ],
        vec![[0, 1, 2]],
    )
    .unwrap();
    let ball: Cutter = Ball::new(3.0).unwrap().into();
    let passing = checked(
        &face,
        ball,
        dvec3(216.549_877_747_872_53, 22.0, 75.984_153_777_065_12),
        &[cut(dvec3(
            217.957_463_322_115_25,
            22.0,
            76.047_767_641_435_87,
        ))],
    );
    assert!(!passing.found(), "{passing:?}");
}
