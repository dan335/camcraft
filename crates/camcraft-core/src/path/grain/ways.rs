//! Which way a finish that cuts both ways cuts each stretch against the
//! stock's grain ([decision 0107], stage 3 of [decision 0097]): where the
//! switch *Use grain direction* is on, no stretch it cuts against the grain
//! is cut conventional where cutting it the other way climbs.
//!
//! Whether a stretch is against the grain is the surface's and the
//! spindle's to say, not the travel's: cut backwards, a stretch cut
//! conventional against the grain is cut climbing against it, and nothing
//! else changes ([`GrainReading::both_ways`]). So each pass is read sample by
//! sample both ways, and each sample asks to be cut as laid (backwards it
//! would be conventional against the grain), backwards (as laid it is), or
//! either.
//!
//! # Closed passes
//!
//! A ring is cut the way that puts more of its length against the grain
//! climbing: turned round where more of it is conventional as laid. It
//! starts where it did, so nothing else moves. What is then still
//! conventional is cut backwards, as on an open pass.
//!
//! # Open passes
//!
//! Each run of samples asking to be cut backwards is a stretch cut on its
//! own: the pass is cut up to it, the tool goes over the stock to the
//! stretch's far end and comes down, cuts back over it, and goes back
//! over it to where the pass goes on. Ground cut either
//! way between two such stretches is cut backwards with them, and at either
//! end of the pass it may be cut with the stretch next to it, which then
//! needs no way back; between a stretch cut backwards and one cut as laid,
//! it is cut backwards up to the tool's radius in from each end, so the
//! leads off the pass before it and onto it fall on ground either way would
//! do. Or the whole pass is turned, and what is then conventional is cut
//! backwards. Of all these, the one that lifts fewest times, then the one
//! that goes least far between cuts.
//!
//! # Links
//!
//! Each way onto a stretch cut backwards, and back from it, goes over the
//! stock ([`Facts::hop_onto`]): across above it and down where that cuts
//! nothing, or lifted, coming down as the operation comes down onto any
//! pass. Staying down along the surface at the feed, the way there would cut
//! the stock still to finish the way it was turned from, and the way back
//! would ride the surface just finished, grazing it the wrong way. So does
//! the way onto a pass whose start, or the end of the one before it,
//! moved.
//!
//! # What is not turned
//!
//! A move that is not a cut (a strategy's own ramp down onto a ring) is
//! never turned, so a pass with one is never turned whole; the rings it goes
//! down to one after another are, each in place, the ramp onto it as it was.
//! Nor is a pass laid neither round at one level nor over the
//! part, as a ramp's down a wall, which cut backwards would cut up under
//! stock it has not reached; nor one told it starts clear of the part. A
//! sample conventional against the grain both ways, as where the tool cuts
//! a wall on each side, stays as it is. Each is counted as left.
//!
//! [decision 0107]: ../../../../../docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md
//! [decision 0097]: ../../../../../docs/decisions/0097-cut-by-the-grain.md

use glam::DVec3;

use crate::load::{Band, GrainReading, Meeting, Travel};
use crate::path::toolpath::{
    Arc, Facts, Join, Lay, Move, MoveKind, MoveRole, PassRef, PassSpan, Toolpath, ToolpathError,
};

/// How a finish's passes are turned against the grain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaysParams {
    /// How far a stretch cut backwards reaches into ground either way would
    /// do, past each end where a stretch cut as laid lies beyond it, in
    /// millimetres: the tool's radius, so the lead off the pass before it
    /// and the lead onto it fall there.
    pub margin: f64,
    /// The longest link the operation makes staying down, in millimetres:
    /// longer, it lifts anyway. Zero where it always lifts.
    pub stay_down: f64,
    /// How near two points are to be one, in millimetres.
    pub tolerance: f64,
}

/// What turning a finish's passes against the grain did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ways {
    /// How far its passes cut conventional against the grain as laid, in
    /// millimetres, as read on them before they were linked.
    pub conventional: f64,
    /// Of that, how far is still cut conventional against the grain: cut so
    /// both ways, on a move or a pass that is not turned, or at a stretch's
    /// end.
    pub left: f64,
    /// Closed passes turned round.
    pub rings: u32,
    /// Open passes cut from their other end.
    pub passes: u32,
    /// Stretches cut backwards on their own.
    pub stretches: u32,
    /// How long those are, in millimetres.
    pub length: f64,
    /// Links added, each over the stock: onto each stretch, and back from
    /// it.
    pub links: u32,
    /// How much further the tool goes between cuts, seen from above, in
    /// millimetres: over each stretch cut backwards and back, and where a
    /// pass now starts or ends elsewhere. An estimate made before linking.
    pub air: f64,
}

/// Which way a stretch of a pass asks to be cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// As it is laid: backwards it would be cut conventional against the
    /// grain, or it is no cut and is never turned.
    Ahead,
    /// Backwards: as laid it is cut conventional against the grain.
    Back,
    /// Either.
    Either,
}

impl Way {
    /// The same stretch, its pass turned round.
    fn turned(self) -> Self {
        match self {
            Way::Ahead => Way::Back,
            Way::Back => Way::Ahead,
            Way::Either => Way::Either,
        }
    }
}

/// A piece of one of a pass's moves, all of whose samples ask the same way.
#[derive(Debug, Clone, Copy)]
struct Seg {
    /// Where it starts.
    from: DVec3,
    /// The piece of the move, from there.
    m: Move,
    /// Which way it asks to be cut.
    way: Way,
    /// How far it is cut conventional against the grain cut as it goes, and
    /// cut the other way, in millimetres.
    conventional: (f64, f64),
}

impl Seg {
    /// Its length.
    fn length(&self) -> f64 {
        self.m.length(self.from)
    }

    /// The same piece cut the other way.
    fn turned(&self) -> Self {
        Self {
            from: self.m.to,
            m: self.m.reversed(self.from),
            way: self.way.turned(),
            conventional: (self.conventional.1, self.conventional.0),
        }
    }

    /// The piece of it from `a` to `b` of the way along, its share of what
    /// it is cut against the grain.
    fn part(&self, a: f64, b: f64) -> Self {
        let (from, m) = part(self.from, &self.m, a, b);
        let share = b - a;
        Self {
            from,
            m,
            way: self.way,
            conventional: (self.conventional.0 * share, self.conventional.1 * share),
        }
    }
}

/// The piece of `m`, from `from`, from `a` to `b` of the way along it: on
/// the same line, or the same arc turning its share.
fn part(from: DVec3, m: &Move, a: f64, b: f64) -> (DVec3, Move) {
    let start = if a <= 0.0 { from } else { m.point_at(from, a) };
    let to = if b >= 1.0 { m.to } else { m.point_at(from, b) };
    let kind = match m.kind {
        MoveKind::Linear => MoveKind::Linear,
        MoveKind::Arc(arc) => MoveKind::Arc(Arc {
            sweep: arc.sweep * (b - a),
            ..arc
        }),
    };
    (start, Move { to, kind, ..*m })
}

/// Whether `m` is cut conventional against the grain.
fn conventional(m: Option<Meeting>) -> bool {
    m.is_some_and(|m| m.band == Band::Against && m.travel == Travel::Conventional)
}

/// How far a move `length` long, read as `samples`, is cut conventional
/// against the grain.
fn against(samples: &[Option<Meeting>], length: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let count = samples.iter().filter(|s| conventional(**s)).count();
    #[allow(clippy::cast_precision_loss)]
    let share = count as f64 / samples.len() as f64;
    length * share
}

/// Pass `span` of `path`, from where its link ends, in segments, each
/// asking one way: a move that is not a cut whole and as laid; a cut by its
/// samples as `ahead` reads them and `back` reads them cut backwards.
fn segments(
    path: &Toolpath,
    span: &PassSpan,
    start: DVec3,
    (ahead, back): (&GrainReading, &GrainReading),
) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::new();
    let mut from = start;
    for i in span.body.clone() {
        let Some(m) = path.moves().get(i) else {
            continue;
        };
        let (fore, aft) = (ahead.samples(i), back.samples(i));
        let length = m.length(from);
        let cut = m.role == MoveRole::Cut;
        if !cut || fore.is_empty() || fore.len() != aft.len() {
            // Never turned, it is never cut backwards.
            out.push(Seg {
                from,
                m: *m,
                way: if cut { Way::Either } else { Way::Ahead },
                conventional: (against(fore, length), if cut { 0.0 } else { length }),
            });
            from = m.to;
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let n = fore.len() as f64;
        let share = length / n;
        // Runs of samples asking the same way, each with how far it is
        // conventional each way.
        let mut runs: Vec<(usize, usize, Way, (f64, f64))> = Vec::new();
        for (k, (&f, &b)) in fore.iter().zip(aft).enumerate() {
            let (cf, cb) = (conventional(f), conventional(b));
            let way = match (cf, cb) {
                (true, false) => Way::Back,
                (false, true) => Way::Ahead,
                _ => Way::Either,
            };
            let c = (if cf { share } else { 0.0 }, if cb { share } else { 0.0 });
            match runs.last_mut() {
                Some(r) if r.2 == way => {
                    r.1 = k + 1;
                    r.3 = (r.3.0 + c.0, r.3.1 + c.1);
                }
                _ => runs.push((k, k + 1, way, c)),
            }
        }
        let whole = Seg {
            from,
            m: *m,
            way: Way::Either,
            conventional: (0.0, 0.0),
        };
        for (a, b, way, c) in runs {
            #[allow(clippy::cast_precision_loss)]
            let mut seg = whole.part(a as f64 / n, b as f64 / n);
            seg.way = way;
            seg.conventional = c;
            out.push(seg);
        }
        from = m.to;
    }
    out
}

/// A pass's segments in pieces, each cut one way: as it goes (`false`) or
/// backwards (`true`), in the order the pass runs.
type Pieces = Vec<(bool, Vec<Seg>)>;

/// `segs`, in the order a pass runs, in pieces: each run asking to be cut
/// backwards one piece cut backwards, and ground either way between two
/// such runs with them; between one and a run cut as laid, the
/// [`WaysParams::margin`] next to it backwards and the rest as laid. Ground
/// either way at the pass's start or end, next to a run cut backwards, is
/// cut backwards with it where `absorb` says so for that end, `(start,
/// end)`, and otherwise as ground between it and a run cut as laid. The
/// rest is cut as it goes.
fn pieces(segs: &[Seg], margin: f64, absorb: (bool, bool)) -> Pieces {
    // Runs of segments asking one way.
    let mut runs: Vec<(Way, Vec<Seg>)> = Vec::new();
    for s in segs {
        match runs.last_mut() {
            Some((w, run)) if *w == s.way => run.push(*s),
            _ => runs.push((s.way, vec![*s])),
        }
    }
    let mut out: Pieces = Vec::new();
    let push = |back: bool, segs: Vec<Seg>, out: &mut Pieces| {
        if segs.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((b, run)) if *b == back => run.extend(segs),
            _ => out.push((back, segs)),
        }
    };
    // The run, its first `margin` cut backwards and the rest as laid; or
    // its last.
    let first_back = |run: &[Seg], out: &mut Pieces| {
        let (near, far) = split_at(run, margin);
        push(true, near, out);
        push(false, far, out);
    };
    let last_back = |run: &[Seg], out: &mut Pieces| {
        let total: f64 = run.iter().map(Seg::length).sum();
        let (near, far) = split_at(run, (total - margin).max(0.0));
        push(false, near, out);
        push(true, far, out);
    };
    for (k, (way, run)) in runs.iter().enumerate() {
        let before = k.checked_sub(1).and_then(|j| runs.get(j)).map(|r| r.0);
        let after = runs.get(k + 1).map(|r| r.0);
        match (way, before, after) {
            (Way::Ahead, ..) => push(false, run.clone(), &mut out),
            (Way::Back, ..) | (Way::Either, Some(Way::Back), Some(Way::Back)) => {
                push(true, run.clone(), &mut out);
            }
            (Way::Either, None, Some(Way::Back)) if absorb.0 => push(true, run.clone(), &mut out),
            (Way::Either, Some(Way::Back), None) if absorb.1 => push(true, run.clone(), &mut out),
            (Way::Either, Some(Way::Back), _) => first_back(run, &mut out),
            (Way::Either, _, Some(Way::Back)) => last_back(run, &mut out),
            (Way::Either, ..) => push(false, run.clone(), &mut out),
        }
    }
    out
}

/// Every way of cutting `segs` in pieces ([`pieces`]) this tries: ground
/// either way at each end of the pass cut with the stretch next to it, or
/// not.
fn options(segs: &[Seg], margin: f64) -> Vec<Pieces> {
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .map(|absorb| pieces(segs, margin, absorb))
        .collect()
}

/// Of `options`, the one that costs least ([`cost`]), the first of two that
/// cost the same, and what it costs.
fn cheapest(
    options: Vec<Pieces>,
    laid: (DVec3, DVec3),
    around: (Option<DVec3>, Option<DVec3>),
    params: &WaysParams,
) -> Option<(Pieces, Cost)> {
    let mut best: Option<(Pieces, Cost)> = None;
    for o in options {
        let c = cost(&o, laid, around, params);
        if best.as_ref().is_none_or(|(_, b)| c < *b) {
            best = Some((o, c));
        }
    }
    best
}

/// `run` cut `at` millimetres along it: the segments before and after.
fn split_at(run: &[Seg], at: f64) -> (Vec<Seg>, Vec<Seg>) {
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut gone = 0.0;
    for s in run {
        let l = s.length();
        if gone + l <= at {
            before.push(*s);
        } else if gone >= at || l <= 0.0 {
            after.push(*s);
        } else {
            let t = (at - gone) / l;
            before.push(s.part(0.0, t));
            after.push(s.part(t, 1.0));
        }
        gone += l;
    }
    (before, after)
}

/// Where `segs` start and end, in the order a pass runs.
fn ends(segs: &[Seg]) -> Option<(DVec3, DVec3)> {
    Some((segs.first()?.from, segs.last()?.m.to))
}

/// How a pass cut as `pieces` says starts and ends: where its first piece
/// starts and its last ends as each is cut.
fn cut_ends(pieces: &Pieces) -> Option<(DVec3, DVec3)> {
    let (first_back, first) = pieces.first()?;
    let (last_back, last) = pieces.last()?;
    let (a, b) = ends(first)?;
    let (c, d) = ends(last)?;
    Some((
        if *first_back { b } else { a },
        if *last_back { c } else { d },
    ))
}

/// What cutting a pass as some pieces costs: how many more times the tool
/// lifts, and how much further it goes between cuts seen from above.
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
struct Cost {
    lifts: u32,
    air: f64,
}

/// The pass between `before` and `after`, where the tool is before it and
/// where the next starts, laid from `laid.0` to `laid.1`, cut as `pieces`:
/// what it costs, as `params` says a link stays down or lifts: each hop
/// over the stock counted a lift, as the linker most often has to.
fn cost(
    pieces: &Pieces,
    laid: (DVec3, DVec3),
    (before, after): (Option<DVec3>, Option<DVec3>),
    params: &WaysParams,
) -> Cost {
    let mut c = Cost::default();
    let flat = |a: DVec3, b: DVec3| a.truncate().distance(b.truncate());
    // A hop over each piece cut backwards, but at the pass's start, and
    // one back over it, but at its end.
    let last = pieces.len().saturating_sub(1);
    for (k, (back, segs)) in pieces.iter().enumerate() {
        if !*back {
            continue;
        }
        let Some((a, b)) = ends(segs) else {
            continue;
        };
        let hops = u32::from(k > 0) + u32::from(k < last);
        let span = flat(a, b);
        if span > params.tolerance {
            c.lifts += hops;
        }
        c.air += f64::from(hops) * span;
    }
    // A link that now goes elsewhere lifts, where it may have stayed down.
    let Some((start, end)) = cut_ends(pieces) else {
        return c;
    };
    let mut moved = |was: f64, now: f64| {
        if was <= params.stay_down {
            c.lifts += 1;
            c.air += now;
        } else {
            c.air += now - was;
        }
    };
    if let Some(p) = before
        && start.distance(laid.0) > params.tolerance
    {
        moved(flat(p, laid.0), flat(p, start));
    }
    if let Some(q) = after
        && end.distance(laid.1) > params.tolerance
    {
        moved(flat(laid.1, q), flat(end, q));
    }
    c
}

/// `path`, an operation's passes in order with the links between them still
/// to make, each cut so that none of its length against the grain is cut
/// conventional where it could climb ([module docs](self)); read as cut by
/// `ahead` and backwards by `back` ([`GrainReading::both_ways`]). Every
/// other pass is as it was, so a path that turns nothing is the same path.
pub fn ways(
    path: &Toolpath,
    (ahead, back): (&GrainReading, &GrainReading),
    params: &WaysParams,
) -> Result<(Toolpath, Ways), ToolpathError> {
    let mut out = Toolpath::new();
    let mut report = Ways {
        conventional: ahead.figures.conventional,
        ..Ways::default()
    };
    let spans = path.spans();
    let moves = path.moves();
    // Where the tool is after the last pass as cut, and whether that is
    // elsewhere than where it was laid to end.
    let mut at: Option<DVec3> = None;
    let mut moved = false;
    let mut changed = false;
    for (k, (span, pass)) in spans.iter().zip(path.pass_list()).enumerate() {
        let link = match (span.way_in, pass.join_moves) {
            (Join::Open, [m]) => Some(*m),
            _ => None,
        };
        let turnable =
            !matches!(pass.facts.lay, Some(Lay::Other)) && pass.facts.starts_clear != Some(true);
        let segs = link
            .filter(|_| turnable)
            .map(|l| segments(path, span, l.to, (ahead, back)))
            .unwrap_or_default();
        // A pass with moves that are no cuts in it is never turned whole;
        // the rings it goes down to one after another are, each in place.
        let fixed = segs.iter().any(|s| s.m.role != MoveRole::Cut);
        let (segs, inner) = if fixed {
            turn_rings(segs, params.tolerance)
        } else {
            (segs, 0)
        };
        // Nothing asks to be cut backwards: as it is, but hopped onto where
        // the pass before it now ends elsewhere.
        let Some(link) = link.filter(|_| inner > 0 || segs.iter().any(|s| s.way == Way::Back))
        else {
            report.left += if segs.is_empty() {
                left_of(path, span, ahead)
            } else {
                segs.iter().map(|s| s.conventional.0).sum::<f64>()
            };
            let mut facts = pass.facts;
            if moved && link.is_some() {
                facts.hop_onto = Some(true);
            }
            out.append_pass(PassRef { facts, ..pass })?;
            at = out.end().or(at);
            moved = false;
            continue;
        };
        let laid = ends(&segs).unwrap_or((link.to, link.to));
        let next = spans
            .get(k + 1)
            .and_then(|s| moves.get(s.join.start))
            .filter(|m| m.role == MoveRole::Link)
            .map(|m| m.to);
        report.rings += inner;
        let closed =
            pass.facts.closed != Some(false) && laid.0.distance(laid.1) <= params.tolerance;
        let around = (at, next);
        let turned_segs: Vec<Seg> = segs.iter().rev().map(Seg::turned).collect();
        let as_laid = cheapest(options(&segs, params.margin), laid, around, params);
        let turned = cheapest(options(&turned_segs, params.margin), laid, around, params);
        let turn = if fixed {
            false
        } else if closed {
            // The way that puts more of its length against the grain
            // climbing.
            let (f, b) = segs.iter().fold((0.0, 0.0), |(f, b), s| {
                (f + s.conventional.0, b + s.conventional.1)
            });
            f > b
        } else {
            match (&as_laid, &turned) {
                (Some((_, a)), Some((_, t))) => t < a,
                _ => false,
            }
        };
        // There is always a way: four are tried each way round.
        let Some((chosen, _)) = (if turn { turned } else { as_laid }) else {
            out.append_pass(pass)?;
            at = out.end().or(at);
            moved = false;
            continue;
        };
        let whole = chosen.len() == 1;
        // Turned whole, as laid with every piece backwards or turned.
        if turn != chosen.first().is_some_and(|p| whole && p.0) {
            if closed {
                report.rings += 1;
            } else {
                report.passes += 1;
            }
        }
        let (start, end) = cut_ends(&chosen).unwrap_or(laid);
        if let Some(p) = at {
            report.air +=
                p.truncate().distance(start.truncate()) - p.truncate().distance(laid.0.truncate());
        }
        // The pieces, each with its link.
        for (j, (backwards, segs)) in chosen.iter().enumerate() {
            let cut: Vec<(DVec3, Move)> = if *backwards {
                segs.iter()
                    .rev()
                    .map(|s| {
                        let t = s.turned();
                        (t.from, t.m)
                    })
                    .collect()
            } else {
                segs.iter().map(|s| (s.from, s.m)).collect()
            };
            let Some(&(first, _)) = cut.first() else {
                continue;
            };
            // Cut the other way from as laid, as the pass is turned and the
            // piece cut backwards in it.
            let flipped = turn != *backwards;
            // A ring in it turned, which side the material is on is no
            // longer one thing.
            let hand = pass.facts.hand.filter(|_| inner == 0);
            let mut facts = Facts {
                closed: if whole {
                    pass.facts.closed
                } else {
                    Some(false)
                },
                hand: hand.map(|h| if flipped { h.flipped() } else { h }),
                ..pass.facts
            };
            if j == 0 {
                if moved || first.distance(laid.0) > params.tolerance {
                    facts.hop_onto = Some(true);
                }
            } else {
                facts.starts_clear = None;
                let from = out.end().unwrap_or(first);
                if from.distance(first) > params.tolerance {
                    facts.hop_onto = Some(true);
                    report.links += 1;
                    report.air += from.truncate().distance(first.truncate());
                }
            }
            if *backwards && !whole {
                report.stretches += 1;
                report.length += segs.iter().map(Seg::length).sum::<f64>();
            }
            out.link_to(first, link.feed.unwrap_or(1.0), facts)?;
            for (_, m) in cut {
                out.push(m)?;
            }
            report.left += segs
                .iter()
                .map(|s| {
                    if *backwards {
                        s.conventional.1
                    } else {
                        s.conventional.0
                    }
                })
                .sum::<f64>();
        }
        moved = end.distance(laid.1) > params.tolerance;
        at = Some(end);
        changed = true;
    }
    if !changed {
        return Ok((path.clone(), report));
    }
    Ok((out, report))
}

/// `segs`, a pass with moves that are no cuts between its cuts, as a
/// strategy's ramps down from ring to ring: each closed run of cuts turned
/// round where more of it is cut conventional against the grain as laid than
/// would be backwards, from where it starts, so nothing else moves; and how
/// many were.
fn turn_rings(segs: Vec<Seg>, tolerance: f64) -> (Vec<Seg>, u32) {
    fn flush(group: &mut Vec<Seg>, out: &mut Vec<Seg>, tolerance: f64) -> u32 {
        let closed = ends(group).is_some_and(|(a, b)| a.distance(b) <= tolerance);
        let (f, b) = group.iter().fold((0.0, 0.0), |(f, b), s| {
            (f + s.conventional.0, b + s.conventional.1)
        });
        let turn = closed && f > b;
        if turn {
            out.extend(group.iter().rev().map(Seg::turned));
            group.clear();
        } else {
            out.append(group);
        }
        u32::from(turn)
    }
    let mut out = Vec::with_capacity(segs.len());
    let mut group = Vec::new();
    let mut turned = 0;
    for s in segs {
        if s.m.role == MoveRole::Cut {
            group.push(s);
        } else {
            turned += flush(&mut group, &mut out, tolerance);
            out.push(s);
        }
    }
    turned += flush(&mut group, &mut out, tolerance);
    (out, turned)
}

/// How far pass `span` of `path` cuts conventional against the grain as
/// `ahead` reads it: what a pass not turned leaves.
fn left_of(path: &Toolpath, span: &PassSpan, ahead: &GrainReading) -> f64 {
    path.steps()
        .enumerate()
        .skip(span.body.start)
        .take(span.body.len())
        .map(|(i, (from, m))| {
            let samples = ahead.samples(i);
            let Some(from) = from.filter(|_| !samples.is_empty()) else {
                return 0.0;
            };
            #[allow(clippy::cast_precision_loss)]
            let share = m.length(from) / samples.len() as f64;
            #[allow(clippy::cast_precision_loss)]
            let n = samples.iter().filter(|s| conventional(**s)).count() as f64;
            share * n
        })
        .sum()
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
