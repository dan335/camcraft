//! Toolpaths: what a strategy produces, and what every later transform operates on.
//!
//! A strategy never emits machine instructions. It emits one of these, and
//! trimming, ordering, tabs, arc fitting and feed optimisation are all
//! `Toolpath -> Toolpath` transforms layered on top, before the linker joins
//! the passes. Only at the very end does
//! `camcraft-post` turn one into an instruction stream. That ordering is enforced by
//! the crate graph — this crate cannot see `camcraft-post`, so it could not emit
//! G-code if it tried.
//!
//! # Roles carry intent
//!
//! Every move records *why* it exists, not just where it goes. Reconstructing that
//! later would be guesswork, and three things depend on it:
//!
//! - per-role feeds, which every real CAM system has
//! - feed optimisation, which needs to know what is actually cutting
//! - the safety check that **no rapid may touch stock** — a defect CAM
//!   programs have shipped with, and free to test once the role is recorded
//!
//! # Links are holes, deliberately
//!
//! A strategy knows where it wants to cut, not how to travel between cuts. It marks
//! those connections [`MoveRole::Link`], meaning "get here, somehow". The linker
//! replaces them with real retracts, rapids and plunges. A finished program contains
//! no links, and that is a checkable property rather than a convention.
//!
//! # Passes say what they are
//!
//! Beside its moves a path keeps an index of its passes ([`PassSpan`]): for
//! each, the moves that get the tool to it, its own moves, how it got there
//! ([`Join`]) and what its strategy said it is ([`Facts`]), each fact `None`
//! where it was not told. The moves are the path, and the index never changes
//! them ([decision 0046]).
//!
//! [decision 0046]: ../../../../docs/decisions/0046-passes-that-know-what-they-are.md

pub use camcraft_geom::arc::Arc;
use camcraft_job::must::is_positive;
use glam::DVec3;

use crate::keep::Writer;

mod pass;

pub use pass::{Entry, Facts, Hand, Join, Lay, Linked, Made, PassRef, PassSpan};

/// How far, in millimetres, an arc's end may be from where its shape says it
/// ends: rounding, and nothing more. An arc of no more radius than this is
/// refused, as no arc at all.
pub(crate) const ARC_END: f64 = 1.0e-6;

/// Whether a three-axis machine cuts an arc about `axis` as one: it turns only
/// about X, Y or Z (`G19`, `G18`, `G17`).
pub fn principal(axis: DVec3) -> bool {
    let a = axis.abs();
    a.max_element() > 1.0 - 1.0e-9
}

/// Whether an arc turns about Z, so runs level, or as a helix about a vertical
/// axis.
pub(crate) fn turns_about_z(arc: &Arc) -> bool {
    arc.axis.z.abs() > 1.0 - 1.0e-9
}

/// Descent-to-advance ratio past which a cutting move is falling rather than
/// cutting along.
///
/// Two conditions make a plunge, not one. Steepness alone is safe: a ball riding
/// down a near-vertical but *smooth* face descends faster than it advances and is
/// fully supported, for a short way. Depth alone is safe too: a long gentle descent
/// is just a cut. The hazard is both together — dropping a long way while barely
/// advancing, which engages the end of the cutter rather than its side. So a plunge
/// is a continuous descent steeper than this that falls further than the
/// operation's `max_cut_step`. Ten is about 84 degrees; real surfaces measured on
/// the router jig top out near 3.
pub const PLUNGE_RATIO: f64 = 10.0;

/// Whether falling `drop` over `flat` of travel seen from above is steeper than
/// `ratio`, fall per unit of travel: at [`PLUNGE_RATIO`], a plunge.
pub(crate) fn steep(drop: f64, flat: f64, ratio: f64) -> bool {
    drop > 0.0 && drop > flat * ratio
}

/// `moves`, each with where it starts: the first at `from`, each after it
/// where the one before ends.
pub fn starting_at<F>(from: DVec3, moves: &[Move<F>]) -> impl Iterator<Item = (DVec3, &Move<F>)> {
    moves
        .iter()
        .scan(from, |at, m| Some((std::mem::replace(at, m.to), m)))
}

/// One continuous steep descent: moves `first..=last`, falling `depth` in all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Descent {
    /// Index of its first move.
    pub first: usize,
    /// Index of its last move.
    pub last: usize,
    /// How far it falls, in millimetres.
    pub depth: f64,
}

/// Continuous steep descents, followed a step at a time: a run of steps each
/// falling steeply is one descent, measured in full, and any other step ends it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SteepRun {
    /// The descent in progress, if one is.
    current: Option<Descent>,
}

impl SteepRun {
    /// Step `i`, falling `drop`, steeply or not. Returns the descent it ends, if
    /// it ends one.
    pub(crate) fn step(&mut self, i: usize, drop: f64, steep: bool) -> Option<Descent> {
        if !steep {
            return self.current.take();
        }
        let d = self.current.get_or_insert(Descent {
            first: i,
            last: i,
            depth: 0.0,
        });
        d.last = i;
        d.depth += drop;
        None
    }

    /// The descent in progress at the end, if one is.
    pub(crate) fn finish(self) -> Option<Descent> {
        self.current
    }
}

/// Why a move exists.
///
/// Ordering is not meaningful; this is a tag, not a scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoveRole {
    /// Non-cutting traverse at maximum speed. Must never touch stock.
    Rapid,
    /// Removing material at cutting feed.
    Cut,
    /// Approach to or departure from a cut, tangential or radial.
    Lead,
    /// A connection between two cuts made without lifting clear: at the cutting
    /// feed, over the part, never into it.
    Transition,
    /// Angled descent into material.
    Ramp,
    /// Straight-down descent into material.
    Plunge,
    /// Withdrawal out of material.
    Retract,
    /// An unplanned connection between cuts. The linker must resolve these; none may
    /// survive into a finished program.
    Link,
}

impl MoveRole {
    /// Whether the linker still has to resolve this move.
    pub fn is_unplanned(&self) -> bool {
        matches!(self, Self::Link)
    }

    /// Whether it runs at the cutting feed through whatever it meets: a cut,
    /// or a transition between cuts. One that falls steeply is a plunge at
    /// the cutting feed ([`Move::falls_steeply`]).
    pub fn at_cutting_feed(&self) -> bool {
        matches!(self, Self::Cut | Self::Transition)
    }

    /// Whether it runs along the work, and may be an arc: a cut, transition,
    /// lead or ramp. Smoothing fits these, and tabs carry them over.
    pub fn along_the_work(&self) -> bool {
        matches!(self, Self::Cut | Self::Transition | Self::Lead | Self::Ramp)
    }
}

/// The shape of a move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MoveKind {
    /// A straight line to the target.
    Linear,
    /// A circular arc, or a helix, to the target, from where the move before it
    /// ended. Only a feeding move follows one: a rapid, plunge or retract is
    /// straight by definition.
    Arc(Arc),
}

/// What a path's moves say their feed as: a number in mm/min, as every path
/// but a strategy's own has it, or, there, how it is worked out
/// ([`Rate`](super::rate::Rate)).
pub trait FeedKind: Copy + PartialEq + std::fmt::Debug + Send + Sync {
    /// The feed in mm/min that no move can be fed at, where it is one: zero,
    /// negative, or not finite.
    fn refused(self) -> Option<f64>;
}

impl FeedKind for f64 {
    fn refused(self) -> Option<f64> {
        (!is_positive(self)).then_some(self)
    }
}

/// No feed at all: a move only asked about, whether it would keep clear, which
/// is never made as it is.
impl FeedKind for () {
    fn refused(self) -> Option<f64> {
        None
    }
}

/// One move of the tool, its feed said as `F`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move<F = f64> {
    /// Where the tool ends up. This is the tool *tip*, in setup space.
    pub to: DVec3,
    /// Straight or arc.
    pub kind: MoveKind,
    /// Why this move exists.
    pub role: MoveRole,
    /// Feed rate, in mm/min once it is written, or `None` for a rapid.
    pub feed: Option<F>,
}

impl<F: FeedKind> Move<F> {
    /// The point a fraction `t` of the way along it, from `from`.
    pub fn point_at(&self, from: DVec3, t: f64) -> DVec3 {
        match self.kind {
            MoveKind::Linear => from.lerp(self.to, t),
            MoveKind::Arc(a) => a.point_at(from, self.to, t),
        }
    }

    /// The direction it runs a fraction `t` of the way along, from `from`, or
    /// `None` for a move that goes nowhere.
    pub fn tangent_at(&self, from: DVec3, t: f64) -> Option<DVec3> {
        match self.kind {
            MoveKind::Linear => (self.to - from).try_normalize(),
            MoveKind::Arc(a) => Some(a.tangent_at(from, self.to, t)),
        }
    }

    /// Its length, from `from`.
    pub fn length(&self, from: DVec3) -> f64 {
        match self.kind {
            MoveKind::Linear => from.distance(self.to),
            MoveKind::Arc(a) => a.length(from, self.to),
        }
    }

    /// How far it runs seen from above, from `from`: an arc that turns about Z
    /// exactly, any other arc along its chords.
    pub fn flat_length(&self, from: DVec3) -> f64 {
        match self.kind {
            MoveKind::Linear => from.truncate().distance(self.to.truncate()),
            MoveKind::Arc(a) if turns_about_z(&a) => a.radius(from) * a.sweep.abs(),
            MoveKind::Arc(_) => {
                let mut at = from;
                let mut length = 0.0;
                for p in self.chords(from, 1e-3) {
                    length += at.truncate().distance(p.truncate());
                    at = p;
                }
                length
            }
        }
    }

    /// Points along it within `tolerance` of it, from `from`, the start left out
    /// and its end last: a straight move's is its end alone.
    pub fn chords(&self, from: DVec3, tolerance: f64) -> Vec<DVec3> {
        match self.kind {
            MoveKind::Linear => vec![self.to],
            MoveKind::Arc(a) => a.chords(from, self.to, tolerance),
        }
    }

    /// Whether, from `from`, it falls more steeply than `ratio` at the
    /// cutting feed: the one test the linker and the release gate share
    /// ([`Toolpath::steep_descents`]).
    pub(crate) fn falls_steeply(&self, from: DVec3, ratio: f64) -> bool {
        self.role.at_cutting_feed() && steep(from.z - self.to.z, self.flat_length(from), ratio)
    }

    /// The same move run backwards, from its end to `from`, with the same role
    /// and feed.
    pub fn reversed(&self, from: DVec3) -> Self {
        Self {
            to: from,
            kind: match self.kind {
                MoveKind::Linear => MoveKind::Linear,
                MoveKind::Arc(a) => MoveKind::Arc(a.reversed()),
            },
            ..*self
        }
    }
}

/// A move that could not be added.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ToolpathError {
    /// A target position was NaN or infinite.
    #[error("move target is not finite: {0:?}")]
    NonFiniteTarget(DVec3),
    /// A feed rate was zero, negative, or not finite.
    #[error("feed rate must be finite and greater than zero, got {0}")]
    BadFeed(f64),
    /// A rapid was given a feed rate, or a feeding move was not.
    #[error("{role:?} moves must {} a feed rate", if *.expected { "have" } else { "not have" })]
    FeedMismatch {
        /// The role in question.
        role: MoveRole,
        /// Whether a feed was expected.
        expected: bool,
    },
    /// An arc was the first move, so had nowhere to start from.
    #[error("an arc cannot be a path's first move")]
    ArcWithoutStart,
    /// An arc's shape was unusable, or it does not end where the move does.
    #[error("the arc to {0:?} is not a usable arc from where the path is")]
    BadArc(DVec3),
    /// A move that must be straight was given an arc.
    #[error("{0:?} moves are straight")]
    CurvedMove(MoveRole),
    /// The index of the path's passes does not fit its moves: a fault in how
    /// camcraft built the path, never in the job ([`Toolpath::check`]).
    #[error("the path's pass {pass} is not indexed as its moves are: {problem}")]
    BrokenPasses {
        /// Which pass, from zero; one past the last for moves after it.
        pass: usize,
        /// What is wrong with it.
        problem: &'static str,
    },
}

/// An ordered sequence of moves, and the passes they make.
///
/// The moves are the path: the post, the simulator and the checks read them
/// alone ([`moves`](Self::moves)). Beside them it keeps a span for each pass
/// ([`pass_list`](Self::pass_list)), built as the moves are pushed: a link
/// opens a pass, told nothing of it, unless it is written with
/// [`link_to`](Self::link_to), which says what the pass is.
///
/// Two paths are equal when their moves are and they say the same of every
/// pass: a path that has lost what its passes are is not the path it was.
/// [`same_moves`](Self::same_moves) compares the moves alone.
///
/// Its feeds are numbers in mm/min, but for a strategy's own path, which says
/// how each is worked out ([`RatedPath`](super::rate::RatedPath)).
#[derive(Debug, Clone, PartialEq)]
pub struct Toolpath<F = f64> {
    moves: Vec<Move<F>>,
    /// A span for each pass, contiguous and in order over `moves`.
    spans: Vec<PassSpan>,
}

impl<F> Default for Toolpath<F> {
    fn default() -> Self {
        Self {
            moves: Vec::new(),
            spans: Vec::new(),
        }
    }
}

impl<F: FeedKind> Toolpath<F> {
    /// An empty path.
    pub fn new() -> Self {
        Self::default()
    }

    /// The same path with each move's feed said as `feed` says it of the
    /// move, by its place in the path, and where it starts, the first as if
    /// from where it ends: nowhere else is it changed.
    pub(super) fn fed_as<G: FeedKind>(
        &self,
        mut feed: impl FnMut(usize, F, (DVec3, DVec3)) -> G,
    ) -> Result<Toolpath<G>, ToolpathError> {
        let start = self.moves.first().map_or(DVec3::ZERO, |m| m.to);
        let moves = starting_at(start, &self.moves)
            .enumerate()
            .map(|(i, (from, m))| {
                let feed = m.feed.map(|f| feed(i, f, (from, m.to)));
                match feed.and_then(FeedKind::refused) {
                    Some(f) => Err(ToolpathError::BadFeed(f)),
                    None => Ok(Move {
                        to: m.to,
                        kind: m.kind,
                        role: m.role,
                        feed,
                    }),
                }
            })
            .collect::<Result<_, _>>()?;
        Ok(Toolpath {
            moves,
            spans: self.spans.clone(),
        })
    }

    /// Where the tool goes along it and what its passes are, written to `w`:
    /// all of it but its feeds, of each only whether there is one.
    pub(crate) fn write_shape(&self, w: &mut Writer) {
        // A few thousand moves at a time, so that a long path is not copied
        // whole.
        const AT_ONCE: usize = 4096;
        w.count(self.moves.len());
        let mut part: Vec<u8> = Vec::new();
        for moves in self.moves.chunks(AT_ONCE) {
            part.clear();
            for Move {
                to,
                kind,
                role,
                feed,
            } in moves
            {
                let mut points = |p: &DVec3| {
                    for x in p.to_array() {
                        part.extend(x.to_bits().to_le_bytes());
                    }
                };
                points(to);
                let arc = match kind {
                    MoveKind::Linear => 0,
                    MoveKind::Arc(Arc {
                        centre,
                        axis,
                        sweep,
                    }) => {
                        points(centre);
                        points(axis);
                        part.extend(sweep.to_bits().to_le_bytes());
                        1
                    }
                };
                part.extend([arc, *role as u8, u8::from(feed.is_some())]);
            }
            w.bytes(&part);
        }
        w.count(self.spans.len());
        for span in &self.spans {
            w.shown(span);
        }
    }

    /// About how many bytes it holds beside its own size: its moves and its
    /// passes.
    pub(crate) fn bytes(&self) -> usize {
        self.moves.len() * size_of::<Move<F>>() + self.spans.len() * size_of::<PassSpan>()
    }

    /// The moves, in order.
    pub fn moves(&self) -> &[Move<F>] {
        &self.moves
    }

    /// How many moves the path has.
    pub fn len(&self) -> usize {
        self.moves.len()
    }

    /// Whether the path has no moves.
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }

    /// Where the tool ends up, or `None` for an empty path.
    pub fn end(&self) -> Option<DVec3> {
        self.moves.last().map(|m| m.to)
    }

    /// Append a move, validating it.
    ///
    /// Rapids must carry no feed and everything else must carry one, so an
    /// unfeedable move cannot reach a post processor and become a silent rapid into
    /// the work.
    pub fn push(&mut self, m: Move<F>) -> Result<(), ToolpathError> {
        if !m.to.is_finite() {
            return Err(ToolpathError::NonFiniteTarget(m.to));
        }
        if let MoveKind::Arc(a) = m.kind {
            if matches!(
                m.role,
                MoveRole::Rapid | MoveRole::Plunge | MoveRole::Retract | MoveRole::Link
            ) {
                return Err(ToolpathError::CurvedMove(m.role));
            }
            let from = self.end().ok_or(ToolpathError::ArcWithoutStart)?;
            if !a.is_usable(from, ARC_END) || !a.ends_at(from, m.to, ARC_END) {
                return Err(ToolpathError::BadArc(m.to));
            }
        }
        let wants_feed = m.role != MoveRole::Rapid;
        match (wants_feed, m.feed) {
            (true, Some(f)) => {
                if let Some(f) = f.refused() {
                    return Err(ToolpathError::BadFeed(f));
                }
            }
            (false, None) => {}
            (expected, _) => {
                return Err(ToolpathError::FeedMismatch {
                    role: m.role,
                    expected,
                });
            }
        }
        self.index(self.moves.len(), m.role);
        self.moves.push(m);
        Ok(())
    }

    /// Move `i`, of `role`, about to be added, put in the index of passes: a
    /// link opens a pass, told nothing of it; any other move is the last
    /// pass's, or starts the head, the moves before any link.
    fn index(&mut self, i: usize, role: MoveRole) {
        if role == MoveRole::Link {
            self.spans.push(PassSpan {
                join: i..i + 1,
                body: i + 1..i + 1,
                way_in: Join::Open,
                facts: Facts::none(),
            });
        } else if let Some(last) = self.spans.last_mut() {
            last.body.end = i + 1;
        } else {
            self.spans.push(PassSpan {
                join: i..i,
                body: i..i + 1,
                way_in: Join::Head,
                facts: Facts::none(),
            });
        }
    }

    /// Append every move of `moves`, in order, validating each.
    ///
    /// Moves are all it is given, so the passes they make are indexed as
    /// [`push`](Self::push) indexes them, told nothing; what another path
    /// said of its passes is kept only by [`append_path`](Self::append_path).
    /// Moves before the first link carry on this path's last pass.
    pub fn append(&mut self, moves: &[Move<F>]) -> Result<(), ToolpathError> {
        moves.iter().try_for_each(|m| self.push(*m))
    }

    /// Append `other`, validating each of its moves, and keep its passes as
    /// they are, with all it says of them.
    ///
    /// Its moves before its first link, if it has any, carry on this path's
    /// last pass, as [`append`](Self::append)'s do, and what either path said
    /// of that pass is dropped: it is no longer the pass either described.
    pub fn append_path(&mut self, other: &Toolpath<F>) -> Result<(), ToolpathError> {
        self.append_spans(&other.moves, &other.spans)
    }

    /// Append one pass of another path, its join and its body, validating each
    /// move, and keep what it is: how it was come to and what it was told. A
    /// head, onto a path that is not empty, carries on its last pass, as
    /// [`append_path`](Self::append_path) has it.
    pub fn append_pass(&mut self, pass: PassRef<'_, F>) -> Result<(), ToolpathError> {
        let moves = [pass.join_moves, pass.body].concat();
        let joined = pass.join_moves.len();
        let span = PassSpan {
            join: 0..joined,
            body: joined..moves.len(),
            way_in: pass.way_in,
            facts: pass.facts,
        };
        self.append_spans(&moves, std::slice::from_ref(&span))
    }

    /// Append `moves`, validating each, indexed as `spans` index them, which
    /// must fit them as [`check`](Self::check) holds.
    fn append_spans(&mut self, moves: &[Move<F>], spans: &[PassSpan]) -> Result<(), ToolpathError> {
        let base = self.moves.len();
        let kept = self.spans.len();
        self.append(moves)?;
        // Every move is in; the passes pushing them opened, and the moves
        // they gave the last pass, are the spans'.
        self.spans.truncate(kept);
        if let Some(last) = self.spans.last_mut() {
            last.body.end = base;
        }
        for span in spans {
            match self.spans.last_mut() {
                Some(last) if span.way_in == Join::Head => {
                    last.body.end = base + span.body.end;
                    last.facts = Facts::none();
                }
                _ => self.spans.push(span.shifted(base)),
            }
        }
        Ok(())
    }

    /// Make the moves from move `at` to the end, written as the last pass's,
    /// the join of a new pass come to by `kind`, told `facts`; the moves
    /// pushed after are its body. So the linker, having made a link, says
    /// what it made and what the pass it leads to is.
    ///
    /// `at` must be within the last pass's own moves, or the end: otherwise
    /// the index is left as it is and the fault said
    /// ([`ToolpathError::BrokenPasses`]). A head whose every move is from
    /// `at` on, as the first link's moves are, is no head: they are all the
    /// join.
    pub fn join_from(
        &mut self,
        at: usize,
        kind: Linked,
        facts: Facts,
    ) -> Result<(), ToolpathError> {
        let end = self.moves.len();
        let fits = match self.spans.last() {
            None => at == 0,
            Some(last) => at <= end && at >= last.body.start,
        };
        if !fits {
            return Err(ToolpathError::BrokenPasses {
                pass: self.spans.len(),
                problem: "a join from outside the last pass's own moves",
            });
        }
        let all_join = self
            .spans
            .last()
            .is_some_and(|last| last.way_in == Join::Head && at == last.body.start);
        if all_join {
            self.spans.pop();
        } else if let Some(last) = self.spans.last_mut() {
            last.body.end = at;
        }
        self.spans.push(PassSpan {
            join: at..end,
            body: end..end,
            way_in: Join::Linked(kind),
            facts,
        });
        Ok(())
    }

    /// Tell the last pass what it is, as [`link_to`](Self::link_to) tells the
    /// pass it opens: for the head, which has no link, or for what is learnt
    /// only once a pass is written. Nothing, on an empty path.
    pub fn tell(&mut self, facts: Facts) {
        if let Some(pass) = self.spans.last_mut() {
            pass.facts = facts;
        }
    }

    /// Tell each pass what the pass in its place in `before` was told: for a
    /// transform that changes the moves within passes but never makes, ends,
    /// drops or moves one, as tabs, smoothing and corner feeds do, so its
    /// passes are `before`'s one for one, each come to the same way.
    ///
    /// Where they are not, the index is left as it is and the fault said
    /// ([`ToolpathError::BrokenPasses`]).
    pub(crate) fn tell_as(&mut self, before: &Toolpath<F>) -> Result<(), ToolpathError> {
        if self.spans.len() != before.spans.len() {
            return Err(ToolpathError::BrokenPasses {
                pass: self.spans.len().min(before.spans.len()),
                problem: "not as many passes as the path it was made from",
            });
        }
        if let Some(k) = self
            .spans
            .iter()
            .zip(&before.spans)
            .position(|(s, b)| s.way_in != b.way_in)
        {
            return Err(ToolpathError::BrokenPasses {
                pass: k,
                problem: "not come to as the pass it was made from",
            });
        }
        for (s, b) in self.spans.iter_mut().zip(&before.spans) {
            s.facts = b.facts;
        }
        Ok(())
    }

    /// Append a link to `to` at `feed`, as [`feed_to`](Self::feed_to) writes a
    /// [`MoveRole::Link`], opening a pass that `facts` says what it is.
    pub fn link_to(&mut self, to: DVec3, feed: F, facts: Facts) -> Result<(), ToolpathError> {
        self.feed_to(to, MoveRole::Link, feed)?;
        self.tell(facts);
        Ok(())
    }

    /// Whether `other` has the same moves, whatever either says of its passes:
    /// the same cut.
    pub fn same_moves(&self, other: &Toolpath<F>) -> bool {
        self.moves == other.moves
    }

    /// The path in passes, each with how the tool got there, the moves that
    /// got it there, its own moves and what it is: first the head, the moves
    /// before the first link, if there are any.
    pub fn pass_list(&self) -> impl Iterator<Item = PassRef<'_, F>> {
        self.spans.iter().map(|s| PassRef {
            way_in: s.way_in,
            join_moves: self.moves.get(s.join.clone()).unwrap_or_default(),
            body: self.moves.get(s.body.clone()).unwrap_or_default(),
            facts: s.facts,
        })
    }

    /// The index of its passes, a span each, in order.
    pub fn spans(&self) -> &[PassSpan] {
        &self.spans
    }

    /// Whether the index of passes fits the moves, as everything that builds
    /// a path keeps it: its spans contiguous and in order from the first move
    /// to the last; a head only first, with nothing before it and something
    /// in it; an open join exactly one link; no link in a pass, nor in a join
    /// made or linked; and, while every join is a head or a link, the passes
    /// beginning where [`passes`](Self::passes) begins them.
    ///
    /// A run checks each operation's path with it in a debug build, where the
    /// path is planned, kept clear of the holder and linked.
    pub fn check(&self) -> Result<(), ToolpathError> {
        let broken =
            |pass: usize, problem: &'static str| Err(ToolpathError::BrokenPasses { pass, problem });
        let mut at = 0;
        for (k, s) in self.spans.iter().enumerate() {
            if s.join.start != at || s.body.start != s.join.end {
                return broken(k, "it does not start where the pass before it ends");
            }
            let (Some(join), Some(body)) = (
                self.moves.get(s.join.clone()),
                self.moves.get(s.body.clone()),
            ) else {
                return broken(k, "it runs past the last move, or backwards");
            };
            let links =
                |moves: &[Move<F>]| moves.iter().filter(|m| m.role == MoveRole::Link).count();
            let wrong = match s.way_in {
                Join::Head if k > 0 => Some("a head after the first pass"),
                Join::Head if !join.is_empty() => Some("a head with moves before it"),
                Join::Head if body.is_empty() => Some("a head with no moves"),
                Join::Open if join.len() != 1 || links(join) != 1 => {
                    Some("an open join that is not one link")
                }
                Join::Made(_) | Join::Linked(_) if links(join) > 0 => {
                    Some("a join made or linked that holds a link")
                }
                _ if links(body) > 0 => Some("a link inside the pass"),
                _ => None,
            };
            if let Some(problem) = wrong {
                return broken(k, problem);
            }
            at = s.body.end;
        }
        if at != self.moves.len() {
            return broken(self.spans.len(), "moves after the last pass");
        }
        // Until joins are made or linked, a pass is what it always was: a
        // link and the moves up to the next.
        if self
            .spans
            .iter()
            .all(|s| matches!(s.way_in, Join::Head | Join::Open))
        {
            let mut starts = self.passes().scan(0, |at, p| {
                let start = *at;
                *at += p.len();
                Some(start)
            });
            let split = "it does not begin where the path's links split it";
            for (k, s) in self.spans.iter().enumerate() {
                if starts.next() != Some(s.join.start) {
                    return broken(k, split);
                }
            }
            if starts.next().is_some() {
                return broken(self.spans.len(), split);
            }
        }
        Ok(())
    }

    /// Append a straight rapid.
    pub fn rapid_to(&mut self, to: DVec3) -> Result<(), ToolpathError> {
        self.push(Move {
            to,
            kind: MoveKind::Linear,
            role: MoveRole::Rapid,
            feed: None,
        })
    }

    /// Append a straight feeding move.
    pub fn feed_to(&mut self, to: DVec3, role: MoveRole, feed: F) -> Result<(), ToolpathError> {
        self.push(Move {
            to,
            kind: MoveKind::Linear,
            role,
            feed: Some(feed),
        })
    }

    /// Append an arc, or a helix, from where the path is.
    pub fn arc_to(
        &mut self,
        to: DVec3,
        arc: Arc,
        role: MoveRole,
        feed: F,
    ) -> Result<(), ToolpathError> {
        self.push(Move {
            to,
            kind: MoveKind::Arc(arc),
            role,
            feed: Some(feed),
        })
    }

    /// Append an arc, as one move where a three-axis machine can cut it as one
    /// ([`principal`]), and otherwise as its chords within `tolerance`, so the
    /// path is what the program will be.
    pub fn arc_or_chords_to(
        &mut self,
        to: DVec3,
        arc: Arc,
        role: MoveRole,
        feed: F,
        tolerance: f64,
    ) -> Result<(), ToolpathError> {
        if principal(arc.axis) {
            return self.arc_to(to, arc, role, feed);
        }
        let from = self.end().ok_or(ToolpathError::ArcWithoutStart)?;
        for p in arc.chords(from, to, tolerance) {
            self.feed_to(p, role, feed)?;
        }
        Ok(())
    }

    /// Whether any move still needs the linker's attention.
    ///
    /// A finished program must answer `false`. This is the checkable form of "links
    /// are holes": nothing convention-based, just a property.
    pub fn has_unplanned_links(&self) -> bool {
        self.moves.iter().any(|m| m.role.is_unplanned())
    }

    /// Its moves, each with where it starts: `None` for the first, which
    /// starts wherever the tool is.
    pub fn steps(&self) -> impl Iterator<Item = (Option<DVec3>, &Move<F>)> {
        self.moves
            .iter()
            .scan(None, |at, m| Some((at.replace(m.to), m)))
    }

    /// The path in passes: each from a [`MoveRole::Link`] up to the next, and
    /// first whatever comes before the first link, if anything does. While
    /// every join is a head or a link, these are the passes of
    /// [`pass_list`](Self::pass_list), each with its link.
    pub fn passes(&self) -> impl Iterator<Item = &[Move<F>]> {
        self.moves.chunk_by(|_, m| m.role != MoveRole::Link)
    }

    /// Every continuous steep descent: a run of consecutive cutting moves, each
    /// falling more steeply than `max_ratio` (fall per unit of horizontal travel).
    ///
    /// A cutting move that drops a long way while barely advancing is a full-depth
    /// plunge wearing a `Cut` label, and at cutting feed that is how end mills get
    /// broken. It arises naturally wherever the CL surface is discontinuous — a
    /// parallel pass crossing a vertical wall samples the top on one side and the
    /// floor on the other, and both samples are correct.
    ///
    /// A descent is measured over the whole run, not move by move: a plunge split
    /// into short moves is still the same plunge, and judging each piece alone
    /// would let it through.
    ///
    /// Detecting it is not optional politeness: every other check in this crate
    /// passes on such a path, because every individual point really is on the
    /// surface. Only the *connection* between them is unmachinable.
    pub fn steep_descents(&self, from: DVec3, max_ratio: f64) -> Vec<Descent> {
        let mut out = Vec::new();
        let mut run = SteepRun::default();
        for (i, (at, m)) in starting_at(from, &self.moves).enumerate() {
            out.extend(run.step(i, at.z - m.to.z, m.falls_steeply(at, max_ratio)));
        }
        out.extend(run.finish());
        out
    }

    /// How many continuous steep descents there are (see
    /// [`steep_descents`](Self::steep_descents)), and the deepest, in millimetres.
    pub fn steep_cut_descents(&self, from: DVec3, max_ratio: f64) -> (u64, f64) {
        let all = self.steep_descents(from, max_ratio);
        let deepest = all.iter().map(|d| d.depth).fold(0.0, f64::max);
        (all.len() as u64, deepest)
    }

    /// Total length of the moves at a feed that cuts, in millimetres: cuts,
    /// ramps, plunges, leads and transitions.
    #[cfg(test)]
    pub(crate) fn cutting_length(&self, from: DVec3) -> f64 {
        starting_at(from, &self.moves)
            .filter(|(_, m)| {
                !matches!(m.role, MoveRole::Rapid | MoveRole::Retract | MoveRole::Link)
            })
            .map(|(at, m)| m.length(at))
            .sum()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
