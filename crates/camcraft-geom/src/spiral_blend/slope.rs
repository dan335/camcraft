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
//! the count is made steeper where that finds it wider ([`fitted`],
//! [`retimed`]).
//!
//! And the least slope along a line is the least of its triangles', each
//! known only as well as its triangle is shaped, so the least of many is
//! lower than the true one: the count has a few hundredths more turns than
//! the stepover asks. So what was measured is used the other way too,
//! before anything is made steeper: a step every point of the spiral across
//! it is nearer than the stepover over is made gentler by the most they
//! measure, where that saves its band a whole turn.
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
use super::{End, SpiralBand, Turns, count_f64, gradient, lines_at, smallest_angle, whole_count};
use crate::isoline::IsoLine;
use crate::trigrid::TriSurface;

/// How many knots the count of turns is kept at in each turn: one, the
/// whole turns alone (the module's notes say why).
pub const KNOTS_A_TURN: usize = 1;

/// How many triangles' gradients are worked out together: fixed, so the
/// same on any number of threads.
const CHUNK: usize = 8192;

/// The least depth below its top a disc's last level is looked for at, as
/// a power of two of the top: all a float holds.
const DEPTHS: f64 = 50.0;

/// How near, as a power of two, a disc's last level's depth below its top
/// is found: within a hundredth of the depth.
const DEPTH_WITHIN: f64 = 0.01;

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
    // No two are the same in order, so it is the one order there is.
    order.par_sort_unstable_by(|&a, &b| {
        let (la, lb) = (at(a).map_or(0.0, |t| t.lo), at(b).map_or(0.0, |t| t.lo));
        la.total_cmp(&lb).then(a.cmp(&b))
    });
    let mut breaks: Vec<f64> = tris.iter().flat_map(|t| [t.lo, t.hi]).collect();
    breaks.par_sort_unstable_by(f64::total_cmp);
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
    // holds: a count that would need more is stuck, at the most.
    let whole = whole_count(total.ceil().max(1.0), MAX_TURNS);
    out.stuck |= whole.is_none();
    let whole = whole.unwrap_or(MAX_TURNS);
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
            let want = total * count_f64(k) / count_f64(knots);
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
/// within half of `stepover` of the line at it: the level, how far the
/// farthest is there, and how many lines were drawn to find it.
///
/// Round its peak the blend falls away as the square of the distance, so a
/// line half a stepover from the peak of a floor a thousand stepovers wide
/// is a part in a million of the blend's top below it, and nearer still on
/// a wider one. So the level is looked for by how far below the top it is,
/// that depth halved as a power of two, [`DEPTHS`] of them, to
/// [`DEPTH_WITHIN`] of one: to under a hundredth of the depth, however
/// small a share of the top that is.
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
    // How far the farthest is at a level; `None` so near the top that no
    // line is drawn there.
    let left = |level: f64| {
        let lines = lines_at(surface, d, band, level);
        (!lines.is_empty()).then(|| {
            left_inside(
                surface,
                d,
                band,
                (level, &points(&lines)),
                (peak_node, stepover),
            )
        })
    };
    // The level a depth of the top over two to the power `t` below it.
    let level = |t: f64| peak * (1.0 - (-t).exp2());
    let (mut lo, mut hi) = (0.0, DEPTHS);
    let mut drawn = 0;
    let mut found = (peak, 0.0);
    while hi - lo > DEPTH_WITHIN {
        let mid = 0.5 * (lo + hi);
        let far = left(level(mid));
        drawn += 1;
        match far {
            Some(far) if far > 0.5 * stepover => lo = mid,
            Some(far) => {
                hi = mid;
                found = (level(mid), far);
            }
            // Too near the top: lower.
            None => hi = mid,
        }
    }
    (found.0, found.1, drawn)
}

/// The least a step of a count is multiplied by: a tenth, so no count comes
/// to nothing.
const LEAST_FACTOR: f64 = 0.1;

/// How many knots, `per_turn` a turn, a count of `total` knots is as whole
/// turns: rounded up, one turn at the least; `None` past the most turns a
/// band holds.
fn whole_knots(total: f64, per_turn: usize, most: usize) -> Option<usize> {
    let per = count_f64(per_turn);
    whole_count((total / per - 1e-9).ceil().max(1.0), most)?.checked_mul(per_turn)
}

/// The knots `levels` of a count of turns, `per_turn` a turn, fitted: the
/// count across the step from each knot to the next multiplied by its
/// `factor`, one where it has none, and the knots laid again evenly in the
/// new count, which is rounded up to whole turns, every turn that much
/// closer. The first and last levels stay. `None` where the new count
/// would pass `most` turns, [`MAX_TURNS`] for all a band holds.
pub fn retimed(levels: &[f64], per_turn: usize, factor: &[f64], most: usize) -> Option<Vec<f64>> {
    let steps = levels.len().saturating_sub(1);
    if steps == 0 || per_turn == 0 {
        return Some(levels.to_vec());
    }
    // The new count at each old knot, in knots.
    let mut counts: Vec<(f64, f64)> = Vec::with_capacity(levels.len());
    let mut count = 0.0;
    for (i, &level) in levels.iter().enumerate() {
        counts.push((level, count));
        count += factor.get(i).copied().unwrap_or(1.0).max(LEAST_FACTOR);
    }
    let total = counts.last().map_or(0.0, |&(_, c)| c);
    let knots = whole_knots(total, per_turn, most)?;
    let mut piece = 0;
    let fitted = (0..=knots)
        .map(|k| {
            if k == 0 {
                return levels.first().copied().unwrap_or(0.0);
            }
            if k == knots {
                return levels.last().copied().unwrap_or(0.0);
            }
            let want = total * count_f64(k) / count_f64(knots);
            let (level, at) = level_at(&counts, want, piece);
            piece = at;
            level
        })
        .collect();
    Some(fitted)
}

/// How far under the stepover the count is fitted to bring the spiral, as
/// a share of it: half a hundredth.
const UNDER: f64 = 0.005;

/// What the count is made steeper by where nothing a revolution before is
/// near enough to measure.
const UNMEASURED: f64 = 2.0;

/// What each step between the knots of each band's count is to be
/// multiplied by ([`retimed`]) for the spiral over a chain's counts of turns
/// `counts` to be the stepover from itself a revolution before where it is
/// widest: `turn` the count of turns at each point of the spiral, and
/// `apart` how far each is from it a revolution before, NaN where nothing
/// is. A point `c` turns out is that far from the spiral at `c − 1`, so
/// every step between those two counts asks to be the gap over the
/// stepover, and each step is given the most any point asks of it.
///
/// Where that is more than one, the spiral farther from itself than
/// `stepover`, the step is made steeper by it, to bring the spiral a little
/// under the stepover ([`UNDER`]). Where `ease` is asked, a step every
/// point asks less than one of is made gentler by the most they ask, to
/// bring it to the stepover, in a band that needs fewer whole turns for it:
/// the slope's count is a bound, the least slope along a line the least of
/// its triangles', and what was measured says how much of it was not
/// needed. Where it is not asked, what a band's steeper steps add to its
/// count is taken from its steps the spiral is nearer itself across, each
/// by the same share of what it measured to spare and none past the
/// stepover: a band's count is whole turns, so a step made steeper by a
/// hundredth would otherwise add a turn to it. One list a band, empty where
/// nothing changes.
pub fn fitted(
    counts: &[super::Count],
    (turn, apart): (&[f64], &[f64]),
    stepover: f64,
    ease: bool,
) -> Vec<Vec<f64>> {
    let target = (1.0 - UNDER) * stepover;
    // The most any point asks of each step of each band: nought where none
    // was measured across it.
    let mut most: Vec<Vec<f64>> = counts
        .iter()
        .map(|k| vec![0.0; k.levels.len().saturating_sub(1)])
        .collect();
    for (&gap, &c) in apart.iter().zip(turn) {
        if gap.is_nan() || !c.is_finite() {
            continue;
        }
        let by = if gap.is_finite() {
            gap / target
        } else {
            UNMEASURED
        };
        for (k, asked) in counts.iter().zip(&mut most) {
            let knots = asked.len();
            let per = count_f64(k.per_turn.max(1));
            // The stretch of the band's own count the gap spans, in knots.
            let (mut lo, mut hi) = (c - 1.0 - k.from, c - k.from);
            if k.against {
                (lo, hi) = (k.steps() - hi, k.steps() - lo);
            }
            let (lo, hi) = (lo.max(0.0) * per, hi.min(k.steps()) * per);
            if knots == 0 || hi <= lo {
                continue;
            }
            // Within the band's knots by the bounds just above: `lo` from
            // nought, `hi` to `k.steps() * per`, which is its count of steps,
            // `knots`; so neither is `None`, and one that were would span no
            // knot of the band.
            let (Some(first), Some(last)) = (
                whole_count(lo.floor(), knots),
                whole_count(hi.ceil().min(count_f64(knots)), knots),
            ) else {
                continue;
            };
            for f in asked.iter_mut().take(last).skip(first) {
                *f = f.max(by);
            }
        }
    }
    // Wider than the stepover, not than the little under it the count is
    // brought to.
    let wide = stepover / target;
    counts
        .iter()
        .zip(most)
        .map(|(k, asked)| {
            // Steeper to a little under the stepover; gentler to the
            // stepover itself.
            let by = |m: f64| {
                if m > wide {
                    m
                } else if ease && m > 0.0 {
                    m / wide
                } else {
                    1.0
                }
            };
            let steeper = asked.iter().any(|&m| m > wide);
            let fewer = ease && {
                let per = k.per_turn.max(1);
                let eased: f64 = asked.iter().map(|&m| by(m)).sum();
                // Neither past the most turns a band holds: the count as it
                // is was made within it, and one eased to more saves nothing.
                matches!(
                    (whole_knots(eased, per, MAX_TURNS), whole_knots(count_f64(asked.len()), per, MAX_TURNS)),
                    (Some(eased), Some(now)) if eased < now
                )
            };
            if !(steeper || fewer) {
                return Vec::new();
            }
            let mut factors: Vec<f64> = asked.iter().map(|&m| by(m)).collect();
            if !ease {
                spared(&mut factors, &asked, wide);
            }
            factors
        })
        .collect()
}

/// Takes what the steeper of a band's `factors` add to its count from its
/// steps with room: a step the spiral was measured `asked` of the target
/// across, less than `wide`, has `1 − asked / wide` of itself to spare
/// before it is the stepover, and each gives the same share of that, all of
/// it where the band has less room than was added.
fn spared(factors: &mut [f64], asked: &[f64], wide: f64) {
    let room = |m: f64| {
        if m > 0.0 && m < wide {
            1.0 - m / wide
        } else {
            0.0
        }
    };
    let added: f64 = factors.iter().map(|f| (f - 1.0).max(0.0)).sum();
    let rooms: f64 = asked.iter().map(|&m| room(m)).sum();
    if added <= 0.0 || rooms <= 0.0 {
        return;
    }
    let share = (added / rooms).min(1.0);
    for (f, &m) in factors.iter_mut().zip(asked) {
        *f -= share * room(m);
    }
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
        let same = retimed(&levels, 8, &[], MAX_TURNS).unwrap();
        for (a, b) in same.iter().zip(&levels) {
            assert!((a - b).abs() < 1e-12);
        }
        // The first turn made twice as steep: three turns, the first two
        // over what was the first.
        let mut factor = vec![1.0; 16];
        factor[..8].fill(2.0);
        let closer = retimed(&levels, 8, &factor, MAX_TURNS).unwrap();
        assert_eq!(closer.len(), 3 * 8 + 1);
        assert_eq!((closer[0], closer[24]), (0.0, 1.0));
        assert!((closer[16] - 0.5).abs() < 1e-12, "{}", closer[16]);
        assert!((closer[8] - 0.25).abs() < 1e-12, "{}", closer[8]);
    }

    /// A count fitted past the most turns a band holds is refused, not cut
    /// short: a step made a million times as steep, or endlessly, is none;
    /// one to exactly the most is kept.
    #[test]
    fn retimed_refuses_a_count_past_the_most_turns() {
        let levels = [0.0, 1.0];
        assert!(retimed(&levels, 1, &[1e6], MAX_TURNS).is_none());
        assert!(retimed(&levels, 1, &[f64::INFINITY], MAX_TURNS).is_none());
        assert!(retimed(&levels, 4, &[1e6], MAX_TURNS).is_none());
        let most = retimed(&levels, 1, &[MAX_TURNS as f64], MAX_TURNS).unwrap();
        assert_eq!(most.len(), MAX_TURNS + 1);
        assert_eq!((most[0], most[MAX_TURNS]), (0.0, 1.0));
    }
}
