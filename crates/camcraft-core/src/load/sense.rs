//! Whether a path makes sense: what it does, read from what its tool met,
//! that a person checking it would ask about ([decision 0058]). Each measure
//! is a figure; past a limit the job's own settings or the thing's own
//! definition give, the checks note it, and a note never fails a job.
//!
//! - **Entries.** What each helix and ramp entry took, against what the
//!   tool's own body would take sunk straight down as deep: an entry is
//!   there to open room for the tool, and one that takes less than the tool
//!   itself found less material than its own body under it.
//! - **In air.** How long, and how far, each kind of move is fed through air.
//! - **Above the material.** How far an entry is fed down before it meets
//!   material, against the safe distance the job says it feeds from.
//! - **Lifts.** Each lift out and back down, and whether going straight
//!   across at the higher of its two ends would have cut nothing as the
//!   stock stood ([`Lift`]).
//! - **Which side.** The time the tool cuts climbing, conventional, or on
//!   both sides. A finish's at the surface it makes, as the grain's reading
//!   reads how the edge meets it ([`SurfaceTravel`]), where the material it
//!   leaves is known. Else from where what it takes lies, on the right of
//!   the way it goes or the left: where its end cuts by where that cut
//!   lies, where only its side does by the side's
//!   ([`Met::sides`](super::engagement::Met)); with a clockwise spindle, on
//!   the right is climb ([`CLIMB`]), with a counter-clockwise one on the
//!   left. A pass its strategy lays whichever way the one before left the
//!   tool, as lines back and forth are, is not held to the way asked.
//! - **Turning back.** Consecutive moves in material whose ways differ by
//!   more than a right angle, and the time the machine slows in material: a
//!   figure only, as an offset pocket turns back at every ring by design.
//! - **A finish asked to rough.** How far a finishing operation cuts deeper
//!   than half its bit, and than all of it.
//! - **Entry feeds.** The share of the time in material fed at the ramp or
//!   plunge feed.
//!
//! [decision 0058]: ../../../../docs/decisions/0058-does-the-path-make-sense.md

use glam::DVec3;

use super::engagement::{Engagement, deeper_than};
use super::grain::SurfaceTravel;
use crate::job::{CutDirection, SpindleDirection};
use crate::path::motion::Planned;
use crate::path::toolpath::{Move, MoveKind, MoveRole, Toolpath};

/// The rapid rate taken where no machine says how fast it goes, in mm/min:
/// as the app's estimate of a program's time takes it.
pub const ASSUMED_RAPID: f64 = 5000.0;

/// Which side of the way the tool goes is climb, its spindle turning
/// clockwise seen from above as every program here turns it (`M3`): the
/// material on its right. A tooth comes round from the front to the right,
/// so on the right it meets the material where the chip is thickest and
/// leaves it at the wall, where the chip is nothing (`climb_is_on_the_right`
/// works it out from the teeth's paths).
pub const CLIMB: Side = Side::Right;

/// Which side of the way the tool goes the material is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// On its right only.
    Right,
    /// On its left only.
    Left,
    /// On both, as in a slot; or straight ahead only.
    Both,
}

/// The sides, in the order [`Met::sides`](super::engagement::Met) counts
/// them.
pub const SIDES: [Side; 3] = [Side::Right, Side::Left, Side::Both];

/// What a fed move is, as the measures sort them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A cut.
    Cut,
    /// A lead on or off a cut.
    Lead,
    /// Between cuts without lifting: a transition.
    Link,
    /// Down a straight ramp.
    Ramp,
    /// Down a helix: a ramp round an arc.
    Helix,
    /// Straight down.
    Plunge,
    /// Up out of a cut, at a feed.
    Retract,
}

/// Every kind, in the order the measures keep them.
pub const KINDS: [Kind; 7] = [
    Kind::Cut,
    Kind::Lead,
    Kind::Link,
    Kind::Ramp,
    Kind::Helix,
    Kind::Plunge,
    Kind::Retract,
];

impl Kind {
    /// What `m` is, where it is fed.
    pub fn of(m: &Move) -> Option<Self> {
        m.feed?;
        Some(match m.role {
            MoveRole::Cut => Kind::Cut,
            MoveRole::Lead => Kind::Lead,
            MoveRole::Transition => Kind::Link,
            MoveRole::Ramp if matches!(m.kind, MoveKind::Arc(_)) => Kind::Helix,
            MoveRole::Ramp => Kind::Ramp,
            MoveRole::Plunge => Kind::Plunge,
            MoveRole::Retract => Kind::Retract,
            MoveRole::Rapid | MoveRole::Link => return None,
        })
    }

    /// Its place in [`KINDS`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Cut => "cut",
            Kind::Lead => "lead",
            Kind::Link => "link",
            Kind::Ramp => "ramp",
            Kind::Helix => "helix",
            Kind::Plunge => "plunge",
            Kind::Retract => "retract",
        }
    }
}

/// A lift out of the material and back down, as the reading found it: from
/// the end of move `from` up, across and down to where the tool comes back to
/// the material, `along` move `to`: the start of the first move after it that
/// is not a plunge or a ramp, or partway down the first plunge or ramp that
/// meets material. Every move it takes cuts nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lift {
    /// The move it leaves from the end of.
    pub from: usize,
    /// The move it comes back to the material in.
    pub to: usize,
    /// How far along move `to` it comes back to the material, from 0, its
    /// start, to 1, its end.
    pub along: f64,
    /// Whether going straight across, level at the higher of where it left
    /// and where it comes back to the material, would have lowered nothing
    /// in the stock as it stood when the tool left, nor come within a
    /// fixture's clearance, where it was asked that ([`Sense::kept_off`]).
    pub clear: bool,
    /// How far above that line it went, in millimetres.
    pub rise: f64,
}

impl Lift {
    /// Whether it could have stayed down: going straight across would have
    /// cut nothing, and it went further above that than the safe distance
    /// `safe`, the most the job asks it to clear material by. One that rose no more than that, as out of one hole and
    /// across to the top of the next, went no higher than it had to.
    pub fn needless(&self, safe: f64) -> bool {
        self.clear && deeper_than(self.rise, safe)
    }

    /// The straight level line it could have gone across instead, of
    /// `moves`, the path it was read from: from where it left to above where
    /// it comes back to the material, at the higher of the two. `None` where
    /// `moves` is not that path.
    pub fn across(&self, moves: &[Move]) -> Option<(DVec3, DVec3)> {
        let left = moves.get(self.from)?.to;
        let back = moves
            .get(self.to)?
            .point_at(moves.get(self.to.checked_sub(1)?)?.to, self.along);
        let z = left.z.max(back.z);
        Some((left.truncate().extend(z), back.truncate().extend(z)))
    }
}

/// What an operation asks that the measures hold it to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asked {
    /// Which way it is asked to cut, where that is a setting of its own.
    pub direction: Option<CutDirection>,
    /// How far above the material it is asked to stop rapiding and feed, in
    /// millimetres.
    pub safe_distance: f64,
    /// Whether it finishes a surface: it does not clear material, and
    /// follows the part down rather than cutting to a depth level by level.
    pub finishing: bool,
    /// Whether it drills: its plunge is its cut.
    pub drills: bool,
    /// Which way its tool's spindle turns, seen from above: which side of
    /// the way it goes is climbing, the right turning clockwise ([`CLIMB`]),
    /// the left the other way.
    pub spindle: SpindleDirection,
}

/// One helix or ramp entry that met material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryRead {
    /// Its first move.
    pub first: usize,
    /// Its last move.
    pub last: usize,
    /// Down a helix, rather than a ramp.
    pub helix: bool,
    /// What it took, in cubic millimetres.
    pub removed: f64,
    /// What the tool's own body takes sunk straight down from the highest
    /// material under it to the entry's foot, in cubic millimetres.
    pub own: f64,
    /// From the highest material under it to its foot, in millimetres.
    pub depth: f64,
    /// How far it is fed down through air before it meets material, in
    /// millimetres: at least, to the sample before the first in material.
    pub above: f64,
    /// How long that takes, in seconds.
    pub above_seconds: f64,
}

/// What a finishing operation cuts deeper than part of its bit: how far, in
/// millimetres, and how long, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Deep {
    /// How far, in millimetres.
    pub length: f64,
    /// How long, in seconds.
    pub seconds: f64,
}

/// What one operation's path comes to, measure by measure.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sense {
    /// Each helix or ramp entry that met material.
    pub entries: Vec<EntryRead>,
    /// How long and how far each kind of fed move goes through air, in
    /// seconds and millimetres, by [`Kind::index`].
    pub air: [(f64, f64); KINDS.len()],
    /// Each lift, as the reading found it.
    pub lifts: Vec<Lift>,
    /// The safe distance it was asked to clear material by, which a lift
    /// that could have stayed down went further above its line than.
    pub safe_distance: f64,
    /// Whether it finishes a surface, so is held to cutting no deeper than
    /// its bit.
    pub finishing: bool,
    /// Whether it is asked to cut one way, so which side the material is on
    /// is asked of it.
    pub directed: bool,
    /// How many of its moves are fed at the ramp or plunge feed.
    pub entry_moves: usize,
    /// How long those that could have stayed down take, from leaving to
    /// where each comes back to the material, in seconds: what staying down
    /// could have saved at most, as none of it cuts.
    pub needless_seconds: f64,
    /// How long it cuts on each side, in seconds, by [`SIDES`] as a
    /// clockwise spindle has them: climbing, conventional, both.
    pub sides: [f64; 3],
    /// Whether its sides are read at the surface it makes, as a finish's
    /// are where what it left is known ([`SurfaceTravel`]), rather than from
    /// where what it takes lies ([`Met::sides`](super::engagement::Met)).
    pub at_surface: bool,
    /// How many passes, runs of cuts, cut anything.
    pub passes: usize,
    /// How many of them are held to the way it is asked to cut: none where
    /// it is asked no one way, else every one but those its strategy lays
    /// whichever way the one before left the tool, as lines cut back and
    /// forth are ([`Facts::held_to_way`](crate::path::toolpath::Facts::held_to_way)).
    pub held: usize,
    /// The first move of each pass held to the way asked that spends more
    /// than half its cutting on the side it was not asked to, what it cuts
    /// on both sides counting as not, with that share.
    pub against: Vec<(usize, f64)>,
    /// How many times it turns back in material, by the kind of the move
    /// after ([`Kind::index`]).
    pub turns: [usize; KINDS.len()],
    /// The sharpest turn back: its move, and the angle in degrees.
    pub sharpest: Option<(usize, f64)>,
    /// How much longer its moves in material take on the machine than at the
    /// feeds asked, in seconds, where a machine says how it moves.
    pub slowing: Option<f64>,
    /// A finishing operation's cuts deeper than half its bit.
    pub deeper_than_half: Deep,
    /// A finishing operation's cuts deeper than all of its bit.
    pub deeper_than_bit: Deep,
    /// A finishing operation's deepest cut: its move, and how deep.
    pub deepest: Option<(usize, f64)>,
    /// How long it is in material, in seconds.
    pub in_material: f64,
    /// How long of that it is fed at the ramp or plunge feed.
    pub entry_feed: f64,
    /// Its longest move in material at the ramp or plunge feed.
    pub longest_entry_feed: Option<usize>,
}

/// How long each move of `path` takes, in seconds, by its place: as
/// `planned` has it where a machine says how it moves, else at its feed, a
/// rapid at [`ASSUMED_RAPID`].
pub fn seconds_of(path: &Toolpath, planned: Option<&Planned>) -> Vec<f64> {
    if let Some(p) = planned {
        return p.moves().iter().map(|m| m.seconds).collect();
    }
    path.steps()
        .map(|(from, m)| {
            let Some(from) = from else { return 0.0 };
            let rate = m.feed.filter(|f| *f > 0.0).unwrap_or(ASSUMED_RAPID);
            m.length(from) / rate * 60.0
        })
        .collect()
}

/// Whether each move of `path` is of a pass held to the way its operation
/// asks, by its place: every one but those of a pass its strategy told is
/// not ([`Facts::held_to_way`](crate::path::toolpath::Facts::held_to_way)).
fn held_moves(path: &Toolpath) -> Vec<bool> {
    let mut held = vec![true; path.moves().len()];
    for span in path.spans() {
        if span.facts.held_to_way == Some(false) {
            for slot in held
                .get_mut(span.join.start..span.body.end)
                .into_iter()
                .flatten()
            {
                *slot = false;
            }
        }
    }
    held
}

/// The share of move `i` in material, by its samples.
fn share(met: &Engagement, i: usize) -> f64 {
    let m = met.met(i);
    if !m.engaged() {
        return 0.0;
    }
    let cutting = met.leads(i).filter(Option::is_some).count();
    #[allow(clippy::cast_precision_loss)]
    let share = cutting as f64 / f64::from(m.samples().max(1));
    share.min(1.0)
}

impl Sense {
    /// What `path` comes to, its tool having met what `met` says, each move
    /// taking as long as `seconds` has it ([`seconds_of`]), on a machine as
    /// `planned` where one says how it moves, asked as `asked` says.
    ///
    /// Which side it cuts on is read at the surface it makes where `surface`
    /// says how its travel meets it, as it is given for a finish: the way a
    /// finish is asked to cut is the way it makes its surface. Else, as for
    /// an operation that clears material, where the chip is the point, from
    /// where what it takes lies.
    pub fn of(
        path: &Toolpath,
        met: &Engagement,
        seconds: &[f64],
        planned: Option<&Planned>,
        (asked, surface): (&Asked, Option<&SurfaceTravel>),
    ) -> Self {
        let moves = path.moves();
        let time = |i: usize| seconds.get(i).copied().unwrap_or(0.0);
        let mut out = Self {
            lifts: met.lifts().to_vec(),
            safe_distance: asked.safe_distance,
            finishing: asked.finishing,
            directed: matches!(
                asked.direction,
                Some(CutDirection::Climb | CutDirection::Conventional)
            ),
            at_surface: surface.is_some(),
            ..Self::default()
        };
        // How many of move `i`'s samples cut on each side, by `SIDES`, as a
        // clockwise spindle has them: climbing on the side climbing is,
        // `CLIMB`, the right, whichever way the spindle turns. At the surface,
        // as its reading says; from where the cut lies, the sides turned
        // over for a spindle turning counter-clockwise, which climbs with the
        // material on its left.
        let turned_over = asked.spindle == SpindleDirection::CounterClockwise;
        let sides_of = |i: usize| match surface {
            Some(s) => {
                let [climbing, across, conventional] = s.of_move(i);
                [climbing, conventional, across]
            }
            None => {
                let [right, left, both] = met.met(i).sides;
                if turned_over {
                    [left, right, both]
                } else {
                    [right, left, both]
                }
            }
        };
        let from_of = |i: usize| i.checked_sub(1).and_then(|k| moves.get(k)).map(|m| m.to);
        let mut slowing = planned.map(|_| 0.0);
        let mut pass: Option<(usize, [f64; 3])> = None;
        let held = held_moves(path);
        let held_at = |i: usize| held.get(i).copied().unwrap_or(true);
        for (i, m) in moves.iter().enumerate() {
            let Some(from) = from_of(i) else { continue };
            let t = time(i);
            let length = m.length(from);
            let met_i = met.met(i);
            let inside = share(met, i);
            if let Some(kind) = Kind::of(m)
                && let Some(slot) = out.air.get_mut(kind.index())
            {
                slot.0 += t * (1.0 - inside);
                slot.1 += length * (1.0 - inside);
            }
            let cutting = inside * t;
            out.in_material += cutting;
            if matches!(m.role, MoveRole::Ramp | MoveRole::Plunge) {
                out.entry_moves += 1;
                out.entry_feed += cutting;
                let longest = out
                    .longest_entry_feed
                    .map_or(0.0, |k| share(met, k) * time(k));
                if cutting > longest {
                    out.longest_entry_feed = Some(i);
                }
            }
            if let (Some(s), Some(p)) = (slowing.as_mut(), planned)
                && met_i.engaged()
                && let Some(r) = p.moves().get(i)
            {
                *s += (r.seconds - r.asked_seconds()).max(0.0) * inside;
            }
            // Which side, by its samples' share of its time.
            let n = f64::from(met_i.samples().max(1));
            let sides = sides_of(i);
            for (k, count) in sides.iter().enumerate() {
                if let Some(slot) = out.sides.get_mut(k) {
                    *slot += t * f64::from(*count) / n;
                }
            }
            // A pass is a run of cuts.
            if m.role == MoveRole::Cut {
                let p = pass.get_or_insert((i, [0.0; 3]));
                for (k, count) in sides.iter().enumerate() {
                    if let Some(slot) = p.1.get_mut(k) {
                        *slot += t * f64::from(*count) / n;
                    }
                }
            } else if let Some(p) = pass.take() {
                out.end_pass(p, held_at(p.0), asked);
            }
            out.turn(moves, i, met);
            if asked.finishing {
                out.deep(i, f64::from(met_i.depth), (length, t), met.diameter);
            }
        }
        if let Some(p) = pass.take() {
            out.end_pass(p, held_at(p.0), asked);
        }
        out.slowing = slowing;
        out.entries = entries(moves, met, seconds);
        out.needless_seconds = out.needless_seconds_of(seconds);
        out
    }

    /// Each lift's straight line across that `kept_off` says would come
    /// within something kept clear of, a fixture's clearance, of `path`, its
    /// moves each taking as long as `seconds` has it: no longer one that
    /// could have stayed down, since what made it lift was not the material.
    pub fn kept_off(
        &mut self,
        path: &Toolpath,
        seconds: &[f64],
        kept_off: impl Fn(DVec3, DVec3) -> bool,
    ) {
        let moves = path.moves();
        for lift in &mut self.lifts {
            if lift.clear && lift.across(moves).is_some_and(|(a, b)| kept_off(a, b)) {
                lift.clear = false;
            }
        }
        self.needless_seconds = self.needless_seconds_of(seconds);
    }

    /// How long the lifts that could have stayed down take, from leaving to
    /// where each comes back to the material, each move taking as long as
    /// `seconds` has it.
    fn needless_seconds_of(&self, seconds: &[f64]) -> f64 {
        let time = |i: usize| seconds.get(i).copied().unwrap_or(0.0);
        self.needless()
            .map(|l| (l.from + 1..l.to).map(time).sum::<f64>() + l.along * time(l.to))
            .sum()
    }

    /// A pass ends: count it, where it cuts, and where it is asked to cut
    /// one way and `held` to that way, whether it spends more than half its
    /// cutting the other way, what it cuts on both sides or ahead counting
    /// as not against it: most of a pass is most of what it cuts.
    fn end_pass(&mut self, (first, sides): (usize, [f64; 3]), held: bool, asked: &Asked) {
        let [right, left, both] = sides;
        let cutting = right + left + both;
        if cutting <= 0.0 {
            return;
        }
        self.passes += 1;
        let other = match asked.direction {
            Some(CutDirection::Climb) => left,
            Some(CutDirection::Conventional) => right,
            _ => return,
        };
        if !held {
            return;
        }
        self.held += 1;
        let share = other / cutting;
        if share > 0.5 {
            self.against.push((first, share));
        }
    }

    /// Whether move `i` turns back on the move before, both in material:
    /// their ways where they meet more than a right angle apart.
    fn turn(&mut self, moves: &[Move], i: usize, met: &Engagement) {
        let (Some(before), Some(m)) = (i.checked_sub(1).and_then(|k| moves.get(k)), moves.get(i))
        else {
            return;
        };
        if m.feed.is_none() || before.feed.is_none() {
            return;
        }
        if !(met.met(i).engaged() && met.met(i - 1).engaged()) {
            return;
        }
        let (Some(a), Some(b)) = (
            i.checked_sub(2).and_then(|k| moves.get(k)).map(|p| p.to),
            Some(before.to),
        ) else {
            return;
        };
        let (Some(out), Some(into)) = (before.tangent_at(a, 1.0), m.tangent_at(b, 0.0)) else {
            return;
        };
        let cos = out.normalize_or_zero().dot(into.normalize_or_zero());
        if cos >= 0.0 {
            return;
        }
        let angle = cos.clamp(-1.0, 1.0).acos().to_degrees();
        if let Some(kind) = Kind::of(m)
            && let Some(n) = self.turns.get_mut(kind.index())
        {
            *n += 1;
        }
        if self.sharpest.is_none_or(|(_, worst)| angle > worst) {
            self.sharpest = Some((i, angle));
        }
    }

    /// A finishing operation's move `i`, `depth` deep, `(length, seconds)`
    /// long, its bit `diameter` across.
    fn deep(&mut self, i: usize, depth: f64, (length, seconds): (f64, f64), diameter: f64) {
        if diameter <= 0.0 {
            return;
        }
        if deeper_than(depth, diameter / 2.0) {
            self.deeper_than_half.length += length;
            self.deeper_than_half.seconds += seconds;
        }
        if deeper_than(depth, diameter) {
            self.deeper_than_bit.length += length;
            self.deeper_than_bit.seconds += seconds;
        }
        if depth > 0.0 && self.deepest.is_none_or(|(_, d)| depth > d) {
            self.deepest = Some((i, depth));
        }
    }

    /// The entries that took less than the tool's own body.
    pub fn starved(&self) -> impl Iterator<Item = &EntryRead> {
        self.entries.iter().filter(|e| e.removed < e.own)
    }

    /// The lifts that could have stayed down.
    pub fn needless(&self) -> impl Iterator<Item = &Lift> {
        self.lifts.iter().filter(|l| l.needless(self.safe_distance))
    }

    /// How many times it turns back in material in all.
    pub fn turned(&self) -> usize {
        self.turns.iter().sum()
    }
}

/// Each helix or ramp entry of `moves` that met material: a run of ramps,
/// what it took, against what the tool's own body takes sunk straight down
/// from the highest material under it to its foot; and how far and how long
/// it is fed down before it meets material.
fn entries(moves: &[Move], met: &Engagement, seconds: &[f64]) -> Vec<EntryRead> {
    let mut out = Vec::new();
    let mut i = 1;
    while i < moves.len() {
        if moves.get(i).is_none_or(|m| m.role != MoveRole::Ramp) {
            i += 1;
            continue;
        }
        let first = i;
        while moves.get(i).is_some_and(|m| m.role == MoveRole::Ramp) {
            i += 1;
        }
        let last = i - 1;
        if let Some(e) = entry(moves, met, seconds, (first, last)) {
            out.push(e);
        }
    }
    out
}

/// The ramp run from move `first` to `last`, where it met material.
fn entry(
    moves: &[Move],
    met: &Engagement,
    seconds: &[f64],
    (first, last): (usize, usize),
) -> Option<EntryRead> {
    let start = moves.get(first.checked_sub(1)?)?.to;
    let mut removed = 0.0;
    let mut top = f64::NEG_INFINITY;
    let mut foot = start.z;
    let mut helix = false;
    // Where it first meets material: how far down from its start, and when.
    let mut meets: Option<(f64, f64)> = None;
    let mut fed = 0.0;
    let mut from = start;
    for k in first..=last {
        let m = moves.get(k)?;
        let t = seconds.get(k).copied().unwrap_or(0.0);
        let read = met.met(k);
        removed += f64::from(read.removed);
        helix |= matches!(m.kind, MoveKind::Arc(_));
        foot = foot.min(m.to.z).min(from.z);
        if read.engaged() {
            top = top.max(from.z.min(m.to.z) + f64::from(read.depth));
            if meets.is_none() {
                // The sample before the first in material: the material is
                // somewhere below it, so it is fed down at least this far
                // through air, to within a sample's step.
                let n = f64::from(read.samples().max(1));
                let j = met.leads(k).position(|l| l.is_some()).unwrap_or(0);
                #[allow(clippy::cast_precision_loss)]
                let along = ((j as f64 - 0.5) / n).max(0.0);
                let at: DVec3 = m.point_at(from, along);
                meets = Some((start.z - at.z, fed + along * t));
            }
        }
        fed += t;
        from = m.to;
    }
    let (above, above_seconds) = meets?;
    let depth = (top - foot).max(0.0);
    Some(EntryRead {
        first,
        last,
        helix,
        removed,
        own: met.own_volume(depth),
        depth,
        above: above.max(0.0),
        above_seconds,
    })
}
