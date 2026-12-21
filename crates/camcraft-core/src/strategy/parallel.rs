//! Parallel (raster) finishing.
//!
//! The simplest 3D finishing strategy, and the one that proves the pipeline: sweep
//! the tool along evenly spaced straight lines and let it ride the surface. Each
//! line is laid on the part as every finish lays its lines ([`crate::strategy::lay`]):
//! sampled exactly, refined to the tolerance, and broken where it must be.
//!
//! # Gaps become links, not guesses
//!
//! Where nothing lies under the tool the pass simply stops, and the connection to
//! the next one is marked [`MoveRole::Link`] for the linker to resolve. The strategy
//! does not invent a traverse it has no business planning.
//!
//! # Kept to a boundary by clipping lines, not probes
//!
//! Kept to picked faces ([`parallel_finish_within`]), each line is cut exactly to
//! where it crosses the boundary, and each piece swept on its own. Asking the
//! drop-cutter for nothing outside instead would end every pass up to a sample
//! short of the boundary, and count each as a coverage break.

use camcraft_geom::contour::Region;
use camcraft_geom::steps::bounded_count;
use glam::{DVec2, dvec2, dvec3};
use rayon::prelude::*;

use crate::control::Watch;
use crate::cutter::keep_out::KeepOut;
use crate::cutter::surfaces::Seat;
use crate::path::toolpath::{Lay, Toolpath};
use crate::strategy::emit::{Emit, Run};
use crate::strategy::lay::{LayParams, LayReport, Line, runs_of};
use crate::strategy::{StrategyError, check};

/// How to lay out the passes.
#[derive(Debug, Clone, PartialEq)]
pub struct ParallelParams {
    /// Pass direction, in radians. Zero runs along +X.
    pub angle: f64,
    /// Cutting feed rate, in mm/min.
    pub feed: f64,
    /// How each pass is laid on the part. Its seed is also the distance
    /// between neighbouring passes, the stepover.
    pub lay: LayParams,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

/// Sweep the tool held over the part, `seat`, along parallel lines across
/// `[min, max]`.
///
/// Returns the path together with a report. The path contains [`MoveRole::Cut`] runs
/// separated by [`MoveRole::Link`] moves; it is not yet machinable, and the linker
/// turns those links into real traverses.
pub fn parallel_finish(
    seat: &Seat<'_>,
    min: DVec2,
    max: DVec2,
    params: &ParallelParams,
) -> Result<(Toolpath, LayReport), StrategyError> {
    parallel_finish_within(seat, min, max, None, params)
}

/// As [`parallel_finish`], with the tool's centre kept inside `boundary` as well
/// as `[min, max]`.
///
/// The lines are laid across the boundary rather than the rectangle, centred on it
/// so neither side is a whole stepover short. Without a boundary this is
/// `parallel_finish`, move for move.
///
/// The lines are sampled in parallel, each with scratch space of its own, and
/// written into the path in order.
pub fn parallel_finish_within(
    seat: &Seat<'_>,
    min: DVec2,
    max: DVec2,
    boundary: Option<&Region>,
    params: &ParallelParams,
) -> Result<(Toolpath, LayReport), StrategyError> {
    check("stepover", params.lay.seed)?;
    check("tolerance", params.lay.tolerance)?;
    check("feed", params.feed)?;
    check("max_cut_step", params.lay.max_cut_step)?;
    if !params.angle.is_finite() {
        return Err(StrategyError::BadParameter {
            name: "angle",
            value: params.angle,
        });
    }
    if !(min.x < max.x && min.y < max.y) {
        return Err(StrategyError::EmptyRegion { min, max });
    }

    let (sin, cos) = params.angle.sin_cos();
    let along = dvec2(cos, sin);
    let across = dvec2(-sin, cos);

    // Project the region corners onto both axes to find the sweep extents.
    let corners = [min, dvec2(max.x, min.y), max, dvec2(min.x, max.y)];
    let span = |axis: DVec2| {
        corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
            let v = c.dot(axis);
            (lo.min(v), hi.max(v))
        })
    };
    let (u0, u1) = span(along);
    let (mut v0, mut v1) = span(across);
    let mut start = v0;
    if let Some(b) = boundary {
        // Across the boundary, where it lies within the rectangle.
        let (lo, hi) =
            b.rings()
                .iter()
                .flat_map(|r| r.points())
                .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                    let v = p.dot(across);
                    (lo.min(v), hi.max(v))
                });
        (v0, v1) = (v0.max(lo), v1.min(hi));
        if v0.is_nan() || v1.is_nan() || v0 >= v1 {
            return Ok((Toolpath::new(), LayReport::default()));
        }
        let n = ((v1 - v0) / params.lay.seed).floor();
        start = v0 + (v1 - v0 - n * params.lay.seed) / 2.0;
    }

    let lines = bounded_count(((v1 - start) / params.lay.seed).floor() + 1.0);
    let keep = KeepOut::new(seat, params.lay.tolerance);

    // Each line's runs, in order; none once it is to stop. Timed as the
    // stage `lay`, each line a piece of it, and `write` (decision 0126).
    let share = 1.0 / f64::from(lines.max(1));
    let laying = params.watch.timer().start("lay");
    let swept: Vec<(Vec<Run>, LayReport)> = (0..lines)
        .into_par_iter()
        .map_init(Vec::new, |scratch, i| {
            laying.busy(|| {
                let mut found = LayReport::default();
                if params.watch.stopped() {
                    return (Vec::new(), found);
                }
                params.watch.add(share);
                let v = start + f64::from(i) * params.lay.seed;
                // Zigzag: reverse alternate passes so the tool does not traverse back.
                let reversed = i % 2 == 1;
                let mut pieces = match boundary {
                    None => vec![(u0, u1)],
                    Some(b) => b
                        .spans(along, v)
                        .into_iter()
                        .map(|(a, b)| (a.max(u0), b.min(u1)))
                        .filter(|(a, b)| a < b)
                        .collect(),
                };
                if reversed {
                    pieces.reverse();
                }

                let mut runs = Vec::new();
                for (p0, p1) in pieces {
                    let (a, b) = if reversed { (p1, p0) } else { (p0, p1) };
                    runs.extend(swept(
                        seat,
                        (along, across, v),
                        (a, b),
                        params,
                        (&keep, scratch, &mut found),
                    ));
                }
                if params.watch.showing() {
                    params.watch.show(runs.iter().map(Run::shown));
                }
                (runs, found)
            })
        })
        .collect();
    laying.end();
    params.watch.check()?;

    let _writing = params.watch.timer().start("write");
    let mut emit = Emit::new(params.feed);
    // Every pass runs over the part, where the tool rests on it, each the
    // other way from the one before, whichever way that cuts.
    emit.told.lay = Some(Lay::OverPart);
    emit.told.held_to_way = Some(false);
    let mut report = LayReport::default();
    for (runs, found) in swept {
        report += found;
        for run in &runs {
            emit.emit(run)?;
        }
    }
    report.passes = emit.passes;
    Ok((emit.path, report))
}

/// The line along `along` at `v` across, from `a` to `b` along it, laid on
/// the part as every pass is: its runs.
fn swept(
    seat: &Seat<'_>,
    (along, across, v): (DVec2, DVec2, f64),
    (a, b): (f64, f64),
    params: &ParallelParams,
    (keep, scratch, found): (&KeepOut<'_>, &mut Vec<u32>, &mut LayReport),
) -> Vec<Run> {
    let mut samples = Vec::new();
    Line {
        probe: |u: f64| {
            let p = along * u + across * v;
            seat.drop_at_in(p.x, p.y, scratch)
                .map(|z| dvec3(p.x, p.y, z))
        },
        params: &params.lay,
        out: &mut samples,
        report: found,
        keep: Some(keep),
    }
    .sweep(a, b);
    runs_of(samples, false, params.lay.max_cut_step, found)
}

/// Lines along `params.angle` over `region`, a stepover apart, cut strip by
/// strip and back and forth within each: for ground whose pieces a line
/// crosses more than once, as a ring round a hollow, where
/// [`parallel_finish_within`]'s line by line would link a pass's end on one
/// side to the next's start across whatever lies between.
///
/// A strip is the spans of neighbouring lines each of which overlaps, seen
/// along the lines, the span before it and only it, the span before it
/// overlapping only it: so each pass ends beside where the next begins, on
/// the same side. Where a piece of the region forks or joins, a strip ends
/// and others begin. Strips are cut in the order of their first line, and
/// within each each pass the other way from the one before. The lines are
/// centred across the region, as [`parallel_finish_within`]'s are.
pub fn parallel_strips(
    seat: &Seat<'_>,
    region: &Region,
    params: &ParallelParams,
) -> Result<(Toolpath, LayReport), StrategyError> {
    check("stepover", params.lay.seed)?;
    check("tolerance", params.lay.tolerance)?;
    check("feed", params.feed)?;
    check("max_cut_step", params.lay.max_cut_step)?;
    let (sin, cos) = params.angle.sin_cos();
    let along = dvec2(cos, sin);
    let across = dvec2(-sin, cos);
    let (lo, hi) =
        region
            .rings()
            .iter()
            .flat_map(|r| r.points())
            .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                let v = p.dot(across);
                (lo.min(v), hi.max(v))
            });
    if lo.partial_cmp(&hi) != Some(std::cmp::Ordering::Less) {
        return Ok((Toolpath::new(), LayReport::default()));
    }
    let seed = params.lay.seed;
    let n = ((hi - lo) / seed).floor();
    let start = lo + (hi - lo - n * seed) / 2.0;
    let at = |i: usize| start + seed * f64::from(u32::try_from(i).unwrap_or(u32::MAX));
    let lines = usize::try_from(bounded_count(n + 1.0)).unwrap_or(0);
    let spans: Vec<Vec<(f64, f64)>> = (0..lines).map(|i| region.spans(along, at(i))).collect();
    let strips = strips(&spans);
    let keep = KeepOut::new(seat, params.lay.tolerance);
    // Each pass, strip by strip, each the other way from the one before.
    let passes: Vec<(usize, (f64, f64), bool)> = strips
        .iter()
        .flat_map(|strip| {
            strip
                .iter()
                .enumerate()
                .map(|(k, &(i, span))| (i, span, k % 2 == 1))
        })
        .collect();
    let share = 1.0 / f64::from(u32::try_from(passes.len().max(1)).unwrap_or(u32::MAX));
    let swept_passes: Vec<(Vec<Run>, LayReport)> = passes
        .par_iter()
        .map_init(Vec::new, |scratch, &(i, (u0, u1), reversed)| {
            let mut found = LayReport::default();
            if params.watch.stopped() {
                return (Vec::new(), found);
            }
            params.watch.add(share);
            let (a, b) = if reversed { (u1, u0) } else { (u0, u1) };
            let runs = swept(
                seat,
                (along, across, at(i)),
                (a, b),
                params,
                (&keep, scratch, &mut found),
            );
            if params.watch.showing() {
                params.watch.show(runs.iter().map(Run::shown));
            }
            (runs, found)
        })
        .collect();
    params.watch.check()?;
    let mut emit = Emit::new(params.feed);
    emit.told.lay = Some(Lay::OverPart);
    emit.told.held_to_way = Some(false);
    let mut report = LayReport::default();
    for (runs, found) in swept_passes {
        report += found;
        for run in &runs {
            emit.emit(run)?;
        }
    }
    report.passes = emit.passes;
    Ok((emit.path, report))
}

/// The strips of `spans`, each line's spans in order along it ([`parallel_strips`]):
/// each a list of (line, span), in the order of their first line.
fn strips(spans: &[Vec<(f64, f64)>]) -> Vec<Vec<(usize, (f64, f64))>> {
    let overlap = |a: (f64, f64), b: (f64, f64)| a.0 < b.1 && b.0 < a.1;
    let mut used: Vec<Vec<bool>> = spans.iter().map(|s| vec![false; s.len()]).collect();
    let mut out = Vec::new();
    for (i, line) in spans.iter().enumerate() {
        for k in 0..line.len() {
            if used.get(i).and_then(|u| u.get(k)).copied().unwrap_or(true) {
                continue;
            }
            let mut strip = Vec::new();
            let (mut li, mut lk) = (i, k);
            loop {
                if let Some(u) = used.get_mut(li).and_then(|u| u.get_mut(lk)) {
                    *u = true;
                }
                let Some(&span) = spans.get(li).and_then(|s| s.get(lk)) else {
                    break;
                };
                strip.push((li, span));
                let here = spans.get(li).map_or(&[][..], Vec::as_slice);
                let next = spans.get(li + 1).map_or(&[][..], Vec::as_slice);
                let after: Vec<usize> = (0..next.len())
                    .filter(|&j| next.get(j).is_some_and(|&s| overlap(span, s)))
                    .collect();
                let [j] = after.as_slice() else {
                    break;
                };
                let Some(&s) = next.get(*j) else {
                    break;
                };
                let before = here.iter().filter(|&&h| overlap(h, s)).count();
                let free = !used
                    .get(li + 1)
                    .and_then(|u| u.get(*j))
                    .copied()
                    .unwrap_or(true);
                if before != 1 || !free {
                    break;
                }
                (li, lk) = (li + 1, *j);
            }
            out.push(strip);
        }
    }
    out
}
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
