use std::time::Instant;

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::*;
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

/// The asymmetric part of the 24 turns: an 8.1 by 6.05 by 4 block, its
/// sides not on the grid's nodes, with a step 1.5 high along X under 2.6, a
/// round pocket to 2.25 and a hole through.
struct Asym;
impl Asym {
    const C: DVec2 = DVec2::new(5.1, 3.6);
    const R: f64 = 1.6;
}
impl Shape for Asym {
    fn size(&self) -> [f64; 3] {
        [8.1, 6.05, 4.0]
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
fn later_block(size: [f64; 3], t: &AxisTurn) -> ((DVec2, DVec2, f64), f64) {
    let (a, b) = (t.apply(DVec3::ZERO), t.apply(DVec3::from_array(size)));
    let (lo, hi) = (a.min(b), a.max(b));
    ((lo.truncate(), hi.truncate(), hi.z), lo.z)
}

/// The most cells and the finest pitch a run gives a stock.
const CAP: f64 = 64.0e6;
const FINEST: f64 = 0.02;

/// The later setup's fresh block for a block `size` from the origin, turned
/// by `t`, on the grid lined up with `before`'s for a setup whose own pitch
/// is `own`: the stock, its block and its floor.
fn lined_up_block(
    before: &Stock,
    size: [f64; 3],
    t: &AxisTurn,
    own: f64,
) -> (Stock, (DVec2, DVec2, f64), f64) {
    let (block, floor) = later_block(size, t);
    let (origin, pitch) = lined_up(before.top(), t, &[block], own, CAP, FINEST).unwrap();
    (
        Stock::from_boxes_on(&[block], floor, origin, pitch).unwrap(),
        block,
        floor,
    )
}

/// As [`lined_up_block`], the stock laid a millimetre under its block, on a
/// floor of its own, as a run lays it so that a cut through reads as through.
/// The floor given back is the block's bottom.
fn lined_up_under(
    before: &Stock,
    size: [f64; 3],
    t: &AxisTurn,
    own: f64,
) -> (Stock, (DVec2, DVec2, f64), f64) {
    let (block, floor) = later_block(size, t);
    let (origin, pitch) = lined_up(before.top(), t, &[block], own, CAP, FINEST).unwrap();
    (
        Stock::from_boxes_on(&[block], floor - 1.0, origin, pitch).unwrap(),
        block,
        floor,
    )
}

/// Block `block` standing on `bottom`, as [`Stock::carried`] is told it.
fn on(block: (DVec2, DVec2, f64), bottom: f64) -> [(DVec2, DVec2, f64); 1] {
    [(block.0, block.1, bottom)]
}

/// Carried `fresh`, its blocks standing as `below` says.
fn carried(fresh: &Stock, below: &[(DVec2, DVec2, f64)], removed: &[Removed<'_>]) -> Stock {
    Stock::carried(fresh.clone(), below, removed).unwrap()
}

/// The material of the carried column `(ix, iy)`.
fn column(s: &Stock, ix: u32, iy: u32) -> Set {
    s.intervals(ix, iy).collect()
}

/// The earlier point that later point `q` is.
fn back_point(t: &AxisTurn, q: DVec3) -> [f64; 3] {
    let mut p = [0.0; 3];
    for i in 0..3 {
        p[t.axis[i]] = t.back(i, q.to_array()[i]);
    }
    p
}

/// Earlier point `p` moved onto shape `s`'s block, its nearest point there.
fn into_block(s: &dyn Shape, p: [f64; 3]) -> [f64; 3] {
    let size = s.size();
    [0, 1, 2].map(|i| p[i].clamp(0.0, size[i]))
}

/// The exact material of the later column at `xy` of a fresh `[floor, top]`
/// after shape `s` turned by `t` removed what it did. A column past the
/// block's sides, where the later grid grows the block to whole cells, has
/// what is at the nearest point of the block.
fn exact(s: &dyn Shape, t: &AxisTurn, xy: DVec2, (floor, top): (f64, f64)) -> Set {
    let fixed = into_block(s, back_point(t, xy.extend(0.0)));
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

/// The turn of `t0` shifted so that the block `size` turns into the later
/// frame's first octant, as a setup measures from its block's corner.
fn into_octant(t0: AxisTurn, size: [f64; 3]) -> AxisTurn {
    let (a, b) = (t0.apply(DVec3::ZERO), t0.apply(DVec3::from_array(size)));
    AxisTurn {
        shift: -a.min(b),
        ..t0
    }
}

/// Every one of the 24 turns of an asymmetric cut block whose sides lie
/// between the grid's nodes, onto the grid lined up with the earlier one:
/// turned upright, each column exactly what is there; turned on a side,
/// never less, and never more by a cell or over. Every column, those past
/// the block's own sides included.
#[test]
fn the_24_turns_against_exact_intervals() {
    let pitch = 0.25;
    let (before, blocks) = earlier(&Asym, pitch);
    let turns = AxisTurn::all(DVec3::ZERO);
    assert_eq!(turns.len(), 24);
    for t0 in turns {
        let t = into_octant(t0, Asym.size());
        let (fresh, block, floor) = lined_up_under(&before, Asym.size(), &t, pitch);
        let r = Removed {
            after: &before,
            blocks: &blocks,
            turn: t,
        };
        let c = carried(&fresh, &on(block, floor), &[r]);
        let top = f64::from(narrow(block.2));
        let mut cut = 0;
        for iy in 0..fresh.top().ny() {
            for ix in 0..fresh.top().nx() {
                let xy = fresh.top().position(ix, iy).unwrap();
                let col = column(&c, ix, iy);
                let e = exact(&Asym, &t, xy, (floor, top));
                let short = measure(&subtract(&e, &col));
                assert_eq!(short, 0.0, "{t:?} at {xy}: carried {col:?}, exact {e:?}");
                if t.upright() {
                    assert_eq!(col, e, "{t:?} at {xy}");
                } else {
                    let over = measure(&subtract(&col, &dilate(&e, pitch)));
                    assert_eq!(over, 0.0, "{t:?} at {xy}: carried {col:?}, exact {e:?}");
                }
                if col != [(floor, top)] {
                    cut += 1;
                }
            }
        }
        assert!(cut > 100, "{t:?}: {cut} columns cut");
    }
}

/// Past the block's sides, where a later grid that does not line up grows
/// the block to whole cells: where the earlier setup cut the block's edge
/// away (the asymmetric part's step, 1.5 high along its −X side), no column
/// stands above what it left at the edge. Every upright turn, onto a grid
/// 1.3 times as coarse and shifted.
#[test]
fn nothing_stands_past_an_edge_cut_away() {
    let pitch = 0.25;
    let (before, blocks) = earlier(&Asym, pitch);
    let off = dvec2(0.11, 0.07);
    for t0 in AxisTurn::all(DVec3::ZERO)
        .into_iter()
        .filter(AxisTurn::upright)
    {
        let t = into_octant(t0, Asym.size());
        let (block, floor) = later_block(Asym.size(), &t);
        let fresh =
            Stock::from_boxes_on(&[block], floor - 1.0, block.0 - off, pitch * 1.3).unwrap();
        let r = Removed {
            after: &before,
            blocks: &blocks,
            turn: t,
        };
        let c = carried(&fresh, &on(block, floor), &[r]);
        let top = f64::from(narrow(block.2));
        let mut past = 0;
        for iy in 0..fresh.top().ny() {
            for ix in 0..fresh.top().nx() {
                let xy = fresh.top().position(ix, iy).unwrap();
                let p = back_point(&t, xy.extend(0.0));
                let inside = (0.0..=8.1).contains(&p[0]) && (0.0..=6.05).contains(&p[1]);
                // Past the block, beside the step, a cell and more from
                // where it ends at 2.6.
                if inside || into_block(&Asym, p)[0] > 2.6 - 2.0 * pitch {
                    continue;
                }
                past += 1;
                let col = column(&c, ix, iy);
                let e = exact(&Asym, &t, xy, (floor, top));
                assert_eq!(col, e, "{t:?} at {xy}");
            }
        }
        assert!(past > 20, "{t:?}: {past} columns past the step's edge");
    }
}

/// Every shape carried upright and on its side, onto grids lined up with the
/// earlier one (at its pitch, for a setup whose own is coarser, and finer by
/// a division) and onto grids that do not line up: never less material than
/// there is, in any column, those past the block's sides included.
#[test]
fn never_less_material_than_exact() {
    let pitch = 0.3;
    for shape in [Analytic::Pocket, Analytic::Slope, Analytic::Slot] {
        let (before, blocks) = earlier(&shape, pitch);
        let check = |fresh: &Stock, t: &AxisTurn, (block, floor): ((DVec2, DVec2, f64), f64)| {
            let r = Removed {
                after: &before,
                blocks: &blocks,
                turn: *t,
            };
            let c = carried(fresh, &on(block, floor), &[r]);
            for iy in 0..fresh.top().ny() {
                for ix in 0..fresh.top().nx() {
                    let xy = fresh.top().position(ix, iy).unwrap();
                    let col = column(&c, ix, iy);
                    let e = exact(&shape, t, xy, (floor, block.2));
                    let short = measure(&subtract(&e, &col));
                    assert!(
                        short <= 1.0e-9,
                        "{shape:?} {t:?} at {xy}: carried {col:?}, exact {e:?}"
                    );
                }
            }
        };
        for own in [pitch, pitch * 1.3, pitch / 2.0] {
            for t in [flip(DVec2::ZERO), side(DVec2::ZERO)] {
                let (fresh, block, floor) = lined_up_under(&before, shape.size(), &t, own);
                check(&fresh, &t, (block, floor));
            }
        }
        for off in [dvec2(0.11, 0.07), dvec2(0.5, 0.29), dvec2(0.2, 0.0)] {
            for t in [flip(off), side(off)] {
                let (block, floor) = later_block(
                    shape.size(),
                    &AxisTurn {
                        shift: t.shift - off.extend(0.0),
                        ..t
                    },
                );
                let fresh = Stock::from_boxes(&[block], floor - 1.0, pitch * 1.3).unwrap();
                check(&fresh, &t, (block, floor));
            }
        }
    }
}

/// The part turned over about X, its later grid shifted by `off`.
fn flip(off: DVec2) -> AxisTurn {
    AxisTurn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(off.x, 40.0 + off.y, 20.0),
    }
}

/// The part stood on its −X end: the later X along the earlier Y, the later
/// Y up the earlier Z, the later Z along the earlier X; the later grid shifted
/// by `off`.
fn side(off: DVec2) -> AxisTurn {
    AxisTurn {
        axis: [1, 2, 0],
        sign: [1.0, 1.0, 1.0],
        shift: dvec3(off.x, off.y, 0.0),
    }
}

/// A block 20.03 by 15.07 by 6, its sides between the nodes of a grid at
/// 0.1 mm, cut by a sweep with a ball.
fn swept_block() -> (Stock, [(DVec2, DVec2, f64); 1], [f64; 3]) {
    let size = [20.03, 15.07, 6.0];
    let blocks = [(DVec2::ZERO, dvec2(size[0], size[1]), size[2])];
    let mut before = Stock::from_boxes(&blocks, 0.0, 0.1).unwrap();
    let moves: Vec<SimMove> = [
        dvec3(-3.0, 4.0, 10.0),
        dvec3(-3.0, 4.0, 3.3),
        dvec3(23.0, 4.0, 3.3),
        dvec3(23.0, 9.1, 3.3),
        dvec3(-3.0, 9.1, 1.7),
        dvec3(-3.0, 13.9, 1.7),
        dvec3(23.0, 13.9, 2.9),
    ]
    .map(|to| SimMove {
        to,
        class: MoveClass::MayCut,
        arc: None,
    })
    .to_vec();
    before.sweep(&moves, &Ball(2.5));
    (before, blocks, size)
}

/// The earlier nodes along an axis of `n` either side of `f`, a position in
/// earlier cells: one when it is on a node, none off the grid.
fn nodes_round(f: f64, n: u32) -> Vec<u32> {
    let r = f.round();
    if (f - r).abs() < 1.0e-6 {
        return if r >= 0.0 && r < f64::from(n) {
            vec![r as u32]
        } else {
            Vec::new()
        };
    }
    let lo = f.floor();
    if lo >= 0.0 && lo + 1.0 < f64::from(n) {
        vec![lo as u32, lo as u32 + 1]
    } else {
        Vec::new()
    }
}

/// Cut by a sweep and turned over onto the grid lined up with the earlier
/// one: a later column on an earlier node is the earlier top turned over, to
/// the bit when the turn adds nothing to Z and within a unit in the last
/// place when it adds the block's thickness; one between earlier nodes takes
/// exactly what every one of them removed; one past the block's own sides,
/// where the later grid grows the block to whole cells, takes what every
/// earlier node round the nearest point of the block removed, so that where
/// the sweep cut the block's edge away it is cut too. For a later setup
/// whose own pitch is the earlier one, coarser, and finer by two and by
/// three.
#[test]
fn a_flip_on_the_lined_up_grid() {
    let (before, blocks, size) = swept_block();
    let b = before.top();
    let pitch = b.pitch();
    for thick in [0.0, size[2]] {
        let t = AxisTurn {
            axis: [0, 1, 2],
            sign: [1.0, -1.0, -1.0],
            shift: dvec3(0.0, size[1], thick),
        };
        for (own, m) in [(0.1, 1.0), (0.17, 1.0), (0.05, 2.0), (0.034, 3.0)] {
            let (fresh, block, floor) = lined_up_under(&before, size, &t, own);
            let f = fresh.top();
            assert_eq!(f.pitch(), pitch / m);
            // The mirrored Y starts at the earlier node past the block's far
            // side, turned over.
            assert!((f.origin().y - (size[1] - 15.1)).abs() < 1.0e-12);
            let c = carried(
                &fresh,
                &on(block, floor),
                &[Removed {
                    after: &before,
                    blocks: &blocks,
                    turn: t,
                }],
            );
            let top = f64::from(narrow(block.2));
            let (mut on_node, mut between, mut past, mut past_cut) = (0, 0, 0, 0);
            for iy in 0..f.ny() {
                for ix in 0..f.nx() {
                    let q = f.position(ix, iy).unwrap();
                    let p = back_point(&t, q.extend(0.0));
                    let col = column(&c, ix, iy);
                    let inside = (0.0..=size[0]).contains(&p[0]) && (0.0..=size[1]).contains(&p[1]);
                    // Past the block: its nearest point.
                    let p = [p[0].clamp(0.0, size[0]), p[1].clamp(0.0, size[1])];
                    let xs = nodes_round(p[0] / pitch, b.nx());
                    let ys = nodes_round(p[1] / pitch, b.ny());
                    let hs: Vec<f32> = ys
                        .iter()
                        .flat_map(|&jy| xs.iter().map(move |&jx| (jx, jy)))
                        .map(|(jx, jy)| narrow(b.get(jx, jy).unwrap()))
                        .collect();
                    let full = vec![(floor, top)];
                    if !inside {
                        past += 1;
                        if col != full {
                            past_cut += 1;
                        }
                    } else if hs.len() == 1 {
                        on_node += 1;
                    } else {
                        between += 1;
                    }
                    if hs.iter().any(|&h| h >= narrow(size[2])) {
                        assert_eq!(col, full, "at {q}");
                        continue;
                    }
                    let h = f64::from(hs.iter().copied().fold(f32::MIN, f32::max));
                    let want = thick - h;
                    assert_eq!(col.len(), 1, "at {q}: {col:?}");
                    let (bottom, t_) = col[0];
                    assert_eq!(t_, top);
                    if thick == 0.0 {
                        assert_eq!(bottom.to_bits(), want.to_bits(), "at {q}");
                    } else {
                        let ulp = f64::from(narrow(want).next_up()) - f64::from(narrow(want));
                        assert!(
                            bottom <= want && want - bottom <= ulp,
                            "at {q}: {bottom} against {want}"
                        );
                    }
                }
            }
            assert!(
                on_node > 1000 && past_cut > 10,
                "{on_node} on nodes, {past} past, {past_cut} of them cut"
            );
            assert_eq!(between > 0, m > 1.0, "{between} between nodes at {own}");
        }
    }
}

/// Carried from a side onto the grid lined up with the earlier one, each
/// later column on an earlier row: never less than there is, and over it
/// along a column by at most one earlier cell. Onto a grid that cannot line
/// up, shifted 0.37 and 0.61 of a cell: every point carried as material
/// within one earlier cell, across the earlier frame, of material that is
/// there.
#[test]
fn a_side_carry_within_a_cell() {
    for shape in [Analytic::Pocket, Analytic::Slope, Analytic::Slot] {
        for pitch in [0.05, 0.1, 0.3] {
            let (before, blocks) = earlier(&shape, pitch);
            let t = side(DVec2::ZERO);
            let (fresh, block, floor) = lined_up_under(&before, shape.size(), &t, pitch);
            let r = [Removed {
                after: &before,
                blocks: &blocks,
                turn: t,
            }];
            let c = carried(&fresh, &on(block, floor), &r);
            let mut over = 0.0_f64;
            for iy in 0..fresh.top().ny() {
                for ix in 0..fresh.top().nx() {
                    let xy = fresh.top().position(ix, iy).unwrap();
                    let col = column(&c, ix, iy);
                    let e = exact(&shape, &t, xy, (floor, block.2));
                    assert!(measure(&subtract(&e, &col)) <= 1.0e-9, "{shape:?} at {xy}");
                    for (a, b) in subtract(&col, &e) {
                        over = over.max(b - a);
                    }
                }
            }
            // A cell, and each end rounded to an `f32` toward more material,
            // a few millionths of a millimetre at 60 mm.
            assert!(
                over <= pitch + 1.0e-5,
                "{shape:?} at {pitch}: {} cells over along a column",
                over / pitch
            );
            if pitch < 0.3 {
                continue;
            }
            // Shifted: across the earlier frame.
            let off = dvec2(0.37, 0.61) * pitch;
            let t = side(off);
            let (block, floor) = later_block(
                shape.size(),
                &AxisTurn {
                    shift: t.shift - off.extend(0.0),
                    ..t
                },
            );
            let fresh = Stock::from_boxes(&[block], floor - 1.0, pitch).unwrap();
            let r = [Removed {
                after: &before,
                blocks: &blocks,
                turn: t,
            }];
            let c = carried(&fresh, &on(block, floor), &r);
            let mut across = 0.0_f64;
            for iy in 0..fresh.top().ny() {
                for ix in 0..fresh.top().nx() {
                    let xy = fresh.top().position(ix, iy).unwrap();
                    let col = column(&c, ix, iy);
                    let e = exact(&shape, &t, xy, (floor, block.2));
                    assert!(measure(&subtract(&e, &col)) <= 1.0e-9, "{shape:?} at {xy}");
                    for (a, b) in subtract(&col, &e) {
                        for k in 0..=8 {
                            let z = a + (b - a) * f64::from(k) / 8.0;
                            let p = into_block(&shape, back_point(&t, xy.extend(z)));
                            across = across.max(distance_to_material(&shape, p, 4.0 * pitch));
                        }
                    }
                }
            }
            assert!(
                across <= pitch + 1.0e-5,
                "{shape:?} at {pitch}: {} cells across",
                across / pitch
            );
        }
    }
}

/// A chain of three: A cuts a pocket from the top; B, turned over and started
/// from what A left on the grid lined up with A's, sweeps a slot from what was
/// the bottom; C, stood on its end, starts from both, each taken from its own
/// grid, B's with what lies beneath it.
#[test]
fn a_chain_of_three() {
    let pitch = 0.25;
    let size = [10.0, 8.0, 6.0];
    let in_pocket = |x: f64, y: f64| 2.1 < x && x < 4.4 && 1.6 < y && y < 6.3;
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
    let a_to_b = AxisTurn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.0, 8.0, 6.0),
    };
    let (b_fresh, b_block, b_floor) = lined_up_under(&a, size, &a_to_b, pitch);
    let b_blocks = [b_block];
    let mut b = carried(
        &b_fresh,
        &on(b_block, b_floor),
        &[Removed {
            after: &a,
            blocks: &a_blocks,
            turn: a_to_b,
        }],
    );
    // What A left shows from underneath: a bottom 3 up under the pocket.
    let (ix, iy) = (12, 32 - 16);
    assert!(in_pocket(3.0, 8.0 - 4.0));
    assert_eq!(column(&b, ix, iy), vec![(3.0, 6.0)]);
    // B sweeps its slot, 2.3 wide, down to 4, along the whole of Y.
    let slot: Vec<SimMove> = [
        dvec3(7.25, -3.0, 10.0),
        dvec3(7.25, -3.0, 4.0),
        dvec3(7.25, 11.0, 4.0),
        dvec3(7.25, 11.0, 10.0),
    ]
    .map(|to| SimMove {
        to,
        class: MoveClass::MayCut,
        arc: None,
    })
    .to_vec();
    b.sweep(&slot, &Flat(1.15));
    assert!(b.under().is_some());
    // C: the part stood on its end, from A and from B.
    let a_to_c = AxisTurn {
        axis: [1, 2, 0],
        sign: [1.0, 1.0, 1.0],
        shift: DVec3::ZERO,
    };
    let b_to_c = AxisTurn {
        axis: [1, 2, 0],
        sign: [-1.0, -1.0, 1.0],
        shift: dvec3(8.0, 6.0, 0.0),
    };
    // B's turn is A's, by way of the part's own frame.
    let m = dvec3(1.25, 2.75, 4.5);
    assert_eq!(b_to_c.apply(a_to_b.apply(m)), a_to_c.apply(m));
    let c_blocks = [(DVec2::ZERO, dvec2(8.0, 6.0), 10.0)];
    let c_fresh = Stock::from_boxes(&c_blocks, -1.0, pitch).unwrap();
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
    let c = carried(&c_fresh, &on(c_blocks[0], 0.0), &removed);
    let mut voided = 0;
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
            let col = column(&c, ix, iy);
            if col.len() > 1 {
                voided += 1;
            }
            assert_eq!(
                measure(&subtract(&e, &col)),
                0.0,
                "at {q}: {col:?} against {e:?}"
            );
            assert_eq!(
                measure(&subtract(&col, &dilate(&e, pitch))),
                0.0,
                "at {q}: {col:?} against {e:?}"
            );
        }
    }
    assert!(voided > 100, "{voided} columns with a void");
}

/// A carried block stands on its own bottom, not on the floor a millimetre
/// under it that a run lays so a cut through reads as through: its volume is
/// the block's less what the earlier setup removed, column by column; a cut
/// through it takes its columns down to the floor, nothing left in them; and
/// each move takes what the volume falls by. Turned over and stood on its
/// end.
#[test]
fn a_carried_block_stands_on_its_bottom() {
    struct Took(f64);
    impl crate::stock::Watcher for Took {
        fn before(&mut self, _: &Stock, _: usize) {}
        fn cut(&mut self, _: usize, cut: crate::stock::MoveCut) {
            self.0 += cut.removed;
        }
    }
    let pitch = 0.25;
    let shape = Analytic::Pocket;
    let (before, blocks) = earlier(&shape, pitch);
    for t in [flip(DVec2::ZERO), side(DVec2::ZERO)] {
        let (fresh, block, floor) = lined_up_under(&before, shape.size(), &t, pitch);
        assert_eq!(fresh.floor(), floor - 1.0);
        let r = [Removed {
            after: &before,
            blocks: &blocks,
            turn: t,
        }];
        let mut c = carried(&fresh, &on(block, floor), &r);
        let f = fresh.top();
        let cell = f.pitch() * f.pitch();
        let mut want = 0.0;
        for iy in 0..f.ny() {
            for ix in 0..f.nx() {
                let col = column(&c, ix, iy);
                assert!(
                    col.iter().all(|&(a, _)| a >= floor),
                    "{t:?}: {col:?} under the block's bottom {floor}"
                );
                let xy = f.position(ix, iy).unwrap();
                want += measure(&exact(&shape, &t, xy, (floor, block.2))) * cell;
            }
        }
        let v = c.volume();
        if t.upright() {
            assert!((v - want).abs() <= 1.0e-6 * want, "{v} against {want}");
        } else {
            // Over by up to a cell along a column, never under.
            assert!(
                v >= want - 1.0e-6 * want && v <= want * 1.01,
                "{v} against {want}"
            );
        }

        // A slot through the block, along X at the middle of Y, 2 wide.
        let y = 0.5 * (block.0.y + block.1.y);
        let z = floor - 0.5;
        let moves: Vec<SimMove> = [
            dvec3(block.0.x - 3.0, y, block.2 + 5.0),
            dvec3(block.0.x - 3.0, y, z),
            dvec3(block.1.x + 3.0, y, z),
        ]
        .map(|to| SimMove {
            to,
            class: MoveClass::MayCut,
            arc: None,
        })
        .to_vec();
        let mut took = Took(0.0);
        c.sweep_watched(&moves, &Flat(1.0), &mut took);
        let fell = v - c.volume();
        assert!(fell > 0.0);
        assert!(
            (took.0 - fell).abs() <= 1.0e-9 * v,
            "{t:?}: moves took {} mm3, the volume fell {fell} mm3",
            took.0
        );
        let iy = ((y - f.origin().y) / f.pitch()).round() as u32;
        for ix in 0..f.nx() {
            assert!(column(&c, ix, iy).is_empty(), "{t:?} at column {ix}");
            assert_eq!(c.top().get(ix, iy), Some(fresh.floor()), "{t:?} at {ix}");
        }
    }
}

/// Where the earlier setup faced the block right to the face the later one
/// stands on, and that face's height is no `f32`, the column is one piece from
/// the facing up: no sheet a rounding thick is left between the bottom and the
/// cut, which from beneath would hide everything the earlier setup cut.
#[test]
fn no_sheet_under_a_cut_to_the_bottom() {
    let pitch = 0.25;
    // Earlier: 4 by 4 by 3.3, laid on a floor a millimetre under it, faced
    // 0.3 off its top.
    let blocks = [(DVec2::ZERO, dvec2(4.0, 4.0), 3.3)];
    let mut before = Stock::from_boxes(&blocks, -1.0, pitch).unwrap();
    for iy in 0..before.field.ny() {
        for ix in 0..before.field.nx() {
            before.field.set(ix, iy, 3.0);
        }
    }
    // Turned over, its old top at 6.8, which no `f32` is.
    let t = AxisTurn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.0, 4.0, 10.1),
    };
    assert_ne!(f64::from(narrow(t.forth(2, 3.3))), t.forth(2, 3.3));
    let block = (DVec2::ZERO, dvec2(4.0, 4.0), 10.1);
    let bottom = 10.1 - 3.3;
    let fresh = Stock::from_boxes(&[block], bottom - 1.0, pitch).unwrap();
    let r = Removed {
        after: &before,
        blocks: &blocks,
        turn: t,
    };
    let c = carried(&fresh, &on(block, bottom), &[r]);
    let f = c.top();
    for iy in 0..f.ny() {
        for ix in 0..f.nx() {
            let col = column(&c, ix, iy);
            assert!(
                col.len() == 1 && (col[0].0 - 7.1).abs() < 1.0e-5,
                "{ix}, {iy}: {col:?}"
            );
        }
    }
}

/// Carried on one thread and on eight, upright, on a side and both at once:
/// the same, to the bit.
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
                assert_eq!(
                    rayon::current_num_threads(),
                    threads,
                    "worked on the wrong pool"
                );
                let (f, s) = (flip(dvec2(0.031, 0.047)), side(dvec2(0.031, 0.047)));
                let one = |t: AxisTurn| Removed {
                    after: &before,
                    blocks: &blocks,
                    turn: t,
                };
                let (block, floor) = later_block(Analytic::Pocket.size(), &f);
                let upright = Stock::from_boxes(&[block], floor - 1.0, 0.13).unwrap();
                let up_on = on(block, floor);
                let (block, floor) = later_block(Analytic::Pocket.size(), &s);
                let stood = Stock::from_boxes(&[block], floor - 1.0, 0.13).unwrap();
                let stood_on = on(block, floor);
                [
                    carried(&upright, &up_on, &[one(f)]),
                    carried(&stood, &stood_on, &[one(s)]),
                    carried(&stood, &stood_on, &[one(s), one(s)]),
                ]
            })
    };
    let (one, eight) = (run(1), run(8));
    let (voids, _, _) = one[1].under().unwrap().counts(0.0);
    assert!(voids > 1000);
    assert_eq!(one[1], one[2]);
    assert_eq!(one, eight);
}

/// The grid a carrying setup is laid on: the earlier pitch, or a whole
/// division of it no coarser than the setup's own; a mirrored axis starting
/// at a turned earlier node; on a side, the axis along the earlier Z starting
/// where the blocks do; and none past the cap or finer than the finest.
#[test]
fn the_lined_up_grid() {
    let earlier = HeightMap::covering(dvec2(-0.4, 0.3), dvec2(100.0, 50.0), 0.1, 0.0).unwrap();
    let flip = AxisTurn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.4, 50.07, 30.0),
    };
    let blocks = [(dvec2(0.4, 0.0), dvec2(100.4, 49.77), 30.0)];
    let near = |a: f64, b: f64| (a - b).abs() < 1.0e-9;
    let at = |own: f64| lined_up(&earlier, &flip, &blocks, own, CAP, FINEST);
    // X: the earlier node at 0.0, moved 0.4; Y: the first earlier node at
    // or past 50.07, 50.1, turned over.
    let (o, p) = at(0.1).unwrap();
    assert_eq!(p, 0.1);
    assert!(near(o.x, 0.4) && near(o.y, -0.03), "{o}");
    assert_eq!(at(0.37).unwrap().1, 0.1);
    let (o, p) = at(0.05).unwrap();
    assert_eq!(p, 0.05);
    assert!(near(o.x, 0.4) && near(o.y, -0.03), "{o}");
    assert_eq!(at(0.034).unwrap().1, 0.1 / 3.0);
    // Just finer than half: a third.
    assert_eq!(at(0.049).unwrap().1, 0.1 / 3.0);
    let coarse = HeightMap::covering(DVec2::ZERO, dvec2(100.0, 50.0), 0.05, 0.0).unwrap();
    assert!(lined_up(&coarse, &flip, &blocks, 0.03, CAP, FINEST).is_some());
    assert_eq!(lined_up(&coarse, &flip, &blocks, 0.024, CAP, FINEST), None);
    // The cap, to the cell, counted as a run's own pitch counts it: the
    // blocks' 100 by 49.77 mm over a cell's area.
    let cells = 100.0 * 49.77 / (0.1 * 0.1);
    assert!(lined_up(&earlier, &flip, &blocks, 0.1, cells, FINEST).is_some());
    assert_eq!(
        lined_up(&earlier, &flip, &blocks, 0.1, cells - 1.0, FINEST),
        None
    );
    assert_eq!(
        lined_up(&earlier, &flip, &blocks, 0.05, cells, FINEST),
        None
    );
    let (o, p) = at(0.1).unwrap();
    // Every node of the stock laid on it is a turned earlier node.
    let s = Stock::from_boxes_on(&blocks, 0.0, o, p).unwrap();
    for (ix, iy) in [(0, 0), (7, 3), (s.top().nx() - 1, s.top().ny() - 1)] {
        let q = s.top().position(ix, iy).unwrap();
        let e = back_point(&flip, q.extend(0.0));
        for (i, v) in [(0, e[0]), (1, e[1])] {
            let f = (v - earlier.origin().to_array()[i]) / 0.1;
            assert!((f - f.round()).abs() < 1.0e-9, "{q}: {f}");
        }
    }
    // Stood on a side: the later X along the earlier Y lines up; the later Y,
    // up the earlier Z, starts where the block does.
    let end = AxisTurn {
        axis: [1, 2, 0],
        sign: [1.0, 1.0, 1.0],
        shift: dvec3(0.02, -3.0, 0.0),
    };
    let blocks = [(dvec2(0.0, -3.0), dvec2(50.0, 27.0), 100.0)];
    let (o, p) = lined_up(&earlier, &end, &blocks, 0.1, CAP, FINEST).unwrap();
    assert!(near(o.x, -0.08) && o.y == -3.0 && p == 0.1, "{o}");
    // Not a turn.
    let mirror = AxisTurn {
        sign: [1.0, 1.0, -1.0],
        ..AxisTurn::NONE
    };
    assert_eq!(lined_up(&earlier, &mirror, &blocks, 0.1, CAP, FINEST), None);
}

/// A stock laid on a grid given: its origin and pitch as given, each block
/// from the cell at or before its start to the one at or past its end, and
/// refused when the grid starts past the blocks.
#[test]
fn blocks_on_a_grid_given() {
    let blocks = [(dvec2(1.0, 2.0), dvec2(3.0, 4.05), 5.0)];
    let s = Stock::from_boxes_on(&blocks, 0.0, dvec2(0.95, 1.93), 0.1).unwrap();
    assert_eq!(
        (s.top().origin(), s.top().pitch()),
        (dvec2(0.95, 1.93), 0.1)
    );
    assert_eq!((s.top().nx(), s.top().ny()), (22, 23));
    assert_eq!(s.top().get(0, 0), Some(5.0));
    assert_eq!(s.top().get(21, 22), Some(5.0));
    // On its own start, the same as laid the usual way.
    let own = Stock::from_boxes(&blocks, 0.0, 0.1).unwrap();
    assert_eq!(
        Stock::from_boxes_on(&blocks, 0.0, dvec2(1.0, 2.0), 0.1).unwrap(),
        own
    );
    assert_eq!(
        Stock::from_boxes_on(&blocks, 0.0, dvec2(1.01, 1.9), 0.1),
        Err(StockError::Uncovered)
    );
}

#[test]
fn turns_are_checked() {
    assert!(AxisTurn::NONE.is_turn());
    let mirror = AxisTurn {
        sign: [1.0, 1.0, -1.0],
        ..AxisTurn::NONE
    };
    assert!(!mirror.is_turn());
    let twice = AxisTurn {
        axis: [0, 0, 2],
        ..AxisTurn::NONE
    };
    assert!(!twice.is_turn());
    for t in AxisTurn::all(dvec3(1.0, 2.0, 3.0)) {
        let p = dvec3(0.5, -7.25, 3.0);
        let q = t.apply(p);
        assert_eq!(back_point(&t, q), p.to_array());
    }
    let fresh = Stock::block(DVec2::ZERO, dvec2(2.0, 2.0), 1.0, 0.0, 0.5).unwrap();
    let r = Removed {
        after: &fresh,
        blocks: &[(DVec2::ZERO, dvec2(2.0, 2.0), 1.0)],
        turn: mirror,
    };
    assert_eq!(
        Stock::carried(fresh.clone(), &[], &[r]),
        Err(StockError::NotATurn)
    );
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

/// Carry `r` onto `fresh`, timed, and say what it holds beneath.
fn carry_timed(name: &str, fresh: &Stock, r: &[Removed<'_>]) -> Stock {
    let cells = fresh.field.data().len();
    let copy = fresh.clone();
    let at = Instant::now();
    let built = rows(copy, &[], r).unwrap();
    let t_carry = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let stock = built.build().unwrap();
    let t_under = at.elapsed().as_secs_f64();
    let under = stock.under().unwrap();
    let (voids, voided, raised) = under.counts(narrow(stock.floor()));
    eprintln!(
        "{name}: later grid {} x {} = {:.2} M cells, pitch {} mm",
        fresh.field.nx(),
        fresh.field.ny(),
        cells as f64 / 1e6,
        fresh.field.pitch()
    );
    eprintln!(
        "  {} voids in {} columns ({:.2} %); {} columns with a bottom above the floor ({:.1} %)",
        voids,
        voided,
        100.0 * voided as f64 / cells as f64,
        raised,
        100.0 * raised as f64 / cells as f64
    );
    eprintln!(
        "  carry (rows built): {t_carry:.2} s; laid out as a stock {t_under:.2} s; in all {:.2} s",
        t_carry + t_under
    );
    eprintln!(
        "  beneath: {:.0} MB, {:.2} bytes a cell; the top field itself {:.0} MB",
        mb(under.bytes()),
        under.bytes() as f64 / cells as f64,
        mb(4 * cells),
    );
    stock
}

/// The yardstick of measurement 4: the earlier setup's moves, turned into the
/// later frame, cutting the later block from underneath by the mirrored rule
/// `bottom <- max(bottom, the tool's underside turned over)`, at every later
/// node over the earlier block. Each column's bottom, or `None` where nothing
/// is left; the later top is `top`.
fn mirrored(
    fresh: &Stock,
    cuts: &[(Box<dyn SweptTool>, Vec<SimMove>)],
    t: &AxisTurn,
    (earlier_floor, earlier_size): (f64, DVec2),
    top: f64,
    slack: f64,
) -> Vec<f64> {
    use camcraft_geom::mesh::distance_to_segment;
    use rayon::prelude::*;
    let f = fresh.top();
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
fn yardsticks(fresh: &Stock, l: f64, t: f64, turn: &AxisTurn) -> [Vec<f64>; 3] {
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
    [yard, strict, generous]: &[Vec<f64>; 3],
    ceiling: f64,
) {
    let f = top.top();
    let (nx, ny) = (f.nx(), f.ny());
    let cell = f.pitch() * f.pitch();
    let tol = 1.0e-4;
    let (mut worst_more, mut worst_less, mut volume, mut differ) = (0.0_f64, 0.0_f64, 0.0, 0_u64);
    let (mut outside, mut worst_outside, mut less_outside) = (0_u64, 0.0_f64, 0.0_f64);
    let mut exact_volume = 0.0;
    for iy in 0..ny {
        for ix in 0..nx {
            let i = (iy * nx + ix) as usize;
            let c = column(top, ix, iy);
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
    let flip = AxisTurn {
        axis: [0, 1, 2],
        sign: [1.0, -1.0, -1.0],
        shift: dvec3(0.0, l, t),
    };
    let (fresh, _, _) = lined_up_block(&before, [l, l, t], &flip, pitch);
    let r = [Removed {
        after: &before,
        blocks: &blocks,
        turn: flip,
    }];
    let top = carry_timed("flip", &fresh, &r);
    let at = Instant::now();
    let yard = yardsticks(&fresh, l, t, &flip);
    eprintln!(
        "yardstick cut three ways in {:.1} s",
        at.elapsed().as_secs_f64()
    );
    against_yardstick("flip at 0.05 mm, lined up", &top, &yard, t);
    drop((top, yard, fresh));
    // Stood on its end: the later X along the earlier −Y, the later Y up
    // the earlier Z, the later Z along the earlier −X. On its own grid at
    // 0.02 mm, 64 million cells, since a third of 0.05 mm is finer than the
    // finest; then on the grid lined up at 0.05 mm.
    let end = AxisTurn {
        axis: [1, 2, 0],
        sign: [-1.0, 1.0, -1.0],
        shift: dvec3(l, 0.0, l),
    };
    let (block, floor) = later_block([l, l, t], &end);
    assert_eq!(
        lined_up(before.top(), &end, &[block], 0.02, CAP, FINEST),
        None
    );
    let r = [Removed {
        after: &before,
        blocks: &blocks,
        turn: end,
    }];
    for (name, fresh) in [
        (
            "side, its own grid",
            Stock::from_boxes(&[block], floor, 0.02).unwrap(),
        ),
        (
            "side, lined up",
            lined_up_block(&before, [l, l, t], &end, pitch).0,
        ),
    ] {
        let top = carry_timed(name, &fresh, &r);
        // The material the carry holds against what the earlier stock holds.
        let v = top.volume();
        eprintln!(
            "  carried volume {v:.0} mm3 against the earlier stock's {:.0} mm3 ({:+.3} %)",
            before.volume(),
            100.0 * (v / before.volume() - 1.0)
        );
    }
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
/// turned over and stood on its end, onto the later grid lined up with the
/// earlier one at its pitch ([`lined_up`]) and onto one of the same pitch
/// shifted 0.37 and 0.61 of a cell. Every column, those past the block's
/// sides included: never less than exact; how far over it, along a column
/// and across the earlier frame; the volume between.
#[test]
#[ignore = "a measurement, run by hand in a release build: decision 0079"]
fn precision_on_analytic_shapes() {
    for shape in [Analytic::Pocket, Analytic::Slope, Analytic::Slot] {
        for pitch in [0.05, 0.1, 0.3] {
            let (before, blocks) = earlier(&shape, pitch);
            for (aligned, off) in [(true, DVec2::ZERO), (false, dvec2(0.37, 0.61) * pitch)] {
                for (kind, t) in [("flip", flip(off)), ("side", side(off))] {
                    let (fresh, block, floor) = if aligned {
                        lined_up_under(&before, shape.size(), &t, pitch)
                    } else {
                        let (block, floor) = later_block(
                            shape.size(),
                            &AxisTurn {
                                shift: t.shift - off.extend(0.0),
                                ..t
                            },
                        );
                        (
                            Stock::from_boxes(&[block], floor - 1.0, pitch).unwrap(),
                            block,
                            floor,
                        )
                    };
                    let r = [Removed {
                        after: &before,
                        blocks: &blocks,
                        turn: t,
                    }];
                    let top = carried(&fresh, &on(block, floor), &r);
                    let cell = pitch * pitch;
                    let (mut short, mut short_cols) = (0.0_f64, 0_u64);
                    let (mut over_along, mut over_across) = (0.0_f64, 0.0_f64);
                    let (mut height, mut over_cols) = (0.0_f64, 0_u64);
                    let (mut dv, mut v) = (0.0, 0.0);
                    for iy in 0..fresh.field.ny() {
                        for ix in 0..fresh.field.nx() {
                            let xy = fresh.field.position(ix, iy).unwrap();
                            let c = column(&top, ix, iy);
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
                                    let p = into_block(&shape, back_point(&t, xy.extend(z)));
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
                        "{shape:?} {pitch} mm {kind} {}, every column: short in {short_cols} columns (worst {short:.2e} mm); over in {over_cols} columns: along a column at most {over_along:.4} mm ({:.2} cells), across the earlier frame at most {over_across:.4} mm ({:.3} cells){}; volume {dv:+.3} mm3 of {v:.0} ({:+.4} %)",
                        if aligned { "lined up" } else { "shifted" },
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
        ("lined up", DVec2::ZERO, pitch),
        (
            "shifted 0.37, 0.61 of a cell",
            dvec2(0.37, 0.61) * pitch,
            pitch,
        ),
        ("at 0.13 mm", DVec2::ZERO, 0.13),
    ] {
        let flip = AxisTurn {
            axis: [0, 1, 2],
            sign: [1.0, -1.0, -1.0],
            shift: dvec3(off.x, l + off.y, t),
        };
        let (block, floor) = later_block(
            [l, l, t],
            &AxisTurn {
                shift: flip.shift - off.extend(0.0),
                ..flip
            },
        );
        let fresh = if off == DVec2::ZERO && later_pitch == pitch {
            lined_up_block(&before, [l, l, t], &flip, pitch).0
        } else {
            Stock::from_boxes(&[block], floor, later_pitch).unwrap()
        };
        let r = [Removed {
            after: &before,
            blocks: &blocks,
            turn: flip,
        }];
        let top = carried(&fresh, &[], &r);
        let yard = yardsticks(&fresh, l, t, &flip);
        against_yardstick(&format!("flip of the 100 mm block, {name}"), &top, &yard, t);
    }
}
