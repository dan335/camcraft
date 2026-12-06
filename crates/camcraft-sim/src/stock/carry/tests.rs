use std::time::Instant;

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::*;
use crate::stock::under::{Beneath, Dense};
use crate::stock::{MoveClass, SimMove, SweptTool};

struct Flat(f64);
impl SweptTool for Flat {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then_some(0.0)
    }
}

struct Ball(f64);
impl SweptTool for Ball {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then(|| self.0 - (self.0 * self.0 - d * d).max(0.0).sqrt())
    }
}

// ---------------------------------------------------------------------------
// Intervals along a line, each `(lo, hi)`, rising and apart.

type Set = Vec<(f64, f64)>;

/// `a` less `b`.
fn subtract(a: &[(f64, f64)], b: &[(f64, f64)]) -> Set {
    let mut out: Set = a.to_vec();
    for &(lo, hi) in b {
        let mut next = Vec::new();
        for (x, y) in out {
            if y <= lo || x >= hi {
                next.push((x, y));
                continue;
            }
            if x < lo {
                next.push((x, lo));
            }
            if y > hi {
                next.push((hi, y));
            }
        }
        out = next;
    }
    out
}

fn measure(a: &[(f64, f64)]) -> f64 {
    a.iter().map(|(x, y)| y - x).sum()
}

/// Pieces sorted and joined where they touch or overlap.
fn tidy(mut a: Set) -> Set {
    a.retain(|(x, y)| x < y);
    a.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut out: Set = Vec::new();
    for (x, y) in a {
        match out.last_mut() {
            Some(last) if x <= last.1 => last.1 = last.1.max(y),
            _ => out.push((x, y)),
        }
    }
    out
}

fn dilate(a: &[(f64, f64)], by: f64) -> Set {
    tidy(a.iter().map(|&(x, y)| (x - by, y + by)).collect())
}

// ---------------------------------------------------------------------------
// Shapes known exactly: a block `size` from the origin, cut down to `h`.

trait Shape: Sync {
    fn size(&self) -> [f64; 3];
    /// The top it is cut to over `(x, y)`.
    fn h(&self, x: f64, y: f64) -> f64;
    /// Where material may begin or end along axis `v` through `fixed`.
    fn breaks(&self, v: usize, fixed: [f64; 3]) -> Vec<f64>;
    /// The most `h` comes to over the rectangle `lo`..`hi`: at a corner, for
    /// every shape here.
    fn max_over(&self, lo: DVec2, hi: DVec2) -> f64 {
        [lo, hi, dvec2(lo.x, hi.y), dvec2(hi.x, lo.y)]
            .iter()
            .map(|p| self.h(p.x, p.y))
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

fn in_block(s: &dyn Shape, p: [f64; 3]) -> bool {
    (0..3).all(|i| (0.0..=s.size()[i]).contains(&p[i]))
}

/// What the shape's cut removed from its block along axis `v` through
/// `fixed`, as coordinates along `v`.
fn removed_along(s: &dyn Shape, v: usize, fixed: [f64; 3]) -> Set {
    let size = s.size();
    let mut at = fixed;
    at[v] = 0.0;
    if !in_block(s, at) {
        return Vec::new();
    }
    let mut b: Vec<f64> = s.breaks(v, fixed);
    b.push(0.0);
    b.push(size[v]);
    b.retain(|x| (0.0..=size[v]).contains(x));
    b.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    for w in b.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        if hi <= lo {
            continue;
        }
        let mut p = fixed;
        p[v] = 0.5 * (lo + hi);
        if p[2] > s.h(p[0], p[1]) {
            out.push((lo, hi));
        }
    }
    tidy(out)
}

/// The asymmetric part of the 24 turns: an 8 by 6 by 4 block with a step
/// 1.5 high along X under 2.6, a round pocket to 2.25 and a hole through.
struct Asym;
impl Asym {
    const C: DVec2 = DVec2::new(5.1, 3.6);
    const R: f64 = 1.6;
}
impl Shape for Asym {
    fn size(&self) -> [f64; 3] {
        [8.0, 6.0, 4.0]
    }
    fn h(&self, x: f64, y: f64) -> f64 {
        if 6.1 < x && x < 7.4 && 0.6 < y && y < 2.1 {
            0.0
        } else if dvec2(x, y).distance_squared(Self::C) < Self::R * Self::R {
            2.25
        } else if x < 2.6 {
            1.5
        } else {
            4.0
        }
    }
    fn breaks(&self, v: usize, f: [f64; 3]) -> Vec<f64> {
        match v {
            0 => {
                let mut b = vec![2.6, 6.1, 7.4];
                b.extend(chord(Self::C.x, f[1] - Self::C.y, Self::R));
                b
            }
            1 => {
                let mut b = vec![0.6, 2.1];
                b.extend(chord(Self::C.y, f[0] - Self::C.x, Self::R));
                b
            }
            _ => vec![self.h(f[0], f[1])],
        }
    }
}

/// Where a line `off` from a circle's centre crosses it, about `c`.
fn chord(c: f64, off: f64, r: f64) -> Vec<f64> {
    if off.abs() < r {
        let w = (r * r - off * off).sqrt();
        vec![c - w, c + w]
    } else {
        Vec::new()
    }
}

/// The three shapes of measurement 3, on a 60 by 40 by 20 block.
#[derive(Clone, Copy, Debug)]
enum Analytic {
    /// A round pocket 12.3 across the radius, 12 deep.
    Pocket,
    /// A face sloping up across X and Y from 3 high.
    Slope,
    /// A slot 6.25 wide through to the floor, along Y.
    Slot,
}

impl Analytic {
    const C: DVec2 = DVec2::new(30.013, 20.007);
    const R: f64 = 12.3;
    const SLOT: (f64, f64) = (20.03, 26.28);
}

impl Shape for Analytic {
    fn size(&self) -> [f64; 3] {
        [60.0, 40.0, 20.0]
    }
    fn h(&self, x: f64, y: f64) -> f64 {
        match self {
            Self::Pocket => {
                if dvec2(x, y).distance_squared(Self::C) < Self::R * Self::R {
                    8.0
                } else {
                    20.0
                }
            }
            Self::Slope => (3.0 + 0.4 * x + 0.15 * y).min(20.0),
            Self::Slot => {
                if Self::SLOT.0 < x && x < Self::SLOT.1 {
                    0.0
                } else {
                    20.0
                }
            }
        }
    }
    fn breaks(&self, v: usize, f: [f64; 3]) -> Vec<f64> {
        match (self, v) {
            (_, 2) => vec![self.h(f[0], f[1])],
            (Self::Pocket, 0) => chord(Self::C.x, f[1] - Self::C.y, Self::R),
            (Self::Pocket, _) => chord(Self::C.y, f[0] - Self::C.x, Self::R),
            (Self::Slope, 0) => vec![(f[2] - 3.0 - 0.15 * f[1]) / 0.4],
            (Self::Slope, _) => vec![(f[2] - 3.0 - 0.4 * f[0]) / 0.15],
            (Self::Slot, 0) => vec![Self::SLOT.0, Self::SLOT.1],
            (Self::Slot, _) => Vec::new(),
        }
    }
}

/// The shape as an earlier setup's final stock at `pitch`: each column cut to
/// the shape's top over it, rounded up, so it holds no less than the shape.
fn earlier(s: &dyn Shape, pitch: f64) -> (Stock, Vec<(DVec2, DVec2, f64)>) {
    let [x, y, z] = s.size();
    let blocks = vec![(DVec2::ZERO, dvec2(x, y), z)];
    let mut st = Stock::from_boxes(&blocks, 0.0, pitch).unwrap();
    let (nx, ny) = (st.field.nx(), st.field.ny());
    for iy in 0..ny {
        for ix in 0..nx {
            let p = st.field.position(ix, iy).unwrap();
            let i = (iy * nx + ix) as usize;
            st.field.data_mut()[i] = up(s.h(p.x, p.y));
        }
    }
    (st, blocks)
}

/// The later setup's fresh blocks for the earlier block `size` turned by
/// `t`: the box it turns into, and its floor.
fn later_block(size: [f64; 3], t: &Turn) -> ((DVec2, DVec2, f64), f64) {
    let (a, b) = (t.apply(DVec3::ZERO), t.apply(DVec3::from_array(size)));
    let (lo, hi) = (a.min(b), a.max(b));
    ((lo.truncate(), hi.truncate(), hi.z), lo.z)
}

/// Carried `fresh`, as its top and what is beneath laid out [`Dense`].
fn carried(fresh: &Stock, removed: &[Removed<'_>]) -> (Stock, Dense) {
    let b = carry(fresh, removed).unwrap();
    (top_stock(fresh, &b), b.dense())
}

/// The material of the carried column `(ix, iy)`.
fn column(top: &Stock, d: &Dense, ix: u32, iy: u32) -> Set {
    let t = top.field.get(ix, iy).unwrap();
    d.material(ix, iy, narrow(t))
        .map(|(a, b)| (f64::from(a), f64::from(b)))
        .collect()
}

/// The earlier point that later point `q` is.
fn back_point(t: &Turn, q: DVec3) -> [f64; 3] {
    let mut p = [0.0; 3];
    for i in 0..3 {
        p[t.axis[i]] = t.back(i, q.to_array()[i]);
    }
    p
}

/// Whether the later column at `xy` crosses shape `s`'s block itself. The
/// earlier grid grows the block outward to whole cells, as every stock's grid
/// does, and the carry reads what that grid says, so within a cell past the
/// block's edge it may take out what the shape never had.
fn over_the_block(s: &dyn Shape, t: &Turn, xy: DVec2) -> bool {
    let p = back_point(t, xy.extend(0.0));
    (0..3)
        .filter(|&i| i != t.axis[2])
        .all(|i| (0.0..=s.size()[i]).contains(&p[i]))
}

/// The exact material of the later column at `xy` of a fresh `[floor, top]`
/// after shape `s` turned by `t` removed what it did.
fn exact(s: &dyn Shape, t: &Turn, xy: DVec2, (floor, top): (f64, f64)) -> Set {
    let fixed = back_point(t, xy.extend(0.0));
    let v = t.axis[2];
    let removed: Set = removed_along(s, v, fixed)
        .into_iter()
        .map(|(a, b)| {
            let (p, q) = (t.forth(2, a), t.forth(2, b));
            (p.min(q), p.max(q))
        })
        .collect();
    subtract(&[(floor, top)], &tidy(removed))
}

// ---------------------------------------------------------------------------
// Unit tests.

/// Every one of the 24 turns of an asymmetric cut block, at a pitch whose
/// nodes the turn keeps on nodes: turned upright, each column exactly what is
/// there; turned on a side, never less, and never more by a cell or over.
#[test]
fn the_24_turns_against_exact_intervals() {
    let pitch = 0.25;
    let (before, blocks) = earlier(&Asym, pitch);
    let turns = Turn::all(DVec3::ZERO);
    assert_eq!(turns.len(), 24);
    for t0 in turns {
        let lo = {
            let (a, b) = (
                t0.apply(DVec3::ZERO),
                t0.apply(DVec3::from_array(Asym.size())),
            );
            a.min(b)
        };
        let t = Turn { shift: -lo, ..t0 };
        let (block, floor) = later_block(Asym.size(), &t);
        let fresh = Stock::from_boxes(&[block], floor, pitch).unwrap();
        let r = Removed {
            after: &before,
            blocks: &blocks,
            turn: t,
        };
        let (top, d) = carried(&fresh, &[r]);
        let upright = t.axis[2] == 2;
        for iy in 0..fresh.field.ny() {
            for ix in 0..fresh.field.nx() {
                let xy = fresh.field.position(ix, iy).unwrap();
                let c = column(&top, &d, ix, iy);
                let e = exact(&Asym, &t, xy, (floor, block.2));
                let short = measure(&subtract(&e, &c));
                assert_eq!(short, 0.0, "{t:?} at {xy}: carried {c:?}, exact {e:?}");
                if upright {
                    assert_eq!(c, e, "{t:?} at {xy}");
                } else {
                    let over = measure(&subtract(&c, &dilate(&e, pitch)));
                    assert_eq!(over, 0.0, "{t:?} at {xy}: carried {c:?}, exact {e:?}");
                }
            }
        }
    }
}

/// On grids that do not line up, every shape, carried upright and on its side:
/// never less material than there is.
#[test]
fn never_less_material_than_exact() {
    let pitch = 0.3;
    for shape in [Analytic::Pocket, Analytic::Slope, Analytic::Slot] {
        let (before, blocks) = earlier(&shape, pitch);
        for off in [dvec2(0.11, 0.07), dvec2(0.5, 0.29), dvec2(0.2, 0.0)] {
            for t in [flip(off), side(off)] {
                let (block, floor) = later_block(
                    shape.size(),
                    &Turn {
                        shift: t.shift - off.extend(0.0),
                        ..t
                    },
                );
                let fresh = Stock::from_boxes(&[block], floor, pitch * 1.3).unwrap();
                let r = Removed {
                    after: &before,
                    blocks: &blocks,
                    turn: t,
                };
                let (top, d) = carried(&fresh, &[r]);
                for iy in 0..fresh.field.ny() {
                    for ix in 0..fresh.field.nx() {
                        let xy = fresh.field.position(ix, iy).unwrap();
                        if !over_the_block(&shape, &t, xy) {
                            continue;
                        }
                        let c = column(&top, &d, ix, iy);
                        let e = exact(&shape, &t, xy, (floor, block.2));
                        let short = measure(&subtract(&e, &c));
                        assert!(
                            short <= 1.0e-9,
                            "{shape:?} {t:?} at {xy}: carried {c:?}, exact {e:?}"
                        );
                    }
                }
            }
        }
    }
}

/// The part turned over about X, its later grid shifted by `off`.
fn flip(off: DVec2) -> Turn {
    Turn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(off.x, 40.0 + off.y, 20.0),
    }
}

/// The part stood on its −X end: the later X along the earlier Y, the later
/// Y up the earlier Z, the later Z along the earlier X; the later grid shifted
/// by `off`.
fn side(off: DVec2) -> Turn {
    Turn {
        axis: [1, 2, 0],
        sign: [1.0, 1.0, 1.0],
        shift: dvec3(off.x, off.y, 0.0),
    }
}

/// Cut by a sweep, flipped onto a grid of the same pitch whose nodes are the
/// earlier ones: each bottom is the earlier top turned over, to the bit.
#[test]
fn equal_pitch_on_an_aligned_grid_is_bit_exact() {
    let pitch = 0.1;
    let blocks = [(DVec2::ZERO, dvec2(20.0, 15.0), 6.0)];
    let mut before = Stock::from_boxes(&blocks, 0.0, pitch).unwrap();
    let moves: Vec<SimMove> = [
        dvec3(-3.0, 4.0, 10.0),
        dvec3(-3.0, 4.0, 3.3),
        dvec3(23.0, 4.0, 3.3),
        dvec3(23.0, 9.1, 3.3),
        dvec3(-3.0, 9.1, 1.7),
    ]
    .map(|to| SimMove {
        to,
        class: MoveClass::MayCut,
        arc: None,
    })
    .to_vec();
    before.sweep(&moves, &Ball(2.5));
    // Turned over with no shift in Z: the later heights are the earlier ones
    // negated, which is exact.
    let t = Turn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.0, 15.0, 0.0),
    };
    let (block, floor) = later_block([20.0, 15.0, 6.0], &t);
    let fresh = Stock::from_boxes(&[block], floor, pitch).unwrap();
    let r = Removed {
        after: &before,
        blocks: &blocks,
        turn: t,
    };
    let (top, d) = carried(&fresh, &[r]);
    let (nx, ny) = (fresh.field.nx(), fresh.field.ny());
    assert_eq!((nx, ny), (before.field.nx(), before.field.ny()));
    let mut cut = 0;
    for iy in 0..ny {
        for ix in 0..nx {
            let h = before.field.data()[(iy * nx + ix) as usize];
            let c = column(&top, &d, ix, ny - 1 - iy);
            if h < 6.0 {
                cut += 1;
                assert_eq!(c, vec![(f64::from(-h), 0.0)]);
            } else {
                assert_eq!(c, vec![(-6.0, 0.0)]);
            }
        }
    }
    assert!(cut > 1000);
    // With the usual shift, the top of the block at the top: within the
    // `f32` the material is kept in.
    let t = Turn {
        shift: dvec3(0.0, 15.0, 6.0),
        ..t
    };
    let (block, floor) = later_block([20.0, 15.0, 6.0], &t);
    let fresh = Stock::from_boxes(&[block], floor, pitch).unwrap();
    let r = Removed {
        after: &before,
        blocks: &blocks,
        turn: t,
    };
    let (top, d) = carried(&fresh, &[r]);
    for iy in 0..ny {
        for ix in 0..nx {
            let h = f64::from(before.field.data()[(iy * nx + ix) as usize]);
            let c = column(&top, &d, ix, ny - 1 - iy);
            let want = 6.0 - h;
            let ulp = f64::from(narrow(want).next_up()) - f64::from(narrow(want));
            assert!(
                c[0].0 <= want && want - c[0].0 <= ulp,
                "{} against {want}",
                c[0].0
            );
        }
    }
}

/// A chain of three: A cuts a pocket from the top; B, turned over and started
/// from what A left, cuts a slot from what was the bottom; C, stood on its
/// end, starts from both, each taken from its own grid.
#[test]
fn a_chain_of_three() {
    let pitch = 0.25;
    let size = [10.0, 8.0, 6.0];
    let in_pocket = |x: f64, y: f64| 2.1 < x && x < 4.4 && 1.6 < y && y < 6.3;
    let in_slot = |x: f64| 6.1 < x && x < 8.4;
    // A, in the part's own frame.
    let a_blocks = [(DVec2::ZERO, dvec2(10.0, 8.0), 6.0)];
    let mut a = Stock::from_boxes(&a_blocks, 0.0, pitch).unwrap();
    for iy in 0..a.field.ny() {
        for ix in 0..a.field.nx() {
            let p = a.field.position(ix, iy).unwrap();
            if in_pocket(p.x, p.y) {
                a.field.set(ix, iy, 3.0);
            }
        }
    }
    // B: turned over about X.
    let a_to_b = Turn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.0, 8.0, 6.0),
    };
    let b_blocks = [(DVec2::ZERO, dvec2(10.0, 8.0), 6.0)];
    let b_fresh = Stock::from_boxes(&b_blocks, 0.0, pitch).unwrap();
    let built = carry(
        &b_fresh,
        &[Removed {
            after: &a,
            blocks: &a_blocks,
            turn: a_to_b,
        }],
    )
    .unwrap();
    let mut b = top_stock(&b_fresh, &built);
    let under = built.dense();
    // What A left shows from underneath: a bottom 3 up under the pocket.
    let (ix, iy) = (12, 31 - 16);
    assert!(in_pocket(3.0, 8.0 - 3.75));
    assert_eq!(column(&b, &under, ix, iy), vec![(3.0, 6.0)]);
    // B cuts its slot down to 4, everywhere along it.
    for iy in 0..b.field.ny() {
        for ix in 0..b.field.nx() {
            let p = b.field.position(ix, iy).unwrap();
            if in_slot(p.x) {
                let top = b.field.get(ix, iy).unwrap();
                let z = under.snap(ix, iy, narrow(top.min(4.0)), 0.0);
                b.field.set(ix, iy, f64::from(z));
            }
        }
    }
    // C: the part stood on its end, from A and from B.
    let a_to_c = Turn {
        axis: [1, 2, 0],
        sign: [1.0, 1.0, 1.0],
        shift: DVec3::ZERO,
    };
    let b_to_c = Turn {
        axis: [1, 2, 0],
        sign: [-1.0, -1.0, 1.0],
        shift: dvec3(8.0, 6.0, 0.0),
    };
    // B's turn is A's, by way of the part's own frame.
    let m = dvec3(1.25, 2.75, 4.5);
    assert_eq!(b_to_c.apply(a_to_b.apply(m)), a_to_c.apply(m));
    let c_blocks = [(DVec2::ZERO, dvec2(8.0, 6.0), 10.0)];
    let c_fresh = Stock::from_boxes(&c_blocks, 0.0, pitch).unwrap();
    let removed = [
        Removed {
            after: &a,
            blocks: &a_blocks,
            turn: a_to_c,
        },
        Removed {
            after: &b,
            blocks: &b_blocks,
            turn: b_to_c,
        },
    ];
    let (top, d) = carried(&c_fresh, &removed);
    for iy in 0..c_fresh.field.ny() {
        for ix in 0..c_fresh.field.nx() {
            let q = c_fresh.field.position(ix, iy).unwrap();
            // The column is the line along the part's X at Y = q.x, Z = q.y.
            let (y, z) = (q.x, q.y);
            let mut gone = Vec::new();
            if z > 3.0 && 1.6 < y && y < 6.3 {
                gone.push((2.1, 4.4));
            }
            if z < 2.0 {
                gone.push((6.1, 8.4));
            }
            let e = subtract(&[(0.0, size[0])], &tidy(gone));
            let c = column(&top, &d, ix, iy);
            assert_eq!(
                measure(&subtract(&e, &c)),
                0.0,
                "at {q}: {c:?} against {e:?}"
            );
            assert_eq!(
                measure(&subtract(&c, &dilate(&e, pitch))),
                0.0,
                "at {q}: {c:?} against {e:?}"
            );
        }
    }
}

/// Carried on one thread and on eight: the same, to the bit.
#[test]
fn one_thread_equals_eight() {
    let pitch = 0.1;
    let (before, blocks) = earlier(&Analytic::Pocket, pitch);
    let run = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| {
                [flip(dvec2(0.031, 0.047)), side(dvec2(0.031, 0.047))].map(|t| {
                    let (block, floor) = later_block(Analytic::Pocket.size(), &t);
                    let fresh = Stock::from_boxes(&[block], floor, 0.13).unwrap();
                    carry(
                        &fresh,
                        &[Removed {
                            after: &before,
                            blocks: &blocks,
                            turn: t,
                        }],
                    )
                    .unwrap()
                })
            })
    };
    let (one, eight) = (run(1), run(8));
    assert!(one[1].rows.iter().any(|r| !r.voids.is_empty()));
    assert_eq!(one, eight);
}

#[test]
fn turns_are_checked() {
    assert!(Turn::none().is_turn());
    let mirror = Turn {
        sign: [1.0, 1.0, -1.0],
        ..Turn::none()
    };
    assert!(!mirror.is_turn());
    let twice = Turn {
        axis: [0, 0, 2],
        ..Turn::none()
    };
    assert!(!twice.is_turn());
    for t in Turn::all(dvec3(1.0, 2.0, 3.0)) {
        let p = dvec3(0.5, -7.25, 3.0);
        let q = t.apply(p);
        assert_eq!(back_point(&t, q), p.to_array());
    }
}

// ---------------------------------------------------------------------------
// Measurements, run by hand in a release build:
// `cargo test -p camcraft-sim --release --lib stock::carry -- --ignored --nocapture --test-threads=1`

/// A path of level moves and moves straight up and down, as the sweep cuts
/// them exactly.
struct Path {
    moves: Vec<SimMove>,
    safe: f64,
}

impl Path {
    fn new(safe: f64) -> Self {
        Self {
            moves: Vec::new(),
            safe,
        }
    }

    fn at(&self) -> Option<DVec3> {
        self.moves.last().map(|m| m.to)
    }

    fn go(&mut self, to: DVec3) {
        self.moves.push(SimMove {
            to,
            class: MoveClass::MayCut,
            arc: None,
        });
    }

    /// Up clear, across, and down to `to`.
    fn enter(&mut self, to: DVec3) {
        if let Some(p) = self.at() {
            self.go(p.truncate().extend(self.safe));
        }
        self.go(to.truncate().extend(self.safe));
        self.go(to);
    }

    /// Back and forth across `lo`..`hi` at `z`, `step` apart, along X.
    fn raster(&mut self, lo: DVec2, hi: DVec2, step: f64, z: f64) {
        self.enter(lo.extend(z));
        let mut y = lo.y;
        let mut right = true;
        loop {
            let x = if right { hi.x } else { lo.x };
            self.go(dvec3(x, y, z));
            if y >= hi.y {
                break;
            }
            y = (y + step).min(hi.y);
            self.go(dvec3(x, y, z));
            right = !right;
        }
    }

    /// A circle of `r` about `c` at `z`, as `n` chords.
    fn ring(&mut self, c: DVec2, r: f64, z: f64, n: u32) {
        let at = |k: u32| {
            let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            (c + r * dvec2(a.cos(), a.sin())).extend(z)
        };
        self.enter(at(0));
        for k in 1..=n {
            self.go(at(k));
        }
    }

    /// The rectangle `lo`..`hi` at `z`.
    fn rect(&mut self, lo: DVec2, hi: DVec2, z: f64) {
        self.enter(lo.extend(z));
        for p in [dvec2(hi.x, lo.y), hi, dvec2(lo.x, hi.y), lo] {
            self.go(p.extend(z));
        }
    }
}

/// A part cut from a block `l` square and `t` thick, made to resemble a real
/// one: faced, two pockets, a bowl finished with a ball, grooves, holes and
/// the outline through to the floor. Each tool's path, in order.
fn a_real_cut(l: f64, t: f64) -> Vec<(Box<dyn SweptTool>, Vec<SimMove>)> {
    let safe = t + 5.0;
    let mut out: Vec<(Box<dyn SweptTool>, Vec<SimMove>)> = Vec::new();
    // Faced 0.5 mm with a 20 mm flat mill.
    let mut p = Path::new(safe);
    p.raster(dvec2(-12.0, -5.0), dvec2(l + 12.0, l + 5.0), 15.0, t - 0.5);
    out.push((Box::new(Flat(10.0)), p.moves));
    // A 6 mm flat mill: a square pocket, a round pocket, grooves, holes and
    // the outline.
    let mut p = Path::new(safe);
    for k in 1..=4 {
        let z = t - 0.5 - 6.0 * f64::from(k);
        p.raster(
            dvec2(0.1 * l + 3.0, 0.1 * l + 3.0),
            dvec2(0.4 * l - 3.0, 0.35 * l - 3.0),
            4.0,
            z,
        );
    }
    let round = dvec2(0.7 * l, 0.25 * l);
    for k in 1..=5 {
        let z = t - 0.5 - 8.0 * f64::from(k);
        let mut r = 0.15 * l - 3.0;
        while r > 0.0 {
            p.ring(round, r, z, 96);
            r -= 4.0;
        }
        p.enter(round.extend(z));
    }
    for k in 0..3 {
        let y = (0.5 + 0.05 * f64::from(k)) * l;
        p.enter(dvec3(0.1 * l, y, t - 10.0));
        p.go(dvec3(0.5 * l, y, t - 10.0));
    }
    let levels: Vec<f64> = (1..8)
        .map(|k| t - t / 8.0 * f64::from(k))
        .chain([-0.5])
        .collect();
    for c in [
        dvec2(0.15, 0.85),
        dvec2(0.85, 0.85),
        dvec2(0.15, 0.55),
        dvec2(0.45, 0.85),
    ] {
        for &z in &levels {
            p.ring(c * l, 5.0, z, 48);
        }
    }
    for &z in &levels {
        p.rect(
            dvec2(0.05 * l - 3.0, 0.05 * l - 3.0),
            dvec2(0.95 * l + 3.0, 0.95 * l + 3.0),
            z,
        );
    }
    out.push((Box::new(Flat(3.0)), p.moves));
    // A bowl 0.12 of the block across, finished with a 6 mm ball ring by ring.
    let mut p = Path::new(safe);
    let (c, rs, rim) = (dvec2(0.7 * l, 0.72 * l), 60.0, 0.12 * l);
    let zc = (t - 0.5) + (rs * rs - rim * rim).max(0.0).sqrt();
    let mut r = 0.0;
    while r <= rim - 3.0 {
        let tip = zc - ((rs - 3.0) * (rs - 3.0) - r * r).sqrt() - 3.0;
        if r == 0.0 {
            p.enter(c.extend(tip));
        } else {
            p.ring(c, r, tip, 96);
        }
        r += 0.75;
    }
    out.push((Box::new(Ball(3.0)), p.moves));
    out
}

/// A tool known only by its trait, for the sweep, which wants one it can name.
struct Dyn<'a>(&'a dyn SweptTool);
impl SweptTool for Dyn<'_> {
    fn max_radius(&self) -> f64 {
        self.0.max_radius()
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        self.0.height_at(d)
    }
}

/// The block `l` square and `t` thick at `pitch`, cut as [`a_real_cut`].
fn cut_block(l: f64, t: f64, pitch: f64) -> (Stock, Vec<(DVec2, DVec2, f64)>) {
    let blocks = vec![(DVec2::ZERO, dvec2(l, l), t)];
    let mut s = Stock::from_boxes(&blocks, 0.0, pitch).unwrap();
    for (tool, moves) in a_real_cut(l, t) {
        s.sweep(&moves, &Dyn(tool.as_ref()));
    }
    (s, blocks)
}

fn mb(bytes: usize) -> f64 {
    bytes as f64 / 1.0e6
}

/// Carry `r` onto `fresh`, timed, and say what each layout holds.
fn carry_timed(name: &str, fresh: &Stock, r: &[Removed<'_>]) -> (UnderBuilder, Dense) {
    let cells = fresh.field.data().len();
    let at = Instant::now();
    let built = carry(fresh, r).unwrap();
    let t_carry = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let dense = built.dense();
    let t_dense = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let offsets = built.offsets();
    let t_offsets = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let hybrid = built.hybrid();
    let t_hybrid = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let top = top_stock(fresh, &built);
    let t_top = at.elapsed().as_secs_f64();
    let voided: usize = built
        .rows
        .iter()
        .map(|r| {
            let mut last = None;
            r.voids
                .iter()
                .filter(|v| last.replace(v.ix) != Some(v.ix))
                .count()
        })
        .sum();
    let raised = built
        .rows
        .iter()
        .flat_map(|r| &r.bottom)
        .filter(|&&b| b > built.floor)
        .count();
    eprintln!(
        "{name}: later grid {} x {} = {:.2} M cells, pitch {} mm",
        fresh.field.nx(),
        fresh.field.ny(),
        cells as f64 / 1e6,
        fresh.field.pitch()
    );
    eprintln!(
        "  {} voids in {} columns ({:.2} %); {} columns with a bottom above the floor ({:.1} %)",
        dense.voids(),
        voided,
        100.0 * voided as f64 / cells as f64,
        raised,
        100.0 * raised as f64 / cells as f64
    );
    eprintln!(
        "  carry (rows built): {t_carry:.2} s; to Dense {t_dense:.2} s; to Offsets {t_offsets:.2} s; to Hybrid {t_hybrid:.2} s; tops into a stock {t_top:.2} s"
    );
    eprintln!(
        "  Dense: {:.0} MB, {:.2} bytes a cell; Offsets: {}; the top field itself {:.0} MB",
        mb(dense.bytes()),
        dense.bytes() as f64 / cells as f64,
        offsets
            .as_ref()
            .map_or("too many bounds for u32 offsets".to_owned(), |o| format!(
                "{:.0} MB, {:.2} bytes a cell",
                mb(o.bytes()),
                o.bytes() as f64 / cells as f64
            )),
        mb(4 * cells),
    );
    eprintln!(
        "  Hybrid: {}",
        hybrid
            .as_ref()
            .map_or("too many ends for u32 offsets".to_owned(), |o| format!(
                "{:.0} MB, {:.2} bytes a cell",
                mb(o.bytes()),
                o.bytes() as f64 / cells as f64
            ))
    );
    drop((offsets, hybrid));
    drop(top);
    (built, dense)
}

/// The yardstick of measurement 4: the earlier setup's moves, turned into the
/// later frame, cutting the later block from underneath by the mirrored rule
/// `bottom <- max(bottom, the tool's underside turned over)`, at every later
/// node over the earlier block. Each column's bottom, or `None` where nothing
/// is left; the later top is `top`.
fn mirrored(
    fresh: &Stock,
    cuts: &[(Box<dyn SweptTool>, Vec<SimMove>)],
    t: &Turn,
    (earlier_floor, earlier_size): (f64, DVec2),
    top: f64,
    slack: f64,
) -> Vec<f64> {
    use camcraft_geom::mesh::distance_to_segment;
    use rayon::prelude::*;
    let f = fresh.field();
    let (nx, ny, origin, pitch) = (f.nx() as usize, f.ny(), f.origin(), f.pitch());
    let mut bottom = vec![fresh.floor(); f.data().len()];
    // Whether a later node is over the earlier block.
    let over = |q: DVec2| {
        let p = back_point(t, q.extend(0.0));
        (0.0..=earlier_size.x).contains(&p[0]) && (0.0..=earlier_size.y).contains(&p[1])
    };
    for (tool, moves) in cuts {
        let r = tool.max_radius();
        for w in moves.windows(2) {
            let (a, b) = (w[0].to, w[1].to);
            // Level: swept along; up or down: stamped at its lower end.
            let (a, b, z) = if (a.z - b.z).abs() <= 1.0e-9 {
                (a, b, a.z.min(b.z))
            } else {
                assert!(a.truncate().distance(b.truncate()) <= 1.0e-9);
                let low = if a.z < b.z { a } else { b };
                (low, low, low.z)
            };
            let (a2, b2) = (t.apply(a).truncate(), t.apply(b).truncate());
            let (lo, hi) = (a2.min(b2) - DVec2::splat(r), a2.max(b2) + DVec2::splat(r));
            let y0 = ((lo.y - origin.y) / pitch).floor().max(0.0) as u32;
            let y1 = (((hi.y - origin.y) / pitch).ceil().max(0.0) as u32).min(ny - 1);
            let x0 = ((lo.x - origin.x) / pitch).floor().max(0.0) as usize;
            let x1 = (((hi.x - origin.x) / pitch).ceil().max(0.0) as usize).min(nx - 1);
            if y0 > y1 || x0 > x1 {
                continue;
            }
            bottom
                .par_chunks_mut(nx)
                .enumerate()
                .skip(y0 as usize)
                .take((y1 - y0 + 1) as usize)
                .for_each(|(iy, row)| {
                    for ix in x0..=x1 {
                        let q = origin + dvec2(ix as f64 * pitch, iy as f64 * pitch);
                        let Some(h) =
                            tool.height_at((distance_to_segment(q, a2, b2) + slack).max(0.0))
                        else {
                            continue;
                        };
                        if !over(q) {
                            continue;
                        }
                        let under = t.forth(2, (z + h).max(earlier_floor));
                        if under > row[ix] {
                            row[ix] = under.min(top);
                        }
                    }
                });
        }
    }
    bottom
}

/// The yardstick three ways: as the tool is, and with every distance from
/// the tool's axis a nanometre longer and a nanometre shorter, so that a cell
/// on the rim of a cut is left out by the one and taken by the other.
fn yardsticks(fresh: &Stock, l: f64, t: f64, turn: &Turn) -> [Vec<f64>; 3] {
    let cuts = a_real_cut(l, t);
    [0.0, 1.0e-6, -1.0e-6].map(|slack| mirrored(fresh, &cuts, turn, (0.0, dvec2(l, l)), t, slack))
}

/// Compare the carried flip with the yardstick, column by column: how many
/// differ by more than a ten-thousandth of a millimetre, the carried bottom
/// against the yardstick's (over it: the carry reads less material); how
/// many fall outside what the yardstick makes of a cell on the rim of a cut
/// either way; and the volume between.
fn against_yardstick(
    name: &str,
    top: &Stock,
    d: &Dense,
    [yard, strict, generous]: &[Vec<f64>; 3],
    ceiling: f64,
) {
    let f = top.field();
    let (nx, ny) = (f.nx(), f.ny());
    let cell = f.pitch() * f.pitch();
    let tol = 1.0e-4;
    let (mut worst_more, mut worst_less, mut volume, mut differ) = (0.0_f64, 0.0_f64, 0.0, 0_u64);
    let (mut outside, mut worst_outside, mut less_outside) = (0_u64, 0.0_f64, 0.0_f64);
    let mut exact_volume = 0.0;
    for iy in 0..ny {
        for ix in 0..nx {
            let i = (iy * nx + ix) as usize;
            let c = column(top, d, ix, iy);
            let carried = c.first().map_or(ceiling, |p| p.0);
            let y = yard[i];
            let diff = carried - y;
            if diff.abs() > tol {
                differ += 1;
            }
            worst_less = worst_less.max(diff);
            worst_more = worst_more.max(-diff);
            let (lo, hi) = (strict[i].min(generous[i]), strict[i].max(generous[i]));
            let out = (lo - carried).max(carried - hi);
            if out > tol {
                outside += 1;
                worst_outside = worst_outside.max(out);
                less_outside = less_outside.max(carried - hi);
            }
            volume += (y - carried) * cell;
            exact_volume += (ceiling - y) * cell;
        }
    }
    eprintln!(
        "{name}: {differ} of {} columns differ by over {tol} mm; carried bottom under the yardstick's by at most {worst_more:.6} mm (more material), over it by at most {worst_less:.6} mm (less material); {outside} columns outside the yardstick's rim either way, by at most {worst_outside:.6} mm (on the side of less material at most {less_outside:.6} mm); volume carried less yardstick {volume:.3} mm3 of {exact_volume:.0} mm3 ({:.5} %)",
        u64::from(nx) * u64::from(ny),
        100.0 * volume / exact_volume
    );
}

/// Measurements 1 and 4 at the cap: a block 400 mm square and 64 mm thick at
/// 0.05 mm, 64 million cells, cut as a real part is; carried turned over onto
/// a grid of the same pitch, and stood on its end onto a grid at 0.02 mm, 64
/// million cells too. Bytes and time of each layout; then the flip against
/// the mirrored cut.
#[test]
#[ignore = "a measurement, run by hand in a release build: decision 0079"]
fn at_the_cap() {
    let (l, t, pitch) = (400.0, 64.0, 0.05);
    let at = Instant::now();
    let (before, blocks) = cut_block(l, t, pitch);
    eprintln!(
        "earlier: {} x {} = {:.2} M cells at {pitch} mm, cut in {:.1} s; volume {:.0} of {:.0} mm3 left",
        before.field.nx(),
        before.field.ny(),
        before.field.data().len() as f64 / 1e6,
        at.elapsed().as_secs_f64(),
        before.volume(),
        l * l * t
    );
    let threads = rayon::current_num_threads();
    eprintln!("rayon threads: {threads}");
    // Turned over about X.
    let flip = Turn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.0, l, t),
    };
    let (block, floor) = later_block([l, l, t], &flip);
    let fresh = Stock::from_boxes(&[block], floor, pitch).unwrap();
    let r = [Removed {
        after: &before,
        blocks: &blocks,
        turn: flip,
    }];
    let (built, dense) = carry_timed("flip", &fresh, &r);
    let top = top_stock(&fresh, &built);
    drop(built);
    let at = Instant::now();
    let yard = yardsticks(&fresh, l, t, &flip);
    eprintln!(
        "yardstick cut three ways in {:.1} s",
        at.elapsed().as_secs_f64()
    );
    against_yardstick("flip at 0.05 mm, aligned", &top, &dense, &yard, t);
    drop((top, dense, yard, fresh));
    // Stood on its end: the later X along the earlier −Y, the later Y up
    // the earlier Z, the later Z along the earlier −X.
    let end = Turn {
        axis: [1, 2, 0],
        sign: [-1.0, 1.0, -1.0],
        shift: dvec3(l, 0.0, l),
    };
    let (block, floor) = later_block([l, l, t], &end);
    let fresh = Stock::from_boxes(&[block], floor, 0.02).unwrap();
    let r = [Removed {
        after: &before,
        blocks: &blocks,
        turn: end,
    }];
    let (built, dense) = carry_timed("side", &fresh, &r);
    let top = top_stock(&fresh, &built);
    // The material the carry holds against what the earlier stock holds.
    let cell = 0.02 * 0.02;
    let mut v = 0.0;
    for iy in 0..fresh.field.ny() {
        for ix in 0..fresh.field.nx() {
            v += measure(&column(&top, &dense, ix, iy)) * cell;
        }
    }
    eprintln!(
        "side: carried volume {v:.0} mm3 against the earlier stock's {:.0} mm3 ({:+.3} %)",
        before.volume(),
        100.0 * (v / before.volume() - 1.0)
    );
}

/// How far, across the earlier frame at the same earlier height, earlier
/// point `p` is from material of shape `s`: by Chebyshev distance, found by
/// halving, up to `most`.
fn distance_to_material(s: &dyn Shape, p: [f64; 3], most: f64) -> f64 {
    let size = s.size();
    let has = |d: f64| {
        let lo = dvec2((p[0] - d).max(0.0), (p[1] - d).max(0.0));
        let hi = dvec2((p[0] + d).min(size[0]), (p[1] + d).min(size[1]));
        lo.x <= hi.x
            && lo.y <= hi.y
            && (0.0..=size[2]).contains(&p[2])
            && s.max_over(lo, hi) >= p[2]
    };
    if has(0.0) {
        return 0.0;
    }
    if !has(most) {
        return f64::INFINITY;
    }
    let (mut a, mut b) = (0.0, most);
    for _ in 0..40 {
        let m = 0.5 * (a + b);
        if has(m) { b = m } else { a = m }
    }
    b
}

/// Measurement 3: each analytic shape at 0.05, 0.1 and 0.3 mm, carried
/// turned over and stood on its end, onto a later grid of the same pitch
/// whose nodes are the earlier ones' and onto one shifted 0.37 and 0.61 of a
/// cell. Never less than exact; how far over it, across the earlier frame;
/// the volume between.
#[test]
#[ignore = "a measurement, run by hand in a release build: decision 0079"]
fn precision_on_analytic_shapes() {
    for shape in [Analytic::Pocket, Analytic::Slope, Analytic::Slot] {
        for pitch in [0.05, 0.1, 0.3] {
            let (before, blocks) = earlier(&shape, pitch);
            for (aligned, off) in [(true, DVec2::ZERO), (false, dvec2(0.37, 0.61) * pitch)] {
                for (kind, t) in [("flip", flip(off)), ("side", side(off))] {
                    let (block, floor) = later_block(
                        shape.size(),
                        &Turn {
                            shift: t.shift - off.extend(0.0),
                            ..t
                        },
                    );
                    let fresh = Stock::from_boxes(&[block], floor, pitch).unwrap();
                    let r = [Removed {
                        after: &before,
                        blocks: &blocks,
                        turn: t,
                    }];
                    let (top, d) = carried(&fresh, &r);
                    let cell = pitch * pitch;
                    let (mut short, mut short_cols) = (0.0_f64, 0_u64);
                    let (mut over_along, mut over_across) = (0.0_f64, 0.0_f64);
                    let (mut height, mut over_cols) = (0.0_f64, 0_u64);
                    let (mut dv, mut v) = (0.0, 0.0);
                    let mut edge = 0_u64;
                    for iy in 0..fresh.field.ny() {
                        for ix in 0..fresh.field.nx() {
                            let xy = fresh.field.position(ix, iy).unwrap();
                            if !over_the_block(&shape, &t, xy) {
                                edge += 1;
                                continue;
                            }
                            let c = column(&top, &d, ix, iy);
                            let e = exact(&shape, &t, xy, (floor, block.2));
                            let s = measure(&subtract(&e, &c));
                            if s > 0.0 {
                                short_cols += 1;
                                short = short.max(s);
                            }
                            let extra = subtract(&c, &e);
                            if !extra.is_empty() {
                                over_cols += 1;
                            }
                            if kind == "flip" {
                                let (cb, eb) = (
                                    c.first().map_or(block.2, |p| p.0),
                                    e.first().map_or(block.2, |p| p.0),
                                );
                                height = height.max((cb - eb).abs());
                            }
                            for &(a, b) in &extra {
                                over_along = over_along.max(b - a);
                                for k in 0..=8 {
                                    let z = a + (b - a) * f64::from(k) / 8.0;
                                    let p = back_point(&t, xy.extend(z));
                                    over_across = over_across.max(distance_to_material(
                                        &shape,
                                        p,
                                        4.0 * pitch,
                                    ));
                                }
                            }
                            dv += (measure(&c) - measure(&e)) * cell;
                            v += measure(&e) * cell;
                        }
                    }
                    eprintln!(
                        "{shape:?} {pitch} mm {kind} {} ({edge} columns past the block's edge left out): short in {short_cols} columns (worst {short:.2e} mm); over in {over_cols} columns: along a column at most {over_along:.4} mm ({:.2} cells), across the earlier frame at most {over_across:.4} mm ({:.3} cells){}; volume {dv:+.3} mm3 of {v:.0} ({:+.4} %)",
                        if aligned { "aligned" } else { "shifted" },
                        over_along / pitch,
                        over_across / pitch,
                        if kind == "flip" {
                            format!("; worst height difference {height:.4} mm")
                        } else {
                            String::new()
                        },
                        100.0 * dv / v
                    );
                }
            }
        }
    }
}

/// Measurement 4 off the cap: the real cut on a block 100 mm square and
/// 25 mm thick at 0.1 mm, turned over onto a grid of the same pitch lined up,
/// shifted 0.37 and 0.61 of a cell, and at 0.13 mm.
#[test]
#[ignore = "a measurement, run by hand in a release build: decision 0079"]
fn flip_against_the_mirrored_cut() {
    let (l, t, pitch) = (100.0, 25.0, 0.1);
    let (before, blocks) = cut_block(l, t, pitch);
    for (name, off, later_pitch) in [
        ("aligned", DVec2::ZERO, pitch),
        (
            "shifted 0.37, 0.61 of a cell",
            dvec2(0.37, 0.61) * pitch,
            pitch,
        ),
        ("at 0.13 mm", DVec2::ZERO, 0.13),
    ] {
        let flip = Turn {
            axis: [0, 1, 2],
            sign: [1.0, -1.0, -1.0],
            shift: dvec3(off.x, l + off.y, t),
        };
        let (block, floor) = later_block(
            [l, l, t],
            &Turn {
                shift: flip.shift - off.extend(0.0),
                ..flip
            },
        );
        let fresh = Stock::from_boxes(&[block], floor, later_pitch).unwrap();
        let r = [Removed {
            after: &before,
            blocks: &blocks,
            turn: flip,
        }];
        let (top, d) = carried(&fresh, &r);
        let yard = yardsticks(&fresh, l, t, &flip);
        against_yardstick(
            &format!("flip of the 100 mm block, {name}"),
            &top,
            &d,
            &yard,
            t,
        );
    }
}
