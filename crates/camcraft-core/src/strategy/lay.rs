//! A line laid on the part: the tool's tip found along it, sampled and refined
//! until the path between samples is within the tolerance of the part, and
//! broken where nothing is under the tool, at a wall, and down a plunge. What
//! every finish that rides the part shares: parallel finishing's passes, a
//! pattern's lines dropped onto the part, Scallop's, pencil's and the 3D
//! spiral's, and the linker's way over the part ([`follow`]).
//!
//! # Sampled from the exact query, not the grid
//!
//! Every point is an exact drop of the tool onto the part ([`Seat`]), never
//! from an interpolated height map. Between grid nodes an interpolant passes
//! *below* a convex surface, and below is a gouge. The grid is for areal
//! questions; this is a path.
//!
//! # Refinement is adaptive and bounded
//!
//! A fixed sample spacing is either too coarse on curvature or ruinously fine on
//! flats. Instead each span is split while its midpoint deviates from the chord by
//! more than the tolerance, up to a fixed number of halvings. Bounded, so a
//! pathological surface produces a coarse path and a diagnostic
//! ([`LayReport::refinement_limited`]) rather than a hang.

use camcraft_geom::steps::bounded_count;
use camcraft_toolpath::cutter::keep_out::KeepOut;
use camcraft_toolpath::cutter::placed::Placed;
use camcraft_toolpath::cutter::surfaces::Seat;
use camcraft_toolpath::path::toolpath::PLUNGE_RATIO;
use glam::{DVec2, DVec3, dvec3};
use rayon::prelude::*;

use crate::strategy::emit::Run;

/// How a line is laid on the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayParams {
    /// Distance between the samples a line is seeded with before it is
    /// refined, in millimetres: it bounds how small a feature can be missed
    /// entirely.
    pub seed: f64,
    /// Chordal tolerance for refinement, in millimetres.
    pub tolerance: f64,
    /// Largest Z drop, in millimetres, that may be traversed as a cutting move.
    ///
    /// Where the CL surface is discontinuous — any tool crossing a vertical wall —
    /// two adjacent samples can sit far apart in Z while barely separated in XY.
    /// Both are correct. Joining them with a cut is not: it is a full-depth plunge
    /// at cutting feed. Past this drop the line is broken instead, and the linker
    /// turns the break into a retract, a traverse and a controlled plunge.
    pub max_cut_step: f64,
}

/// The most times a span is halved while out of tolerance: twelve make a seed
/// span 4096 pieces, a micron each on a seed of four millimetres. The bound,
/// counted where a span reaches it ([`LayReport::refinement_limited`]), so a
/// surface no chord can follow gives a coarser path and a diagnostic, never a
/// hang.
const MAX_DEPTH: u32 = 12;

/// What happened while laying lines on the part, beyond the lines themselves.
///
/// Returned rather than logged, because silently emitting a path that hit its
/// refinement limit is exactly the failure this project refuses to have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayReport {
    /// Spans halved as often as refinement may while still out of tolerance.
    /// Non-zero means the path is coarser than requested.
    pub refinement_limited: u64,
    /// Spans that shrank below the geometric limit while still out of tolerance.
    ///
    /// This is the signature of a genuine discontinuity in the CL surface — a flat
    /// mill crossing a step, or any tool passing a vertical wall — where no chord
    /// can follow the surface however finely it is split. Expected on most real
    /// parts, and distinct from giving up early, which is why it is counted
    /// separately. Every emitted point is still exactly on the surface.
    pub discontinuities: u64,
    /// Contiguous runs of cutting produced.
    pub passes: u64,
    /// Passes broken because coverage ended part-way through a span.
    ///
    /// The tool reaches no material somewhere between two samples, so the two sides
    /// must not be joined by a cut. Common on the outermost scanlines, which graze
    /// the edge of the part.
    pub coverage_breaks: u64,
    /// Passes broken because the surface dropped further than `max_cut_step`,
    /// at a wall or down a face steeper than [`PLUNGE_RATIO`].
    ///
    /// Not a fault. Each one is a plunge that would otherwise have been cut at
    /// feed, and is now a retract and a controlled re-entry.
    pub wall_breaks: u64,
    /// Rings round the walls the passes leave to them, as an operation finishes
    /// its steep ground: none for a sweep alone.
    pub walls: u64,
    /// Passes broken because a span that could be split no further could not
    /// be shown to keep out of the part ([`KeepOut`]): the tool cannot follow
    /// the part there without cutting into it, so it lifts and comes back down.
    pub not_clear: u64,
}

impl std::ops::AddAssign for LayReport {
    fn add_assign(&mut self, other: Self) {
        let Self {
            refinement_limited,
            discontinuities,
            passes,
            coverage_breaks,
            wall_breaks,
            walls,
            not_clear,
        } = other;
        self.walls += walls;
        self.not_clear += not_clear;
        self.refinement_limited += refinement_limited;
        self.discontinuities += discontinuities;
        self.passes += passes;
        self.coverage_breaks += coverage_breaks;
        self.wall_breaks += wall_breaks;
    }
}

impl LayReport {
    /// Whether anything needs the caller's attention.
    ///
    /// Discontinuities do not count: they are a property of the part, not a
    /// shortcoming of the path.
    pub fn is_clean(&self) -> bool {
        self.refinement_limited == 0
    }
}

/// The tool's tip on the part along the line from `from` to `to`, as a pass
/// would sample it: seeded every `seed` millimetres and refined until the path
/// between samples is within `tolerance` of the part. Only points with part under
/// the tool; walls are kept, not broken at.
///
/// For the linker, to take a link over the part without reaching into it.
pub(crate) fn follow(
    seat: &Seat<'_>,
    from: DVec2,
    to: DVec2,
    tolerance: f64,
    seed: f64,
) -> Vec<DVec3> {
    if from.distance(to) < 1e-9 {
        return seat
            .drop_at(from.x, from.y)
            .map(|z| vec![dvec3(from.x, from.y, z)])
            .unwrap_or_default();
    }
    let params = LayParams {
        seed,
        tolerance,
        max_cut_step: f64::INFINITY,
    };
    let mut report = LayReport::default();
    sample_polyline(seat, &[from, to], false, (&params, None), &mut report)
        .into_iter()
        .flatten()
        .map(Placed::at)
        .collect()
}

/// The tool's tip on the part along the polyline `points`, closed back to its
/// first point if `closed`: sampled and refined as a parallel pass is, segment by
/// segment, and broken where it is as a parallel pass is, where nothing is under
/// the tool, at a wall, and down a steep stretch.
///
/// A closed line unbroken comes back closed. One broken is started where it
/// breaks, so no run crosses the join.
pub(crate) fn sweep_polyline(
    seat: &Seat<'_>,
    points: &[DVec2],
    closed: bool,
    params: &LayParams,
    report: &mut LayReport,
) -> Vec<Run> {
    let keep = KeepOut::new(seat, params.tolerance);
    let samples = sample_polyline(seat, points, closed, (params, Some(&keep)), report);
    runs_of(samples, closed, params.max_cut_step, report)
}

/// Segments of a long open line sampled together, each such stretch on a
/// thread of its own.
const CHUNK: usize = 512;

/// As [`sweep_polyline`], for an open line: a long one sampled a stretch of
/// [`CHUNK`] segments at a time in parallel, each stretch from its first point
/// afresh, then joined and broken as one. The stretches are the line's own,
/// whatever the number of cores, so the result is too.
pub(crate) fn sweep_open_polyline(
    seat: &Seat<'_>,
    points: &[DVec2],
    params: &LayParams,
    report: &mut LayReport,
) -> Vec<Run> {
    if points.len() <= 2 * CHUNK {
        return sweep_polyline(seat, points, false, params, report);
    }
    let starts: Vec<usize> = (0..points.len() - 1).step_by(CHUNK).collect();
    let keep = KeepOut::new(seat, params.tolerance);
    let stretches: Vec<(Vec<Option<Placed>>, LayReport)> = starts
        .par_iter()
        .map(|&a| {
            let b = (a + CHUNK).min(points.len() - 1);
            let mut found = LayReport::default();
            let stretch = points.get(a..=b).unwrap_or_default();
            let samples = sample_polyline(seat, stretch, false, (params, Some(&keep)), &mut found);
            (samples, found)
        })
        .collect();
    let mut samples = Vec::new();
    for (k, (some, found)) in stretches.into_iter().enumerate() {
        *report += found;
        // Each stretch after the first starts where the last ended, sampled.
        samples.extend(some.into_iter().skip(usize::from(k > 0)));
    }
    runs_of(samples, false, params.max_cut_step, report)
}

/// The tool's tip on the part along `points`, closed back to the first if
/// `closed`: each segment sampled and refined, `None` where nothing is under
/// the tool.
fn sample_polyline(
    seat: &Seat<'_>,
    points: &[DVec2],
    closed: bool,
    (params, keep): (&LayParams, Option<&KeepOut<'_>>),
    report: &mut LayReport,
) -> Vec<Option<Placed>> {
    // The drop-cutter's list of triangles, made once for the whole line.
    let mut scratch = Vec::new();
    let mut samples: Vec<Option<Placed>> = Vec::new();
    let ends = points.iter().zip(
        points
            .iter()
            .skip(1)
            .chain(points.first().filter(|_| closed)),
    );
    for (&from, &to) in ends {
        let length = from.distance(to);
        if length < 1e-12 {
            continue;
        }
        let along = (to - from) / length;
        // Each segment starts where the last ended, already sampled.
        let start = samples.last().copied();
        let mut line = Line {
            probe: |u: f64| {
                let p = from + along * u;
                seat.place_in(p.x, p.y, &mut scratch)
            },
            params,
            out: &mut samples,
            report,
            keep,
        };
        match start {
            Some(first) => line.sweep_on(first, 0.0, length),
            None => line.sweep(0.0, length),
        }
    }

    samples
}

/// A line's samples as runs, broken where it is as a parallel pass is: where
/// nothing is under the tool, and down a stretch steeper than a plunge that
/// falls or climbs further than max_cut_step. Every point of a run is one an
/// exact question placed ([`Placed`]).
pub(crate) fn runs_of(
    samples: Vec<Option<Placed>>,
    closed: bool,
    max_cut_step: f64,
    report: &mut LayReport,
) -> Vec<Run> {
    let mut samples: Vec<Option<DVec3>> = samples.into_iter().map(|p| p.map(Placed::at)).collect();
    if closed && samples.len() > 2 {
        // The join is the first point, sampled again at the end.
        samples.pop();
        if samples.iter().all(Option::is_some) {
            return ring(
                samples.into_iter().flatten().collect(),
                max_cut_step,
                report,
            );
        }
        // Broken: started at a break, so no run crosses the join.
        if let Some(at) = samples.iter().position(Option::is_none) {
            samples.rotate_left(at);
        }
    }
    open_runs(
        samples
            .split(|p| p.is_none())
            .flat_map(|run| {
                let run: Vec<DVec3> = run.iter().filter_map(|p| *p).collect();
                break_steep(run, max_cut_step, report)
            })
            .collect(),
    )
}

/// `run`, broken where it falls or climbs further than a cut step while steeper
/// than a plunge, as a parallel pass is ([`break_steep`]): a closed one as a
/// ring sampled all the way round is ([`ring`]). For a pass whose points are
/// found otherwise, as a pencil's.
pub(crate) fn broken_steep(run: Run, max_cut_step: f64, report: &mut LayReport) -> Vec<Run> {
    if run.closed {
        ring(run.points, max_cut_step, report)
    } else {
        open_runs(break_steep(run.points, max_cut_step, report))
    }
}

/// A closed line sampled all the way round without a break: one closed run, or,
/// broken down steep stretches, the runs between them, those either side of the
/// join made one.
fn ring(mut points: Vec<DVec3>, max_cut_step: f64, report: &mut LayReport) -> Vec<Run> {
    // Judged steep all the way round, back to where it started.
    if let Some(&first) = points.first() {
        points.push(first);
    }
    let mut runs: Vec<Vec<DVec3>> = break_steep(points, max_cut_step, report)
        .into_iter()
        .filter(|run| run.len() >= 2)
        .collect();
    if let [whole] = runs.as_mut_slice()
        && whole.first() == whole.last()
    {
        whole.pop();
        return vec![Run {
            points: std::mem::take(whole),
            closed: true,
            first: Vec::new(),
        }];
    }
    if runs.len() > 1
        && let (Some(last), Some(first)) = (runs.last(), runs.first())
        && last.last() == first.first()
    {
        let head = runs.remove(0);
        if let Some(last) = runs.last_mut() {
            last.extend(head.into_iter().skip(1));
        }
    }
    open_runs(runs)
}

/// `runs` as open runs, those of fewer than two points left out.
fn open_runs(runs: Vec<Vec<DVec3>>) -> Vec<Run> {
    runs.into_iter()
        .filter(|run| run.len() >= 2)
        .map(|points| Run {
            points,
            closed: false,
            first: Vec::new(),
        })
        .collect()
}

/// Break a run wherever it falls, or climbs, further than `max_cut_step` while
/// steeper than [`PLUNGE_RATIO`].
///
/// Refinement only breaks at a genuine discontinuity. A steep face that is
/// straight passes the chord test at once, so a pass would ride down it at
/// cutting feed; and split finely, each move alone falls little while the whole
/// still plunges. So the run is judged here, as the gate judges it: by each
/// continuous steep stretch in full. Both directions, because ordering may reverse
/// a pass and turn a climb into a descent.
///
/// The stretch is left out: the linker retracts from its top and plunges, at the
/// plunge feed, to its foot.
fn break_steep(run: Vec<DVec3>, max_cut_step: f64, report: &mut LayReport) -> Vec<Vec<DVec3>> {
    // How far a segment falls (negative: climbs), when it is steeper than the ratio.
    let steep = |a: DVec3, b: DVec3| -> Option<f64> {
        let fall = a.z - b.z;
        let flat = (b.truncate() - a.truncate()).length();
        (fall.abs() > flat * PLUNGE_RATIO).then_some(fall)
    };
    let mut out = Vec::new();
    let mut piece: Vec<DVec3> = Vec::new();
    let mut i = 0;
    while let Some(&p) = run.get(i) {
        piece.push(p);
        // The steep stretch starting here, all one way: where it ends and how far.
        let mut j = i;
        let mut total = 0.0;
        while let (Some(&a), Some(&b)) = (run.get(j), run.get(j + 1)) {
            let Some(f) = steep(a, b) else { break };
            if j > i && (f > 0.0) != (total > 0.0) {
                break;
            }
            total += f;
            j += 1;
        }
        if total.abs() > max_cut_step {
            report.wall_breaks += 1;
            out.push(std::mem::take(&mut piece));
            i = j;
        } else {
            i += 1;
        }
    }
    out.push(piece);
    out
}

/// Refinement stops once a span is this many tolerances wide.
///
/// Below it, the surface is discontinuous rather than merely curved, and further
/// splitting cannot help.
const GEOMETRIC_LIMIT: f64 = 0.5;

/// One line of a sweep being sampled: how a point along it is probed, the limits
/// it is refined to, and where its samples and counts go.
pub(crate) struct Line<'s, F> {
    /// The tool's tip on the surface at a distance along the line, if anything is
    /// under it there: dropped there, or, for scallop's passes round a wall,
    /// found beside it at a height ([`crate::strategy::scallop`]). Placed by
    /// an exact question either way ([`Placed`]).
    pub(crate) probe: F,
    pub(crate) params: &'s LayParams,
    pub(crate) out: &'s mut Vec<Option<Placed>>,
    pub(crate) report: &'s mut LayReport,
    /// Whether the tool keeps out of the part along a span, to the tolerance:
    /// the question the check of the program asks of it ([`KeepOut`]); not
    /// asked of a line laid for the linker to choose from, which asks it of
    /// the way it chooses.
    pub(crate) keep: Option<&'s KeepOut<'s>>,
}

impl<F: FnMut(f64) -> Option<Placed>> Line<'_, F> {
    /// Sample the line from `a` to `b`.
    pub(crate) fn sweep(&mut self, a: f64, b: f64) {
        let first = (self.probe)(a);
        self.out.push(first);
        self.sweep_on(first, a, b);
    }

    /// Sample the line from `a` to `b`, whose sample at `a`, `first`, is already
    /// out.
    pub(crate) fn sweep_on(&mut self, first: Option<Placed>, a: f64, b: f64) {
        // Coarse seeding, then adaptive refinement between seeds. The
        // seed spacing bounds how small a feature can be missed entirely.
        let steps = bounded_count(((b - a).abs() / self.params.seed).ceil());
        let mut prev = first;

        for k in 1..=steps {
            let t = f64::from(k) / f64::from(steps);
            let u = a + (b - a) * t;
            let next = (self.probe)(u);
            if let (Some(p0), Some(p1)) = (prev, next) {
                let u0 = a + (b - a) * (f64::from(k - 1) / f64::from(steps));
                self.refine(u0, p0, u, p1, 0);
            }
            self.out.push(next);
            prev = next;
        }
    }

    /// Split a span while its midpoint deviates from the chord by more than
    /// tolerance, or the tool along it is not shown to keep out of the part
    /// ([`KeepOut`]): the middle bounds how far the chord leaves stock above
    /// the part, and only the question asked along the whole span bounds how
    /// far it goes into it, since a span whose middle lies on the chord can
    /// still go in near an end, or either side of the middle.
    ///
    /// A span that can be split no further is kept only where it is shown to
    /// keep out of the part, and does not fall further than a cut step; else
    /// the pass is broken there.
    ///
    /// Emits interior points only; the caller supplies both endpoints.
    fn refine(&mut self, u0: f64, at0: Placed, u1: f64, at1: Placed, depth: u32) {
        let params = self.params;
        let (p0, p1) = (at0.at(), at1.at());
        let um = (u0 + u1) / 2.0;
        let Some(at_m) = (self.probe)(um) else {
            // Coverage ends *inside* this span. Returning quietly would leave the two
            // endpoints adjacent in the output and joined by a cut, across a region
            // where the surface was never established -- which is how a 17 mm step got
            // traversed at cutting feed on a scanline grazing the part edge. Break the
            // run instead; the linker turns it into a retract and a re-entry.
            self.report.coverage_breaks += 1;
            self.out.push(None);
            return;
        };
        let pm = at_m.at();
        // A drop is straight below the chord's middle, so only its height can be
        // off; a point found round a wall at a height ([`Line::probe`]) is off
        // sideways too.
        let off = pm - (p0 + p1) * 0.5;
        let within = off.z.abs() <= params.tolerance && off.truncate().length() <= params.tolerance;
        // Dropped straight below the chord's middle, the drop there is known.
        let middle = (off.truncate().length() < 1e-12).then_some(at_m);
        let clear = within
            && self
                .keep
                .is_none_or(|k| k.cleared(at0, at1, middle).is_some());
        if clear {
            return;
        }
        // Within the tolerance at the middle, it was asked, and is not shown
        // clear; out of it, it is asked only where the span can be split no
        // further.
        let keep = self.keep;
        // Far off the chord, the drop at its middle says nothing useful of
        // how far into the part the chord goes: it is dropped on afresh.
        let keeps_out = || !within && keep.is_none_or(|k| k.cleared(at0, at1, None).is_some());
        // A span narrower than this cannot be meaningfully split further; continuing
        // would just burn depth against a step the chord can never follow.
        if (u1 - u0).abs() <= params.tolerance * GEOMETRIC_LIMIT {
            if !within {
                self.report.discontinuities += 1;
            }
            // If the surface drops far enough here that joining the two sides would
            // mean plunging at cutting feed, break the pass. `None` is the same
            // marker a coverage gap uses, so the split and the linker's retract come
            // out of machinery that already exists.
            if !within && (p0.z - p1.z).abs() > params.max_cut_step {
                self.report.wall_breaks += 1;
                self.out.push(None);
            } else if !keeps_out() {
                self.report.not_clear += 1;
                self.out.push(None);
            }
            return;
        }
        if depth >= MAX_DEPTH {
            if !within {
                self.report.refinement_limited += 1;
            }
            if !keeps_out() {
                self.report.not_clear += 1;
                self.out.push(None);
            }
            return;
        }
        self.refine(u0, at0, um, at_m, depth + 1);
        self.out.push(Some(at_m));
        self.refine(um, at_m, u1, at1, depth + 1);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
