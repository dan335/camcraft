//! The spiral over the chain of bands, smoothed, laid on the part and cut.

use std::collections::{BTreeMap, HashMap};

use camcraft_geom::isoline::{self, IsoLine, Lies, Mark};
use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::spiral_blend as gb;
use camcraft_geom::timer::Span;
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::{
    Key, Link, ROUNDS, Refusal, SHARP, Solved, Spiral3dParams, SpiralFound, WITHIN, count, key,
    turned,
};
use crate::cutter::keep_out::KeepOut;
use crate::cutter::surfaces::Seat;
use crate::path::toolpath::{Facts, Lay, MoveRole, Toolpath};
use crate::strategy::StrategyError;
use crate::strategy::ground::{Ground, guided};
use crate::strategy::lay::{LayParams, LayReport};

/// How many times each point of the spiral is averaged with its neighbours.
const SMOOTHING_PASSES: u32 = 20;

/// How many points of the path are laid together, each stretch on a thread
/// of its own: fixed, so the stretches are the same on any number.
const STRETCH: usize = 2048;

/// A point of the path to lay: where it is, which ground it is on, and the
/// triangle of that ground's mesh the path runs through from it.
#[derive(Debug, Clone, Copy)]
struct Tagged {
    at: DVec3,
    ground: usize,
    tri: u32,
}

/// The spiral over `chain`, its bands' blends and turns `solved`, laid on
/// `grounds` and cut as `params` ask: what was found of it in `report`, and
/// what laying it on the part found added to `sweep`. Its path, and the
/// centre it goes round, seen from above.
pub(super) fn cut(
    seat: &Seat<'_>,
    grounds: &[&Ground],
    (chain, solved): (&[Link], &mut [Solved]),
    params: &Spiral3dParams,
    (report, sweep): (&mut SpiralFound, &mut LayReport),
) -> Result<(Toolpath, DVec2), StrategyError> {
    let surface = Merged::of(chain)?;
    let (peak, centre) = centre(chain, solved)?;
    report.peak = peak;
    // Built outward turning anticlockwise where it is cut so outward, or
    // clockwise inward; else the other way round.
    let ccw = params.anticlockwise == params.outward;
    let sense = |p: DVec3| {
        let f = gb::fraction(p, centre);
        if ccw || f <= 0.0 { f } else { 1.0 - f }
    };
    let fraction: Vec<f64> = surface.places.iter().map(|&p| sense(p)).collect();

    // Timed as the stages `draw` and `lay` (decision 0126).
    let timer = params.watch.timer();
    let (drawn, apart, rounds) = timer.time("draw", || {
        drawn_within(
            &surface,
            grounds,
            (chain, solved),
            (&fraction, &sense),
            params,
        )
    })?;
    report.rounds = rounds;
    let finite = || apart.iter().copied().filter(|g| !g.is_nan());
    report.apart = (
        finite().fold(f64::INFINITY, f64::min),
        finite().fold(0.0, f64::max),
    );
    report.revolutions = drawn.spiral.revolutions;
    report.off_spiral = count(drawn.spiral.others);
    report.off_spiral_at = drawn.spiral.other_at;
    let tagged = drawn.tagged;
    params.watch.check()?;
    let mut pieces = laid(seat, grounds, &tagged, params, sweep);
    let back = going_back(&pieces, &sense);
    report.backward = count(back.len());
    report.backward_at = back.first().copied();
    if !params.outward {
        pieces.reverse();
        for piece in &mut pieces {
            piece.reverse();
        }
    }
    // Round the peak the turns are tight by nature, the last oval a stepover
    // or two across: they are no edge crossed.
    let near = |p: DVec3| {
        peak.is_some_and(|c| c.truncate().distance(p.truncate()) < 2.0 * params.stepover)
    };
    let (sharp, sharpest) = sharp_turns(&pieces, near);
    report.sharp = sharp;
    report.sharpest = sharpest;

    let mut out = Toolpath::new();
    let facts = Facts {
        closed: Some(false),
        lay: Some(Lay::OverPart),
        ..Facts::none()
    };
    for piece in pieces.iter().filter(|p| p.len() > 1) {
        let Some(&first) = piece.first() else {
            continue;
        };
        // The strategy does not plan how to arrive; the linker does.
        out.link_to(first, params.feed, facts)?;
        for &p in piece.iter().skip(1) {
            out.feed_to(p, MoveRole::Cut, params.feed)?;
        }
        report.passes += 1;
    }
    Ok((out, centre))
}

/// The centre the spiral goes round, seen from above, of `chain`, its bands'
/// blends `solved`: the floor's peak, where the chain ends in a disc, which
/// is said too; else the middle of its inner border.
fn centre(chain: &[Link], solved: &[Solved]) -> Result<(Option<DVec3>, DVec2), StrategyError> {
    let Some((first, s)) = chain.first().zip(solved.first()) else {
        return Err(StrategyError::Fault(
            "a 3D spiral's chain has no band to go round".into(),
        ));
    };
    let peak = first
        .is_disc()
        .then(|| gb::highest(&s.values).and_then(|t| first.band.places.get(t as usize).copied()))
        .flatten();
    let centre = match peak {
        Some(p) => p.truncate(),
        None => middle(&first.border_line(first.zero, 1)?),
    };
    Ok((peak, centre))
}

/// The spiral over `surface`, drawn, measured a revolution back all along,
/// and where it is farther than the stepover from itself there the steps of
/// the turns of `chain`'s bands `solved` that make it so tightened and it is
/// drawn again, until it is within a hundredth, in [`ROUNDS`] rounds at the
/// most: the spiral, how far it is from itself a revolution back at each
/// point, and the rounds it took.
fn drawn_within(
    surface: &Merged,
    grounds: &[&Ground],
    (chain, solved): (&[Link], &mut [Solved]),
    (fraction, sense): (&[f64], &impl Fn(DVec3) -> f64),
    params: &Spiral3dParams,
) -> Result<(Drawn, Vec<f64>, u32), StrategyError> {
    let mut rounds = 0;
    // Each round within the stage `draw`: drawn, measured a revolution
    // back, and its turns tightened, each counted.
    let timer = params.watch.timer().within("draw");
    loop {
        let drawn = timer.time("spiral", || {
            draw(surface, (chain, solved), (fraction, sense), params)
        })?;
        let apart = timer.time("behind", || {
            gb::behind(&drawn.points(), &drawn.revolutions, 2.0 * params.stepover)
        });
        params.watch.check()?;
        let widest = apart
            .iter()
            .copied()
            .filter(|g| !g.is_nan())
            .fold(0.0, f64::max);
        if widest <= (1.0 + WITHIN) * params.stepover || rounds >= ROUNDS {
            return Ok((drawn, apart, rounds));
        }
        let turn: Vec<f64> = drawn.revolutions.iter().map(|r| r - drawn.start).collect();
        let blamed = gb::blame(&drawn.counts, (&turn, &apart), params.stepover);
        if blamed.is_empty() {
            return Ok((drawn, apart, rounds));
        }
        let tightening = timer.start("tighten");
        retightened(
            grounds,
            (chain, solved),
            &blamed,
            params.stepover,
            &tightening,
        )?;
        tightening.end();
        rounds += 1;
    }
}

/// Every band of a chain as one surface, the borders two share made one
/// vertex.
struct Merged {
    places: Vec<DVec3>,
    /// Each vertex's band and its number there.
    whose: Vec<(usize, usize)>,
    faces: Vec<[u32; 3]>,
    /// Each face's band and its triangle of that band's ground's mesh.
    owner: Vec<(usize, u32)>,
}

impl Merged {
    fn of(chain: &[Link]) -> Result<Self, StrategyError> {
        let mut by_place: HashMap<Key, u32> = HashMap::new();
        let mut out = Self {
            places: Vec::new(),
            whose: Vec::new(),
            faces: Vec::new(),
            owner: Vec::new(),
        };
        for (k, link) in chain.iter().enumerate() {
            let band = &link.band;
            let on_border = band.on_border();
            let mut map: Vec<u32> = Vec::with_capacity(band.places.len());
            for (v, &p) in band.places.iter().enumerate() {
                let border = on_border.get(v).copied().unwrap_or(false);
                if border && let Some(&g) = by_place.get(&key(p)) {
                    map.push(g);
                    continue;
                }
                let g = u32::try_from(out.places.len()).map_err(|_| {
                    StrategyError::Fault(format!(
                        "a 3D spiral's surface has more than {} vertices",
                        u32::MAX
                    ))
                })?;
                out.places.push(p);
                out.whose.push((k, v));
                if border {
                    by_place.insert(key(p), g);
                }
                map.push(g);
            }
            for (f, &t) in band.faces.iter().zip(&band.triangles) {
                out.faces
                    .push(f.map(|v| map.get(v as usize).copied().unwrap_or(u32::MAX)));
                out.owner.push((k, t));
            }
        }
        Ok(out)
    }
}

/// The spiral drawn once over a chain's turns ([`draw`]).
struct Drawn {
    spiral: gb::Spiral,
    /// The chain's count of turns.
    counts: Vec<gb::Count>,
    /// The path to lay: once round the turn it starts on, the spiral, once
    /// round the edge it ends on, smoothed.
    tagged: Vec<Tagged>,
    /// The revolutions made from its first point to each.
    revolutions: Vec<f64>,
    /// The revolutions at which the spiral itself starts, from nought on the
    /// count of turns: one where the path starts once round.
    start: f64,
}

impl Drawn {
    fn points(&self) -> Vec<DVec3> {
        self.tagged.iter().map(|t| t.at).collect()
    }
}

/// The spiral over `surface`, the chain's bands made one, at its turns as
/// `solved` holds them: `fraction` the fraction of a revolution at each of
/// its vertices, as `sense` gives it of a place.
fn draw(
    surface: &Merged,
    (chain, solved): (&[Link], &[Solved]),
    (fraction, sense): (&[f64], &impl Fn(DVec3) -> f64),
    params: &Spiral3dParams,
) -> Result<Drawn, Refusal> {
    // The count of turns over the whole chain: nought at the middle, the
    // disc crossed against its levels, from its last turn out to its border.
    let counts = gb::chain(
        chain
            .iter()
            .zip(solved)
            .map(|(l, s)| (s.turns.levels.clone(), l.is_disc()))
            .collect(),
    );
    let turn: Vec<f64> = surface
        .whose
        .iter()
        .map(|&(k, v)| {
            let value = solved.get(k).and_then(|s| s.values.get(v)).copied();
            counts
                .get(k)
                .zip(value)
                .map_or(f64::NAN, |(c, value)| c.at(value))
        })
        .collect();
    let spiral = gb::spiral(&surface.places, &surface.faces, &turn, fraction, 0.0)
        .ok_or(Refusal::NoSpiral)?;

    // The path: once round the turn the spiral starts on, the spiral, and
    // once round the edge it ends on.
    let (Some(start), Some(end)) = (spiral.points.first(), spiral.points.last()) else {
        return Err(Refusal::NoSpiral);
    };
    let inner = chain
        .first()
        .zip(solved.first())
        .and_then(|(l, s)| end_turn(l, s, true));
    let outer = chain
        .last()
        .zip(solved.last())
        .and_then(|(l, s)| end_turn(l, s, false));
    let mut path: Vec<Tagged> = Vec::new();
    if let Some((line, ground)) = inner {
        path.extend(round(line, (start.at, ground), sense));
        path.pop();
    }
    for p in &spiral.points {
        let Some(&(k, tri)) = surface.owner.get(p.face as usize) else {
            continue;
        };
        let ground = chain.get(k).map_or(0, |l| l.ground);
        path.push(Tagged {
            at: p.at,
            ground,
            tri,
        });
    }
    if let Some((line, ground)) = outer {
        path.extend(round(line, (end.at, ground), sense).into_iter().skip(1));
    }
    path.dedup_by(|b, a| a.at.distance(b.at) < 1e-9);

    // Smoothed within a fiftieth of the stepover of where it lay, resampled
    // a fifth of one apart: the corners where it crosses the surface's edges
    // are taken out, and the gaps between turns barely move.
    let raw: Vec<DVec3> = path.iter().map(|t| t.at).collect();
    let smooth = params.watch.timer().time("draw/smooth", || {
        gb::smoothed(
            &raw,
            params.stepover / 5.0,
            SMOOTHING_PASSES,
            params.stepover / 50.0,
        )
    });
    let tagged: Vec<Tagged> = smooth
        .points
        .iter()
        .zip(&smooth.on)
        .filter_map(|(&at, &o)| {
            let t = path.get(o)?;
            Some(Tagged {
                at,
                ground: t.ground,
                tri: t.tri,
            })
        })
        .collect();
    let mut revolutions = Vec::with_capacity(tagged.len());
    let mut made = 0.0;
    for (i, t) in tagged.iter().enumerate() {
        if let Some(before) = i.checked_sub(1).and_then(|j| tagged.get(j)) {
            made += gb::rise(sense(before.at), sense(t.at));
        }
        revolutions.push(made);
    }
    Ok(Drawn {
        spiral,
        counts,
        tagged,
        revolutions,
        start: if inner.is_some() { 1.0 } else { 0.0 },
    })
}

/// The turn of band `link`, its turns `solved`, at the chain's middle where
/// `inner`, else at its outside, and the ground it is on: the disc's turns
/// run from its border in to its peak, a ring's from its inner border out.
fn end_turn<'a>(link: &Link, solved: &'a Solved, inner: bool) -> Option<(&'a IsoLine, usize)> {
    let lines = if link.is_disc() == inner {
        solved.turns.lines.last()
    } else {
        solved.turns.lines.first()
    };
    Some((lines?.first()?, link.ground))
}

/// The turns of `chain`'s bands `solved` chosen again, from the first step
/// `blamed` names in each on, each step it names held within the share it
/// gives of what it was held within ([`gb::blame`]), each band a piece of
/// `timed`.
fn retightened(
    grounds: &[&Ground],
    (chain, solved): (&[Link], &mut [Solved]),
    blamed: &BTreeMap<(usize, usize), f64>,
    stepover: f64,
    timed: &Span,
) -> Result<(), StrategyError> {
    let mut from: BTreeMap<usize, usize> = BTreeMap::new();
    for (&(band, step), &by) in blamed {
        let Some(s) = solved.get_mut(band) else {
            continue;
        };
        if s.tight.len() <= step {
            s.tight.resize(step + 1, 1.0);
        }
        if let Some(t) = s.tight.get_mut(step) {
            *t *= by;
        }
        let f = from.entry(band).or_insert(step);
        *f = (*f).min(step);
    }
    let again: Vec<(usize, gb::Turns)> = from
        .par_iter()
        .map(|(&band, &step)| {
            timed.busy(|| {
                let (Some(link), Some(s)) = (chain.get(band), solved.get(band)) else {
                    return Err(StrategyError::Fault(format!(
                        "band {} of a 3D spiral's {} was blamed",
                        band + 1,
                        chain.len()
                    )));
                };
                let turns = turned(
                    grounds,
                    (link, band + 1),
                    &s.values,
                    stepover,
                    Some((&s.turns, &s.tight, step)),
                )?;
                Ok((band, turns))
            })
        })
        .collect::<Result<_, _>>()?;
    for (band, turns) in again {
        if let Some(s) = solved.get_mut(band) {
            s.turns = turns;
        }
    }
    Ok(())
}

/// The middle of closed `line`, seen from above: the centroid of what it
/// bounds.
fn middle(line: &IsoLine) -> DVec2 {
    let p: Vec<DVec2> = line.points.iter().map(|m| m.at.truncate()).collect();
    let n = p.len();
    let (mut twice, mut sum) = (0.0, DVec2::ZERO);
    for i in 0..n {
        let (Some(&a), Some(&b)) = (p.get(i), p.get((i + 1) % n)) else {
            continue;
        };
        let c = a.perp_dot(b);
        twice += c;
        sum += (a + b) * c;
    }
    if twice.abs() > 1e-12 {
        sum / (3.0 * twice)
    } else {
        p.iter().copied().sum::<DVec2>() / f64::from(u32::try_from(n.max(1)).unwrap_or(1))
    }
}

/// Closed `line`, on ground `ground`, once round the way the fraction
/// `sense` rises, from `from` back to it: placed on its nearest piece.
fn round(
    line: &IsoLine,
    (from, ground): (DVec3, usize),
    sense: &impl Fn(DVec3) -> f64,
) -> Vec<Tagged> {
    let mut m: Vec<Mark> = line.points.clone();
    let n = m.len();
    let total: f64 = (0..n)
        .filter_map(|i| Some(gb::rise(sense(m.get(i)?.at), sense(m.get((i + 1) % n)?.at))))
        .sum();
    if total < 0.0 {
        m = isoline::reversed(&m, true);
    }
    let nearest = (0..m.len())
        .filter_map(|i| {
            let (a, b) = (m.get(i)?.at, m.get((i + 1) % n)?.at);
            Some((i, closest_point_on_segment(from, a, b).distance(from)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(i, _)| i);
    let tri = m.get(nearest).map_or(u32::MAX, |k| k.onward);
    let mut out = vec![Tagged {
        at: from,
        ground,
        tri,
    }];
    out.extend((1..=m.len()).filter_map(|k| {
        let mark = m.get((nearest + k) % m.len())?;
        Some(Tagged {
            at: mark.at,
            ground,
            tri: mark.onward,
        })
    }));
    out.push(Tagged {
        at: from,
        ground,
        tri,
    });
    out
}

/// `path` laid on the part: in stretches, each on its ground and no longer
/// than [`STRETCH`], each through to the first point of the next, laid on
/// its own thread ([`guided::sweep`]), and joined where the end of one and
/// the start of the next are one place or a move between them the check
/// keeps out of the part; broken where they are not, or where the check
/// broke a stretch.
fn laid(
    seat: &Seat<'_>,
    grounds: &[&Ground],
    path: &[Tagged],
    params: &Spiral3dParams,
    report: &mut LayReport,
) -> Vec<Vec<DVec3>> {
    let sweep = LayParams {
        seed: params.stepover,
        tolerance: params.tolerance,
        max_cut_step: params.max_cut_step,
    };
    // Thinned to a twenty-fifth of the tolerance: a chord left on a curve of
    // radius R turns sqrt(8 e / R) from the next, so at the 0.05 tolerance
    // under five degrees where it curves wider than 2 mm.
    let thin = params.tolerance / 25.0;
    let mut stretches: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < path.len() {
        let ground = path.get(i).map(|t| t.ground);
        let mut j = i;
        while j + 1 < path.len()
            && j + 1 - i < STRETCH
            && path.get(j + 1).map(|t| t.ground) == ground
        {
            j += 1;
        }
        stretches.push((i, j));
        i = j + 1;
    }
    // Timed as the stage `lay`, each stretch a piece of it.
    let laying = params.watch.timer().start("lay");
    let laid: Vec<(Vec<Vec<DVec3>>, LayReport)> = stretches
        .par_iter()
        .map(|&(i, j)| {
            laying.busy(|| {
                let end = (j + 1).min(path.len().saturating_sub(1));
                let own = path.get(j).map_or(u32::MAX, |t| t.tri);
                let marks: Vec<Mark> = (i..=end)
                    .filter_map(|k| {
                        let t = path.get(k)?;
                        Some(Mark {
                            at: t.at,
                            lies: Lies::Inside,
                            // The next stretch's first point, reached through
                            // this one's last triangle.
                            onward: if k > j { own } else { t.tri },
                        })
                    })
                    .collect();
                let mut r = LayReport::default();
                let ground = path.get(i).and_then(|t| grounds.get(t.ground));
                let runs = match ground {
                    Some(g) => guided::sweep(seat, g, (&marks, false), thin, &sweep, &mut r),
                    None => Vec::new(),
                };
                (runs.into_iter().map(|run| run.points).collect(), r)
            })
        })
        .collect();
    laying.end();
    let keep = KeepOut::new(seat, params.tolerance);
    let mut pieces: Vec<Vec<DVec3>> = Vec::new();
    for (runs, r) in laid {
        *report += r;
        for (k, run) in runs.into_iter().enumerate() {
            let end = pieces.last().and_then(|p| p.last()).copied();
            let skip = end
                .filter(|_| k == 0)
                .and_then(|a| joined(a, &run, &keep, params));
            match (pieces.last_mut(), skip) {
                (Some(piece), Some(skip)) => piece.extend(run.into_iter().skip(skip)),
                _ => pieces.push(run),
            }
        }
    }
    pieces
}

/// How many of `run`'s first points to leave out to go on from `end`, where
/// the stretch before it ended, laid through to `run`'s first: that point
/// laid again, the same to within the tolerance, so on from `end` to its
/// next; or on to it, where it is no further than a stepover; each move the
/// check keeps out of the part. `None` where it cannot: the spiral is broken
/// there.
fn joined(end: DVec3, run: &[DVec3], keep: &KeepOut<'_>, params: &Spiral3dParams) -> Option<usize> {
    let first = *run.first()?;
    let apart = end.distance(first);
    if apart < 1e-9 {
        return Some(1);
    }
    if apart < params.tolerance
        && let Some(&next) = run.get(1)
        && keep.clear(end, next)
    {
        return Some(1);
    }
    (apart <= params.stepover && keep.clear(end, first)).then_some(0)
}

/// Where `pieces`, laid from the middle out, go back round the centre whose
/// fraction of a revolution `sense` gives: the start of each run of moves
/// along which the fraction falls, each piece on its own. Measured on the path
/// as it is cut, not on the line drawn across the surface's triangles before
/// it is smoothed: that line can step back by rounding where it crosses a
/// sliver whose corners are one place to within a millionth of a millimetre
/// and whose values differ by as little, which no program shows, and the
/// smoothing takes it out. Any fall counts: smoothed, the path's points are
/// a fifth of a stepover apart, a move laid between them keeps their way
/// round, and one that goes on round rises far more than the fraction is
/// rounded to, some 3e-4 of a revolution at the least on the bowls measured
/// against some 1e-16.
pub(super) fn going_back(pieces: &[Vec<DVec3>], sense: &impl Fn(DVec3) -> f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    for piece in pieces {
        let mut falling = false;
        for w in piece.windows(2) {
            let &[a, b] = w else {
                continue;
            };
            let falls = gb::rise(sense(a), sense(b)) < 0.0;
            if falls && !falling {
                out.push(a);
            }
            falling = falls;
        }
    }
    out
}

/// How many moves of `pieces` turn more than [`SHARP`] from the move before,
/// and the sharpest turn of all, in degrees, with where; none where it is
/// `near` the peak.
fn sharp_turns(pieces: &[Vec<DVec3>], near: impl Fn(DVec3) -> bool) -> (u64, Option<(f64, DVec3)>) {
    let (mut count, mut sharpest) = (0u64, None::<(f64, DVec3)>);
    for piece in pieces {
        for w in piece.windows(3) {
            let &[a, b, c] = w else {
                continue;
            };
            if near(b) {
                continue;
            }
            let (Some(u), Some(v)) = ((b - a).try_normalize(), (c - b).try_normalize()) else {
                continue;
            };
            let angle = u.dot(v).clamp(-1.0, 1.0).acos().to_degrees();
            if angle > SHARP {
                count += 1;
            }
            if sharpest.is_none_or(|(s, _)| angle > s) {
                sharpest = Some((angle, b));
            }
        }
    }
    (count, sharpest)
}
