//! How far apart two families of closed lines are: the distance from a point
//! to the nearest of a set of segments, by a grid of cells over them.

use std::collections::HashMap;

use glam::DVec3;
use rayon::prelude::*;

use crate::mesh::closest_point_on_segment;

/// How many rings of cells round a point's are searched before every
/// segment is: the turns' cells are half a stepover across, so twelve
/// stepovers, past any gap asked of (two); the distance
/// found is the same either way, every segment searched where the rings
/// find none surely nearest.
const RINGS: i64 = 24;

/// The segments of closed lines, filed by the cells of a grid they reach.
#[derive(Debug, Clone)]
pub struct Near {
    cell: f64,
    segments: Vec<(DVec3, DVec3)>,
    cells: HashMap<(i64, i64, i64), Vec<u32>>,
}

impl Near {
    /// The segments of `lines`, each closed, filed in cells `cell` across.
    pub fn new(lines: &[Vec<DVec3>], cell: f64) -> Self {
        let cell = if cell.is_finite() && cell > 0.0 {
            cell
        } else {
            1.0
        };
        let mut segments = Vec::new();
        // A line of one point has no segment, not one from it to itself.
        for line in lines.iter().filter(|line| line.len() > 1) {
            for (a, b) in line.iter().zip(line.iter().cycle().skip(1)) {
                segments.push((*a, *b));
            }
        }
        let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
        for (i, &(a, b)) in (0u32..).zip(&segments) {
            let (lo, hi) = (key(a.min(b), cell), key(a.max(b), cell));
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    for z in lo.2..=hi.2 {
                        cells.entry((x, y, z)).or_default().push(i);
                    }
                }
            }
        }
        Self {
            cell,
            segments,
            cells,
        }
    }

    /// The distance from `p` to the nearest segment; infinite where there is
    /// none.
    pub fn distance(&self, p: DVec3) -> f64 {
        let (best, sure) = self.search(p, RINGS);
        if sure {
            return best;
        }
        self.segments
            .iter()
            .map(|&(a, b)| closest_point_on_segment(p, a, b).distance(p))
            .fold(best, f64::min)
    }

    /// The distance from `p` to the nearest segment where it is no more than
    /// `limit`; infinite where it is more.
    pub fn distance_within(&self, p: DVec3, limit: f64) -> f64 {
        let rings = (limit / self.cell).ceil().clamp(0.0, 1e6);
        #[allow(clippy::cast_possible_truncation)]
        let (best, _) = self.search(p, rings as i64 + 1);
        if best <= limit { best } else { f64::INFINITY }
    }

    /// The nearest distance found from `p` in the cells up to `rings` round
    /// its own, and whether nothing farther out can be nearer.
    fn search(&self, p: DVec3, rings: i64) -> (f64, bool) {
        let k = key(p, self.cell);
        let mut best = f64::INFINITY;
        let mut ring = 0;
        while ring <= rings {
            for x in -ring..=ring {
                for y in -ring..=ring {
                    for z in -ring..=ring {
                        if x.abs().max(y.abs()).max(z.abs()) != ring {
                            continue;
                        }
                        let Some(list) = self.cells.get(&(k.0 + x, k.1 + y, k.2 + z)) else {
                            continue;
                        };
                        for &s in list {
                            if let Some(&(a, b)) = self.segments.get(s as usize) {
                                best = best.min(closest_point_on_segment(p, a, b).distance(p));
                            }
                        }
                    }
                }
            }
            // Anything in a ring farther out is at least this far.
            #[allow(clippy::cast_precision_loss)]
            if best <= ring as f64 * self.cell {
                return (best, true);
            }
            ring += 1;
        }
        (best, false)
    }
}

/// The cell holding `p`.
#[allow(clippy::cast_possible_truncation)]
fn key(p: DVec3, cell: f64) -> (i64, i64, i64) {
    let k = |v: f64| (v / cell).floor() as i64;
    (k(p.x), k(p.y), k(p.z))
}

/// The points of closed `lines` no more than `step` apart along them.
fn dense(lines: &[Vec<DVec3>], step: f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    for line in lines {
        for (a, b) in line
            .iter()
            .zip(line.iter().cycle().skip(1))
            .take(line.len())
        {
            let parts = (a.distance(*b) / step).ceil().clamp(1.0, 1e4);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = parts as u32;
            for i in 0..n {
                out.push(a.lerp(*b, f64::from(i) / f64::from(n)));
            }
        }
    }
    out
}

/// How far apart two families of closed lines are at their widest: the
/// farthest any point of either is from the nearest point of the other
/// (the Hausdorff distance), each line sampled `step` apart along it.
pub fn gap(a: &[Vec<DVec3>], b: &[Vec<DVec3>], step: f64) -> f64 {
    let one = |from: &[Vec<DVec3>], to: &[Vec<DVec3>]| {
        let near = Near::new(to, 4.0 * step);
        dense(from, step)
            .into_iter()
            .map(|p| near.distance(p))
            .fold(0.0, f64::max)
    };
    one(a, b).max(one(b, a))
}

/// [`gap`] where it is no more than `limit`; infinite where it is more,
/// found without measuring how much more.
pub fn gap_within(a: &[Vec<DVec3>], b: &[Vec<DVec3>], step: f64, limit: f64) -> f64 {
    let one = |from: &[Vec<DVec3>], to: &[Vec<DVec3>]| {
        let near = Near::new(to, 4.0 * step);
        let mut widest: f64 = 0.0;
        for p in dense(from, step) {
            widest = widest.max(near.distance_within(p, limit));
            if widest > limit {
                break;
            }
        }
        widest
    };
    let g = one(a, b);
    if g > limit {
        return f64::INFINITY;
    }
    let g = g.max(one(b, a));
    if g > limit { f64::INFINITY } else { g }
}

/// How far a revolution before a point is looked for, either way, in
/// revolutions: a sixth.
const ROUND: f64 = 1.0 / 6.0;

/// A line and the revolutions made to each point of it from its first,
/// increasing. A point whose revolutions are NaN is a break in the line: it
/// is not measured, and no segment to or from it is of the line.
pub type Wound<'a> = (&'a [DVec3], &'a [f64]);

/// How far each point of open line `points` is from the line a revolution
/// before it: `revolutions` the revolutions made to each point from the
/// first, increasing, the distance to the nearest segment of the line
/// between a sixth of a revolution either side of one revolution back. NaN
/// for a point less than a revolution from the first, infinite where none is
/// within `limit`. Each point measured on its own, in parallel, so the same
/// on any number of threads.
pub fn behind(points: &[DVec3], revolutions: &[f64], limit: f64) -> Vec<f64> {
    let line = (points, revolutions);
    back(line, limit).into_iter().map(|(g, _)| g).collect()
}

/// How far each point of line `laid` is from it a revolution before, as
/// [`behind`] measures it, and the same with NaN for each point that is, or
/// whose nearest place a revolution before is, farther than `allowed` from
/// line `drawn` at its own revolution: a line laid from `drawn` that has
/// departed from it there. The revolutions of both are counted alike.
pub fn behind_held(
    laid: Wound<'_>,
    drawn: Wound<'_>,
    allowed: f64,
    limit: f64,
) -> (Vec<f64>, Vec<f64>) {
    let off = nearest(laid, drawn, 0.0, limit);
    let on = |i: usize| off.get(i).is_some_and(|&(d, _)| d <= allowed);
    let measured = back(laid, limit);
    let held = measured
        .iter()
        .enumerate()
        .map(|(i, &(g, before))| {
            if on(i) && before.is_some_and(|s| on(s) && on(s + 1)) {
                g
            } else {
                f64::NAN
            }
        })
        .collect();
    (measured.into_iter().map(|(g, _)| g).collect(), held)
}

/// [`nearest`] on `line` itself a revolution before, NaN for a point less
/// than a revolution from its first.
fn back(line: Wound<'_>, limit: f64) -> Vec<(f64, Option<usize>)> {
    let first = line.1.first().copied().unwrap_or(0.0);
    let mut out = nearest(line, line, 1.0, limit);
    for (o, r) in out.iter_mut().zip(line.1) {
        if r - first < 1.0 {
            *o = (f64::NAN, None);
        }
    }
    out
}

/// How far each point of `of` is from `line` at `before` revolutions before
/// its own, to a sixth of one either side, and the segment of `line` nearest
/// it; infinite, with none, where none is within `limit`.
fn nearest(
    of: Wound<'_>,
    (points, revolutions): Wound<'_>,
    before: f64,
    limit: f64,
) -> Vec<(f64, Option<usize>)> {
    let cell = if limit.is_finite() && limit > 0.0 {
        limit
    } else {
        1.0
    };
    let n = points.len().min(revolutions.len());
    let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    for i in 0..n.saturating_sub(1) {
        let (Some(&a), Some(&b), Ok(id)) = (points.get(i), points.get(i + 1), u32::try_from(i))
        else {
            continue;
        };
        let (lo, hi) = (key(a.min(b), cell), key(a.max(b), cell));
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                for z in lo.2..=hi.2 {
                    cells.entry((x, y, z)).or_default().push(id);
                }
            }
        }
    }
    let at = |(&p, &r): (&DVec3, &f64)| -> (f64, Option<usize>) {
        if r.is_nan() {
            return (f64::NAN, None);
        }
        let k = key(p, cell);
        let (from, to) = (r - before - ROUND, r - before + ROUND);
        let mut best = (f64::INFINITY, None);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    for &s in filed(&cells, (k.0 + x, k.1 + y, k.2 + z)) {
                        let s = s as usize;
                        let (Some(&ra), Some(&rb)) = (revolutions.get(s), revolutions.get(s + 1))
                        else {
                            continue;
                        };
                        if ra.is_nan() || rb.is_nan() || ra.max(rb) < from || ra.min(rb) > to {
                            continue;
                        }
                        let (Some(&a), Some(&b)) = (points.get(s), points.get(s + 1)) else {
                            continue;
                        };
                        let d = closest_point_on_segment(p, a, b).distance(p);
                        if d < best.0 {
                            best = (d, Some(s));
                        }
                    }
                }
            }
        }
        if best.0 <= limit {
            best
        } else {
            (f64::INFINITY, None)
        }
    };
    of.0.par_iter().zip(of.1).map(at).collect()
}

/// The segments filed in cell `k` of `cells`; none where it has none.
fn filed(cells: &HashMap<(i64, i64, i64), Vec<u32>>, k: (i64, i64, i64)) -> &[u32] {
    cells.get(&k).map_or(&[], Vec::as_slice)
}
