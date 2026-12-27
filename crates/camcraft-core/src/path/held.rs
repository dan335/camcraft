//! A finishing path over the part kept clear of it by the rest of the tool:
//! its shank, and its holder or the spindle's nose ([decision 0021]).
//!
//! The rest of the tool is dropped onto the part as one tool with the cutter,
//! each piece a flat-ended cylinder at its own height above the tip,
//! OpenCAMLib's composite cutter: the tip may go no lower than the highest any
//! of them comes to rest, less its height. Where that is higher than the pass,
//! by more than the tolerance, the pass would bring the rest of the tool into
//! the part, and it is either **pulled away**, lifted to it and leaving the
//! material there, or **trimmed**, cut out where it is and the pieces either
//! side passes of their own, for the linker to join round; or the operation
//! **fails**, at the first.
//!
//! The pass is looked at at each of its points, and between them as finely as
//! the narrowest piece is wide; where it changes from clear to not, it is
//! found to within the tolerance, so what is kept is clear wherever it was
//! looked at, and the simulator checks it all again.
//!
//! [decision 0021]: ../../../../docs/decisions/0021-shank-and-holder.md

use camcraft_sim::stock::{Guard, Stock};
use glam::{DVec2, DVec3};

use super::LEAST_CUT;
use super::linker::Clearance;
use super::toolpath::{
    Facts, FeedKind, Lay, Move, MoveKind, MoveRole, Toolpath, ToolpathError, starting_at,
};
use crate::cutter::assembly::Body;
use crate::cutter::dropcutter::DropCutter;
use crate::job::tool_shape::{Flat, ToolError};

/// How deep a stretch is halved looking for where it changes, or where a
/// pulled-away pass bends: a stretch of 1 m to under a micron.
const MOST_HALVINGS: u32 = 30;

/// The rest of the tool, dropped onto the part, or onto the material as it
/// stands, which holds the part.
pub struct HeldDrop<'a> {
    /// The part, and each piece as a cylinder and how far above the tip its
    /// bottom is.
    part: Option<(&'a DropCutter<'a>, Vec<(Flat, f64)>)>,
    /// The material, and the body watched for in it.
    stock: Option<(&'a Guard<'a, Body>, &'a Stock)>,
    /// The narrowest piece, its radius: how finely a pass is looked along.
    narrowest: f64,
}

impl<'a> HeldDrop<'a> {
    /// `body`, the rest of the tool grown by its clearances, dropped onto the
    /// part by `cutter` exactly; its tapers in steps of `tolerance`.
    pub fn over_part(
        cutter: &'a DropCutter<'a>,
        body: &Body,
        tolerance: f64,
    ) -> Result<Self, ToolError> {
        let sizes = body.cylinders(tolerance);
        let cylinders = sizes
            .iter()
            .map(|&(r, bottom)| Ok((Flat::new(r)?, bottom)))
            .collect::<Result<Vec<_>, ToolError>>()?;
        Ok(Self {
            part: Some((cutter, cylinders)),
            stock: None,
            narrowest: narrowest(body, tolerance),
        })
    }

    /// `body` against `stock` as `guard`, made over it with the same body,
    /// finds it: the material as it stands, which holds the part, to the
    /// simulator's grid, and is quick to ask however wide the holder is.
    pub fn over_stock(
        guard: &'a Guard<'a, Body>,
        stock: &'a Stock,
        body: &Body,
        tolerance: f64,
    ) -> Self {
        Self {
            part: None,
            stock: Some((guard, stock)),
            narrowest: narrowest(body, tolerance),
        }
    }

    /// The lowest the tip may be at `(x, y)` for none of the rest of the tool
    /// to meet the part, where any of it is over the part.
    pub fn tip_at(&self, x: f64, y: f64) -> Option<f64> {
        let (cutter, cylinders) = self.part.as_ref()?;
        cylinders
            .iter()
            .filter_map(|(c, bottom)| Some(cutter.drop_at(c, x, y)? - bottom))
            .reduce(f64::max)
    }

    /// How far above `p` the tip must be: nothing where it is clear.
    fn lift_at(&self, p: DVec3) -> f64 {
        let part = self.tip_at(p.x, p.y).map_or(0.0, |z| (z - p.z).max(0.0));
        let stock = self
            .stock
            .map_or(0.0, |(guard, stock)| guard.rise_at(stock, p));
        part.max(stock)
    }
}

/// The radius of the narrowest piece of `body`.
fn narrowest(body: &Body, tolerance: f64) -> f64 {
    body.cylinders(tolerance)
        .iter()
        .map(|c| c.0)
        .fold(f64::INFINITY, f64::min)
}

/// How high a link crosses, `inner`'s height or higher where the rest of the
/// tool, as `guard` watches for it, would meet the material as it stood
/// before the operation, `stock`: so a link never drags a holder across the
/// work.
pub struct HeldClearance<'a, C> {
    /// How high the cutter alone must cross.
    pub inner: &'a C,
    /// The rest of the tool, and the material, where the operation keeps it
    /// clear.
    pub held: Option<(&'a Guard<'a, Body>, &'a Stock)>,
}

impl<C: Clearance> Clearance for HeldClearance<'_, C> {
    fn safe_z(&self, from: DVec2, to: DVec2, tool_radius: f64) -> f64 {
        let z = self.inner.safe_z(from, to, tool_radius);
        z + self
            .held
            .map_or(0.0, |(guard, stock)| guard.rise_along(stock, from, to, z))
    }

    fn keeps_clear(&self, from: DVec3, way: &[DVec3]) -> bool {
        let Some((guard, stock)) = self.held else {
            return true;
        };
        // Each stretch at the lower of its ends: the body is no lower
        // anywhere along it.
        let mut at = from;
        way.iter().all(|&p| {
            let clear = guard.rise_along(stock, at.truncate(), p.truncate(), at.z.min(p.z)) <= 0.0;
            at = p;
            clear
        })
    }

    fn keeps_off<F: FeedKind>(&self, from: DVec3, moves: &[Move<F>]) -> bool {
        self.inner.keeps_off(from, moves)
    }

    fn apart(&self, from: DVec2, to: DVec2) -> bool {
        self.inner.apart(from, to)
    }
}

/// What to do where the rest of the tool would meet the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear {
    /// Lift the pass clear, leaving the material there.
    PullAway,
    /// Cut it out, the pieces either side passes of their own.
    Trim,
}

/// What keeping clear did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Kept {
    /// Passes in the path given.
    pub before: u64,
    /// Passes after.
    pub after: u64,
    /// Stretches lifted or cut out.
    pub stretches: u64,
    /// The first place the rest of the tool met the part, if it did.
    pub first: Option<DVec3>,
}

/// `path`, a strategy's passes each a [`MoveRole::Link`] to its start and then
/// its cuts, kept clear of the part by `held`, as `how` says, to within
/// `tolerance`. A move that is clear is kept as it is; one that is not is
/// followed by chords within the tolerance, and what is made of it is
/// straight.
pub fn keep_clear(
    path: &Toolpath,
    held: &HeldDrop<'_>,
    how: Clear,
    tolerance: f64,
) -> Result<(Toolpath, Kept), ToolpathError> {
    // Looked along no coarser than half the narrowest piece is wide; less
    // than the tolerance is clear.
    let step = (held.narrowest * 0.5).max(tolerance);
    let lift = |p: DVec3| {
        let l = held.lift_at(p);
        if l > tolerance { l } else { 0.0 }
    };
    match how {
        Clear::Trim => cut_out(path, |p| lift(p) > 0.0, step, tolerance),
        Clear::PullAway => pull_away(path, &lift, step, tolerance),
    }
}

/// `path`, a strategy's passes each a [`MoveRole::Link`] to its start and then
/// its cuts, with what `out` holds of cut out, and the pieces either side
/// passes of their own, for the linker to join round. A move is looked at
/// along its chords within `tolerance`, no further apart than `step`, and
/// where it changes from kept to out, or back, that is found to within the
/// tolerance; a move kept all the way is kept as it is, and what is made of
/// one that is not is straight.
///
/// A closed pass, a ring back to where it started, cut out in places, is cut
/// from where one stretch cut out ends round to where the next begins, each
/// piece once: the piece it would end with goes on into the one it starts
/// with, since where a ring starts is only where it was begun.
///
/// A piece is told what its pass was, how it lies, which side it cuts and
/// what it is in, and that it is open; a pass nothing is cut out of is kept
/// with all it was told (decision 0046).
///
/// What is cut out where the rest of the tool would meet the part
/// ([`keep_clear`]), and where the tool would rest only on faces it avoids
/// ([`crate::path::avoid::machined_only`]).
pub(crate) fn cut_out(
    path: &Toolpath,
    out: impl Fn(DVec3) -> bool,
    step: f64,
    tolerance: f64,
) -> Result<(Toolpath, Kept), ToolpathError> {
    let (made, kept) = cut_out_by(path, &out, &mut |at: DVec3, m: &Move, was_out: bool| {
        let looked: Vec<(DVec3, bool)> = looked_along(at, m, step, tolerance)
            .into_iter()
            .map(|p| (p, out(p)))
            .collect();
        if !was_out && looked.iter().all(|l| !l.1) {
            return None;
        }
        // Where it changes, to within the tolerance: a point that is kept,
        // ending the stretch before it.
        let mut was = (at, was_out);
        let mut stretches = Vec::with_capacity(looked.len());
        for (p, over) in looked {
            if was.1 != over {
                stretches.push((edge_between(was.0, p, &out, tolerance, was.1), was.1));
            }
            stretches.push((p, over));
            was = (p, over);
        }
        Some(stretches)
    })?;
    Ok((made.into_path()?, kept))
}

/// What of a move is cut out, as [`cut_out_by`] asks it, from where it
/// starts, of the move, and whether the stretch before it was cut out:
/// `None` where it is all kept and that one was not, else its stretches in
/// order, each where it ends and whether it is cut out; a stretch kept is
/// cut straight.
type Stretches<'a> = dyn FnMut(DVec3, &Move, bool) -> Option<Vec<(DVec3, bool)>> + 'a;

/// `path`, a strategy's passes each a [`MoveRole::Link`] to its start and then
/// its cuts, with what `stretches` says of each move cut out, a pass that
/// starts where `starts_out` holds starting cut out, and the pieces either
/// side passes of their own, for the linker to join round, told what
/// [`cut_out`] tells them: the pieces made, in the order of the passes they
/// are of, and what was kept.
fn cut_out_by(
    path: &Toolpath,
    starts_out: &dyn Fn(DVec3) -> bool,
    split_of: &mut Stretches<'_>,
) -> Result<(Out, Kept), ToolpathError> {
    let mut made = Out::default();
    let mut kept = Kept::default();
    for (n, told) in path.pass_list().enumerate() {
        made.pass = n;
        let pass = [told.join_moves, told.body].concat();
        if pass.iter().any(|m| m.role == MoveRole::Cut) {
            kept.before += 1;
        }
        let Some((first, rest)) = pass.split_first() else {
            continue;
        };
        let closed = rest
            .last()
            .is_some_and(|m| m.to.distance(first.to) < LEAST_CUT);
        let pieces = made.starts.len();
        let stretches = kept.stretches;
        // A piece is what is left of the pass with a stretch taken out: it
        // lies as the pass does, cuts on the same side and is in the same
        // area, and does not end where it starts. Only one that starts where
        // the pass did starts as it did.
        made.told = Facts {
            closed: Some(false),
            starts_clear: None,
            ..told.facts
        };
        let starts_kept = !starts_out(first.to);
        let mut was = (first.to, !starts_kept);
        if was.1 {
            kept.first.get_or_insert(first.to);
            kept.stretches += 1;
        } else {
            made.start(first.to, first.feed);
        }
        for (at, m) in starting_at(first.to, rest) {
            let Some(split) = split_of(at, m, was.1) else {
                // Kept all the way: as it is, where there is a pass to go on.
                made.push(m);
                was = (m.to, false);
                continue;
            };
            for (p, over) in split {
                if over {
                    kept.first.get_or_insert(p);
                    if !was.1 {
                        kept.stretches += 1;
                        made.close();
                    }
                } else {
                    if was.1 {
                        made.start(was.0, m.feed);
                    }
                    made.cut(p, m);
                }
                was = (p, over);
            }
        }
        made.close();
        if closed && starts_kept && !was.1 && made.starts.len() > pieces + 1 {
            made.join_ends(pieces);
        }
        // Nothing taken out, it is the pass whole, and all it was told.
        if kept.stretches == stretches {
            made.retell(pieces, told.facts);
        } else if made.starts_at(pieces) == Some(first.to)
            && let Some(f) = made.facts.get_mut(pieces)
        {
            f.starts_clear = told.facts.starts_clear;
        }
    }
    kept.after = made.count();
    Ok((made, kept))
}

/// `path`, a strategy's passes each a [`MoveRole::Link`] to its start and then
/// its cuts, with what of them would bring the tool within a fixture's
/// clearance cut out, as `held` holds the tool over the setup's fixtures
/// ([`Fixtures::held`](crate::fixtures::Fixtures::held)), and the pieces
/// either side passes of their own, for the linker to join round, told what
/// [`cut_out`] tells them ([decision 0080]); and how long a stretch was cut
/// out for each fixture, by its place in the setup's order, in millimetres.
///
/// Every move kept is shown clear by the same question the check of the
/// fixtures asks (CC117), exactly: a move clear all the way is kept as it
/// is; one that is not is taken as chords within `tolerance`, looked at no
/// further apart than `step`, and where it changes from clear to not it is
/// halved until a stretch shown clear ends no more than `tolerance` from
/// one that is not. Between two places in a clearance it is taken to be in
/// all the way. With nothing cut out, it is `path` itself.
///
/// The pieces of a pass are cut in its order, but that where one ends
/// within `reach` of where a later piece of it starts, at its height to
/// within the tolerance and with the straight between them clear of every
/// fixture, that one goes next ([`Out::go_on_beside`]): so the rows a
/// facing turns between beside a fixture are cut one after another on its
/// one side and then on its other, each linked to the next beside it,
/// rather than every one lifted over it and entered again.
///
/// [decision 0080]: ../../../../docs/decisions/0080-fixtures.md
pub(crate) fn clear_of_fixtures(
    path: &Toolpath,
    held: &crate::fixtures::Held<'_>,
    (step, reach): (f64, f64),
    tolerance: f64,
) -> Result<(Toolpath, Kept, Vec<f64>), ToolpathError> {
    let step = step.max(tolerance);
    let mut lengths = vec![0.0; held.fixtures().len()];
    let inside = |p: DVec3| held.inside_at(p).is_some();
    let (mut made, kept) = cut_out_by(path, &inside, &mut |at: DVec3, m: &Move, was_out: bool| {
        if !was_out && held.keeps_out(at, m) {
            return None;
        }
        let mut split = Vec::new();
        let mut from = (at, inside(at));
        for to in m.chords(at, tolerance) {
            let n = camcraft_geom::steps::bounded_count((from.0.distance(to) / step).ceil());
            for k in 1..=n {
                let p = from.0.lerp(to, f64::from(k) / f64::from(n));
                let here = (p, inside(p));
                sides_of(held, from, here, tolerance, &mut split);
                from = here;
            }
        }
        for (a, b) in std::iter::once(at)
            .chain(split.iter().map(|s| s.0))
            .zip(&split)
        {
            if b.1 {
                let line = Move {
                    to: b.0,
                    kind: MoveKind::Linear,
                    ..*m
                };
                let which = held.along(a, &line).or_else(|| held.inside_at(b.0));
                if let Some(l) = which.and_then(|w| lengths.get_mut(w.fixture)) {
                    *l += a.distance(b.0);
                }
            }
        }
        Some(split)
    })?;
    if kept.stretches == 0 {
        return Ok((path.clone(), kept, lengths));
    }
    made.go_on_beside(|a, s| {
        a.truncate().distance(s.truncate()) <= reach
            && (s.z - a.z).abs() <= tolerance
            && held.clear(a, s)
    });
    Ok((made.into_path()?, kept, lengths))
}

/// The straight stretch from `a` to `b`, each a place and whether the tool
/// there is in a clearance, as stretches each kept or cut out (the
/// [`Stretches`] a move gives): in at both ends, cut out all the way; out at
/// both and shown clear between, kept; otherwise halved, until what is not
/// shown clear is no longer than `tolerance` and is cut out.
fn sides_of(
    held: &crate::fixtures::Held<'_>,
    a: (DVec3, bool),
    b: (DVec3, bool),
    tolerance: f64,
    split: &mut Vec<(DVec3, bool)>,
) {
    if a.1 && b.1 {
        split.push((b.0, true));
        return;
    }
    if !a.1 && !b.1 && held.clear(a.0, b.0) {
        split.push((b.0, false));
        return;
    }
    if a.0.distance(b.0) <= tolerance {
        split.push((b.0, true));
        return;
    }
    let mid = a.0.lerp(b.0, 0.5);
    let mid = (mid, held.inside_at(mid).is_some());
    sides_of(held, a, mid, tolerance, split);
    sides_of(held, mid, b, tolerance, split);
}

/// `path`'s passes lifted by `lift` where it is more than nothing, as
/// [`Clear::PullAway`] keeps them clear: each move looked at as
/// [`cut_out`] looks at it, and lifted between where it is looked at, bent
/// where the lift bends by more than `tolerance`. A pass lifted anywhere is no
/// longer said to lie over the part or at a level (decision 0046).
fn pull_away(
    path: &Toolpath,
    lift: &impl Fn(DVec3) -> f64,
    step: f64,
    tolerance: f64,
) -> Result<(Toolpath, Kept), ToolpathError> {
    let mut out = Out::default();
    let mut kept = Kept::default();
    for told in path.pass_list() {
        let pass = [told.join_moves, told.body].concat();
        if pass.iter().any(|m| m.role == MoveRole::Cut) {
            kept.before += 1;
        }
        let Some((first, rest)) = pass.split_first() else {
            continue;
        };
        let (pieces, stretches) = (out.starts.len(), kept.stretches);
        out.told = told.facts;
        let mut was = (first.to, lift(first.to));
        let start_lifted = was.1 > 0.0;
        if was.1 > 0.0 {
            kept.first.get_or_insert(first.to);
            kept.stretches += 1;
        }
        out.start(first.to + DVec3::Z * was.1, first.feed);
        for (at, m) in starting_at(first.to, rest) {
            let looked: Vec<(DVec3, f64)> = looked_along(at, m, step, tolerance)
                .into_iter()
                .map(|p| (p, lift(p)))
                .collect();
            if was.1 <= 0.0 && looked.iter().all(|l| l.1 <= 0.0) {
                // Clear all the way: as it is.
                out.push(m);
                was = (m.to, 0.0);
                continue;
            }
            for (p, l) in looked {
                if l > 0.0 {
                    kept.first.get_or_insert(p);
                    if was.1 <= 0.0 {
                        kept.stretches += 1;
                    }
                }
                pull_between(was, (p, l), lift, tolerance, m, &mut out, 0);
                was = (p, l);
            }
        }
        out.close();
        // Lifted anywhere, the tool no longer rests on the part there, nor
        // keeps to one level: how it lies is no longer said, but where it
        // was neither, as it still is. It closes where it did, its ends
        // lifted alike, cuts on the same side and is in the same area. Its
        // start lifted, nothing is said of where it now starts.
        if kept.stretches > stretches {
            out.retell(
                pieces,
                Facts {
                    lay: told.facts.lay.filter(|l| *l == Lay::Other),
                    starts_clear: told.facts.starts_clear.filter(|_| !start_lifted),
                    ..told.facts
                },
            );
        }
    }
    kept.after = out.count();
    Ok((out.into_path()?, kept))
}

/// Where move `m`, from `at`, is looked at: along its chords within
/// `tolerance`, no further apart than `step`, its start left out.
fn looked_along(at: DVec3, m: &Move, step: f64, tolerance: f64) -> Vec<DVec3> {
    let mut looked = Vec::new();
    let mut from = at;
    for to in m.chords(from, tolerance) {
        let n = camcraft_geom::steps::bounded_count((from.distance(to) / step).ceil());
        looked.extend((1..=n).map(|k| from.lerp(to, f64::from(k) / f64::from(n))));
        from = to;
    }
    looked
}

/// `path`, holes each a pass, less those `held` says the rest of the tool
/// would meet the part or the material going down into, to within
/// `tolerance`: a hole is drilled to its depth or not at all. A hole kept is
/// kept whole, its link and its moves as they are, and still says which hole
/// it is and all else it was told; one left out is gone, link and all.
pub fn skip_unreached(
    path: &Toolpath,
    held: &HeldDrop<'_>,
    tolerance: f64,
) -> Result<(Toolpath, Kept), ToolpathError> {
    let mut kept = Kept::default();
    let mut out = Toolpath::new();
    for pass in path.pass_list() {
        kept.before += 1;
        // A hole goes straight down: its lowest point is where the rest of
        // the tool is lowest.
        let deepest = pass
            .join_moves
            .iter()
            .chain(pass.body)
            .map(|m| m.to)
            .min_by(|a, b| a.z.total_cmp(&b.z));
        match deepest {
            Some(p) if held.lift_at(p) > tolerance => {
                kept.first.get_or_insert(p);
                kept.stretches += 1;
            }
            _ => {
                kept.after += 1;
                out.append_pass(pass)?;
            }
        }
    }
    Ok((out, kept))
}

/// From `a`, lifted by `la`, to `b`, lifted by `lb`: the lifted pass between,
/// bent where the lift between them bends by more than the tolerance.
fn pull_between(
    (a, la): (DVec3, f64),
    (b, lb): (DVec3, f64),
    lift: &impl Fn(DVec3) -> f64,
    tolerance: f64,
    m: &Move,
    out: &mut Out,
    depth: u32,
) {
    let mid = a.lerp(b, 0.5);
    if depth < MOST_HALVINGS && a.distance(b) > tolerance {
        let lm = lift(mid);
        let straight = (a.z + la + b.z + lb) * 0.5;
        if (mid.z + lm - straight).abs() > tolerance {
            pull_between((a, la), (mid, lm), lift, tolerance, m, out, depth + 1);
            pull_between((mid, lm), (b, lb), lift, tolerance, m, out, depth + 1);
            return;
        }
    }
    out.cut(b + DVec3::Z * lb, m);
}

/// Where between `a` and `b` the pass changes from kept to cut out, as `out`
/// says, or back, to within the tolerance: a point that is kept, on the side
/// it is.
fn edge_between(
    a: DVec3,
    b: DVec3,
    out: &impl Fn(DVec3) -> bool,
    tolerance: f64,
    a_over: bool,
) -> DVec3 {
    // `clear` is the kept end, `over` the other, closing in.
    let (mut clear, mut over) = if a_over { (b, a) } else { (a, b) };
    for _ in 0..MOST_HALVINGS {
        if clear.distance(over) <= tolerance {
            break;
        }
        let mid = clear.lerp(over, 0.5);
        if out(mid) {
            over = mid;
        } else {
            clear = mid;
        }
    }
    clear
}

/// The passes being made.
#[derive(Default)]
struct Out {
    /// Every pass made so far, each from its link on.
    kept: Vec<Move>,
    /// Where each of them starts in it.
    starts: Vec<usize>,
    /// What each of them is.
    facts: Vec<Facts>,
    /// The pass being made, from its link on.
    piece: Vec<Move>,
    /// What the pass being made is.
    told: Facts,
    /// Which of the passes given the pass being made is of, by its place.
    pass: usize,
    /// And which each pass made is of.
    of: Vec<usize>,
}

impl Out {
    /// How many passes it has made.
    fn count(&self) -> u64 {
        self.starts.len() as u64
    }

    /// Where the `k`-th pass made starts: where its link goes.
    fn starts_at(&self, k: usize) -> Option<DVec3> {
        let start = self.starts.get(k)?;
        self.kept.get(*start).map(|m| m.to)
    }

    /// Each pass made after the first `kept`, if any, is what `facts` says.
    fn retell(&mut self, kept: usize, facts: Facts) {
        for f in self.facts.iter_mut().skip(kept) {
            *f = facts;
        }
    }

    /// The passes made, as a path, each told what it is.
    fn into_path(self) -> Result<Toolpath, ToolpathError> {
        let mut path = Toolpath::new();
        let ends = self.starts.iter().skip(1).copied().chain([self.kept.len()]);
        for ((&start, end), &facts) in self.starts.iter().zip(ends).zip(&self.facts) {
            // Each from its link, which opens it.
            path.append(self.kept.get(start..end).unwrap_or_default())?;
            path.tell(facts);
        }
        Ok(path)
    }

    /// The last pass made goes on into the one made `first` of them, in its
    /// place, and the first's link goes: the two were one ring's end and its
    /// start. Not where the last does not end where the first starts, as
    /// where the ring's first stretch was too short to keep.
    fn join_ends(&mut self, first: usize) {
        let (Some(&at), Some(&last)) = (self.starts.get(first), self.starts.last()) else {
            return;
        };
        let meet = match (self.kept.last(), self.kept.get(at)) {
            (Some(end), Some(start)) => end.to.distance(start.to) < LEAST_CUT,
            _ => false,
        };
        if last <= at || !meet {
            return;
        }
        // Both pieces of the one ring, told alike.
        self.starts.pop();
        self.facts.pop();
        self.of.pop();
        let end: Vec<Move> = self.kept.drain(last..).collect();
        let shift = end.len() - 1;
        self.kept.splice(at..=at, end);
        for s in self.starts.iter_mut().skip(first + 1) {
            *s += shift;
        }
    }

    /// A pass starts at `at`, linked to.
    fn start(&mut self, at: DVec3, feed: Option<f64>) {
        self.close();
        self.piece.push(Move {
            to: at,
            kind: MoveKind::Linear,
            role: MoveRole::Link,
            feed,
        });
    }

    /// The pass goes on by `m`, as it is.
    fn push(&mut self, m: &Move) {
        if !self.piece.is_empty() {
            self.piece.push(*m);
        }
    }

    /// The pass goes on to `to` as `m` does, straight.
    fn cut(&mut self, to: DVec3, m: &Move) {
        if self.piece.is_empty() {
            return;
        }
        self.piece.push(Move {
            to,
            kind: MoveKind::Linear,
            ..*m
        });
    }

    /// The pass ends: kept if it cuts anything.
    fn close(&mut self) {
        let piece = std::mem::take(&mut self.piece);
        let cuts = piece.windows(2).any(|w| match w {
            [a, b] => a.to.distance(b.to) >= LEAST_CUT,
            _ => false,
        });
        if cuts {
            self.starts.push(self.kept.len());
            self.facts.push(self.told);
            self.of.push(self.pass);
            self.kept.extend(piece);
        }
    }

    /// The moves of the `k`-th pass made, from its link on.
    fn moves_of(&self, k: usize) -> &[Move] {
        let start = self.starts.get(k).copied().unwrap_or(self.kept.len());
        let end = self.starts.get(k + 1).copied().unwrap_or(self.kept.len());
        self.kept.get(start..end).unwrap_or_default()
    }

    /// The pieces of each pass given in its order, but that where a later
    /// piece of the same pass starts `beside` where the last ended (asked of
    /// that end and its start), the first such goes next; where none does,
    /// the first left. A piece comes forward only to where the last left the
    /// tool, and never into another pass, so the passes keep the strategy's
    /// order; `beside` asks for the same height, so no level is cut before
    /// the one above it.
    fn go_on_beside(&mut self, beside: impl Fn(DVec3, DVec3) -> bool) {
        let first = |k: usize| self.moves_of(k).first().map(|m| m.to);
        let last = |k: usize| self.moves_of(k).last().map(|m| m.to);
        let mut order = Vec::with_capacity(self.starts.len());
        let mut k = 0;
        while k < self.starts.len() {
            let pass = self.of.get(k).copied();
            let mut left: Vec<usize> = (k..self.starts.len())
                .take_while(|&i| self.of.get(i).copied() == pass)
                .collect();
            k += left.len().max(1);
            let mut at: Option<DVec3> = None;
            while !left.is_empty() {
                let next = at.and_then(|a| {
                    left.iter()
                        .position(|&i| first(i).is_some_and(|s| beside(a, s)))
                });
                let i = left.remove(next.unwrap_or(0));
                at = last(i);
                order.push(i);
            }
        }
        if order.iter().enumerate().all(|(n, &i)| n == i) {
            return;
        }
        let mut made = Self {
            kept: Vec::with_capacity(self.kept.len()),
            ..Self::default()
        };
        for &i in &order {
            made.starts.push(made.kept.len());
            made.kept.extend_from_slice(self.moves_of(i));
            made.facts.extend(self.facts.get(i));
            made.of.extend(self.of.get(i));
        }
        *self = made;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::cutter::assembly::Assembly;
    use crate::job::{Holder, HolderSegment, ToolSpec};
    use crate::strategy::drilling::hole_facts;
    use camcraft_geom::synthetic;
    use glam::dvec3;

    /// A 6 mm flat sticking out 10 mm from a 30 mm holder.
    fn held_tool() -> ToolSpec {
        ToolSpec {
            diameter: 6.0,
            flute_length: Some(10.0),
            stickout: Some(10.0),
            holder: Some(Holder {
                name: String::new(),
                segments: vec![HolderSegment::cylinder(30.0, 40.0)],
            }),
            ..ToolSpec::default()
        }
    }

    /// A pass along the floor toward a wall 20 high, the part standing at
    /// x < 0: the holder, 10 up and 15 out, meets its top within 15 of it.
    fn across() -> Toolpath {
        let mut p = Toolpath::new();
        p.feed_to(dvec3(40.0, 0.0, 0.0), MoveRole::Link, 1000.0)
            .unwrap();
        p.feed_to(dvec3(3.0, 0.0, 0.0), MoveRole::Cut, 1000.0)
            .unwrap();
        p
    }

    fn wall() -> camcraft_geom::mesh::TriMesh {
        synthetic::step(20.0, 200.0)
    }

    #[test]
    fn a_pass_is_pulled_away_where_the_holder_would_meet_the_part() {
        let mesh = wall();
        let cutter = DropCutter::new(&mesh);
        let body = Assembly::of(&held_tool(), None).body(0.0, 0.0);
        let held = HeldDrop::over_part(&cutter, &body, 0.01).unwrap();
        let (path, kept) = keep_clear(&across(), &held, Clear::PullAway, 0.01).unwrap();
        assert!(kept.first.is_some());
        // Far from the wall it stays down; within the holder's reach of the
        // wall, the tip is lifted so the holder clears its top: 20 - 10.
        for m in path.moves() {
            if m.to.x > 15.5 {
                assert!(m.to.z.abs() < 1e-9, "{m:?}");
            }
            if m.to.x < 14.5 {
                assert!((m.to.z - 10.0).abs() < 0.02, "{m:?}");
            }
        }
    }

    /// Two holes down to the floor, one far from the wall and one within the
    /// holder's reach of it: that one is not drilled, the other is.
    #[test]
    fn a_hole_the_holder_cannot_reach_is_not_drilled() {
        let mesh = wall();
        let cutter = DropCutter::new(&mesh);
        let body = Assembly::of(&held_tool(), None).body(0.0, 0.0);
        let held = HeldDrop::over_part(&cutter, &body, 0.01).unwrap();
        let mut holes = Toolpath::new();
        for (i, x) in [40.0, 10.0].into_iter().enumerate() {
            holes
                .link_to(dvec3(x, 0.0, 25.0), 1000.0, hole_facts(i))
                .unwrap();
            holes
                .feed_to(dvec3(x, 0.0, 0.0), MoveRole::Plunge, 300.0)
                .unwrap();
            holes
                .feed_to(dvec3(x, 0.0, 25.0), MoveRole::Retract, 1000.0)
                .unwrap();
        }
        let (kept, report) = skip_unreached(&holes, &held, 0.01).unwrap();
        assert_eq!((report.before, report.after, report.stretches), (2, 1, 1));
        assert!(kept.moves().iter().all(|m| (m.to.x - 40.0).abs() < 1e-9));
        // The hole kept is kept whole, and is still the first hole: never
        // drilled short.
        let first = holes.pass_list().next().unwrap();
        assert_eq!(kept.pass_list().collect::<Vec<_>>(), [first]);
        assert_eq!(kept.check(), Ok(()));
    }

    /// A ring cut out across one stretch is one pass, from where that ends
    /// round to where it begins: not two, parted where the ring was begun.
    #[test]
    fn a_ring_cut_out_in_one_place_is_one_pass() {
        let corners = [
            dvec3(0.0, 0.0, 0.0),
            dvec3(10.0, 0.0, 0.0),
            dvec3(10.0, 10.0, 0.0),
            dvec3(0.0, 10.0, 0.0),
        ];
        let mut ring = Toolpath::new();
        ring.feed_to(corners[0], MoveRole::Link, 1000.0).unwrap();
        for &c in corners[1..].iter().chain(&corners[..1]) {
            ring.feed_to(c, MoveRole::Cut, 1000.0).unwrap();
        }
        let (path, kept) = cut_out(&ring, |p| p.x > 8.0, 0.5, 0.01).unwrap();
        assert_eq!((kept.before, kept.after, kept.stretches), (1, 1, 1));
        let moves = path.moves();
        let links = moves.iter().filter(|m| m.role == MoveRole::Link).count();
        assert_eq!(links, 1);
        assert!(
            moves[0].to.distance(dvec3(8.0, 10.0, 0.0)) < 0.02,
            "{moves:?}"
        );
        let end = moves.last().unwrap().to;
        assert!(end.distance(dvec3(8.0, 0.0, 0.0)) < 0.02, "{moves:?}");
    }

    /// Cut out in its middle, a pass told it starts clear is two pieces: the
    /// one that starts where it did is still told so, and the other, which
    /// starts where the stretch cut out ends, is told nothing of its start;
    /// cut out where it starts, neither is.
    #[test]
    fn only_a_piece_from_where_its_pass_started_starts_as_it_did() {
        let mut pass = Toolpath::new();
        let told = Facts {
            starts_clear: Some(true),
            ..Facts::none()
        };
        pass.link_to(dvec3(0.0, 0.0, 0.0), 1000.0, told).unwrap();
        pass.feed_to(dvec3(10.0, 0.0, 0.0), MoveRole::Cut, 1000.0)
            .unwrap();
        let piece = Facts {
            closed: Some(false),
            ..Facts::none()
        };
        let (middle, kept) = cut_out(&pass, |p| p.x > 4.0 && p.x < 6.0, 0.5, 0.01).unwrap();
        assert_eq!(kept.after, 2);
        let from_start = Facts {
            starts_clear: Some(true),
            ..piece
        };
        assert_eq!(crate::testing::facts_of(&middle), [from_start, piece]);
        let (start, _) = cut_out(&pass, |p| p.x < 2.0, 0.5, 0.01).unwrap();
        assert_eq!(crate::testing::facts_of(&start), [piece]);
    }

    #[test]
    fn a_pass_is_trimmed_where_the_holder_would_meet_the_part() {
        let mesh = wall();
        let cutter = DropCutter::new(&mesh);
        let body = Assembly::of(&held_tool(), None).body(0.0, 0.0);
        let held = HeldDrop::over_part(&cutter, &body, 0.01).unwrap();
        let (path, kept) = keep_clear(&across(), &held, Clear::Trim, 0.01).unwrap();
        assert_eq!(kept.after, 1);
        assert_eq!(kept.stretches, 1);
        let last = path.moves().last().unwrap().to;
        assert!((last.x - 15.0).abs() < 0.02, "trimmed at {last:?}");
        assert!(path.moves().iter().all(|m| m.to.z.abs() < 1e-9));
    }

    /// The square ring of [`a_ring_cut_out_in_one_place_is_one_pass`], then
    /// an open pass beside it, each told all it is.
    fn told_ring_and_pass() -> (Toolpath, Facts, Facts) {
        let ring_facts = Facts {
            closed: Some(true),
            lay: Some(Lay::AtLevel(0.0)),
            hand: Some(crate::path::toolpath::Hand::Right),
            target: Some(2),
            starts_clear: None,
            held_to_way: None,
            hop_onto: None,
        };
        let open = Facts {
            closed: Some(false),
            lay: Some(Lay::OverPart),
            hand: Some(crate::path::toolpath::Hand::Left),
            target: Some(5),
            starts_clear: None,
            held_to_way: None,
            hop_onto: None,
        };
        let mut p = Toolpath::new();
        p.link_to(dvec3(0.0, 0.0, 0.0), 1000.0, ring_facts).unwrap();
        for c in [(10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)] {
            p.feed_to(dvec3(c.0, c.1, 0.0), MoveRole::Cut, 1000.0)
                .unwrap();
        }
        p.link_to(dvec3(0.0, 20.0, 0.0), 1000.0, open).unwrap();
        p.feed_to(dvec3(5.0, 20.0, 0.0), MoveRole::Cut, 1000.0)
            .unwrap();
        (p, ring_facts, open)
    }

    /// Cut out in one place, a ring is one piece, open, and otherwise what
    /// the ring was; a pass nothing is cut out of keeps all it was told.
    #[test]
    fn the_pieces_of_a_pass_cut_out_are_open_and_keep_the_rest() {
        let (path, ring, open) = told_ring_and_pass();
        let (pieces, kept) = cut_out(&path, |p| p.x > 8.0 && p.y < 15.0, 0.5, 0.01).unwrap();
        assert_eq!((kept.before, kept.after, kept.stretches), (2, 2, 1));
        let piece = Facts {
            closed: Some(false),
            ..ring
        };
        assert_eq!(crate::testing::facts_of(&pieces), [piece, open]);
        assert_eq!(pieces.check(), Ok(()));

        // Cut in two, a pass is two pieces told alike.
        let (pieces, kept) = cut_out(
            &path,
            |p| p.y > 15.0 && (2.0..3.0).contains(&p.x),
            0.5,
            0.01,
        )
        .unwrap();
        assert_eq!((kept.after, kept.stretches), (3, 1));
        assert_eq!(crate::testing::facts_of(&pieces), [ring, open, open]);
        // Nothing cut out, the path is as it was, all it was told with it.
        let (whole, _) = cut_out(&path, |_| false, 0.5, 0.01).unwrap();
        assert_eq!(whole, path);
    }

    /// Pulled away, a pass is no longer said to lie as it was laid, at its
    /// level or over the part, but closes where it did and cuts on the same
    /// side; one nowhere lifted keeps all it was told.
    #[test]
    fn a_pass_pulled_away_no_longer_says_how_it_lies() {
        let mesh = wall();
        let cutter = DropCutter::new(&mesh);
        let body = Assembly::of(&held_tool(), None).body(0.0, 0.0);
        let held = HeldDrop::over_part(&cutter, &body, 0.01).unwrap();
        let told = |lay| Facts {
            closed: Some(false),
            lay: Some(lay),
            hand: Some(crate::path::toolpath::Hand::Left),
            target: Some(1),
            starts_clear: None,
            held_to_way: None,
            hop_onto: None,
        };
        for lay in [Lay::OverPart, Lay::AtLevel(0.0), Lay::Other] {
            let mut far = Toolpath::new();
            far.link_to(dvec3(80.0, 0.0, 0.0), 1000.0, told(lay))
                .unwrap();
            far.feed_to(dvec3(60.0, 0.0, 0.0), MoveRole::Cut, 1000.0)
                .unwrap();
            let mut laid = crate::testing::told_each(&across(), |_| told(lay));
            laid.append_path(&far).unwrap();
            let (path, _) = keep_clear(&laid, &held, Clear::PullAway, 0.01).unwrap();
            let lifted = Facts {
                lay: (lay == Lay::Other).then_some(lay),
                ..told(lay)
            };
            assert_eq!(crate::testing::facts_of(&path), [lifted, told(lay)]);
            assert_eq!(path.check(), Ok(()));
        }
    }
}
