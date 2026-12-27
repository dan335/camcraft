//! Passes written into a path, as every finishing strategy writes them: a
//! [`MoveRole::Link`] to each one's start, for the linker to resolve, then its
//! cuts ([`Emit`]); and where closed rings cut one after another start
//! ([`Seam`]).

use camcraft_geom::contour::closed_edges;
use camcraft_toolpath::path::rate::{Rate, RatedPath};
use camcraft_toolpath::path::toolpath::{Facts, Lay, MoveRole, PLUNGE_RATIO};
use glam::{DVec2, DVec3};

use crate::strategy::StrategyError;
use crate::strategy::nesting::take_nearest;

/// The most laps of a ring a ramp down onto it may take.
const MOST_RAMP_LAPS: f64 = 100.0;

/// A stretch of cutting on the part: its points, and whether it closes on itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Run {
    /// Each point on the exact surface; a closed run does not repeat its first.
    pub(crate) points: Vec<DVec3>,
    /// Whether it closes on itself.
    pub(crate) closed: bool,
    /// Stretches of it cut before it, each open and a pass of its own: the
    /// faces of a closed pass round a wall cut first, against the grain
    /// ([`Wall::first_cuts`](camcraft_toolpath::path::walls::Wall::first_cuts)).
    pub(crate) first: Vec<Run>,
}

impl Run {
    /// Its points as a line to show, back to its first where it closes
    /// ([`Watch::show`](camcraft_toolpath::control::Watch::show)).
    pub(crate) fn shown(&self) -> Vec<DVec3> {
        let mut line = self.points.clone();
        if self.closed
            && let Some(&first) = self.points.first()
        {
            line.push(first);
        }
        line
    }
}

/// Passes written into a path, in the order they are cut, from where the tool is.
pub(crate) struct Emit {
    /// The path so far.
    pub(crate) path: RatedPath,
    /// Where the last pass left the tool, seen from above.
    pub(crate) at: Option<DVec2>,
    /// The feed its passes are cut at.
    pub(crate) feed: Rate,
    /// Passes written.
    pub(crate) passes: u64,
    /// Ramping down along a closed ring from the closed ring above it, as
    /// contour finishing goes from level to level: the ramp's angle from level,
    /// in radians, and how near where the last ended the ring must start.
    pub(crate) ramp: Option<(f64, f64)>,
    /// Only where the way straight down onto the ring falls steeper than a
    /// plunge, and further than this, the fall at the cutting feed the gate
    /// refuses, which the linker would lift for. `None`: onto every ring lower
    /// than the last.
    pub(crate) ramp_past: Option<f64>,
    /// Where the last pass left the tool, and whether it was closed.
    end: Option<(DVec3, bool)>,
    /// The seam closed rings start on, once the first is cut where one is
    /// asked for ([`Emit::nearest_first_on_a_seam`]).
    seam: Option<Seam>,
    /// Whether closed rings start where the strategy started them, rather
    /// than nearest the tool or on the seam: on long grain, read against
    /// the grain ([`Wall::started`](camcraft_toolpath::path::walls::Wall::started)).
    pub(crate) keep_starts: bool,
    /// What every pass it writes is, as its strategy says, but for whether
    /// it closes, which each run says of itself: set before the passes it is
    /// true of, as a level's before that level's rings.
    pub(crate) told: Facts,
}

impl Emit {
    pub(crate) fn new() -> Self {
        Self {
            path: RatedPath::new(),
            at: None,
            feed: Rate::CUT,
            passes: 0,
            ramp: None,
            ramp_past: None,
            end: None,
            seam: None,
            keep_starts: false,
            told: Facts::none(),
        }
    }

    /// `run`: what of it is cut first, each a pass of its own; then a link to
    /// its start, for the linker to resolve, and its cuts; a closed one back
    /// round to where it started. The pass is what [`told`](Self::told)
    /// says, and closed or open as the run is.
    pub(crate) fn emit(&mut self, run: &Run) -> Result<(), StrategyError> {
        // Each at its own level: those of the levels below, gone down to
        // one after another, at theirs.
        let told = self.told;
        for before in &run.first {
            if let (Some(Lay::AtLevel(_)), Some(p)) = (told.lay, before.points.first()) {
                self.told.lay = Some(Lay::AtLevel(p.z));
            }
            self.emit(before)?;
            self.told = told;
        }
        let Some(&first) = run.points.first() else {
            return Ok(());
        };
        if self.ramp_onto(run)? {
            return Ok(());
        }
        // The strategy does not plan how to arrive; the linker does.
        let facts = Facts {
            closed: Some(run.closed),
            ..self.told
        };
        self.path.link_to(first, self.feed, facts)?;
        for &p in run.points.iter().skip(1) {
            self.path.feed_to(p, MoveRole::Cut, self.feed)?;
        }
        if run.closed {
            self.path.feed_to(first, MoveRole::Cut, self.feed)?;
        }
        self.passes += 1;
        let end = if run.closed {
            first
        } else {
            run.points.last().map_or(first, |p| *p)
        };
        self.at = Some(end.truncate());
        self.end = Some((end, run.closed));
        Ok(())
    }

    /// `run`, a closed ring below the closed ring just cut that starts beside
    /// where that ended, gone down to along itself at the ramp angle, from the
    /// height the tool left, and then cut once round from where the ramp
    /// reaches it. `false`, writing nothing, where it is not such a ring.
    ///
    /// The ramp rides above the ring: at each of its points, the ring's own
    /// height and what is left of the drop. A ring's points are where the tool
    /// is clear of the part, as it is anywhere above them, so a ring that rises
    /// and falls is ramped onto as a level one is, never dipping under it.
    fn ramp_onto(&mut self, run: &Run) -> Result<bool, StrategyError> {
        let (Some((angle, near)), Some((left, true)), true) = (self.ramp, self.end, run.closed)
        else {
            return Ok(false);
        };
        // The ring started at its point nearest where the tool left off, on a
        // side or at a corner.
        let ring = &run.points;
        let n = ring.len();
        let from = left.truncate();
        let nearest = (0..n)
            .filter_map(|i| {
                let (a, b) = (*ring.get(i)?, *ring.get((i + 1) % n)?);
                let (a2, b2) = (a.truncate(), b.truncate());
                let along = (b2 - a2).length_squared();
                let t = if along > 0.0 {
                    ((from - a2).dot(b2 - a2) / along).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let p = a.lerp(b, t);
                Some((p.truncate().distance(from), i, p))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0));
        let Some((gap, i, start)) = nearest else {
            return Ok(false);
        };
        let points: Vec<DVec3> = std::iter::once(start)
            .chain((1..=n).filter_map(|k| ring.get((i + k) % n).copied()))
            .collect();
        let n = points.len();
        let first = start;
        let drop = left.z - first.z;
        let lap: f64 = closed_edges(&points).map(|(a, b)| a.distance(b)).sum();
        if n < 3 || drop <= 1e-9 || lap <= 1e-9 || gap > near {
            return Ok(false);
        }
        if self
            .ramp_past
            .is_some_and(|least| drop <= least || drop <= PLUNGE_RATIO * gap)
        {
            return Ok(false);
        }
        // A ramp too shallow to reach the ring within so many laps of it is
        // not one: the tool goes down another way.
        let length = drop / angle.tan();
        if length.is_nan() || length > MOST_RAMP_LAPS * lap {
            return Ok(false);
        }
        let ramp = MoveRole::Transition;
        // Over to the ring, at the height the tool left.
        let mut at = left;
        let mut go = |path: &mut RatedPath, p: DVec3, role: MoveRole| {
            if p.distance(at) > 1e-9 {
                at = p;
                path.feed_to(p, role, self.feed)
            } else {
                Ok(())
            }
        };
        go(&mut self.path, first.truncate().extend(left.z), ramp)?;
        // Down along it, round again if it is short, to where the ramp reaches
        // the ring's level.
        let mut along = 0.0;
        let mut i = 0;
        let end = loop {
            let (Some(&a), Some(&b)) = (points.get(i % n), points.get((i + 1) % n)) else {
                return Ok(false);
            };
            let piece = a.distance(b);
            if along + piece >= length {
                let t = if piece > 0.0 {
                    (length - along) / piece
                } else {
                    1.0
                };
                break (i, a.lerp(b, t));
            }
            along += piece;
            go(
                &mut self.path,
                b.truncate()
                    .extend(left.z - drop * along / length + (b.z - first.z)),
                ramp,
            )?;
            i += 1;
        };
        let (i, reached) = end;
        go(&mut self.path, reached, ramp)?;
        // Once round from there, back to it.
        for k in 1..=n {
            if let Some(&p) = points.get((i + k) % n) {
                go(&mut self.path, p, MoveRole::Cut)?;
            }
        }
        go(&mut self.path, reached, MoveRole::Cut)?;
        // Gone down to without a link, the ring is cut on in the pass before
        // it, which is no longer one closed ring at one level: it keeps only
        // what is still true of it, what is true of both.
        let before = self.path.pass_list().last().map(|p| p.facts);
        if let Some(before) = before {
            self.path.tell(Facts {
                closed: None,
                lay: before.lay.filter(|l| Some(*l) == self.told.lay),
                hand: before.hand.filter(|h| Some(*h) == self.told.hand),
                target: before.target.filter(|t| Some(*t) == self.told.target),
                // It starts where the pass before it did.
                starts_clear: before.starts_clear,
                held_to_way: before
                    .held_to_way
                    .filter(|h| Some(*h) == self.told.held_to_way),
                hop_onto: None,
            });
        }
        self.passes += 1;
        self.at = Some(reached.truncate());
        self.end = Some((reached, true));
        Ok(true)
    }

    /// The seam closed rings start on, once the first is cut, where one is
    /// laid ([`Emit::nearest_first_on_a_seam`]).
    pub(crate) fn seam(&self) -> Option<Seam> {
        self.seam
    }

    /// `runs`, the nearest next from where the tool is: a closed one started at
    /// its point nearest, and, `both_ways`, an open one from its nearer end.
    pub(crate) fn nearest_first(
        &mut self,
        runs: Vec<Run>,
        both_ways: bool,
    ) -> Result<(), StrategyError> {
        self.nearest_first_on_a_seam(runs.into_iter().map(|r| (r, None)).collect(), both_ways)
    }

    /// [`Emit::nearest_first`], each run with the side of it, its left as it
    /// runs or its right, a seam goes out to from where it starts: the first
    /// closed run cut with a side lays the seam every closed ring after it
    /// starts on, where it crosses it ([`Seam`]).
    pub(crate) fn nearest_first_on_a_seam(
        &mut self,
        mut runs: Vec<(Run, Option<bool>)>,
        both_ways: bool,
    ) -> Result<(), StrategyError> {
        loop {
            let at = self.at;
            let Some((mut run, seam_left)) = take_nearest(&mut runs, |(r, _)| {
                at.map_or(0.0, |a| start_distance(r, a, both_ways))
            }) else {
                break;
            };
            if let Some(at) = at {
                if run.closed && self.keep_starts {
                    // Started where the strategy started it.
                } else if run.closed {
                    // On the seam where the last ring left the tool beside it,
                    // as near as a ramp starts; a ring ramped onto, or begun
                    // elsewhere, leaves it further off, and the next starts
                    // nearest where it is, as a ramp onto it would.
                    let near = self.ramp.map_or(f64::INFINITY, |(_, near)| near);
                    let seam = self.seam.filter(|seam| seam.beside(at, near));
                    if !seam.is_some_and(|seam| seam.start(&mut run, at)) {
                        start_near(&mut run, at);
                    }
                } else if both_ways
                    && let (Some(first), Some(last)) = (run.points.first(), run.points.last())
                    && last.truncate().distance(at) < first.truncate().distance(at)
                {
                    run.points.reverse();
                }
            }
            if run.closed
                && self.seam.is_none()
                && let Some(left) = seam_left
            {
                self.seam = Seam::from_start(&run, left);
            }
            self.emit(&run)?;
        }
        Ok(())
    }
}

/// Where closed rings cut one after another start, so the seam where each
/// steps to the next is one straight line seen from above: the half of an
/// upright plane through where the first started, square to it, on the side
/// the rings go on to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seam {
    from: DVec2,
    way: DVec2,
}

impl Seam {
    /// The seam from where closed `ring` starts, out to its `left` as it runs,
    /// or its right. `None` where it has no length there.
    fn from_start(ring: &Run, left: bool) -> Option<Self> {
        let (a, b) = (
            ring.points.first()?.truncate(),
            ring.points.get(1)?.truncate(),
        );
        let along = (b - a).try_normalize()?;
        let way = if left { along.perp() } else { -along.perp() };
        Some(Self { from: a, way })
    }

    /// Where closed `ring` crosses the seam, the crossing nearest `at` where
    /// it crosses more than once: the segment from its point `i` to the next,
    /// and how far along it, `0..=1`. `None` where it does not cross it.
    pub(crate) fn crossing(self, ring: &Run, at: DVec2) -> Option<(usize, f64)> {
        let n = ring.points.len();
        let across = |p: DVec3| (p.truncate() - self.from).perp_dot(self.way);
        (0..n)
            .filter_map(|i| {
                let (a, b) = (*ring.points.get(i)?, *ring.points.get((i + 1) % n)?);
                let (sa, sb) = (across(a), across(b));
                if (sa > 0.0) == (sb > 0.0) {
                    return None;
                }
                let t = sa / (sa - sb);
                let p = a.lerp(b, t).truncate();
                // On the half of the plane the rings go on to.
                ((p - self.from).dot(self.way) >= 0.0).then_some((i, t, p.distance(at)))
            })
            .min_by(|x, y| x.2.total_cmp(&y.2))
            .map(|(i, t, _)| (i, t))
    }

    /// Whether `at` is within `near` of it.
    fn beside(self, at: DVec2, near: f64) -> bool {
        let off = at - self.from;
        off.perp_dot(self.way).abs() <= near && off.dot(self.way) >= -near
    }

    /// `ring`, closed, started at its point nearest where it crosses the
    /// seam ([`crossing`](Self::crossing)), going the same way; `false`,
    /// leaving it as it was, where it does not cross it. A point of its own,
    /// not one put on a chord between two: every point a pass has is where the
    /// tool rests on the part, and a strategy that wants one on the seam puts
    /// it there itself.
    fn start(self, ring: &mut Run, at: DVec2) -> bool {
        let Some((i, t)) = self.crossing(ring, at) else {
            return false;
        };
        let n = ring.points.len();
        ring.points
            .rotate_left(if t <= 0.5 { i } else { (i + 1) % n });
        true
    }
}

/// How far the tool at `at` is from where `run` would start.
pub(crate) fn start_distance(run: &Run, at: DVec2, both_ways: bool) -> f64 {
    let d = |p: &DVec3| p.truncate().distance(at);
    if let Some(first) = run.first.first() {
        first.points.first().map_or(f64::MAX, d)
    } else if run.closed {
        run.points.iter().map(d).fold(f64::MAX, f64::min)
    } else {
        let first = run.points.first().map_or(f64::MAX, d);
        let last = run.points.last().map_or(f64::MAX, d);
        if both_ways { first.min(last) } else { first }
    }
}

/// A closed run started at its point nearest `at`, going the same way.
pub(crate) fn start_near(run: &mut Run, at: DVec2) {
    let nearest = run
        .points
        .iter()
        .enumerate()
        .min_by(|a, b| {
            a.1.truncate()
                .distance(at)
                .total_cmp(&b.1.truncate().distance(at))
        })
        .map(|(i, _)| i);
    if let Some(i) = nearest {
        run.points.rotate_left(i);
    }
}
