//! A band's turns from its blend's slope: the count of turns as one smooth
//! function of the blend, worked out in one sweep over the band's triangles
//! with no line drawn to find it.
//!
//! # The count
//!
//! The gap between the lines of a blend `u` at two levels `a` and `b`, at a
//! point of the first, is the way up the slope from it to the second: the
//! integral of `du / |∇u|` along that way. It is widest where the slope is
//! least, so it is never more than the integral of `du / g(u)` from `a` to
//! `b`, `g(u)` the least size of the gradient on the triangles the line at
//! `u` crosses. So with the count of turns `c(u)` such that
//!
//! ```text
//! dc/du = 1 / (stepover · g(u))
//! ```
//!
//! no two lines a whole turn apart in `c` are farther apart than the
//! stepover anywhere, and where the slope is the same all along a line they
//! are just that far apart. The same holds between the spiral and itself a
//! revolution before, which is one turn of `c` away all along: there is no
//! pair of turns the spiral lies between whose step can change under it.
//!
//! `g` is constant between the values at which a triangle of the band starts
//! or stops being crossed, so it is found exactly by one sweep through the
//! triangles in the order of their least value, the least gradient of those
//! being crossed kept as the sweep goes ([`least_slopes`]); `c` is its
//! integral, a straight line between those values.
//!
//! # What is first order in it
//!
//! The blend is straight within each triangle, so `g` is the gradient of
//! the blend as solved, not of the true one; and the gap is taken up the
//! slope, where the nearest point of the next line may be nearer. Both make
//! the turns closer than the stepover, never farther, but for the error of
//! the gradient on a badly shaped triangle: where a line crosses a well
//! shaped triangle, only those are asked ([`SHAPED`](super::turns)). The
//! spiral as drawn is still measured against itself a revolution back, and
//! the count is made steeper where that finds it wider ([`retimed`]).
//!
//! # Knots
//!
//! The count is kept as the blend's value at each of [`KNOTS_A_TURN`] even
//! shares of every turn, straight between ([`super::Count`]). One a turn,
//! the whole turns alone, is what is kept: between two turns the
//! spiral then crosses from the one to the next evenly in the blend's value
//! over the revolution. With two, four or eight
//! knots a turn the count follows the integral more closely, but the spiral
//! crosses from turn to turn at a rate that changes within the revolution,
//! and on a part with walls and edges (the ops-3d test job) it turned back on
//! itself and the check of its moves broke it in up to four pieces.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::DVec3;
use rayon::prelude::*;

use super::turns::{MAX_TURNS, SHAPED, left_inside, points};
use super::{End, SpiralBand, Turns, gradient, lines_at, smallest_angle};
use crate::isoline::IsoLine;
use crate::trigrid::TriSurface;

/// How many knots the count of turns is kept at in each turn: one, the
/// whole turns alone (the module's notes say why).
pub const KNOTS_A_TURN: usize = 1;

/// How many triangles' gradients are worked out together: fixed, so the
/// same on any number of threads.
const CHUNK: usize = 8192;

/// How many times a disc's last level is halved in on.
const HALVINGS: u32 = 40;

/// A triangle of a band as the sweep reads it: the least and greatest of
/// the blend at its corners, its gradient's size, and whether it is well
/// shaped.
#[derive(Debug, Clone, Copy)]
struct Crossed {
    lo: f64,
    hi: f64,
    slope: f64,
    shaped: bool,
}

/// The least size of blend `d`'s gradient on the triangles of `band` that
/// the line at each level crosses, the well shaped ones where the line
/// crosses any: as `(level, slope)`, the slope holding from that level to
/// the next, in order of level; a stretch no triangle with a gradient is
/// crossed in has the slope before it.
pub fn least_slopes(surface: &impl TriSurface, d: &[f64], band: &SpiralBand) -> Vec<(f64, f64)> {
    least_slopes_of(&crossed(surface, d, band))
}

/// Each triangle of `band` the sweep reads, in the band's order: those with
/// a finite gradient above nought and a range of values.
fn crossed(surface: &impl TriSurface, d: &[f64], band: &SpiralBand) -> Vec<Crossed> {
    let corners: Vec<([DVec3; 3], [f64; 3])> = band
        .triangles
        .iter()
        .filter_map(|&t| {
            let c = surface.triangle(t)?;
            let p = [
                surface.point(c[0])?,
                surface.point(c[1])?,
                surface.point(c[2])?,
            ];
            let v = c.map(|n| d.get(n as usize).copied().unwrap_or(f64::NAN));
            Some((p, v))
        })
        .collect();
    corners
        .par_chunks(CHUNK)
        .flat_map_iter(|chunk| {
            chunk.iter().filter_map(|&(p, v)| {
                let lo = v[0].min(v[1]).min(v[2]);
                let hi = v[0].max(v[1]).max(v[2]);
                let slope = gradient(p, v).filter(|g| g.is_finite() && *g > 0.0)?;
                (lo < hi).then(|| Crossed {
                    lo,
                    hi,
                    slope,
                    shaped: smallest_angle(p) >= SHAPED,
                })
            })
        })
        .collect()
}

/// [`least_slopes`] of the triangles `tris`.
fn least_slopes_of(tris: &[Crossed]) -> Vec<(f64, f64)> {
    let mut order: Vec<u32> = (0u32..).take(tris.len()).collect();
    let at = |i: u32| tris.get(i as usize).copied();
    order.sort_by(|&a, &b| {
        let (la, lb) = (at(a).map_or(0.0, |t| t.lo), at(b).map_or(0.0, |t| t.lo));
        la.total_cmp(&lb).then(a.cmp(&b))
    });
    let mut breaks: Vec<f64> = tris.iter().flat_map(|t| [t.lo, t.hi]).collect();
    breaks.sort_by(f64::total_cmp);
    breaks.dedup();
    // The triangles being crossed, least gradient first, the well shaped
    // and all of them: one that is no longer crossed is dropped when it
    // comes to the top. A positive float's bits order as it does.
    let mut shaped: BinaryHeap<(Reverse<u64>, u32)> = BinaryHeap::new();
    let mut any: BinaryHeap<(Reverse<u64>, u32)> = BinaryHeap::new();
    let mut next = 0usize;
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut last = f64::NAN;
    for &level in &breaks {
        // Crossed just above `level`: those starting at it or below, and
        // ending above it.
        while let Some(t) = order.get(next).and_then(|&i| at(i).map(|t| (i, t)))
            && t.1.lo <= level
        {
            let key = (Reverse(t.1.slope.to_bits()), t.0);
            any.push(key);
            if t.1.shaped {
                shaped.push(key);
            }
            next += 1;
        }
        let top = |heap: &mut BinaryHeap<(Reverse<u64>, u32)>| {
            while let Some(&(_, i)) = heap.peek() {
                match at(i) {
                    Some(t) if t.hi > level => return Some(t.slope),
                    _ => {
                        heap.pop();
                    }
                }
            }
            None
        };
        let slope = top(&mut shaped).or_else(|| top(&mut any)).unwrap_or(last);
        if slope.is_finite() && slope.to_bits() != last.to_bits() {
            out.push((level, slope));
            last = slope;
        }
    }
    out
}

/// The count of turns at each break of `slopes` up to level `top`, at
/// `stepover`: the integral of `du / (stepover · g)` from the first break,
/// as `(level, count)`, straight between, ending at `top`.
fn counts(slopes: &[(f64, f64)], top: f64, stepover: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(slopes.len() + 1);
    let mut count = 0.0;
    for (i, &(level, slope)) in slopes.iter().enumerate() {
        if level >= top {
            break;
        }
        out.push((level, count));
        let next = slopes.get(i + 1).map_or(top, |&(l, _)| l.min(top));
        count += (next - level) / (stepover * slope);
    }
    out.push((top, count));
    out
}

/// The level at which the count `(level, count)` pieces of `counts`,
/// increasing in both, reaches `want`, from piece `from` on: the level, and
/// the piece it lies in.
fn level_at(counts: &[(f64, f64)], want: f64, mut from: usize) -> (f64, usize) {
    while let Some(&(_, c)) = counts.get(from + 1)
        && c < want
        && from + 2 < counts.len()
    {
        from += 1;
    }
    let (Some(&(l0, c0)), Some(&(l1, c1))) = (counts.get(from), counts.get(from + 1)) else {
        return (counts.last().map_or(0.0, |&(l, _)| l), from);
    };
    let level = if c1 > c0 {
        l0 + (l1 - l0) * ((want - c0) / (c1 - c0)).clamp(0.0, 1.0)
    } else {
        l1
    };
    (level, from)
}

/// The turns of blend `d`, one a vertex of `surface`, over `band`, by its
/// slope: from `start`, its border where the blend is nought, to `end`, the
/// count of turns the integral of the module's rule, made a whole number of
/// turns by drawing every turn that much closer. Its levels are the count's
/// knots, [`KNOTS_A_TURN`] a turn, and its lines the whole turns', each
/// drawn once.
///
/// On a disc the turns end at the lowest level at which every vertex above
/// it is within half a stepover of its line, found by halving.
pub fn slope_turns(
    surface: &(impl TriSurface + Sync),
    d: &[f64],
    band: &SpiralBand,
    start: IsoLine,
    end: &End,
    stepover: f64,
) -> Turns {
    let per_turn = KNOTS_A_TURN;
    let mut out = Turns {
        per_turn,
        ..Turns::default()
    };
    let slopes = least_slopes_of(&crossed(surface, d, band));
    let Some(&(least, _)) = slopes.first() else {
        out.stuck = true;
        return out;
    };
    let top = match end {
        End::Border(_) => 1.0,
        End::Peak => {
            let (top, left, drawn) = last_level(surface, d, band, stepover);
            out.left = left;
            out.drawn += drawn;
            top
        }
    };
    if top.partial_cmp(&least) != Some(std::cmp::Ordering::Greater) {
        out.stuck = true;
        return out;
    }
    let counts = counts(&slopes, top, stepover);
    let total = counts.last().map_or(0.0, |&(_, c)| c);
    if !(total.is_finite() && total > 0.0) {
        out.stuck = true;
        return out;
    }
    // A whole number of turns, each that much closer; no more than a band
    // holds.
    let turns = total.ceil().max(1.0);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let (whole, most) = ((turns as usize).min(MAX_TURNS), MAX_TURNS as f64);
    if turns > most {
        out.stuck = true;
    }
    let knots = whole * per_turn;
    let mut piece = 0;
    out.levels = (0..=knots)
        .map(|k| {
            if k == 0 {
                return 0.0;
            }
            if k == knots {
                return top;
            }
            #[allow(clippy::cast_precision_loss)]
            let want = total * (k as f64) / (knots as f64);
            let (level, at) = level_at(&counts, want, piece);
            piece = at;
            level
        })
        .collect();
    out.lines = lines_of(surface, d, band, (&out.levels, per_turn), (start, end));
    out.drawn += u32::try_from(out.lines.len()).unwrap_or(u32::MAX);
    out
}

/// The lines of the whole turns of knots `levels`, `per_turn` a turn: the
/// first `start`, the last `end`'s border where it has one, the rest drawn
/// across `band`, each on its own, in parallel in their order.
fn lines_of(
    surface: &(impl TriSurface + Sync),
    d: &[f64],
    band: &SpiralBand,
    (levels, per_turn): (&[f64], usize),
    (start, end): (IsoLine, &End),
) -> Vec<Vec<IsoLine>> {
    let whole: Vec<f64> = levels.iter().step_by(per_turn.max(1)).copied().collect();
    let last = whole.len().saturating_sub(1);
    let between: Vec<Vec<IsoLine>> = whole
        .par_iter()
        .enumerate()
        .skip(1)
        .map(|(k, &level)| match end {
            End::Border(line) if k == last => vec![line.clone()],
            _ => lines_at(surface, d, band, level),
        })
        .collect();
    std::iter::once(vec![start]).chain(between).collect()
}

/// On a disc, the lowest level at which every vertex of `band` above it is
/// within half of `stepover` of the line at it, to a part in a million of
/// the blend's top: the level, how far the farthest is there, and how many
/// lines were drawn to find it.
fn last_level(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    stepover: f64,
) -> (f64, f64, u32) {
    let value = |n: u32| d.get(n as usize).copied().unwrap_or(f64::NAN);
    let local: Vec<f64> = band.nodes.iter().map(|&n| value(n)).collect();
    let (peak_node, peak) = super::highest(&local)
        .and_then(|l| band.nodes.get(l as usize))
        .map_or((u32::MAX, f64::NEG_INFINITY), |&n| (n, value(n)));
    let left = |level: f64| {
        let lines = lines_at(surface, d, band, level);
        if lines.is_empty() {
            return 0.0;
        }
        left_inside(
            surface,
            d,
            band,
            (level, &points(&lines)),
            (peak_node, stepover),
        )
    };
    let (mut lo, mut hi) = (0.0, peak);
    let mut drawn = 0;
    let mut found = (peak, 0.0);
    for _ in 0..HALVINGS {
        if hi - lo <= 1e-6 * peak.abs() {
            break;
        }
        let mid = 0.5 * (lo + hi);
        let far = left(mid);
        drawn += 1;
        if far <= 0.5 * stepover {
            hi = mid;
            found = (mid, far);
        } else {
            lo = mid;
        }
    }
    (found.0, found.1, drawn)
}

/// The knots `levels` of a count of turns, `per_turn` a turn, made steeper:
/// the count across the step from each knot to the next multiplied by its
/// `factor`, one where it has none, and the knots laid again evenly in the
/// new count, which is rounded up to whole turns, every turn that much
/// closer. The first and last levels stay.
pub fn retimed(levels: &[f64], per_turn: usize, factor: &[f64]) -> Vec<f64> {
    let steps = levels.len().saturating_sub(1);
    if steps == 0 || per_turn == 0 {
        return levels.to_vec();
    }
    // The new count at each old knot, in knots.
    let mut counts: Vec<(f64, f64)> = Vec::with_capacity(levels.len());
    let mut count = 0.0;
    for (i, &level) in levels.iter().enumerate() {
        counts.push((level, count));
        count += factor.get(i).copied().unwrap_or(1.0).max(1.0);
    }
    let total = counts.last().map_or(0.0, |&(_, c)| c);
    #[allow(clippy::cast_precision_loss)]
    let per = per_turn as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let knots = ((total / per - 1e-9).ceil().max(1.0) as usize) * per_turn;
    let mut piece = 0;
    (0..=knots)
        .map(|k| {
            if k == 0 {
                return levels.first().copied().unwrap_or(0.0);
            }
            if k == knots {
                return levels.last().copied().unwrap_or(0.0);
            }
            #[allow(clippy::cast_precision_loss)]
            let want = total * (k as f64) / (knots as f64);
            let (level, at) = level_at(&counts, want, piece);
            piece = at;
            level
        })
        .collect()
}

/// How far under the stepover the count is made steeper to bring the
/// spiral, as a share of it: half a hundredth.
const UNDER: f64 = 0.005;

/// What the count is made steeper by where nothing a revolution before is
/// near enough to measure.
const UNMEASURED: f64 = 2.0;

/// Where the spiral over a chain's counts of turns `counts` is farther than
/// `stepover` from itself a revolution before, what each step between the
/// knots of each band's count is to be made steeper by ([`retimed`]): `turn`
/// the count of turns at each point of the spiral, and `apart` how far each
/// is from it a revolution before, NaN where nothing is. A point `c` turns
/// out is that far from the spiral at `c − 1`, so every step between those
/// two counts is made steeper by the gap over the stepover, the most any
/// point asks of it. One list a band, empty where nothing is asked of it.
pub fn steeper(
    counts: &[super::Count],
    (turn, apart): (&[f64], &[f64]),
    stepover: f64,
) -> Vec<Vec<f64>> {
    let target = (1.0 - UNDER) * stepover;
    let mut out: Vec<Vec<f64>> = counts.iter().map(|_| Vec::new()).collect();
    for (&gap, &c) in apart.iter().zip(turn) {
        if gap.is_nan() || gap <= stepover || !c.is_finite() {
            continue;
        }
        let by = if gap.is_finite() {
            gap / target
        } else {
            UNMEASURED
        };
        for (k, factors) in counts.iter().zip(&mut out) {
            let knots = k.levels.len().saturating_sub(1);
            #[allow(clippy::cast_precision_loss)]
            let per = k.per_turn.max(1) as f64;
            // The stretch of the band's own count the gap spans, in knots.
            let (mut lo, mut hi) = (c - 1.0 - k.from, c - k.from);
            if k.against {
                (lo, hi) = (k.steps() - hi, k.steps() - lo);
            }
            let (lo, hi) = (lo.max(0.0) * per, hi.min(k.steps()) * per);
            if knots == 0 || hi <= lo {
                continue;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (first, last) = (lo.floor() as usize, (hi.ceil() as usize).min(knots));
            if factors.is_empty() {
                factors.resize(knots, 1.0);
            }
            for f in factors.iter_mut().take(last).skip(first) {
                *f = f.max(by);
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;

    fn tri(lo: f64, hi: f64, slope: f64, shaped: bool) -> Crossed {
        Crossed {
            lo,
            hi,
            slope,
            shaped,
        }
    }

    #[test]
    fn the_least_slope_is_of_the_triangles_being_crossed() {
        let tris = [
            tri(0.0, 0.6, 2.0, true),
            tri(0.2, 0.4, 1.0, true),
            tri(0.5, 1.0, 3.0, true),
        ];
        assert_eq!(
            least_slopes_of(&tris),
            vec![(0.0, 2.0), (0.2, 1.0), (0.4, 2.0), (0.6, 3.0)]
        );
    }

    #[test]
    fn a_badly_shaped_triangle_is_asked_only_where_no_other_is_crossed() {
        let tris = [
            tri(0.0, 0.5, 2.0, true),
            tri(0.0, 1.0, 0.1, false),
            tri(0.8, 1.0, 4.0, true),
        ];
        assert_eq!(
            least_slopes_of(&tris),
            vec![(0.0, 2.0), (0.5, 0.1), (0.8, 4.0)]
        );
    }

    #[test]
    fn the_count_is_the_integral_and_its_knots_even() {
        // Slope 1 to a half, then 2: at a stepover of 0.1, five turns and
        // then two and a half.
        let slopes = [(0.0, 1.0), (0.5, 2.0)];
        let c = counts(&slopes, 1.0, 0.1);
        assert_eq!(c.len(), 3);
        assert!((c[1].1 - 5.0).abs() < 1e-12 && (c[2].1 - 7.5).abs() < 1e-12);
        let (level, _) = level_at(&c, 6.0, 0);
        assert!((level - 0.7).abs() < 1e-12, "{level}");
    }

    #[test]
    fn retimed_keeps_its_ends_and_closes_up_where_asked() {
        let levels: Vec<f64> = (0..=16).map(|k| k as f64 / 16.0).collect();
        // Untouched, the same knots.
        let same = retimed(&levels, 8, &[]);
        for (a, b) in same.iter().zip(&levels) {
            assert!((a - b).abs() < 1e-12);
        }
        // The first turn made twice as steep: three turns, the first two
        // over what was the first.
        let mut factor = vec![1.0; 16];
        factor[..8].fill(2.0);
        let closer = retimed(&levels, 8, &factor);
        assert_eq!(closer.len(), 3 * 8 + 1);
        assert_eq!((closer[0], closer[24]), (0.0, 1.0));
        assert!((closer[16] - 0.5).abs() < 1e-12, "{}", closer[16]);
        assert!((closer[8] - 0.25).abs() < 1e-12, "{}", closer[8]);
    }
}
