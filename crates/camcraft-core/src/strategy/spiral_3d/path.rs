//! The spiral over the chain of bands, smoothed, laid on the part and cut.

use std::collections::HashMap;

use camcraft_geom::isoline::{self, IsoLine, Lies, Mark};
use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::spiral_blend as gb;
use camcraft_toolpath::cutter::keep_out::KeepOut;
use camcraft_toolpath::cutter::surfaces::Seat;
use camcraft_toolpath::path::rate::{Rate, RatedPath};
use camcraft_toolpath::path::toolpath::{Facts, Lay, MoveRole};
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::{
    EASINGS, FAR, FLAT_SHARE, Key, Link, Refusal, SHARP, Solved, Spiral3dParams, SpiralFound,
    WITHIN, count, key,
};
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
) -> Result<(RatedPath, DVec2), StrategyError> {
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
    let (mut drawn, mut own, mut rounds) = timer.time("draw", || {
        drawn_within(&surface, (chain, solved), (&fraction, &sense), params)
    })?;
    // The last measure is of the spiral as laid on the part, by the one the
    // drawn spiral is fitted by. Where it is farther from itself a revolution
    // back than the stepover, to a hundredth, its count is made steeper by
    // what the laid spiral measures and it is drawn and laid again, in the
    // rounds left of the most there are. A round is kept only where it brings
    // the widest gap asked down; the first that does not ends the rounds, the
    // counts put back as they were before it and the spiral drawn and laid
    // from them once more. One that asks more turns than a band may have ends
    // them too, with the spiral it was asked of. Asked only where it lies, there and a
    // revolution back, within what the surface it was drawn on may be out by
    // ([`FLAT_SHARE`]): a point farther off is where laying left the drawn
    // spiral, which no closer turn mends. The drawn spiral's own gaps are
    // asked beside it, so no step is made gentler than they allow. How wide
    // it is said to be is over every point.
    let within = timer.within("draw");
    // What the last round was made for, and the counts before it.
    let mut before: Option<(f64, Vec<Vec<f64>>)> = None;
    let mut ended = false;
    let (mut pieces, apart, found) = loop {
        params.watch.check()?;
        let mut found = LayReport::default();
        let pieces = laid(seat, grounds, &drawn.tagged, params, &mut found);
        let (points, revolutions, apart, held) = within.time("laid", || {
            let places = drawn.points();
            let line = (places.as_slice(), drawn.revolutions.as_slice());
            let allowed = FLAT_SHARE * params.stepover;
            let (points, revolutions) = wound(&pieces, line, &sense, allowed);
            let (apart, held) = gb::behind_held(
                (&points, &revolutions),
                line,
                allowed,
                FAR * params.stepover,
            );
            (points, revolutions, apart, held)
        });
        report.held = widest(&held).max(widest(&own));
        let wide = report.held > (1.0 + WITHIN) * params.stepover;
        let worse = !ended && before.as_ref().is_some_and(|b| report.held >= b.0);
        let factors = if ended || worse || rounds >= params.rounds || !wide {
            Vec::new()
        } else {
            let made = revolutions.iter().chain(&drawn.revolutions);
            let turn: Vec<f64> = made.map(|r| r - drawn.start).collect();
            let asked: Vec<f64> = held.iter().chain(&own).copied().collect();
            gb::fitted(&drawn.counts, (&turn, &asked), params.stepover, false)
        };
        if !worse && factors.iter().all(Vec::is_empty) {
            break (pieces, apart, found);
        }
        if let Some((_, counts)) = before.take().filter(|_| worse) {
            for (s, levels) in solved.iter_mut().zip(counts) {
                s.turns.levels = levels;
            }
            rounds -= 1;
            ended = true;
        } else {
            let counts = solved.iter().map(|s| s.turns.levels.clone()).collect();
            // A round that asks more turns than a band may have cannot be
            // drawn: the spiral stays as it is laid, and how wide it is is
            // said.
            if within
                .time("fit", || refit(solved, &factors, params.most_turns))
                .is_err()
            {
                break (pieces, apart, found);
            }
            before = Some((report.held, counts));
            rounds += 1;
        }
        // Let go before the next is drawn.
        drop((pieces, points, revolutions, apart, held, drawn));
        params.watch.check()?;
        drawn = within.time("spiral", || {
            draw(&surface, (chain, solved), (&fraction, &sense), params)
        })?;
        own = within.time("behind", || drawn.apart(params.stepover));
    };
    *sweep += found;
    report.rounds = rounds;
    report.apart = (
        apart.iter().copied().fold(f64::INFINITY, f64::min),
        widest(&apart),
    );
    report.revolutions = drawn.spiral.revolutions;
    report.off_spiral = count(drawn.spiral.others);
    report.off_spiral_at = drawn.spiral.other_at;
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

    let mut out = RatedPath::new();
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
        out.link_to(first, Rate::CUT, facts)?;
        for &p in piece.iter().skip(1) {
            out.feed_to(p, MoveRole::Cut, Rate::CUT)?;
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
/// and the count of turns of `chain`'s bands `solved` fitted to what that
/// finds ([`gb::fitted`]) and the spiral drawn again: first made gentler
/// where it is nearer itself than the stepover all across a step and a
/// band is saved a whole turn by it, and then made steeper where it is farther
/// than the stepover, until it is within a hundredth, in `params.rounds`
/// at the most: the spiral, how far it is from itself a revolution back at
/// each point, and the rounds it was made steeper in.
fn drawn_within(
    surface: &Merged,
    (chain, solved): (&[Link], &mut [Solved]),
    (fraction, sense): (&[f64], &impl Fn(DVec3) -> f64),
    params: &Spiral3dParams,
) -> Result<(Drawn, Vec<f64>, u32), StrategyError> {
    let mut rounds = 0;
    // Made gentler first, while that saves a band a whole turn, [`EASINGS`]
    // times at the most; once made steeper, only steeper.
    let mut eased = 0;
    // Each round within the stage `draw`: drawn, measured a revolution
    // back, and its count of turns fitted, each counted.
    let timer = params.watch.timer().within("draw");
    loop {
        let drawn = timer.time("spiral", || {
            draw(surface, (chain, solved), (fraction, sense), params)
        })?;
        let apart = timer.time("behind", || drawn.apart(params.stepover));
        params.watch.check()?;
        let wide = widest(&apart) > (1.0 + WITHIN) * params.stepover;
        let ease = rounds == 0 && eased < EASINGS;
        if rounds >= params.rounds || !(wide || ease) {
            return Ok((drawn, apart, rounds));
        }
        let turn: Vec<f64> = drawn.revolutions.iter().map(|r| r - drawn.start).collect();
        // The count fitted to what was measured, once for every place
        // found, with no turn chosen again.
        let factors = gb::fitted(&drawn.counts, (&turn, &apart), params.stepover, ease);
        if factors.iter().all(Vec::is_empty) {
            return Ok((drawn, apart, rounds));
        }
        timer.time("fit", || refit(solved, &factors, params.most_turns))?;
        // A round that only made it gentler drew nothing closer.
        if wide {
            rounds += 1;
        } else {
            eased += 1;
        }
    }
}

/// The most of `apart`, leaving out each NaN, a point not measured: nought
/// where none was, infinite where a point has nothing near enough.
fn widest(apart: &[f64]) -> f64 {
    apart.iter().copied().fold(0.0, f64::max)
}

/// The count of turns of each band `solved` multiplied by its `factors`
/// ([`gb::retimed`]), where it has any: every band's, or, where one would
/// have more than `most` turns, none.
fn refit(solved: &mut [Solved], factors: &[Vec<f64>], most: usize) -> Result<(), Refusal> {
    let fitted = |(i, (s, factor)): (usize, (&Solved, &Vec<f64>))| {
        if factor.is_empty() {
            return Ok(None);
        }
        gb::retimed(&s.turns.levels, s.turns.per_turn.max(1), factor, most)
            .map(Some)
            .ok_or(Refusal::TooManyTurns { band: i + 1 })
    };
    let levels: Vec<Option<Vec<f64>>> = solved
        .iter()
        .zip(factors)
        .enumerate()
        .map(fitted)
        .collect::<Result<_, _>>()?;
    for (s, levels) in solved.iter_mut().zip(levels) {
        let Some(levels) = levels else { continue };
        let t = &mut s.turns;
        t.levels = levels;
        // Its first and last turns are where they were; those between are
        // not drawn again, and nothing reads them.
        if t.lines.len() > 2 {
            t.lines.drain(1..t.lines.len() - 1);
        }
    }
    Ok(())
}

/// The revolutions made to each of `points` about the centre whose fraction
/// of a revolution `sense` gives, nought at the first.
fn along(points: &[DVec3], sense: &impl Fn(DVec3) -> f64) -> Vec<f64> {
    let mut made = 0.0;
    let mut before: Option<f64> = None;
    points
        .iter()
        .map(|&p| {
            let now = sense(p);
            made += before.map_or(0.0, |b| gb::rise(b, now));
            before = Some(now);
            made
        })
        .collect()
}

/// How many of a piece's points, evenly along it, say where on the drawn
/// line it was laid from ([`wound`]).
const PLACED_BY: usize = 33;

/// `pieces`, laid in order from line `drawn`, as one line with the
/// revolutions made to each point, counted as `drawn`'s are. Each piece is
/// counted from the drawn line, not from the piece before it: what a break
/// between two skips may be more than half a revolution, and the fraction
/// `sense` gives does not say how many. It is placed by the middle of what
/// [`PLACED_BY`] of its points say, each that lies within `allowed` of the
/// drawn line by the drawn point nearest it, so one that has gone over onto
/// another turn does not take the piece there. A piece with no such point
/// has left the drawn line whole, and goes on from the piece before it.
/// Between two pieces is a point with no revolutions, a break in the line
/// ([`gb::behind`]).
pub(super) fn wound(
    pieces: &[Vec<DVec3>],
    (drawn, made): gb::Wound<'_>,
    sense: &impl Fn(DVec3) -> f64,
    allowed: f64,
) -> (Vec<DVec3>, Vec<f64>) {
    let nearest = |p: DVec3| {
        drawn
            .par_iter()
            .zip(made)
            .map(|(d, &r)| (d.distance(p), r))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
    };
    let mut points: Vec<DVec3> = Vec::new();
    let mut revolutions: Vec<f64> = Vec::new();
    for piece in pieces {
        let Some(&first) = piece.first() else {
            continue;
        };
        let own = along(piece, sense);
        let mut said: Vec<f64> = (0..PLACED_BY)
            .map(|k| k * (piece.len() - 1) / (PLACED_BY - 1))
            .filter_map(|i| {
                let (off, at) = nearest(*piece.get(i)?)?;
                (off <= allowed).then_some(at - own.get(i)?)
            })
            .collect();
        said.sort_by(f64::total_cmp);
        let end = points.last().copied().zip(revolutions.last().copied());
        let on = |(p, r): (DVec3, f64)| r + gb::rise(sense(p), sense(first));
        let shift = said
            .get(said.len() / 2)
            .copied()
            .or_else(|| end.map(on))
            .unwrap_or(0.0);
        if let Some((p, _)) = end {
            points.push(p);
            revolutions.push(f64::NAN);
        }
        points.extend(piece);
        revolutions.extend(own.iter().map(|r| r + shift));
    }
    (points, revolutions)
}

/// Every band of a chain as one surface, the borders two share made one
/// vertex.
struct Merged {
    places: Vec<DVec3>,
    /// Each vertex's band and its number there.
    whose: Vec<(usize, usize)>,
    faces: Vec<[u32; 3]>,
    /// Each face's band and the triangle of that band's ground's mesh it
    /// lies in.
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
                out.owner.push((k, link.on_ground(t)));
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

    /// How far each point is from the spiral a revolution back, cut at
    /// `stepover`.
    fn apart(&self, stepover: f64) -> Vec<f64> {
        gb::behind(&self.points(), &self.revolutions, FAR * stepover)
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
    let counts = gb::chain_of_knots(
        chain
            .iter()
            .zip(solved)
            .map(|(l, s)| (s.turns.levels.clone(), l.is_disc(), s.turns.per_turn.max(1)))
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
    if let Some((line, link)) = inner {
        path.extend(round(line, (start.at, link), sense));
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
    if let Some((line, link)) = outer {
        path.extend(round(line, (end.at, link), sense).into_iter().skip(1));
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
    let places: Vec<DVec3> = tagged.iter().map(|t| t.at).collect();
    let revolutions = along(&places, sense);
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
fn end_turn<'a>(
    link: &'a Link,
    solved: &'a Solved,
    inner: bool,
) -> Option<(&'a IsoLine, &'a Link)> {
    let lines = if link.is_disc() == inner {
        solved.turns.lines.last()
    } else {
        solved.turns.lines.first()
    };
    Some((lines?.first()?, link))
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

/// Closed `line`, a line of `link`'s band, once round the way the fraction
/// `sense` rises, from `from` back to it: placed on its nearest piece.
fn round(
    line: &IsoLine,
    (from, link): (DVec3, &Link),
    sense: &impl Fn(DVec3) -> f64,
) -> Vec<Tagged> {
    let ground = link.ground;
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
    let tri = m
        .get(nearest)
        .map_or(u32::MAX, |k| link.on_ground(k.onward));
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
            tri: link.on_ground(mark.onward),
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
