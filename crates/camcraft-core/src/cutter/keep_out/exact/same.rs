//! A level move told with fewer drops held to the one it was, every place of
//! it a drop: the same bits, on real parts, for every shape of cutter.

use super::*;
use crate::cutter::allowance::{Allowance, Grown};
use crate::cutter::dropcutter::as_it_was::ball_as_it_was;
use crate::cutter::tool::{Ball, Bullnose, Cone, Cutter, Flat};
use camcraft_geom::mesh::TriMesh;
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

/// The bowl, the dish and a part of pockets, bosses and walls.
pub(crate) fn parts() -> Vec<(&'static str, TriMesh)> {
    let at = |name: &str| format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let step = |name: &str| {
        camcraft_import::step::load_step(at(name), 0.0175)
            .unwrap()
            .0
            .mesh()
            .clone()
    };
    let mm = camcraft_import::stl::Units::Millimetres;
    vec![
        ("bowl", step("step/bowl_01.step")),
        ("ops-3d", step("step/ops_3d.step")),
        (
            "dish",
            camcraft_import::stl::load_stl(at("stl/dish.stl"), mm)
                .unwrap()
                .0,
        ),
    ]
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

/// Those of them whose drops are told from others: all but a cone's.
fn concave() -> Vec<EffectiveTool> {
    let told: Vec<_> = tools()
        .into_iter()
        .filter(DropTest::drops_concave)
        .collect();
    assert!(told.len() >= 9, "{}", told.len());
    told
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

const MOVES: usize = 4000;

/// Each move says what it said when each of its places was a drop, to the
/// last bit, and by the same triangles in the same order.
#[test]
fn a_move_says_what_it_said() {
    for (name, mesh) in parts() {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let faces = [Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            }];
            let asked = moves(&cutter, &tool, 0x9e37_79b9 + n as u64, MOVES);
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
            assert!(entered > MOVES / 100, "{name} {tool:?}: {entered} went in");
        }
    }
}

/// Every halving told without a drop is what a drop there says.
#[test]
fn no_place_is_told_wrong() {
    let (mut told, mut dropped, mut wrong) = (0u64, 0u64, 0u64);
    for (name, mesh) in parts() {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in concave().into_iter().enumerate() {
            let f = Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            };
            let asked = moves(&cutter, &tool, 0x51ed_270b + n as u64, MOVES);
            let counted = asked
                .par_iter()
                .map(|&(a, b)| {
                    let mut c = (0u64, 0u64, 0u64);
                    let place = ROUNDING_PLACE / a.truncate().distance(b.truncate());
                    each_triangle(&f, (a, b), |g, _| {
                        let g0 = g(0.0);
                        let Some(s1) = [1.0, 0.5, 0.25, 0.75].into_iter().find(|&s| g(s) > ABOVE)
                        else {
                            return;
                        };
                        if g0 > ABOVE {
                            return;
                        }
                        let (out, inside) = known(&g, (g0, s1), (ABOVE, place));
                        let (mut lo, mut up) = (0.0, s1);
                        for _ in 0..HALVES {
                            let m = 0.5 * (lo + up);
                            if m <= lo || m >= up {
                                break;
                            }
                            let is_in = g(m) > ABOVE;
                            if m <= out || m >= inside {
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

/// A triangle's drop is concave along a move, to rounding: never under the
/// line between two others, nor over it past them.
#[test]
fn the_lines_bound_the_drops() {
    let mut worst = 0.0f64;
    for (name, mesh) in parts() {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in concave().into_iter().enumerate() {
            let f = Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            };
            let asked = moves(&cutter, &tool, 0x2545_f491 + n as u64, MOVES);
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

/// The bound a triangle's box gives is over its drop, everywhere in the box
/// of places it is asked for, and out of reach only where the drop is.
#[test]
fn a_box_bounds_the_drop() {
    for (name, mesh) in parts() {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let f = Faces {
                cutter: cutter.clone(),
                tool,
                lower: 0.0,
            };
            moves(&cutter, &tool, 0x0dd_ba11 + n as u64, MOVES)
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

/// A drop, and what holds the tool there, are what they were when every
/// triangle under it was dropped onto, to the last bit.
#[test]
fn a_drop_says_what_it_said() {
    for (name, mesh) in parts() {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in tools().into_iter().enumerate() {
            let asked = moves(&cutter, &tool, 0x1234_5678 + n as u64, 4 * MOVES);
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
            assert!(held > MOVES / 10, "{name} {tool:?}: {held}");
        }
    }
}

/// A ball's drop onto one triangle is what it was when everything was worked
/// out at each drop, to the last bit, and it stands past a height exactly where
/// the ball over the triangle says so, whatever it is asked to look at first.
#[test]
fn a_ball_over_a_triangle_drops_as_it_did() {
    let (mut touched, mut past) = (0u64, 0u64);
    for (name, mesh) in parts() {
        let cutter = DropCutter::new(&mesh);
        for (n, tool) in concave().into_iter().enumerate() {
            let asked = moves(&cutter, &tool, 0x6a09_e667 + n as u64, MOVES);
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
                                past += u64::from(says);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(touched > 100_000 && past > 100_000, "{touched} {past}");
}
