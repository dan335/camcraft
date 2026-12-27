//! Feed eased through the stretches a finish cuts against the stock's grain
//! ([decision 0097], stage 2): where the switch *Use grain direction* is on.
//!
//! Where the fibres ahead of the edge run into the part, the edge gets under
//! them and lifts them; the thicker the chip, the harder it pulls, and the
//! deeper they split before they break. A slower feed takes a thinner chip
//! each tooth, so the stretches the reading of the passes
//! ([`GrainReading`]) calls against are cut slower, by how strongly they
//! are, and by how the travel meets the surface.
//!
//! # How much slower
//!
//! Each sample of a move in material, against the grain, weighs
//! `w = strength · travel`: the strength the reading gives
//! ([`Lean::strength`](crate::load::Lean::strength)), and the travel
//! [`CONVENTIONAL`], [`ACROSS`] or [`CLIMBING`]. It asks for
//! `feed · (1 − w (1 − worst))`, `worst` the share of the feed asked the
//! user gives the worst stretch; with the grain or neither, nothing. The
//! feed asked is the operation's cutting feed; a move already slower, at a
//! corner slowed or a finishing feed, keeps its own.
//!
//! # Never so slow it rubs
//!
//! Below a chip as thin as its edge is round, a tooth rubs more than it
//! cuts, and burnishes and tears the fibres it was to cut clean
//! ([`THINNEST`](camcraft_job::chip_window::THINNEST)). Where the spindle's speed and the
//! tool's flutes are known, a stretch is never eased so far that the largest
//! chip on it, `fz · lead`, comes under it; where either is not, the share
//! alone sets the feed.
//!
//! # Where the feed changes
//!
//! A move is cut in two where the feed asked changes along it, at the edges
//! of the samples its reading was made at, each piece on the same line or
//! arc: no point is moved. A piece shorter than [`EaseParams::shortest`] is
//! taken into its neighbour, the slower of the two, so the feed does not
//! change every few tenths. Feeds go in steps of a twentieth of the feed
//! asked, rounded down, and the floor up. The machine's own planner slows
//! before a slower move at its acceleration, so a change of feed is a ramp
//! on the machine already, and none is written.
//!
//! [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md

use glam::DVec3;

use super::toolpath::{Arc, Move, MoveKind, MoveRole, Toolpath, ToolpathError};

pub mod ways;
use crate::load::{Band, Engagement, GrainReading, Meeting, Travel};

/// How much of the slowing a stretch cut conventional against the grain
/// takes: all of it. The edge leaves the surface there, lifting the fibres
/// it is under, where the studies behind decision 0061 find them torn.
pub const CONVENTIONAL: f64 = 1.0;

/// How much a stretch whose travel goes across the edge's way takes, up or
/// down a slope: between the other two, as the edge neither leaves the
/// surface nor comes to it along the travel. A judgement.
pub const ACROSS: f64 = 2.0 / 3.0;

/// How much a stretch cut climbing against the grain takes: a third. The
/// edge comes to the surface there and presses the fibres on, but still
/// gets under them ahead of it. A judgement.
pub const CLIMBING: f64 = 1.0 / 3.0;

/// The steps feeds go in, as a share of the feed asked.
const STEP: f64 = 0.05;

/// Two feeds closer than this, in mm/min, are one: far finer than any
/// controller is told a feed, and the steps are a twentieth of the feed.
const SAME: f64 = 1.0e-3;

/// How a path's feeds are eased against the grain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EaseParams {
    /// The feed asked, the operation's cutting feed, in mm/min.
    pub feed: f64,
    /// The feed on a stretch as much against the grain as any can be, cut
    /// conventional, as a share of `feed`: from above nothing to one.
    pub worst: f64,
    /// How many teeth go round a minute, the spindle's speed times the
    /// tool's flutes, where both are known.
    pub teeth: Option<f64>,
    /// The thinnest chip a stretch may be eased to, in millimetres.
    pub thinnest: f64,
    /// The shortest piece cut off a move, in millimetres.
    pub shortest: f64,
}

/// What easing did, over the stretches cut against the grain.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Eased {
    /// How far the passes cut against the grain, in millimetres, as read
    /// on them before they were linked.
    pub against: f64,
    /// Of that, how far is cut slower than before.
    pub eased: f64,
    /// Of that, how far the floor held faster than the share asked.
    pub held: f64,
    /// The feeds along the against length, each a mean over it, in mm/min.
    pub mean: Feeds,
    /// The worst stretch: the sample weighed most, its feeds and where.
    pub worst: Option<(Feeds, DVec3)>,
    /// The slowest feed any piece is cut at, and where its middle is.
    pub slowest: Option<(f64, DVec3)>,
    /// How much longer the operation takes at the feeds asked, in seconds.
    pub longer: f64,
    /// Whether the floor was worked out: the spindle's speed and the tool's
    /// flutes known. Where it was not, the share alone set every feed.
    pub floor: bool,
}

/// A stretch's feeds: as it was asked, by the share alone, and as eased,
/// the floor and its neighbours had, in mm/min.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Feeds {
    /// As the path asked.
    pub asked: f64,
    /// As the share alone would have it.
    pub share: f64,
    /// As eased.
    pub eased: f64,
}

/// How much of the slowing `m` asks for: nothing but against the grain.
pub fn weight(m: Meeting) -> f64 {
    if m.band != Band::Against {
        return 0.0;
    }
    m.strength()
        * match m.travel {
            Travel::Conventional => CONVENTIONAL,
            Travel::Across => ACROSS,
            Travel::Climbing => CLIMBING,
        }
}

/// `path` with its cuts, and the transitions between them, fed slower
/// through the stretches `reading` calls against the grain, as `params`
/// says; `met`, what its tool met, giving each sample's chip. Nothing else changes: every move goes where it went,
/// cut in pieces where the feed changes along it.
pub fn ease(
    path: &Toolpath,
    reading: &GrainReading,
    met: &Engagement,
    params: &EaseParams,
) -> Result<(Toolpath, Eased), ToolpathError> {
    let step = (params.feed * STEP).max(f64::MIN_POSITIVE);
    let mut out = Toolpath::new();
    let mut report = Eased {
        floor: params.teeth.is_some(),
        ..Eased::default()
    };
    let mut sums = Feeds::default();
    let mut heaviest = 0.0;
    for (i, (from, m)) in path.steps().enumerate() {
        let samples = reading.samples(i);
        // A cut, or a transition between two along the surface at the
        // cutting feed: each makes the surface it goes over.
        let (Some(from), Some(asked), MoveRole::Cut | MoveRole::Transition, false) =
            (from, m.feed, m.role, samples.is_empty())
        else {
            out.push(*m)?;
            continue;
        };
        let leads: Vec<Option<f64>> = met.leads(i).collect();
        let length = m.length(from);
        #[allow(clippy::cast_precision_loss)]
        let n = samples.len() as f64;
        let share = length / n;
        // What each sample asks for, by the share alone, a step at a time.
        let wanted: Vec<f64> = samples
            .iter()
            .map(|s| {
                let w = s.map_or(0.0, weight);
                if w <= 0.0 {
                    return asked;
                }
                let f = params.feed * (1.0 - w * (1.0 - params.worst));
                ((f / step).floor() * step).max(step).min(asked)
            })
            .collect();
        let pieces = pieces(&wanted, share, params.shortest);
        // Each piece at the slowest its samples asked, but never so slow its
        // largest chip comes under the thinnest.
        let fed: Vec<(usize, usize, f64)> = pieces
            .iter()
            .map(|&(a, b, f)| {
                let lead = leads
                    .get(a..b)
                    .unwrap_or_default()
                    .iter()
                    .flatten()
                    .fold(0.0_f64, |l, &x| l.max(x));
                let floor = params
                    .teeth
                    .filter(|_| lead > 0.0)
                    .map_or(0.0, |t| ((params.thinnest * t / lead) / step).ceil() * step);
                let f = if f < asked {
                    f.max(floor).min(asked)
                } else {
                    asked
                };
                (a, b, f)
            })
            .collect();
        let fed = joined(fed);
        for &(a, b, f) in &fed {
            #[allow(clippy::cast_precision_loss)]
            let (t0, t1) = (a as f64 / n, b as f64 / n);
            let to = if b >= samples.len() {
                m.to
            } else {
                m.point_at(from, t1)
            };
            // A piece of an arc is the same arc, turning its share.
            let kind = match m.kind {
                MoveKind::Linear => MoveKind::Linear,
                MoveKind::Arc(arc) => MoveKind::Arc(Arc {
                    sweep: arc.sweep * (t1 - t0),
                    ..arc
                }),
            };
            out.push(Move {
                to,
                kind,
                feed: Some(f),
                ..*m
            })?;
            if f < asked {
                report.longer += length * (t1 - t0) * 60.0 * (1.0 / f - 1.0 / asked);
                if report.slowest.is_none_or(|(s, _)| f < s) {
                    report.slowest = Some((f, m.point_at(from, (t0 + t1) / 2.0)));
                }
            }
        }
        // What came of each sample against the grain.
        for (k, (s, &want)) in samples.iter().zip(&wanted).enumerate() {
            let Some(s) = s.filter(|s| s.band == Band::Against) else {
                continue;
            };
            let eased = fed
                .iter()
                .find(|&&(a, b, _)| k >= a && k < b)
                .map_or(asked, |p| p.2);
            report.against += share;
            if eased < asked {
                report.eased += share;
            }
            if eased > want {
                report.held += share;
            }
            sums.asked += asked * share;
            sums.share += want * share;
            sums.eased += eased * share;
            let w = weight(s);
            if w > heaviest {
                heaviest = w;
                #[allow(clippy::cast_precision_loss)]
                let t = (k as f64 + 0.5) / n;
                let feeds = Feeds {
                    asked,
                    share: want,
                    eased,
                };
                report.worst = Some((feeds, m.point_at(from, t)));
            }
        }
    }
    if report.against > 0.0 {
        report.mean = Feeds {
            asked: sums.asked / report.against,
            share: sums.share / report.against,
            eased: sums.eased / report.against,
        };
    }
    // Every pass is the one it was, only fed slower in places.
    out.tell_as(path)?;
    Ok((out, report))
}

/// The runs of samples each `share` long that ask for the same feed in
/// `wanted`, as `(first, end, feed)`: each shorter than `shortest` taken
/// into its slower neighbour, the shortest first, at the slower feed.
fn pieces(wanted: &[f64], share: f64, shortest: f64) -> Vec<(usize, usize, f64)> {
    let mut out: Vec<(usize, usize, f64)> = Vec::new();
    for (k, &f) in wanted.iter().enumerate() {
        match out.last_mut() {
            Some(last) if (last.2 - f).abs() < SAME => last.1 = k + 1,
            _ => out.push((k, k + 1, f)),
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let long = |p: &(usize, usize, f64)| (p.1 - p.0) as f64 * share;
    while out.len() > 1 {
        let Some(k) = (0..out.len())
            .filter(|&k| out.get(k).is_some_and(|p| long(p) < shortest))
            .min_by(|&a, &b| {
                let l = |k: usize| out.get(k).map_or(0.0, long);
                l(a).total_cmp(&l(b))
            })
        else {
            break;
        };
        let feed = |k: Option<usize>| k.and_then(|k| out.get(k)).map(|p| p.2);
        let (before, after) = (k.checked_sub(1), Some(k + 1).filter(|&j| j < out.len()));
        let into = match (feed(before), feed(after)) {
            (Some(b), Some(a)) if a < b => after,
            (Some(_), _) => before,
            _ => after,
        };
        let (Some(j), Some(&p)) = (into, out.get(k)) else {
            break;
        };
        if let Some(q) = out.get_mut(j) {
            *q = (q.0.min(p.0), q.1.max(p.1), q.2.min(p.2));
        }
        out.remove(k);
    }
    out
}

/// `pieces` with neighbours at the same feed made one.
fn joined(pieces: Vec<(usize, usize, f64)>) -> Vec<(usize, usize, f64)> {
    let mut out: Vec<(usize, usize, f64)> = Vec::with_capacity(pieces.len());
    for p in pieces {
        match out.last_mut() {
            Some(last) if (last.2 - p.2).abs() < SAME => last.1 = p.1,
            _ => out.push(p),
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
