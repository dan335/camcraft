//! A level move told with fewer drops held to the one it was, every place of
//! it a drop: the same bits, on real parts, for every shape of cutter.

use super::*;
use crate::cutter::allowance::{Allowance, Grown};
use crate::cutter::dropcutter::as_it_was::ball_as_it_was;
use camcraft_geom::mesh::TriMesh;
use camcraft_job::tool_shape::{Ball, Bullnose, Cone, Cutter, Flat};
use rayon::prelude::*;

/// [`entry_with`] as it was: every triangle dropped onto at the move's start,
/// and every halving a drop.
fn entry_as_it_was(
    faces: &[Faces<'_>],
    (a, b): (DVec3, DVec3),
    hair: f64,
    scratch: &mut Vec<u32>,
) -> First {
    let mut found = Found::default();
    let mut first: Option<(f64, Vec<(usize, u32)>)> = None;
    let flat = (a.truncate(), b.truncate());
    let lowest = a.z.min(b.z);
    for (face, f) in faces.iter().enumerate() {
        let lift = f.tool.above_contact() - f.lower;
        let r = f.tool.max_radius();
        let reach = r + ROUNDING;
        f.cutter
            .candidates_along(flat, reach, lowest - lift - ROUNDING, scratch);
        for &i in scratch.iter() {
            let Some(tri) = f.cutter.triangle(i) else {
                continue;
            };
            let g = |t: f64| {
                let p = a.lerp(b, t);
                f.tool
                    .drop_triangle(p.x, p.y, &tri)
                    .map_or(f64::NEG_INFINITY, |z| z - f.lower - p.z)
            };
            // In at the start: inside the triangle's reach and below where it
            // would rest on it. Only touching it with its side there, at the
            // edge of its reach, it goes in, if anywhere, at once.
            let g0 = g(0.0);
            found.tests += 1;
            if g0 > hair {
                if nearest((flat.0, flat.0), &tri, reach).is_some_and(|(_, d)| d < r - ROUNDING) {
                    return First::StartsIn { face, triangle: i };
                }
                enter(&mut first, 0.0, (face, i));
                continue;
            }
            let hi = first.as_ref().map_or(1.0, |(t, _)| (t + TIE).min(1.0));
            if hi <= 0.0 {
                continue;
            }
            let end = a.lerp(b, hi);
            let low = a.z.min(end.z);
            let top = tri[0].z.max(tri[1].z).max(tri[2].z);
            if top + lift - low <= hair {
                continue;
            }
            let Some((near, apart)) = nearest((flat.0, end.truncate()), &tri, reach) else {
                continue;
            };
            let rim_of = |apart: f64, low: f64| top + lift - rise(&f.tool, apart, r) - low;
            if rim_of(apart, low) <= hair {
                continue;
            }
            let rim = |s0: f64, s1: f64| {
                let (p, q) = (a.lerp(b, s0 * hi), a.lerp(b, s1 * hi));
                nearest((p.truncate(), q.truncate()), &tri, reach)
                    .map_or(f64::NEG_INFINITY, |(_, apart)| rim_of(apart, p.z.min(q.z)))
            };
            let gs = |s: f64| g(s * hi);
            let Some((_, s1)) = greatest((&gs, &rim), (near, hair), true, &mut found) else {
                continue;
            };
            // Not in at the start, in at `s1`: in between, where it is in is
            // an interval reaching `s1`, so its near end is where a halving
            // closes on.
            let (mut lo, mut up) = (0.0, s1);
            for _ in 0..HALVES {
                let m = 0.5 * (lo + up);
                if m <= lo || m >= up {
                    break;
                }
                found.tests += 1;
                if gs(m) > hair {
                    up = m;
                } else {
                    lo = m;
                }
            }
            enter(&mut first, lo * hi, (face, i));
        }
    }
    match first {
        Some((t, by)) => First::At { t, by },
        None => First::Never,
    }
}

/// [`first_entry`] as it was.
pub(crate) fn first_as_it_was(faces: &[Faces<'_>], m: (DVec3, DVec3)) -> First {
    entry_as_it_was(faces, m, ABOVE, &mut Vec::new())
}

/// The path of a part of the fixtures.
fn at(name: &str) -> String {
    format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// The bowl, the dish and a part of pockets, bosses and walls.
pub(crate) fn parts() -> Vec<(&'static str, TriMesh)> {
    let step = |name: &str| {
        camcraft_import::step::load_step(at(name), 0.0175)
            .unwrap()
            .0
            .mesh()
            .clone()
    };
    let mut parts = vec![
        ("bowl", step("step/bowl_01.step")),
        ("ops-3d", step("step/ops_3d.step")),
    ];
    parts.extend(dish());
    parts
}

/// The dish alone, for the runs made every day.
pub(crate) fn dish() -> Vec<(&'static str, TriMesh)> {
    let mm = camcraft_import::stl::Units::Millimetres;
    let (mesh, _) = camcraft_import::stl::load_stl(at("stl/dish.stl"), mm).unwrap();
    vec![("dish", mesh)]
}

/// Every shape of cutter offered, as it is, grown by stock to leave and
/// shrunk: a cone grown is three.
fn tools() -> Vec<EffectiveTool> {
    let cutters: [Cutter; 6] = [
        Flat::new(3.0).unwrap().into(),
        Ball::new(3.0).unwrap().into(),
        Bullnose::new(3.0, 1.0).unwrap().into(),
        Cone::new(4.0, 0.0, 30f64.to_radians()).unwrap().into(),
        Cone::new(4.0, 0.5, 45f64.to_radians()).unwrap().into(),
        Cone::new(2.0, 0.1, 3f64.to_radians()).unwrap().into(),
    ];
    let mut out = Vec::new();
    for c in &cutters {
        for by in [0.0, 0.3, -0.05] {
            let stock = Allowance::isotropic(by).unwrap();
            if let Ok(g) = Grown::of(c, stock) {
                out.extend(g.pieces().iter().copied());
            }
        }
    }
    assert!(out.len() >= 18, "{}", out.len());
    out
}

/// Those of them whose drops are told from others: the balls ([`Zones`]).
fn balls() -> Vec<EffectiveTool> {
    let flat = [DVec3::ZERO, DVec3::X, DVec3::Y];
    let balls: Vec<_> = tools()
        .into_iter()
        .filter(|t| t.ball_over(&flat).is_some())
        .collect();
    assert!(balls.len() >= 3, "{}", balls.len());
    balls
}

/// A run of numbers from nought to one, always the same.
struct Run(u64);
impl Run {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        f64::from(u32::try_from(self.0 >> 32).unwrap()) / f64::from(u32::MAX)
    }
}

/// `count` moves over `cutter`'s part for `tool`: along a lattice's sides and
/// across its cells and at any angle, from a thirtieth of its size down; at a
/// height between the lowest and the highest the part stands, at the height
/// of the drop at the start, or climbing or falling.
fn moves(
    cutter: &DropCutter<'_>,
    tool: &EffectiveTool,
    seed: u64,
    count: usize,
) -> Vec<(DVec3, DVec3)> {
    let on = cutter.mesh().bounds().unwrap();
    let mut run = Run(seed);
    let size = on.max - on.min;
    (0..count)
        .map(|k| {
            let at = DVec2::new(
                on.min.x + size.x * run.next(),
                on.min.y + size.y * run.next(),
            );
            let long = [0.2, 0.4, 0.8, 1.6, 0.03 * size.x][k % 5];
            let turn = if k % 3 == 0 {
                std::f64::consts::TAU * run.next()
            } else {
                (8.0 * run.next()).floor() * std::f64::consts::FRAC_PI_4
            };
            let to = at + long * DVec2::from_angle(turn);
            let drop = cutter.drop_at(tool, at.x, at.y);
            let between = on.min.z + size.z * run.next();
            let z = if k % 4 == 0 {
                drop.unwrap_or(between)
            } else {
                between
            };
            let climb = if k % 7 == 0 {
                long * (run.next() - 0.5)
            } else {
                0.0
            };
            (at.extend(z), to.extend(z + climb))
        })
        .collect()
}

/// Every triangle a move of `faces` might go into, its drop less the tip's
/// height along the move, as [`entry_with`] asks it.
fn each_triangle(
    f: &Faces<'_>,
    (a, b): (DVec3, DVec3),
    mut told: impl FnMut(&dyn Fn(f64) -> f64, &[DVec3; 3]),
) {
    let mut scratch = Vec::new();
    f.cutter.candidates_along(
        (a.truncate(), b.truncate()),
        f.tool.max_radius() + ROUNDING,
        a.z.min(b.z) - f.tool.above_contact() - ROUNDING,
        &mut scratch,
    );
    for &i in &scratch {
        let tri = f.cutter.triangle(i).unwrap();
        let g = |t: f64| {
            let p = a.lerp(b, t);
            f.tool
                .drop_triangle(p.x, p.y, &tri)
                .map_or(f64::NEG_INFINITY, |z| z - f.lower - p.z)
        };
        told(&g, &tri);
    }
}

/// How many moves a tool makes over each part.
const MOVES: usize = 4000;
/// How many it makes in the runs made every day, over the dish alone.
const FEW: usize = 60;

/// Each move says what it said when each of its places was a drop, to the
/// last bit, and by the same triangles in the same order.
fn a_move_says_what_it_said_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let faces = [Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            }];
            let asked = moves(&cutter, &tool, 0x9e37_79b9 + n as u64, count);
            let entered: usize = asked
                .par_iter()
                .map(|&m| {
                    let new = entry_with(&faces, m, ABOVE, &mut Vec::new());
                    let old = entry_as_it_was(&faces, m, ABOVE, &mut Vec::new());
                    let bits = |f: &First| match f {
                        First::At { t, .. } => Some(t.to_bits()),
                        _ => None,
                    };
                    assert!(
                        new == old && bits(&new) == bits(&old),
                        "{name} {tool:?} {m:?}: {new:?}, was {old:?}"
                    );
                    usize::from(matches!(new, First::At { .. }))
                })
                .sum();
            assert!(entered > count / 100, "{name} {tool:?}: {entered} went in");
        }
    }
}

/// [`a_move_says_what_it_said_over`], over the dish.
#[test]
fn a_move_says_what_it_said() {
    a_move_says_what_it_said_over(dish(), FEW);
}

/// [`a_move_says_what_it_said_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_move_says_what_it_said_everywhere() {
    a_move_says_what_it_said_over(parts(), MOVES);
}

/// Every halving told without a drop is what a drop there says.
fn no_place_is_told_wrong_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    let (mut told, mut dropped, mut wrong) = (0u64, 0u64, 0u64);
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in balls().into_iter().enumerate() {
            let f = Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            };
            let asked = moves(&cutter, &tool, 0x51ed_270b + n as u64, count);
            let counted = asked
                .par_iter()
                .map(|&(a, b)| {
                    let mut c = (0u64, 0u64, 0u64);
                    let place = ROUNDING_PLACE / a.truncate().distance(b.truncate());
                    each_triangle(&f, (a, b), |g, tri| {
                        let g0 = g(0.0);
                        let Some(s1) = [1.0, 0.5, 0.25, 0.75].into_iter().find(|&s| g(s) > ABOVE)
                        else {
                            return;
                        };
                        if g0 > ABOVE {
                            return;
                        }
                        let Some(zones) = Zones::new(tool.max_radius(), tri, (a, b)) else {
                            return;
                        };
                        let (out, inside) = known(&g, (g0, s1), (ABOVE, place), &zones);
                        let (mut lo, mut up) = (0.0, s1);
                        for _ in 0..HALVES {
                            let m = 0.5 * (lo + up);
                            if m <= lo || m >= up {
                                break;
                            }
                            let is_in = g(m) > ABOVE;
                            if (m <= out && zones.at(m) != Zone::Edge) || m >= inside {
                                c.0 += 1;
                                c.2 += u64::from(is_in != (m >= inside));
                            } else {
                                c.1 += 1;
                            }
                            if is_in { up = m } else { lo = m }
                        }
                    });
                    c
                })
                .reduce(|| (0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
            assert_eq!(counted.2, 0, "{name} {tool:?}: {counted:?}");
            told += counted.0;
            dropped += counted.1;
            wrong += counted.2;
        }
    }
    println!("{told} places told, {dropped} dropped at, {wrong} told wrong");
    // Of random moves most go in where the height leaps, at the edge of the
    // tool's reach, and nothing is told there.
    assert!(told > dropped / 10, "{told} told, {dropped} dropped at");
}

/// [`no_place_is_told_wrong_over`], over the dish.
#[test]
fn no_place_is_told_wrong() {
    no_place_is_told_wrong_over(dish(), FEW);
}

/// [`no_place_is_told_wrong_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn no_place_is_told_wrong_everywhere() {
    no_place_is_told_wrong_over(parts(), MOVES);
}

/// A triangle's drop is concave along a move, to rounding: never under the
/// line between two others, nor over it past them. At places taken at random
/// only, which is no proof of it for a tool with a sharp tip or rim: a drop
/// takes a point just outside a triangle for one on it, which lifts such a
/// tool by more than this allows, and random places hardly ever fall there
/// ([`Zones`]). So only a ball is told by the line, and what holds a ball to
/// it along walls is [`the_margin_holds_over`].
fn the_lines_bound_the_drops_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    let mut worst = 0.0f64;
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let f = Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            };
            let asked = moves(&cutter, &tool, 0x2545_f491 + n as u64, count);
            let off = asked
                .par_iter()
                .enumerate()
                .map(|(k, &(a, b))| {
                    let mut run = Run(1 + k as u64);
                    for _ in 0..8 {
                        run.next();
                    }
                    let mut t = [run.next(), run.next(), run.next()];
                    t.sort_by(f64::total_cmp);
                    let mut worst = 0.0f64;
                    each_triangle(&f, (a, b), |g, _| {
                        let v = t.map(g);
                        if v.iter().all(|v| v.is_finite()) && t[0] < t[1] && t[1] < t[2] {
                            let u = (t[1] - t[0]) / (t[2] - t[0]);
                            worst = worst.max(v[0] + (v[2] - v[0]) * u - v[1]);
                        }
                    });
                    worst
                })
                .reduce(|| 0.0, f64::max);
            println!("{name} {tool:?}: {off:e}");
            worst = worst.max(off);
        }
    }
    println!("worst {worst:e} mm");
    assert!(worst < SURE / 10.0, "{worst:e}");
}

/// [`the_lines_bound_the_drops_over`], over the dish.
#[test]
fn the_lines_bound_the_drops() {
    the_lines_bound_the_drops_over(dish(), FEW);
}

/// [`the_lines_bound_the_drops_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_lines_bound_the_drops_everywhere() {
    the_lines_bound_the_drops_over(parts(), MOVES);
}

/// The bound a triangle's box gives is over its drop, everywhere in the box
/// of places it is asked for, and out of reach only where the drop is.
fn a_box_bounds_the_drop_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let f = Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            };
            moves(&cutter, &tool, 0x0dd_ba11 + n as u64, count)
                .par_iter()
                .for_each(|&(a, b)| {
                    let level = (a, b.truncate().extend(a.z));
                    let (p, q) = (a.truncate(), b.truncate());
                    each_triangle(&f, level, |g, tri| {
                        let most = ceiling(&tool, (p.min(q), p.max(q)), tri);
                        for t in [0.0, 0.3, 0.5, 1.0] {
                            let v = g(t) + a.z;
                            assert!(
                                v == f64::NEG_INFINITY || most.is_some_and(|m| m > v),
                                "{name} {tool:?} {level:?}: {v} over {most:?}"
                            );
                        }
                    });
                });
        }
    }
}

/// [`a_box_bounds_the_drop_over`], over the dish.
#[test]
fn a_box_bounds_the_drop() {
    a_box_bounds_the_drop_over(dish(), FEW);
}

/// [`a_box_bounds_the_drop_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_box_bounds_the_drop_everywhere() {
    a_box_bounds_the_drop_over(parts(), MOVES);
}

/// A drop, and what holds the tool there, are what they were when every
/// triangle under it was dropped onto, to the last bit.
fn a_drop_says_what_it_said_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let asked = moves(&cutter, &tool, 0x1234_5678 + n as u64, 4 * count);
            let held: usize = asked
                .par_iter()
                .map(|&(p, _)| {
                    let mut scratch = Vec::new();
                    let (mut new, mut old) = (Vec::new(), Vec::new());
                    let at = (p.x, p.y);
                    let bits = |z: Option<f64>| z.map(f64::to_bits);
                    let z = cutter.drop_at_in(&tool, p.x, p.y, &mut scratch);
                    let was = cutter.drop_as_it_was(&tool, at, &mut scratch, None);
                    assert_eq!(bits(z), bits(was), "{name} {tool:?} {p}");
                    let z = cutter.rest_on_in(&tool, at, &mut scratch, &mut new);
                    let was = cutter.drop_as_it_was(&tool, at, &mut scratch, Some(&mut old));
                    assert_eq!((bits(z), &new), (bits(was), &old), "{name} {tool:?} {p}");
                    usize::from(z.is_some())
                })
                .sum();
            assert!(held > count / 10, "{name} {tool:?}: {held}");
        }
    }
}

/// [`a_drop_says_what_it_said_over`], over the dish.
#[test]
fn a_drop_says_what_it_said() {
    a_drop_says_what_it_said_over(dish(), FEW);
}

/// [`a_drop_says_what_it_said_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_drop_says_what_it_said_everywhere() {
    a_drop_says_what_it_said_over(parts(), MOVES);
}

/// A ball's drop onto one triangle is what it was when everything was worked
/// out at each drop, to the last bit, and it stands past a height exactly where
/// the ball over the triangle says so, whatever it is asked to look at first.
fn a_ball_over_a_triangle_drops_as_it_did_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    let (mut touched, mut past) = (0usize, 0usize);
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let asked = moves(&cutter, &tool, 0x6a09_e667 + n as u64, count);
            for &(a, b) in &asked {
                let mut scratch = Vec::new();
                let flat = (a.truncate(), b.truncate());
                cutter.candidates_along(flat, tool.max_radius(), a.z, &mut scratch);
                for &i in &scratch {
                    let tri = cutter.triangle(i).unwrap();
                    let Some(ball) = tool.ball_over(&tri) else {
                        continue;
                    };
                    // The ball that touches: the tool with its stock to leave.
                    let r = tool.max_radius();
                    for t in [0.0, 0.31, 0.5, 0.77, 1.0] {
                        let p = a.lerp(b, t);
                        let was = ball_as_it_was(r, p.x, p.y, &tri);
                        let now = ball.drop(p.x, p.y);
                        assert_eq!(now, tool.drop_triangle(p.x, p.y, &tri), "{name} {tool:?}");
                        assert_eq!(now.is_some(), was.is_some(), "{name} {tool:?}");
                        let Some(z) = now else { continue };
                        touched += 1;
                        let as_was = was.unwrap() + tool.tip_offset();
                        assert_eq!(z.to_bits(), as_was.to_bits());
                        for level in [z - 1e-3, z.next_down(), z, z.next_up(), p.z] {
                            for first in 0..7 {
                                let last = std::cell::Cell::new(first);
                                let says = ball.over((p.x, p.y), |h| h > level, &last);
                                assert_eq!(says, z > level, "{name} {tool:?} {level}");
                                past += usize::from(says);
                            }
                        }
                    }
                }
            }
        }
    }
    let least = 20 * count;
    assert!(touched > least && past > least, "{touched} {past}");
}

/// [`a_ball_over_a_triangle_drops_as_it_did_over`], over the dish.
#[test]
fn a_ball_over_a_triangle_drops_as_it_did() {
    a_ball_over_a_triangle_drops_as_it_did_over(dish(), FEW);
}

/// [`a_ball_over_a_triangle_drops_as_it_did_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_ball_over_a_triangle_drops_as_it_did_everywhere() {
    a_ball_over_a_triangle_drops_as_it_did_over(parts(), MOVES);
}

/// Walks past `count` of a part's triangles, the most upright first: across
/// each side of the box round it, on out to a radius `r` off it and a few last
/// places either way, then along it there and back. Where a tool's reach ends on
/// a box's side is where which triangles a drop looks at changes.
fn walks(mesh: &TriMesh, r: f64, count: usize) -> Vec<Vec<DVec2>> {
    let mut tris: Vec<[DVec3; 3]> = (0..mesh.len()).filter_map(|i| mesh.triangle(i)).collect();
    let upright = |t: &[DVec3; 3]| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        if n == DVec3::ZERO { 2.0 } else { n.z.abs() }
    };
    tris.sort_by(|a, b| upright(a).total_cmp(&upright(b)));
    // Half of them the most upright, half spread over all.
    let spread = tris.len().div_ceil(count / 2).max(1);
    let some: Vec<_> = tris
        .iter()
        .take(count / 2)
        .chain(tris.iter().step_by(spread))
        .collect();
    let mut out = Vec::new();
    for t in some {
        let (lo, hi) = (
            t[0].min(t[1]).min(t[2]).truncate(),
            t[0].max(t[1]).max(t[2]).truncate(),
        );
        // Each side: where it is, which way is out, and the way along it.
        for (axis, out_of, side) in [
            (0, 1.0, hi.x),
            (0, -1.0, lo.x),
            (1, 1.0, hi.y),
            (1, -1.0, lo.y),
        ] {
            let (from, to) = if axis == 0 {
                (lo.y, hi.y)
            } else {
                (lo.x, hi.x)
            };
            let place = |off: f64, u: f64| {
                let (o, a) = (side + out_of * off, from + (to - from) * u);
                if axis == 0 {
                    DVec2::new(o, a)
                } else {
                    DVec2::new(a, o)
                }
            };
            let last = (side.abs() + r) * f64::EPSILON;
            // The margin at the edge of the reach, and some way in from it.
            let far = [lo, hi]
                .iter()
                .map(|p| p.abs().max_element())
                .fold(r, f64::max);
            let room = room(far.max(t.iter().map(|p| p.z.abs()).fold(0.0, f64::max)));
            let mut walk: Vec<DVec2> = (0..12)
                .map(|k| place(r * f64::from(k) / 11.0, 0.4))
                .collect();
            let places = [0.0, 1.0, 2.0, 5.0, 20.0, 100.0, -1.0, -3.0].map(|k| k * last);
            let margins = [1e-4, 0.01, 0.1, 0.5, 0.999, 1.001, 2.0]
                .map(|k| [k, -k])
                .into_iter()
                .flatten()
                .map(|k| k * room);
            let inner = [-1e-4, -1e-3, -4e-3, -2e-2];
            for by in places.into_iter().chain(margins).chain(inner) {
                let off = r + by;
                // Along it, on the part again, and back along it.
                walk.extend((0..7).map(|i| place(off, f64::from(i) / 6.0)));
                walk.push(place(0.5 * r, 0.5));
                walk.extend((0..7).rev().map(|i| place(off, (f64::from(i) + 0.3) / 6.6)));
                walk.push(place(0.9 * r, 0.2));
            }
            out.push(walk);
        }
    }
    out
}

/// One drop after another along walks over a part, off its walls by the tool's
/// radius and back, each says what it said when every triangle under the tool
/// was dropped onto, whatever the drop before it found.
fn drops_in_turn_say_what_they_said_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    let (mut places, mut differ, mut lower) = (0u64, 0u64, 0u64);
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        let counted: Vec<(u64, u64, u64)> = tools()
            .par_iter()
            .map(|tool| {
                let (mut n, mut off, mut low) = (0, 0, 0);
                let (mut scratch, mut new, mut old) = (Vec::new(), Vec::new(), Vec::new());
                let bits = |z: Option<f64>| z.map(f64::to_bits);
                for walk in walks(&mesh, tool.max_radius(), count) {
                    for held in [false, true] {
                        for p in &walk {
                            new.clear();
                            old.clear();
                            let at = (p.x, p.y);
                            let (z, was) = if held {
                                (
                                    cutter.rest_on_in(tool, at, &mut scratch, &mut new),
                                    cutter.drop_as_it_was(
                                        tool,
                                        at,
                                        &mut Vec::new(),
                                        Some(&mut old),
                                    ),
                                )
                            } else {
                                (
                                    cutter.drop_at_in(tool, p.x, p.y, &mut scratch),
                                    cutter.drop_as_it_was(tool, at, &mut Vec::new(), None),
                                )
                            };
                            n += 1;
                            off += u64::from(bits(z) != bits(was) || new != old);
                            low += u64::from(z.is_some() && z < was);
                        }
                    }
                }
                (n, off, low)
            })
            .collect();
        let sum = counted
            .iter()
            .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
        println!(
            "{name}: {} places in turn, {} differ, {} of them lower",
            sum.0, sum.1, sum.2
        );
        places += sum.0;
        differ += sum.1;
        lower += sum.2;
    }
    assert!(places > 1_000, "{places}");
    assert_eq!(differ, 0, "of {places}, {lower} of them lower");
}

/// A step.
fn step() -> Vec<(&'static str, TriMesh)> {
    vec![("step", camcraft_geom::synthetic::step(6.0, 20.0))]
}

/// A step, and every part.
fn step_and_parts() -> Vec<(&'static str, TriMesh)> {
    let mut all = step();
    all.extend(parts());
    all
}

/// [`drops_in_turn_say_what_they_said_over`], over a step and the dish.
#[test]
fn drops_in_turn_say_what_they_said() {
    drops_in_turn_say_what_they_said_over(step(), 6);
    drops_in_turn_say_what_they_said_over(dish(), 2);
}

/// [`drops_in_turn_say_what_they_said_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn drops_in_turn_say_what_they_said_everywhere() {
    drops_in_turn_say_what_they_said_over(step_and_parts(), 12);
}

/// A move along a part's walls, off them by the tool's radius and a few last
/// places either way or closing on them by no more, says what it said when each
/// of its places was a drop.
fn a_move_along_a_wall_says_what_it_said_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    let (mut all, mut went, mut differ, mut late) = (0u64, 0u64, 0u64, 0u64);
    let mut worst = 0.0f64;
    for (_, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        let on = mesh.bounds().unwrap();
        for tool in tools() {
            let faces = [Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            }];
            let r = tool.max_radius();
            let counted = walks(&mesh, r, count)
                .par_iter()
                .enumerate()
                .map(|(k, walk)| {
                    let mut run = Run(77 + k as u64);
                    let (mut n, mut at, mut off, mut after) = (0u64, 0u64, 0u64, 0u64);
                    let mut far = 0.0f64;
                    // Between two places of the walk that lie a radius off it.
                    for i in (12..walk.len().saturating_sub(16)).step_by(3) {
                        for next in [6, 5, 16, 21] {
                            let Some(&q) = walk.get(i + next) else {
                                continue;
                            };
                            let p = walk[i];
                            // Off it by up to a ten-millionth of a millimetre too.
                            let nudge = 10f64.powf(-16.0 + 9.0 * run.next()) * (run.next() - 0.5);
                            let q = q + DVec2::splat(nudge);
                            let z = on.min.z + (on.max.z - on.min.z) * run.next();
                            let m = (p.extend(z), q.extend(z));
                            let new = entry_with(&faces, m, ABOVE, &mut Vec::new());
                            let old = entry_as_it_was(&faces, m, ABOVE, &mut Vec::new());
                            n += 1;
                            at += u64::from(matches!(old, First::At { .. }));
                            if new != old {
                                off += 1;
                                let t = |f: &First| match f {
                                    First::At { t, .. } => *t,
                                    First::StartsIn { .. } => 0.0,
                                    First::Never => 1.0,
                                };
                                after += u64::from(t(&new) > t(&old));
                                far = far.max((t(&new) - t(&old)).abs() * p.distance(q));
                            }
                        }
                    }
                    (n, at, off, after, far)
                })
                .reduce(
                    || (0, 0, 0, 0, 0.0),
                    |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3, a.4.max(b.4)),
                );
            all += counted.0;
            went += counted.1;
            differ += counted.2;
            late += counted.3;
            worst = worst.max(counted.4);
        }
    }
    println!(
        "{all} moves along walls, {went} went in, {differ} differ, {late} late, by up to {worst:e} mm"
    );
    assert!(went > all / 100, "{went} of {all}");
    assert_eq!(differ, 0, "of {all}, by up to {worst:e} mm");
}

/// [`a_move_along_a_wall_says_what_it_said_over`], over a step and the dish.
#[test]
fn a_move_along_a_wall_says_what_it_said() {
    a_move_along_a_wall_says_what_it_said_over(step(), 12);
    a_move_along_a_wall_says_what_it_said_over(dish(), 2);
}

/// [`a_move_along_a_wall_says_what_it_said_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_move_along_a_wall_says_what_it_said_everywhere() {
    a_move_along_a_wall_says_what_it_said_over(step_and_parts(), 24);
}

/// Whether a drop onto a triangle finds anything turns on rounding only within
/// the margin of the edge of the tool's reach ([`room`]), and three drops of a
/// ball along a wall well within it are in line to what [`Zones`] allows them.
fn the_margin_holds_over(parts: Vec<(&str, TriMesh)>, count: usize) {
    for (name, mesh) in parts {
        let cutter = DropCutter::new(&mesh);
        let each: Vec<([f64; 3], [u64; 2])> = tools()
            .par_iter()
            .map(|tool| {
                let r = tool.max_radius();
                // How far within the reach nothing was found, and how far out of it
                // something was, each as a share of the margin; how far off the line
                // a ball's drop came, as a share of what is allowed. How many threes
                // were in line to it, and how many over a triangle not told by.
                let (mut w, mut n) = ([0.0f64; 3], [0u64; 2]);
                let mut near = Vec::new();
                for walk in walks(&mesh, r, count) {
                    for (p, q) in walk.iter().zip(walk.iter().skip(1)) {
                        cutter.candidates_along((*p, *q), r + 1e-3, f64::NEG_INFINITY, &mut near);
                        for &i in &near {
                            let tri = cutter.triangle(i).unwrap();
                            let far = tri.iter().map(|v| v.abs().max_element());
                            let far = far.chain([p.abs().max_element(), q.abs().max_element()]);
                            let margin = room(far.fold(r, f64::max));
                            let at = [0.0, 0.37, 1.0].map(|t| {
                                let c = p.lerp(*q, t);
                                let off = nearest((c, c), &tri, f64::INFINITY).unwrap().1;
                                (off, tool.drop_triangle(c.x, c.y, &tri))
                            });
                            for (off, z) in at {
                                let k = usize::from(z.is_some());
                                let past = if k == 0 { r - off } else { off - r };
                                w[k] = w[k].max(past / margin);
                            }
                            if tool.ball_over(&tri).is_none() {
                                continue;
                            }
                            let Some(zones) = Zones::new(r, &tri, (p.extend(0.0), q.extend(0.0)))
                            else {
                                n[1] += 1;
                                continue;
                            };
                            if [0.0, 0.37, 1.0]
                                .iter()
                                .any(|&t| zones.at(t) != Zone::Within)
                            {
                                continue;
                            }
                            let [z0, z1, z2] = at.map(|(_, z)| z.unwrap());
                            n[0] += 1;
                            w[2] = w[2].max((z0 + (z2 - z0) * 0.37 - z1) / (0.75 * SURE));
                        }
                    }
                }
                (w, n)
            })
            .collect();
        let (mut worst, mut asked) = ([0.0f64; 3], [0u64; 2]);
        for (w, n) in each {
            for (a, b) in worst.iter_mut().zip(w) {
                *a = a.max(b);
            }
            for (a, b) in asked.iter_mut().zip(n) {
                *a += b;
            }
        }
        println!("{name}: nothing in, something out, off the line {worst:?}, {asked:?} threes");
        let [nothing, something, line] = worst;
        assert!(nothing < 0.5 && something < 0.5, "{name}: {worst:?}");
        assert!(line < 1.0 && asked[0] > 100, "{name}: {worst:?} {asked:?}");
    }
}

/// [`the_margin_holds_over`], over a step and the dish.
#[test]
fn the_margin_holds() {
    the_margin_holds_over(step(), 6);
    the_margin_holds_over(dish(), 2);
}

/// [`the_margin_holds_over`], over every part.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_margin_holds_everywhere() {
    the_margin_holds_over(step_and_parts(), 4);
}

/// Nothing is told of drops over a triangle too steep, or of a needle: the
/// arithmetic of a drop onto one is off by more than a halving is sure by.
#[test]
fn a_triangle_too_steep_tells_nothing() {
    let over = |run: f64| {
        let tri = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(0.0, 8.0, 0.0),
            DVec3::new(run, 0.0, 10.0),
        ];
        Zones::new(1.5, &tri, (DVec3::ZERO, DVec3::new(3.0, 0.0, 0.0))).is_some()
    };
    assert!(over(10.0) && over(2.0), "a slope is told by");
    assert!(!over(1e-2) && !over(1e-7), "a wall that leans is not");
    // An upright one holds the ball by its edges, and is.
    assert!(over(0.0));
}
