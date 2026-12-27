use camcraft_toolpath::path::toolpath::{Move, MoveKind};

use super::*;

fn params() -> FaceParams {
    FaceParams {
        area: (dvec2(0.0, 0.0), dvec2(100.0, 50.0)),
        angle: 0.0,
        stepover: 9.5,
        // To the tool's centre: its radius and 2 mm more.
        extension: 7.0,
        radius: 5.0,
        levels: LevelsAsked {
            top: 3.0,
            bottom: 0.0,
            stepdown: None,
        },
        direction: FaceDirection::BothWays,
        clockwise: true,
        held: Held::default(),
    }
}

fn cuts(path: &RatedPath) -> Vec<DVec3> {
    path.moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to)
        .collect()
}

/// Each move with where it starts, the first, which has no start, left out.
fn with_starts(path: &RatedPath) -> Vec<(DVec3, Move<Rate>)> {
    path.moves().windows(2).map(|w| (w[0].to, w[1])).collect()
}

/// Each turn: its start, its end and its arc.
fn turns(path: &RatedPath) -> Vec<(DVec3, DVec3, Arc)> {
    with_starts(path)
        .into_iter()
        .filter_map(|(from, m)| match m.kind {
            MoveKind::Arc(a) => Some((from, m.to, a)),
            MoveKind::Linear => None,
        })
        .collect()
}

/// Passes cover the area edge to edge, evenly no more than the stepover
/// apart, at the bottom alone; the first starts and the last ends the
/// extension off it, to the tool's centre, and the rest turn into each other
/// half their spacing short of that.
#[test]
fn passes_cover_the_area_and_run_off_it() {
    let (path, report) = face(&params()).unwrap();
    // 50 wide at 9.5 apart: 6 steps, 7 passes.
    assert_eq!(report.rings, 7);
    assert_eq!(report.levels, 1);
    assert_eq!(report.passes, 7);
    let moves = path.moves();
    let ys: Vec<f64> = moves.iter().map(|m| m.to.y).collect();
    assert_eq!(ys.first(), Some(&0.0));
    assert_eq!(ys.last(), Some(&50.0));
    let gap = 50.0 / 6.0;
    let short = 7.0 - gap / 2.0;
    assert_eq!(moves.first().unwrap().to.x, -7.0);
    assert_eq!(moves.last().unwrap().to.x, 107.0);
    for m in &moves[1..moves.len() - 1] {
        assert_eq!(m.to.z, 0.0);
        let off = if m.to.x < 50.0 {
            -m.to.x
        } else {
            m.to.x - 100.0
        };
        assert!((off - short).abs() < 1e-9, "{}", m.to);
    }
    // Both ways: one link in, and every turn is cut without lifting.
    assert_eq!(moves[0].role, MoveRole::Link);
    assert!(moves[1..].iter().all(|m| m.role == MoveRole::Cut));
    assert_eq!(turns(&path).len(), 6);
    let mut rows: Vec<f64> = cuts(&path).iter().map(|p| p.y).collect();
    rows.dedup();
    for w in rows.windows(2) {
        assert!(((w[1] - w[0]) - gap).abs() < 1e-9, "{w:?}");
    }
}

/// Each turn is a half circle at the cutting feed, its diameter the distance
/// between the two passes, tangent to both, bulging away from the stock: its
/// farthest point the extension off the area.
#[test]
fn a_turn_is_a_half_circle_out_to_the_extension() {
    let p = params();
    let (path, _) = face(&p).unwrap();
    let gap = 50.0 / 6.0;
    for (from, to, arc) in turns(&path) {
        assert!((arc.sweep.abs() - PI).abs() < 1e-12, "{arc:?}");
        assert_eq!(arc.axis, DVec3::Z);
        assert!((arc.centre - (from + to) / 2.0).length() < 1e-9);
        assert!((arc.radius(from) - gap / 2.0).abs() < 1e-9);
        // Both ends level along the passes: tangent to both.
        assert!((from.x - to.x).abs() < 1e-9 && (to.y - from.y).abs() > 0.0);
        let far = arc.point_at(from, to, 0.5);
        let off = if far.x < 50.0 { -far.x } else { far.x - 100.0 };
        assert!((off - p.extension).abs() < 1e-9, "{far}");
        assert!((far.y - arc.centre.y).abs() < 1e-9);
    }
    let fed = path.moves().iter().skip(1);
    assert!(fed.clone().all(|m| m.feed == Some(Rate::CUT)));
}

/// Where the extension is less than half the spacing, the passes turn on the
/// area's edge and the turn reaches half the spacing off it.
#[test]
fn a_short_extension_turns_on_the_edge() {
    let p = FaceParams {
        extension: 2.0,
        ..params()
    };
    let (path, _) = face(&p).unwrap();
    let gap = 50.0 / 6.0;
    let all = turns(&path);
    assert_eq!(all.len(), 6);
    for (from, to, arc) in all {
        for end in [from, to] {
            assert!(end.x == 0.0 || end.x == 100.0, "{end}");
        }
        let far = arc.point_at(from, to, 0.5);
        let off = if far.x < 50.0 { -far.x } else { far.x - 100.0 };
        assert!((off - gap / 2.0).abs() < 1e-9, "{far}");
    }
    let moves = path.moves();
    assert_eq!(moves.first().unwrap().to.x, -2.0);
    assert_eq!(moves.last().unwrap().to.x, 102.0);
}

/// The least distance from `q` to the cutting moves of `path`, seen from
/// above, a half circle's exactly.
fn nearest(path: &RatedPath, q: DVec2) -> f64 {
    with_starts(path)
        .into_iter()
        .filter(|(_, m)| m.role == MoveRole::Cut)
        .map(|(from, m)| {
            let (a, b) = (from.truncate(), m.to.truncate());
            match m.kind {
                MoveKind::Linear => {
                    let d = b - a;
                    let t = ((q - a).dot(d) / d.length_squared().max(1e-300)).clamp(0.0, 1.0);
                    q.distance(a + d * t)
                }
                MoveKind::Arc(arc) => {
                    let c = arc.centre.truncate();
                    let out = arc.point_at(from, m.to, 0.5).truncate() - c;
                    if (q - c).dot(out) >= 0.0 {
                        (q.distance(c) - out.length()).abs()
                    } else {
                        q.distance(a).min(q.distance(b))
                    }
                }
            }
        })
        .fold(f64::INFINITY, f64::min)
}

/// The farthest a point of `area` is from a cut of `path`, sampled every
/// half millimetre.
fn farthest_uncut(path: &RatedPath, (lo, hi): (DVec2, DVec2)) -> f64 {
    let (nx, ny) = (80u32, 50u32);
    let mut worst = 0.0f64;
    for i in 0..=nx {
        for j in 0..=ny {
            let q =
                lo + (hi - lo) * dvec2(f64::from(i) / f64::from(nx), f64::from(j) / f64::from(ny));
            worst = worst.max(nearest(path, q));
        }
    }
    worst
}

/// Every point of the area is within the tool's radius of a cut, at any
/// angle, with any extension, nought among them, and with passes as far
/// apart as the tool is wide, cut both ways and one way; no pass turns before
/// the tool's centre is off the area; and nothing goes further off it than
/// the extension, or half the spacing where that is more, a turn needing that
/// much room. The same on areas padded unequally, held back on one side.
#[test]
fn every_point_is_cut_at_any_angle() {
    let footprint = (dvec2(0.0, 0.0), dvec2(40.0, 25.0));
    let padded = |offset: f64, padding: Padding| faced_area(footprint, offset, &padding).unwrap();
    let areas = [
        footprint,
        padded(
            0.0,
            Padding {
                right: 10.0,
                front: -5.0,
                ..Padding::default()
            },
        ),
        padded(
            2.0,
            Padding {
                left: -8.0,
                back: 6.0,
                ..Padding::default()
            },
        ),
    ];
    let mut missed = Vec::new();
    for area in areas {
        let (lo, hi) = area;
        for angle in [0.0, 20.0, 45.0, 70.0, 90.0, 135.0] {
            for stepover in [6.0, 9.0, 10.0] {
                for extension in [0.0, 2.5, 5.05, 10.0] {
                    let p = FaceParams {
                        area,
                        angle: f64::to_radians(angle),
                        stepover,
                        extension,
                        ..params()
                    };
                    let (path, report) = face(&p).unwrap();
                    let one_way = FaceParams {
                        direction: FaceDirection::Climb,
                        ..p
                    };
                    let say =
                        format!("{area:?} {angle}° stepover {stepover} extension {extension}");
                    let spacing = {
                        let (_, v) = frame(p.angle);
                        let across =
                            [lo, hi, dvec2(lo.x, hi.y), dvec2(hi.x, lo.y)].map(|c| c.dot(v));
                        let most = across.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                        let least = across.iter().copied().fold(f64::INFINITY, f64::min);
                        let gaps = u32::try_from(report.rings - 1).unwrap();
                        (most - least) / f64::from(gaps)
                    };
                    let room = extension.max(spacing / 2.0);
                    for (how, path) in [
                        ("both ways", &path),
                        ("one way", &face(&one_way).unwrap().0),
                    ] {
                        let worst = farthest_uncut(path, area);
                        if worst > p.radius + 1e-9 {
                            missed.push(format!("{say} {how}: {worst:.3} from a cut"));
                        }
                        let farthest = farthest_off(path, area);
                        assert!(farthest <= room + 1e-6, "{say} {how}: {farthest:.3} off");
                    }
                    for (from, to, _) in turns(&path) {
                        for end in [from, to] {
                            let inside = end.x > lo.x + 1e-9
                                && end.x < hi.x - 1e-9
                                && end.y > lo.y + 1e-9
                                && end.y < hi.y - 1e-9;
                            assert!(!inside, "{angle}° {stepover} {extension}: turns at {end}");
                        }
                    }
                }
            }
        }
    }
    assert!(
        missed.is_empty(),
        "points left uncut:\n{}",
        missed.join("\n")
    );
}

/// The stock left by `path`, a block 3 mm over the faced level standing well
/// past `area` all round, cut by a flat of radius `r`: each pass the linker
/// would bring the tool to is come down onto from above, so only the cutting
/// moves cut.
fn cut_stock(path: &RatedPath, (lo, hi): (DVec2, DVec2), r: f64) -> camcraft_sim::stock::Stock {
    use camcraft_job::tool_shape::Flat;
    use camcraft_sim::stock::{MoveClass, SimMove, Stock};
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    use camcraft_toolpath::path::simadapt::sim_move;
    let margin = DVec2::splat(3.0 * r + 12.0);
    let mut stock = Stock::block(lo - margin, hi + margin, 3.0, -5.0, 0.2).unwrap();
    let above = |p: DVec3| SimMove {
        to: dvec3(p.x, p.y, 20.0),
        class: MoveClass::Rapid,
        arc: None,
    };
    let mut moves = Vec::new();
    let mut here: Option<DVec3> = None;
    for m in path.moves() {
        if m.role == MoveRole::Link {
            moves.extend(here.map(above));
            moves.push(above(m.to));
            moves.push(SimMove {
                to: m.to,
                class: MoveClass::MayCut,
                arc: None,
            });
        } else {
            moves.push(sim_move(m));
        }
        here = Some(m.to);
    }
    let tool = EffectiveTool::new(&Flat::new(r).unwrap(), Allowance::none()).unwrap();
    stock.apply(&moves, &tool);
    stock
}

/// Cut from simulated stock, nothing of the faced area is left standing above
/// the faced level, at any angle, with no extension, a short one or one that
/// clears the tool, cut both ways and one way, on areas padded unequally too:
/// every column of the stock more than a cell inside the area is down to the
/// level.
#[test]
fn nothing_of_the_area_is_left_standing() {
    let footprint = (dvec2(0.0, 0.0), dvec2(40.0, 25.0));
    let padded = faced_area(
        footprint,
        2.0,
        &Padding {
            left: -8.0,
            back: 6.0,
            ..Padding::default()
        },
    )
    .unwrap();
    let mut left = Vec::new();
    for area in [footprint, padded] {
        let (lo, hi) = area;
        for angle in [0.0, 20.0, 30.0, 45.0, 70.0, 90.0, 135.0] {
            // Passes the whole tool's width apart leave a line of no width
            // between them, which a column standing on it reads either way:
            // the widest here is a little less.
            for stepover in [6.0, 9.0, 9.9] {
                for extension in [0.0, 1.0, 2.5, 5.05] {
                    for direction in [FaceDirection::BothWays, FaceDirection::Climb] {
                        let p = FaceParams {
                            area,
                            angle: f64::to_radians(angle),
                            stepover,
                            extension,
                            direction,
                            ..params()
                        };
                        let stock = cut_stock(&face(&p).unwrap().0, area, p.radius);
                        let field = stock.top();
                        let inside = DVec2::splat(field.pitch());
                        let (mut columns, mut tallest) = (0u32, 0.0f64);
                        for iy in 0..field.ny() {
                            for ix in 0..field.nx() {
                                let (Some(q), Some(h)) =
                                    (field.position(ix, iy), field.get(ix, iy))
                                else {
                                    continue;
                                };
                                let within =
                                    q.cmpgt(lo + inside).all() && q.cmplt(hi - inside).all();
                                if within && h > 1e-3 {
                                    columns += 1;
                                    tallest = tallest.max(h);
                                }
                            }
                        }
                        if columns > 0 {
                            left.push(format!(
                                "{area:?} {angle}° stepover {stepover} extension {extension} \
                                 {direction:?}: {columns} column(s) left, up to {tallest:.3} mm"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(left.is_empty(), "left standing:\n{}", left.join("\n"));
}

/// The held sides of `area` as segments of its edge, with the way out of it.
fn held_edges(held: Held, (lo, hi): (DVec2, DVec2)) -> Vec<(DVec2, DVec2, DVec2)> {
    [
        (
            held.left,
            dvec2(lo.x, lo.y),
            dvec2(lo.x, hi.y),
            dvec2(-1.0, 0.0),
        ),
        (
            held.right,
            dvec2(hi.x, lo.y),
            dvec2(hi.x, hi.y),
            dvec2(1.0, 0.0),
        ),
        (
            held.front,
            dvec2(lo.x, lo.y),
            dvec2(hi.x, lo.y),
            dvec2(0.0, -1.0),
        ),
        (
            held.back,
            dvec2(lo.x, hi.y),
            dvec2(hi.x, hi.y),
            dvec2(0.0, 1.0),
        ),
    ]
    .into_iter()
    .filter(|e| e.0)
    .map(|(_, a, b, out)| (a, b, out))
    .collect()
}

/// Whether `q`, in `area`, is in the fillet of the tool's radius `r` left in a
/// corner between two held sides.
fn in_a_held_corner(q: DVec2, held: Held, (lo, hi): (DVec2, DVec2), r: f64) -> bool {
    [
        (
            held.left && held.front,
            dvec2(lo.x + r, lo.y + r),
            -1.0,
            -1.0,
        ),
        (
            held.right && held.front,
            dvec2(hi.x - r, lo.y + r),
            1.0,
            -1.0,
        ),
        (held.right && held.back, dvec2(hi.x - r, hi.y - r), 1.0, 1.0),
        (held.left && held.back, dvec2(lo.x + r, hi.y - r), -1.0, 1.0),
    ]
    .into_iter()
    .any(|(both, c, sx, sy)| {
        both && (q.x - c.x) * sx > 0.0 && (q.y - c.y) * sy > 0.0 && q.distance(c) > r - 1e-9
    })
}

/// With sides held, every point of the area is within the tool's radius of a
/// cut but those in the fillet a corner between two held sides keeps, and no
/// point past a held side is: the cutter goes to its edge and no further, at
/// any angle, with any stepover up to the tool's width and either extension.
#[test]
fn a_held_side_is_cut_to_its_edge_and_no_further() {
    let area = (dvec2(0.0, 0.0), dvec2(40.0, 25.0));
    let r = 5.0;
    let none = Held::default();
    let cases = [
        Held {
            front: true,
            ..none
        },
        Held {
            left: true,
            right: true,
            ..none
        },
        Held {
            left: true,
            front: true,
            ..none
        },
        Held {
            left: true,
            right: true,
            front: true,
            back: true,
        },
    ];
    let mut wrong = Vec::new();
    for held in cases {
        for angle in [0.0, 30.0, 45.0, 90.0, 120.0] {
            for stepover in [6.0, 9.0, 10.0] {
                for extension in [2.5, 5.05] {
                    for direction in [FaceDirection::BothWays, FaceDirection::Climb] {
                        let p = FaceParams {
                            area,
                            angle: f64::to_radians(angle),
                            stepover,
                            extension,
                            held,
                            direction,
                            ..params()
                        };
                        let (path, _) = face(&p).unwrap();
                        let say = format!("{held:?} {angle}° {stepover} {extension} {direction:?}");
                        // Every point of the area cut, but a held corner's fillet.
                        let (lo, hi) = area;
                        let mut uncut = 0.0f64;
                        for i in 0..=80 {
                            for j in 0..=50 {
                                let q = lo
                                    + (hi - lo) * dvec2(f64::from(i) / 80.0, f64::from(j) / 50.0);
                                if !in_a_held_corner(q, held, area, r) {
                                    uncut = uncut.max(nearest(&path, q));
                                }
                            }
                        }
                        if uncut > r + 1e-9 {
                            wrong.push(format!("{say}: a point {uncut:.3} from a cut"));
                        }
                        // Nothing past a held side: the stock there, from its
                        // edge out three radii, all along it and three radii
                        // past each end.
                        for (a, b, out) in held_edges(held, area) {
                            let along = (b - a).normalize();
                            let mut closest = f64::INFINITY;
                            for i in 0..=100 {
                                for j in 1..=15 {
                                    let s =
                                        -3.0 * r + (a.distance(b) + 6.0 * r) * f64::from(i) / 100.0;
                                    let q = a + along * s + out * (0.2 * f64::from(j));
                                    closest = closest.min(nearest(&path, q));
                                }
                            }
                            if closest < r - 1e-9 {
                                wrong.push(format!(
                                    "{say}: cuts {:.3} past a held side",
                                    r - closest
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Held on one side, a level starts off the stock past a free side, whichever
/// way it would otherwise have started; held all round, it starts where it
/// must, on a held side, for the linker to ramp into.
#[test]
fn a_level_starts_off_the_stock_where_it_can() {
    let none = Held::default();
    for (angle, held) in [
        (0.0, Held { left: true, ..none }),
        (
            0.0,
            Held {
                right: true,
                ..none
            },
        ),
        (
            30.0,
            Held {
                front: true,
                ..none
            },
        ),
        (30.0, Held { back: true, ..none }),
    ] {
        let mut p = FaceParams {
            angle: f64::to_radians(angle),
            held,
            ..params()
        };
        p.levels.stepdown = Some(1.0);
        let (path, _) = face(&p).unwrap();
        let (lo, hi) = p.area;
        let starts: Vec<DVec3> = path
            .pass_list()
            .map(|pass| pass.join_moves.last().unwrap().to)
            .collect();
        // Each level's first pass, and every side's own cut, starts off the
        // area past a free side.
        for s in starts {
            let off = s.x < lo.x || s.x > hi.x || s.y < lo.y || s.y > hi.y;
            assert!(off, "{angle}° {held:?}: starts at {s}, on the stock");
        }
    }
    let all = Held {
        left: true,
        right: true,
        front: true,
        back: true,
    };
    let p = FaceParams {
        held: all,
        ..params()
    };
    let (path, _) = face(&p).unwrap();
    let first = path.moves().first().unwrap().to;
    assert!(first.x >= 5.0 - 1e-9 && first.y >= 5.0 - 1e-9, "{first}");
}

/// Two held sides nearer than the tool is wide are refused, saying which.
#[test]
fn held_sides_nearer_than_the_tool_are_refused() {
    let p = FaceParams {
        area: (dvec2(0.0, 0.0), dvec2(100.0, 9.0)),
        held: Held {
            front: true,
            back: true,
            ..Held::default()
        },
        ..params()
    };
    let refused = face(&p).unwrap_err().to_string();
    assert!(
        refused.contains("front") && refused.contains("back"),
        "{refused}"
    );
    // One held side less than a radius from the free side across from it:
    // one pass, a radius in from the held side, covers all between.
    let p = FaceParams {
        area: (dvec2(0.0, 0.0), dvec2(100.0, 4.0)),
        held: Held {
            back: true,
            ..Held::default()
        },
        ..p
    };
    let (path, report) = face(&p).unwrap();
    assert_eq!(report.rings, 1);
    assert!(path.moves().iter().all(|m| (m.to.y - -1.0).abs() < 1e-9));
}

/// The area faced is the footprint grown by the stock offset all round and by
/// each side's padding on that side, held back where it is negative; padding
/// that leaves nothing across X or Y is refused, naming the axis and its sides.
#[test]
fn padding_grows_each_side_on_its_own() {
    let footprint = (dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    let padding = Padding {
        left: 0.0,
        right: 10.0,
        front: -5.0,
        back: 2.5,
    };
    let (lo, hi) = faced_area(footprint, 1.0, &padding).unwrap();
    assert_eq!(lo, dvec2(-1.0, 4.0));
    assert_eq!(hi, dvec2(111.0, 53.5));
    assert_eq!(
        faced_area(footprint, 0.0, &Padding::default()).unwrap(),
        footprint
    );
    let held_back = Padding {
        front: -30.0,
        back: -20.0,
        ..Padding::default()
    };
    let refused = faced_area(footprint, 0.0, &held_back)
        .unwrap_err()
        .to_string();
    for word in ["front", "back", "-30", "-20", "across Y"] {
        assert!(refused.contains(word), "{refused}");
    }
    let held_back = Padding {
        left: -60.0,
        right: -41.0,
        ..Padding::default()
    };
    let refused = faced_area(footprint, 0.5, &held_back)
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("left") && refused.contains("across X"),
        "{refused}"
    );
}

/// Multiple depths are evenly spaced down to the bottom, each level starting
/// where the one above finished; with none, the bottom alone; with the
/// bottom not below the top, nothing, and said.
#[test]
fn levels_step_down_to_the_bottom() {
    let mut p = params();
    p.levels.stepdown = Some(1.0);
    let (path, report) = face(&p).unwrap();
    assert_eq!(report.levels, 3);
    let moves = path.moves();
    let links: Vec<&DVec3> = moves
        .iter()
        .filter(|m| m.role == MoveRole::Link)
        .map(|m| &m.to)
        .collect();
    assert_eq!(links.len(), 3);
    assert_eq!(links[0].z, 2.0);
    assert_eq!(links[2].z, 0.0);
    // The second level starts on the side the first ended on.
    assert_eq!(links[1].y, 50.0);

    p.levels.bottom = 3.0;
    let (path, report) = face(&p).unwrap();
    assert!(path.moves().is_empty());
    assert_eq!(report.too_shallow, 1);
}

/// Climb and conventional cut every pass the same way, each the opposite of
/// the other, the linker bringing the tool back between; climb with a
/// clockwise spindle keeps the uncut side on the right.
#[test]
fn one_way_passes_all_go_the_same_way() {
    for (direction, clockwise, way) in [
        (FaceDirection::Climb, true, -1.0),
        (FaceDirection::Conventional, true, 1.0),
        (FaceDirection::Climb, false, 1.0),
    ] {
        let p = FaceParams {
            direction,
            clockwise,
            ..params()
        };
        let (path, _) = face(&p).unwrap();
        let moves = path.moves();
        assert_eq!(moves.iter().filter(|m| m.role == MoveRole::Link).count(), 7);
        assert!(turns(&path).is_empty());
        for pair in moves.chunks(2) {
            assert_eq!(pair[0].role, MoveRole::Link);
            let dx = pair[1].to.x - pair[0].to.x;
            assert_eq!(dx.signum(), way, "{direction:?} {clockwise}");
            // Each runs the full extension off the area at both ends.
            for m in pair {
                assert!(m.to.x == -7.0 || m.to.x == 107.0, "{}", m.to);
            }
        }
    }
}

/// How far `q` is off `area`, along X or Y, whichever is more: nought or less
/// on it.
fn off((lo, hi): (DVec2, DVec2), q: DVec2) -> f64 {
    (lo.x - q.x).max(q.x - hi.x).max(lo.y - q.y).max(q.y - hi.y)
}

/// The farthest the cutting moves of `path` take the tool's centre off
/// `area`, arcs sampled finely.
fn farthest_off(path: &RatedPath, area: (DVec2, DVec2)) -> f64 {
    with_starts(path)
        .into_iter()
        .filter(|(_, m)| m.role == MoveRole::Cut)
        .flat_map(|(from, m)| {
            (0..=64).map(move |k| match m.kind {
                MoveKind::Linear => from.lerp(m.to, f64::from(k) / 64.0),
                MoveKind::Arc(arc) => arc.point_at(from, m.to, f64::from(k) / 64.0),
            })
        })
        .map(|q| off(area, q.truncate()))
        .fold(f64::NEG_INFINITY, f64::max)
}

/// At an angle, the tool comes and goes the extension off the area, clear of
/// it; the turns take the tool's centre off the area and no further off it
/// than the extension, the passes ending where each is done and the turn
/// running along the extension between them; and the passes reach its far
/// corners.
#[test]
fn angled_passes_run_off_the_area() {
    let p = FaceParams {
        angle: 30f64.to_radians(),
        ..params()
    };
    let (path, _) = face(&p).unwrap();
    let (lo, hi) = (dvec2(-5.0, -5.0), dvec2(105.0, 55.0));
    let inside = |q: DVec3| q.x > lo.x && q.x < hi.x && q.y > lo.y && q.y < hi.y;
    let moves = path.moves();
    for m in [moves.first().unwrap(), moves.last().unwrap()] {
        assert!(!inside(m.to), "{} is on the stock", m.to);
    }
    let on = |q: DVec3| q.x > 0.0 && q.x < 100.0 && q.y > 0.0 && q.y < 50.0;
    let all = turns(&path);
    assert!(!all.is_empty());
    for (from, to, arc) in all {
        let far = arc.point_at(from, to, 0.5);
        assert!(!on(far), "{far} turns on the stock");
    }
    let farthest = farthest_off(&path, p.area);
    assert!((farthest - p.extension).abs() < 1e-6, "{farthest}");
    let (_, v) = frame(p.angle);
    let across: Vec<f64> = cuts(&path).iter().map(|q| q.truncate().dot(v)).collect();
    let most = across.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let least = across.iter().copied().fold(f64::INFINITY, f64::min);
    let far = [
        dvec2(0.0, 0.0),
        dvec2(100.0, 0.0),
        dvec2(100.0, 50.0),
        dvec2(0.0, 50.0),
    ]
    .map(|c| c.dot(v));
    let (want_lo, want_hi) = (
        far.iter().copied().fold(f64::INFINITY, f64::min),
        far.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    assert!((most - want_hi).abs() < 1e-9 && (least - want_lo).abs() < 1e-9);
}

/// A pass extension below zero, or no area, is refused or faces nothing.
#[test]
fn a_bad_extension_is_refused() {
    let p = FaceParams {
        extension: -1.0,
        ..params()
    };
    assert!(face(&p).is_err());
    let p = FaceParams {
        area: (dvec2(0.0, 0.0), dvec2(0.0, 10.0)),
        ..params()
    };
    assert!(face(&p).unwrap().0.moves().is_empty());
}

/// Each pass says what it is: open, at its level, and cut one way, with the
/// side not yet cut on the hand climbing with a clockwise spindle has it.
#[test]
fn a_pass_says_its_level_and_side() {
    for (direction, clockwise, hand) in [
        (FaceDirection::Climb, true, Some(Hand::Right)),
        (FaceDirection::Conventional, true, Some(Hand::Left)),
        (FaceDirection::Climb, false, Some(Hand::Left)),
        (FaceDirection::BothWays, true, None),
    ] {
        let p = FaceParams {
            direction,
            clockwise,
            ..params()
        };
        let (path, _) = face(&p).unwrap();
        assert!(path.pass_list().count() > 0);
        for pass in path.pass_list() {
            let z = pass.join_moves.first().unwrap().to.z;
            let told = Facts {
                closed: Some(false),
                lay: Some(Lay::AtLevel(z)),
                hand,
                target: None,
                starts_clear: None,
                held_to_way: None,
                hop_onto: None,
            };
            assert_eq!(pass.facts, told, "{direction:?} {clockwise}");
        }
    }
}
