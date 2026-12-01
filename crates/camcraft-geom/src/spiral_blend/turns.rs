//! The levels of a blend whose lines are a band's turns, no two neighbours
//! farther apart than the stepover anywhere.

use glam::DVec3;

use super::{SpiralBand, gap_within, gradient, lines_at, smallest_angle};
use crate::isoline::IsoLine;
use crate::trigrid::TriSurface;

/// How near the stepover a step's widest gap is closed in on, as a share of
/// it.
pub const WITHIN: f64 = 0.01;

/// How many lines are drawn, at the most, to find one step.
const MAX_TRIES: u32 = 48;

/// How finely each turn is sampled where the gap to the next is measured, the
/// stepover over this: sampled so, the widest gap is short of the true one by
/// at most half a sample times the sine of the angle between the two lines,
/// within the hundredth of a stepover the search closes in to ([`WITHIN`])
/// where the two meet at under 9°, and the spiral as laid is measured again
/// all along and tightened where it is wider. On the held dish, a fourth and
/// a sixteenth post the same programs as an eighth, the sixteenth in twice the
/// time.
const SAMPLES_A_STEPOVER: f64 = 8.0;

/// Where the bracket on a turn's level is this share of the blend's top or
/// narrower, the search stops: a few hundred roundings of a value, far below
/// what the blend is solved to ([`super::TOLERANCE`]), so nothing finer is
/// told apart; a hundred times wider or narrower posts the held dish's
/// programs the same.
const BRACKET: f64 = 1e-13;

/// How many turns a band holds at the most.
const MAX_TURNS: usize = 20_000;

/// Triangles whose smallest angle is less than this, in radians, are not
/// asked their gradient where a better shaped one is crossed: 20°.
const SHAPED: f64 = 0.349;

/// Where a band's turns end.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    /// On its far border, where the blend is one: the border as a line.
    Border(IsoLine),
    /// Round its peak, where what is left inside the last turn is narrower
    /// than a stepover across.
    Peak,
}

/// A band's turns ([`turns`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turns {
    /// Each turn's level, the first the start border's.
    pub levels: Vec<f64>,
    /// Each turn's lines: one closed line each, where all is well.
    pub lines: Vec<Vec<IsoLine>>,
    /// The widest gap from each turn to the next, as measured.
    pub gaps: Vec<f64>,
    /// How many lines were drawn to find the levels.
    pub drawn: u32,
    /// Whether the search for each step, one a gap, ended at its bound
    /// short of the stepover, the step then less than it need be.
    pub bounded: Vec<bool>,
    /// Whether the last step was evened out with the one before.
    pub evened: bool,
    /// On a disc, how far the farthest vertex inside the last turn is from
    /// it.
    pub left: f64,
    /// Whether the turns stopped short of their end: no level beyond the
    /// last could be found within the stepover.
    pub stuck: bool,
    /// On a disc, whether they ended because the next turn would have been
    /// less than a stepover across.
    pub small: bool,
}

/// The points of `lines`, each closed.
fn points(lines: &[IsoLine]) -> Vec<Vec<DVec3>> {
    lines
        .iter()
        .map(|l| l.points.iter().map(|m| m.at).collect())
        .collect()
}

/// The turns of blend `d`, one a vertex of `surface`, over `band`: from
/// `start`, its border where the blend is nought, each next level the
/// largest for which the widest gap from the last line is within
/// `stepover`, to `end`. Each step is estimated as the stepover times the
/// gradient where it is least along the last line, on its well shaped
/// triangles, then the gap between the two lines measured and the level
/// closed in on until it is within a hundredth of the stepover. On a ring
/// the last step lands on the far border, evened out with the one before;
/// on a disc the turns end when every vertex inside the last is within half
/// a stepover of it, or where the next would be less than a stepover across,
/// which is no turn worth cutting.
pub fn turns(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    start: IsoLine,
    end: &End,
    stepover: f64,
) -> Turns {
    let out = Turns {
        levels: vec![0.0],
        lines: vec![vec![start]],
        ..Turns::default()
    };
    grown(surface, d, band, end, (stepover, &[]), out)
}

/// [`turns`] chosen again from turn `from` on, the turns to it kept as
/// `prior` found them, the step from turn `k` to the next held within
/// `tight[k]` of the stepover, and within the whole of it where `tight` has
/// no `k`: a step tightened where the spiral between two turns was found
/// farther than the stepover from itself a revolution before. Round a peak
/// the turns end as they do at the whole stepover.
pub fn tightened(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    end: &End,
    (stepover, tight): (f64, &[f64]),
    (prior, from): (&Turns, usize),
) -> Turns {
    let keep = from.min(prior.levels.len().saturating_sub(1));
    let out = Turns {
        levels: prior.levels.iter().take(keep + 1).copied().collect(),
        lines: prior.lines.iter().take(keep + 1).cloned().collect(),
        gaps: prior.gaps.iter().take(keep).copied().collect(),
        drawn: prior.drawn,
        bounded: prior.bounded.iter().take(keep).copied().collect(),
        ..Turns::default()
    };
    grown(surface, d, band, end, (stepover, tight), out)
}

/// `out`'s turns grown on from its last to `end`, the step from turn `k`
/// within `tight[k]` of `stepover` ([`tightened`]).
fn grown(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    end: &End,
    (stepover, tight): (f64, &[f64]),
    mut out: Turns,
) -> Turns {
    let step = stepover / SAMPLES_A_STEPOVER;
    let within = |k: usize| stepover * tight.get(k).copied().unwrap_or(1.0).clamp(0.0, 1.0);
    let value = |n: u32| d.get(n as usize).copied().unwrap_or(f64::NAN);
    // The peak in the count's order, so that it is the highest point counted.
    let local: Vec<f64> = band.nodes.iter().map(|&n| value(n)).collect();
    let (peak_node, peak) = super::highest(&local)
        .and_then(|l| band.nodes.get(l as usize))
        .map_or((u32::MAX, f64::NEG_INFINITY), |&n| (n, value(n)));
    let top = match end {
        End::Border(_) => 1.0,
        End::Peak => peak,
    };
    let far = match end {
        End::Border(line) => Some(points(std::slice::from_ref(line))),
        End::Peak => None,
    };
    while out.levels.len() < MAX_TURNS {
        let c = out.levels.last().copied().unwrap_or(0.0);
        let target = within(out.levels.len().saturating_sub(1));
        let cur = points(out.lines.last().map_or(&[][..], Vec::as_slice));
        if let Some(far) = &far {
            let g = gap_within(&cur, far, step, 2.0 * stepover);
            if g <= target {
                out.levels.push(1.0);
                out.lines.push(match end {
                    End::Border(line) => vec![line.clone()],
                    End::Peak => Vec::new(),
                });
                out.gaps.push(g);
                out.bounded.push(false);
                even(surface, d, band, &mut out, (stepover, &within));
                return out;
            }
        } else {
            let left = left_inside(surface, d, band, (c, &cur), (peak_node, stepover));
            if left <= 0.5 * stepover {
                out.left = left;
                return out;
            }
        }
        let least = least_gradient(surface, d, out.lines.last().map_or(&[][..], Vec::as_slice));
        let est = target * least;
        let (mut lo, mut hi) = (c, top);
        let mut lo_found: Option<(Vec<IsoLine>, f64)> = None;
        let mut t = if est.is_finite() && est > 0.0 && c + est < hi {
            c + est
        } else {
            0.5 * (lo + hi)
        };
        let mut reached = false;
        for i in 0..MAX_TRIES {
            let lines = lines_at(surface, d, band, t);
            out.drawn += 1;
            let g = if lines.is_empty() {
                f64::INFINITY
            } else {
                gap_within(&cur, &points(&lines), step, 2.0 * stepover)
            };
            if g <= target {
                lo = t;
                lo_found = Some((lines, g));
                if g >= (1.0 - WITHIN) * target {
                    reached = true;
                    break;
                }
            } else {
                hi = t;
            }
            // In proportion to the gap where it is known, every other try;
            // halving else.
            let guess = c + (t - c) * ((1.0 - 0.5 * WITHIN) * target / g);
            t = if i % 2 == 0 && g.is_finite() && g > 0.0 && guess > lo && guess < hi {
                guess
            } else {
                0.5 * (lo + hi)
            };
            if hi - lo <= BRACKET * top.abs().max(1.0) {
                break;
            }
        }
        let Some((lines, g)) = lo_found else {
            out.stuck = true;
            return out;
        };
        // Round a peak, a line less than a stepover across is no turn: the
        // turns end at the one before.
        if far.is_none() && across(&points(&lines), stepover) < stepover {
            out.small = true;
            out.left = left_inside(surface, d, band, (c, &cur), (peak_node, f64::INFINITY));
            return out;
        }
        out.levels.push(lo);
        out.lines.push(lines);
        out.gaps.push(g);
        out.bounded.push(!reached);
    }
    out.stuck = true;
    out
}

/// How far across closed `lines` are at their widest: the greatest distance
/// between two of their points, where it is less than `limit`; infinite for
/// lines longer than eight times `limit`, which no line so small is unless
/// it wanders.
fn across(lines: &[Vec<DVec3>], limit: f64) -> f64 {
    let all: Vec<DVec3> = lines.iter().flatten().copied().collect();
    let length: f64 = lines
        .iter()
        .map(|l| {
            l.iter()
                .zip(l.iter().cycle().skip(1))
                .take(l.len())
                .map(|(a, b)| a.distance(*b))
                .sum::<f64>()
        })
        .sum();
    if length > 8.0 * limit {
        return f64::INFINITY;
    }
    let mut widest: f64 = 0.0;
    for (i, a) in all.iter().enumerate() {
        for b in all.iter().skip(i + 1) {
            widest = widest.max(a.distance(*b));
        }
    }
    widest
}

/// The least size of `d`'s gradient on the triangles `lines` run through,
/// the well shaped ones where any is.
fn least_gradient(surface: &impl TriSurface, d: &[f64], lines: &[IsoLine]) -> f64 {
    let mut shaped = f64::INFINITY;
    let mut any = f64::INFINITY;
    for m in lines.iter().flat_map(|l| &l.points) {
        let Some(c) = surface.triangle(m.onward) else {
            continue;
        };
        let p = c.map(|n| surface.point(n).unwrap_or(DVec3::NAN));
        let v = c.map(|n| d.get(n as usize).copied().unwrap_or(f64::NAN));
        let Some(g) = gradient(p, v).filter(|g| g.is_finite() && *g > 0.0) else {
            continue;
        };
        any = any.min(g);
        if smallest_angle(p) >= SHAPED {
            shaped = shaped.min(g);
        }
    }
    if shaped.is_finite() { shaped } else { any }
}

/// How far the farthest of `band`'s vertices above `level` is from `line`,
/// the line at that level; asked only where the peak, `peak`, is within a
/// stepover of the line, and otherwise infinite.
fn left_inside(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    (level, line): (f64, &[Vec<DVec3>]),
    (peak, stepover): (u32, f64),
) -> f64 {
    let near = super::Near::new(line, 0.5 * stepover);
    let Some(top) = surface.point(peak) else {
        return f64::INFINITY;
    };
    if near.distance(top) > stepover {
        return f64::INFINITY;
    }
    band.nodes
        .iter()
        .filter(|&&n| d.get(n as usize).is_some_and(|&v| v > level))
        .filter_map(|&n| surface.point(n))
        .map(|p| near.distance(p))
        .fold(0.0, f64::max)
}

/// The last two steps of `turns`, to its far border, evened out: the level
/// before the border moved so that the widest gap either side of it is the
/// same share of what it is to be within, `within` of the step's number,
/// where both stay within it; `stepover` the whole step.
fn even(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    turns: &mut Turns,
    (stepover, within): (f64, &impl Fn(usize) -> f64),
) {
    let step = stepover / SAMPLES_A_STEPOVER;
    let n = turns.levels.len();
    if n < 3 {
        return;
    }
    let (w0, w1) = (within(n - 3), within(n - 2));
    if !(w0 > 0.0 && w1 > 0.0) {
        return;
    }
    let (Some(&a), Some(before), Some(far)) = (
        turns.levels.get(n - 3),
        turns.lines.get(n - 3).map(|l| points(l)),
        turns.lines.get(n - 1).map(|l| points(l)),
    ) else {
        return;
    };
    let (mut lo, mut hi) = (a, 1.0);
    let mut best: Option<(f64, Vec<IsoLine>, f64, f64, f64)> = None;
    for _ in 0..MAX_TRIES / 2 {
        let t = 0.5 * (lo + hi);
        let lines = lines_at(surface, d, band, t);
        turns.drawn += 1;
        if lines.is_empty() {
            break;
        }
        let p = points(&lines);
        let (g0, g1) = (
            gap_within(&before, &p, step, 2.0 * stepover),
            gap_within(&p, &far, step, 2.0 * stepover),
        );
        // How much of what each is to be within it takes, the more.
        let share = (g0 / w0).max(g1 / w1);
        if g0 <= w0 && g1 <= w1 && best.as_ref().is_none_or(|b| share < b.4) {
            best = Some((t, lines, g0, g1, share));
        }
        if g0 / w0 < g1 / w1 {
            lo = t;
        } else {
            hi = t;
        }
        if (g0 / w0 - g1 / w1).abs() <= WITHIN {
            break;
        }
    }
    let old = (turns.gaps.get(n - 3).copied().unwrap_or(0.0) / w0)
        .max(turns.gaps.get(n - 2).copied().unwrap_or(0.0) / w1);
    if let Some((t, lines, g0, g1, share)) = best
        && share <= old.max(1.0)
    {
        if let Some(l) = turns.levels.get_mut(n - 2) {
            *l = t;
        }
        if let Some(l) = turns.lines.get_mut(n - 2) {
            *l = lines;
        }
        if let Some(g) = turns.gaps.get_mut(n - 3) {
            *g = g0;
        }
        if let Some(g) = turns.gaps.get_mut(n - 2) {
            *g = g1;
        }
        turns.evened = true;
    }
}
