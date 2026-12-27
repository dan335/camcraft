//! The machine-independent instruction stream.
//!
//! `camcraft-core` produces a [`Toolpath`]; this crate turns it into a sequence of
//! [`Op`], and a profile renders that into one dialect. The engine never sees this
//! type and never sees G-code — the crate graph makes that structural rather than a
//! matter of discipline.
//!
//! # Structure, not just moves
//!
//! The stream carries section boundaries naming the operation, tool, strategy and
//! work offset. Posts need those to write headers, tool-change blocks and setup
//! sheets; a flat list of coordinates leaves every post guessing.
//!
//! # Arcs
//!
//! An arc of the path is an [`Op::Arc`], in whichever of the three planes it
//! turns in. The engine only makes arcs a three-axis machine can cut
//! ([`principal`]), and one that is not is refused rather than guessed at.

use std::collections::BTreeMap;

use camcraft_job::{Coolant, SpindleDirection};
use camcraft_toolpath::path::drilling::{
    Back, DrillFeeds, Hole, Pecks, RETRACT_GAP, drill_hole, hole_bottoms,
};
use camcraft_toolpath::path::toolpath::{Arc, Lay, Move, MoveKind, MoveRole, Toolpath, principal};
use glam::{DVec2, DVec3, dvec3};

use crate::profile::ProgramUnits;
use crate::work_zero::WorkZero;

/// Which moves of which operation a line of a program does: of the program's
/// operations, the one at `op`, counted from 0 in the order they are cut,
/// and of its path's moves, `first` to `last`, both included. One move,
/// mostly; a canned cycle drills a hole of several in one line, and its
/// source is the whole pass of that hole, the moves that come to it
/// included ([`Drilled::first`]).
///
/// A program is posted with one for each line ([`lower_traced`],
/// [`crate::render::render_traced`]), and reading it back checks each
/// ([`crate::readback::check_traced`]); so the app can say which line a move
/// is on, and which move a line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Source {
    /// The operation, by its place among the program's, from 0.
    pub op: u32,
    /// The first move of its path the line does, from 0.
    pub first: u32,
    /// The last, `first` for a line of one move.
    pub last: u32,
}

impl Source {
    /// Move `k` of operation `op` alone.
    pub fn of(op: usize, k: usize) -> Self {
        Self::span(op, k, k)
    }

    /// Moves `first` to `last` of operation `op`.
    pub fn span(op: usize, first: usize, last: usize) -> Self {
        let n = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
        Self {
            op: n(op),
            first: n(first),
            last: n(last),
        }
    }

    /// Whether it does move `k` of operation `op`.
    pub fn has(&self, op: usize, k: usize) -> bool {
        self.op as usize == op && (self.first as usize..=self.last as usize).contains(&k)
    }
}

/// A canned drilling cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleKind {
    /// Simple drill (`G81`).
    Drill,
    /// Drill with a pause at the bottom (`G82`).
    DrillDwell,
    /// Peck drill (`G83`).
    Peck,
}

/// One machine-independent instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Beginning of one operation's output.
    SectionStart {
        /// Human name of the operation.
        op_name: String,
        /// Tool number.
        tool: u32,
        /// Strategy that produced it.
        strategy: String,
        /// Work offset in force, 54 for `G54`.
        wcs: u8,
    },
    /// End of the current operation's output, before what ends the program
    /// or comes between it and the next.
    SectionEnd,
    /// Where the work zero of the operations that follow is, and on which
    /// work offset, for the operator to read before cutting: before the first
    /// operation, and again before one whose work zero or offset is another.
    WorkZero {
        /// Work offset, 54 for `G54`.
        wcs: u8,
        /// Where its zero is, and the stock round it.
        zero: WorkZero,
    },
    /// Set the program units.
    Units(ProgramUnits),
    /// Every tool the program uses, by its number, each once and in the
    /// numbers' order, with what it is, for the operator to have loaded
    /// before starting ([decision 0132]).
    ///
    /// [decision 0132]: ../../../docs/decisions/0132-tool-numbers-are-the-machines.md
    Tools(Vec<(u32, String)>),
    /// Select a work offset, 54 for `G54`.
    WorkOffset(u8),
    /// Change to a tool.
    ToolChange {
        /// Tool number.
        tool: u32,
        /// Description for the operator.
        comment: String,
    },
    /// Start the spindle.
    SpindleOn {
        /// Speed in rev/min.
        rpm: u32,
        /// Direction: `M3` clockwise, `M4` counter-clockwise.
        dir: SpindleDirection,
    },
    /// Stop the spindle.
    SpindleOff,
    /// Turn coolant on: `M8` flood, `M7` mist. [`lower`] never emits it with
    /// [`Coolant::Off`].
    CoolantOn(Coolant),
    /// Turn coolant off.
    CoolantOff,
    /// Traverse at maximum speed.
    Rapid {
        /// Target position.
        to: DVec3,
    },
    /// Move at a feed rate.
    Feed {
        /// Target position.
        to: DVec3,
        /// Feed in mm/min.
        feed: f64,
        /// Why this move exists, so a profile can vary its output by role.
        role: MoveRole,
    },
    /// Circular interpolation, from where the tool is: an arc, or a helix,
    /// about X, Y or Z.
    Arc {
        /// Target position.
        to: DVec3,
        /// The arc.
        arc: Arc,
        /// Feed in mm/min.
        feed: f64,
        /// Why this move exists.
        role: MoveRole,
    },
    /// Canned cycle: one hole.
    Cycle {
        /// Which cycle.
        kind: CycleKind,
        /// Where the hole is.
        at: DVec2,
        /// Final depth.
        depth: f64,
        /// Retract height.
        retract: f64,
        /// Peck increment, where the cycle uses one.
        peck: Option<f64>,
        /// Seconds to pause at the bottom, where the cycle does.
        dwell: Option<f64>,
        /// Feed in mm/min.
        feed: f64,
    },
    /// Pause where the tool is, in seconds (`G4`): at the bottom of a hole
    /// drilled as its moves.
    Dwell(f64),
    /// Start of a run of canned cycles, each returning to the height it
    /// started from (`G98`).
    CycleStart,
    /// End of a run of canned cycles (`G80`).
    CycleEnd,
    /// Text passed through untouched, for manual NC and probe macros.
    Raw(String),
    /// Take the tool straight up clear of everything, as the profile does it.
    SafeRetract,
    /// Send the machine home across, as the profile does it.
    Home,
    /// End of program.
    ProgramEnd,
}

/// Everything a program needs that a toolpath does not carry.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgramSpec {
    /// Operation name.
    pub op_name: String,
    /// Strategy that produced the path.
    pub strategy: String,
    /// Tool number.
    pub tool: u32,
    /// What the tool is, for the operator: said in the program's list of
    /// tools and again where it is changed to.
    pub tool_comment: String,
    /// Work offset, 54 for `G54`.
    pub wcs: u8,
    /// Spindle speed.
    pub rpm: u32,
    /// Spindle direction.
    pub spin: SpindleDirection,
    /// Coolant; [`Coolant::Off`] leaves it off.
    pub coolant: Coolant,
    /// Program units.
    pub units: ProgramUnits,
    /// How a drilling operation's holes are written as canned cycles instead
    /// of their moves, for a profile that takes them: each hole a pass of the
    /// path, and the whole path its moves where one is not exactly its cycle
    /// ([`drilled`]).
    pub drill: Option<DrillCycles>,
    /// Seconds to pause at the bottom of each hole of a drilling's path
    /// posted as its moves: a dwell after the move that reaches its bottom
    /// ([`camcraft_toolpath::path::drilling::hole_bottoms`]).
    pub hole_dwell: Option<f64>,
    /// Where the setup's work zero is, said in the program before the
    /// operation where it is not what the one before was cut at
    /// ([`Op::WorkZero`]); none says nothing.
    pub work_zero: Option<WorkZero>,
}

/// How a drilling operation's holes are written as canned cycles: the holes
/// themselves are the passes of its path ([`drilled`]).
#[derive(Debug, Clone, PartialEq)]
pub struct DrillCycles {
    /// Depth of each peck (`G83`), if it pecks.
    pub peck: Option<f64>,
    /// Seconds to pause at the bottom (`G82`), if it does and does not peck.
    pub dwell: Option<f64>,
    /// Feed down into each hole, in mm/min.
    pub feed: f64,
    /// The height the tool crosses between holes at, and returns to (`G98`).
    pub clearance: f64,
}

impl Default for ProgramSpec {
    fn default() -> Self {
        Self {
            op_name: "operation".into(),
            strategy: "parallel".into(),
            tool: 1,
            tool_comment: String::new(),
            wcs: 54,
            rpm: 18000,
            spin: SpindleDirection::Clockwise,
            coolant: Coolant::Off,
            units: ProgramUnits::Mm,
            drill: None,
            hole_dwell: None,
            work_zero: None,
        }
    }
}

/// A toolpath that cannot be turned into a program.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum LowerError {
    /// The path still contains moves the linker was supposed to resolve.
    ///
    /// Refused rather than rendered: a link is "get here somehow", and a post that
    /// guessed would be inventing a traverse nobody planned.
    #[error("toolpath still contains {0} unresolved link(s); run the linker first")]
    UnresolvedLinks(usize),
    /// A work offset outside the usual range.
    #[error("work offset {0} is not in the range 54..=59")]
    BadWorkOffset(u8),
    /// An arc turns about something other than X, Y or Z, which no three-axis
    /// machine can cut as an arc.
    #[error("the arc to {0:?} is not in the XY, XZ or YZ plane")]
    ArcOutOfPlane(DVec3),
    /// A move that feeds has no feed: one
    /// [`Toolpath::push`](camcraft_toolpath::path::toolpath::Toolpath::push) would
    /// have refused.
    #[error("the move to {0:?} has no feed it can be written with")]
    NoFeed(DVec3),
    /// One program asked of no paths at all.
    #[error("a program of no operations")]
    Nothing,
    /// One program asked of paths in other units, which one program cannot
    /// hold.
    #[error("one program cannot hold operations in other units")]
    UnitsDiffer,
}

/// Turn a linked toolpath into an instruction stream.
///
/// Refuses a path containing unresolved links. That check lives here rather than in
/// a post because every post would otherwise have to repeat it, and one that forgot
/// would emit a program with a hole in it.
pub fn lower(path: &Toolpath, spec: &ProgramSpec) -> Result<Vec<Op>, LowerError> {
    lower_all(&[(path, spec)])
}

/// Turn several linked toolpaths into one instruction stream: one program
/// holding each, in order, as [`lower`] would each alone, but for what comes
/// between two of them ([decision 0074]).
///
/// At its head, every tool it uses ([`Op::Tools`]).
///
/// Before the first, and before one cut at another work offset or zero,
/// where its work zero is ([`Op::WorkZero`]), where its spec says.
///
/// Between two, the tool always goes straight up clear of everything first,
/// so nothing goes across from one's end to the next one's start at a height
/// only checked inside one of them. Then, for another tool, what begins every
/// program: the spindle stopped, the tool changed, the work offset and the
/// spindle started. For the same tool, the spindle keeps turning, its speed
/// set again only where it differs, and a change of direction stopping it
/// first; the work offset is written only where it differs.
///
/// [decision 0074]: ../../../docs/decisions/0074-one-program-for-a-setup.md
pub fn lower_all(parts: &[(&Toolpath, &ProgramSpec)]) -> Result<Vec<Op>, LowerError> {
    lower_traced(parts).map(|(ops, _)| ops)
}

/// The tools `parts` are cut with, each number once, in the numbers' order,
/// with what the first operation to use it says it is.
fn tools(parts: &[(&Toolpath, &ProgramSpec)]) -> Vec<(u32, String)> {
    let mut out = BTreeMap::new();
    for (_, spec) in parts {
        out.entry(spec.tool)
            .or_insert_with(|| spec.tool_comment.clone());
    }
    out.into_iter().collect()
}

/// [`lower_all`], and beside each instruction where it comes from: the
/// moves of the path, by the path's place in `parts`, that a motion
/// does ([`Source`]), and nothing for what no move asks for: a tool change,
/// the spindle, a retract between operations, a pause, the cycles' modes.
/// The instructions are [`lower_all`]'s, the same whichever is called.
pub fn lower_traced(
    parts: &[(&Toolpath, &ProgramSpec)],
) -> Result<(Vec<Op>, Vec<Option<Source>>), LowerError> {
    let Some((_, first)) = parts.first() else {
        return Err(LowerError::Nothing);
    };
    for (path, spec) in parts {
        fit(path, spec)?;
        if spec.units != first.units {
            return Err(LowerError::UnitsDiffer);
        }
    }

    // The profile header owns the program name via `{name}`; repeating it here
    // would print it twice in every file.
    let len: usize = parts.iter().map(|(p, _)| p.len() + 16).sum();
    let mut out = Vec::with_capacity(len);
    let mut from = Vec::with_capacity(len);
    out.push(Op::Units(first.units));
    out.push(Op::Tools(tools(parts)));
    let mut before: Option<&ProgramSpec> = None;
    for (n, (path, spec)) in parts.iter().enumerate() {
        if let Some(zero) = &spec.work_zero
            && before.is_none_or(|b| (b.wcs, &b.work_zero) != (spec.wcs, &spec.work_zero))
        {
            out.push(Op::WorkZero {
                wcs: spec.wcs,
                zero: zero.clone(),
            });
        }
        out.push(Op::SectionStart {
            op_name: spec.op_name.clone(),
            tool: spec.tool,
            strategy: spec.strategy.clone(),
            wcs: spec.wcs,
        });
        match before {
            Some(b) if b.tool == spec.tool => {
                if b.spin != spec.spin {
                    out.push(Op::SpindleOff);
                }
                out.push(Op::SafeRetract);
                if b.wcs != spec.wcs {
                    out.push(Op::WorkOffset(spec.wcs));
                }
                if b.rpm != spec.rpm || b.spin != spec.spin {
                    out.push(Op::SpindleOn {
                        rpm: spec.rpm,
                        dir: spec.spin,
                    });
                }
            }
            _ => {
                // The spindle is stopped and the tool raised before any tool
                // change, whatever ran before.
                out.push(Op::SpindleOff);
                out.push(Op::SafeRetract);
                out.push(Op::ToolChange {
                    tool: spec.tool,
                    comment: spec.tool_comment.clone(),
                });
                out.push(Op::WorkOffset(spec.wcs));
                out.push(Op::SpindleOn {
                    rpm: spec.rpm,
                    dir: spec.spin,
                });
            }
        }
        let coolant = spec.coolant != Coolant::Off;
        if coolant {
            out.push(Op::CoolantOn(spec.coolant));
        }

        // Everything so far asked for by no move.
        from.resize(out.len(), None);
        match spec
            .drill
            .as_ref()
            .and_then(|d| Some((d, drilled(path, d)?)))
        {
            Some((d, holes)) => cycles(d, &holes, (n, &mut out, &mut from)),
            None => moves(path, spec.hole_dwell, (n, &mut out, &mut from))?,
        }

        if coolant {
            out.push(Op::CoolantOff);
        }
        out.push(Op::SectionEnd);
        before = Some(spec);
    }
    out.push(Op::SpindleOff);
    out.push(Op::SafeRetract);
    out.push(Op::Home);
    out.push(Op::ProgramEnd);
    from.resize(out.len(), None);
    Ok((out, from))
}

/// Whether `path` can be posted with `spec` at all.
fn fit(path: &Toolpath, spec: &ProgramSpec) -> Result<(), LowerError> {
    let unresolved = path
        .moves()
        .iter()
        .filter(|m| m.role.is_unplanned())
        .count();
    if unresolved > 0 {
        return Err(LowerError::UnresolvedLinks(unresolved));
    }
    if !(54..=59).contains(&spec.wcs) {
        return Err(LowerError::BadWorkOffset(spec.wcs));
    }
    if let Some(m) = path
        .moves()
        .iter()
        .find(|m| matches!(m.kind, MoveKind::Arc(a) if !principal(a.axis)))
    {
        return Err(LowerError::ArcOutOfPlane(m.to));
    }
    Ok(())
}

/// One hole of a drilling's path, as a canned cycle drills it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drilled {
    /// The first move of the path's pass that drills it, the moves that come
    /// to it included: what its cycle's line does, with `last`.
    pub first: usize,
    /// The last move of that pass.
    pub last: usize,
    /// Where its axis is.
    pub at: DVec2,
    /// How low the tool's tip goes in it.
    pub bottom: f64,
    /// The height it feeds down from and backs out to, the R plane: where the
    /// path stops coming down at rapid, and never below where the drilling
    /// backs out to.
    pub retract: f64,
    /// The highest the path goes on its way to it: where it goes across. A
    /// cycle goes across higher, at the clearance height (`G98`), the one
    /// place a program of cycles and its path differ on purpose.
    pub crossing: f64,
}

/// How near, in millimetres, the moves of a hole's pass must be to what its
/// cycle does: rounding, and nothing more.
const SAME: f64 = 1.0e-9;

/// The holes of `path`, in order, when each is exactly what a canned cycle of
/// `d` does: otherwise `None`, and the path is posted as its moves.
///
/// A cycle is a pass of the path written short, so nothing is posted that the
/// path does not hold. A pass is a hole where it says so (its facts give the
/// hole it is, [`camcraft_toolpath::path::drilling::hole_facts`]). Each such
/// pass must be what the drilling writes for one hole: straight down and up
/// its axis, from its R plane to its bottom and back, pecking as `d` pecks,
/// each peck back down the hole at its feed or at rapid, at `d`'s feed. It
/// must be come to at rapid down to its R plane, as the cycle comes to it,
/// and nothing on the way to it may go higher than the clearance height, at
/// which the cycles go across. Anything else that feeds, a pass that is no
/// hole or a hole that is not its cycle, and the whole operation is posted as
/// its moves: a program is one or the other, so its every hole is gone across
/// to at one known height, and read back as one or the other.
///
/// A drilling that both pecks and pauses is posted as its moves: the peck
/// cycle has no pause, and the pause is kept.
pub fn drilled(path: &Toolpath, d: &DrillCycles) -> Option<Vec<Drilled>> {
    if d.peck.is_some() && d.dwell.is_some() {
        return None;
    }
    let mut holes = Vec::new();
    for (pass, span) in path.pass_list().zip(path.spans()) {
        let told = pass.facts.target.is_some() && pass.facts.lay == Some(Lay::Other);
        if !told {
            // Only travel, at or below where the cycles travel.
            let travels = pass
                .join_moves
                .iter()
                .chain(pass.body)
                .all(|m| m.role == MoveRole::Rapid && m.to.z <= d.clearance + SAME);
            if !travels {
                return None;
            }
            continue;
        }
        let hole = as_cycle(pass.join_moves, pass.body, d)?;
        holes.push(Drilled {
            first: span.join.start,
            last: span.body.end.checked_sub(1)?,
            ..hole
        });
    }
    (!holes.is_empty()).then_some(holes)
}

/// The hole a pass come to by `join` and made of `body` drills, when it is
/// exactly what a cycle of `d` does ([`drilled`]).
fn as_cycle(join: &[Move], body: &[Move], d: &DrillCycles) -> Option<Drilled> {
    let at = body.first()?.to.truncate();
    let over = |m: &Move| m.to.truncate().distance(at) <= SAME;
    // Its R plane: where the drilling backs out to.
    let retract = body.iter().find(|m| m.role == MoveRole::Retract)?.to.z;
    let bottom = body.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    // What the drilling writes for this hole, its link left off.
    let hole = Hole {
        at,
        top: retract - RETRACT_GAP,
        start: retract - RETRACT_GAP,
        bottom,
        radius: 0.0,
        through: false,
    };
    let feeds = DrillFeeds {
        down: d.feed,
        out: d.feed,
    };
    let same = |m: &Move, w: &Move| {
        m.role == w.role
            && m.to.distance(w.to) <= SAME
            && (m.role != MoveRole::Plunge
                || m.feed
                    .zip(w.feed)
                    .is_some_and(|(a, b)| (a - b).abs() <= SAME))
    };
    // Its pecks back out of it and come back down at its feed or at rapid,
    // as a peck cycle does: either is the cycle's.
    let drills_as = |pecks: Pecks| -> Option<usize> {
        let mut made = Toolpath::new();
        drill_hole(&mut made, 0, &hole, pecks, feeds).ok()?;
        let want = made.moves().get(1..)?;
        let drills = body.get(..want.len())?;
        drills
            .iter()
            .zip(want)
            .all(|(m, w)| same(m, w))
            .then_some(want.len())
    };
    let drilled = match d.peck {
        Some(q) => {
            drills_as(Pecks::Out(q, Back::Fed)).or_else(|| drills_as(Pecks::Out(q, Back::Rapid)))
        }
        None => drills_as(Pecks::None),
    }?;
    let after = body.get(drilled..)?;
    // After it, only up out of it, as after the last hole.
    let mut z = retract;
    for m in after {
        if !over(m) || m.to.z < z - SAME || !matches!(m.role, MoveRole::Rapid | MoveRole::Retract) {
            return None;
        }
        z = m.to.z;
    }
    // Come to across no higher than the cycles go across, and down its axis:
    // at rapid as far as the path rapids, which is where the cycle's R plane
    // is, never below the drilling's own, then at the drilling's feed onto
    // that, as the cycle feeds from its R plane.
    if join.iter().any(|m| m.to.z > d.clearance + SAME) {
        return None;
    }
    let last_rapid = join.iter().rposition(|m| m.role == MoveRole::Rapid)?;
    let (rapid, fed) = join.get(last_rapid..)?.split_first()?;
    let at_feed =
        |m: &Move| m.role == MoveRole::Plunge && m.feed.is_some_and(|f| (f - d.feed).abs() <= SAME);
    if !over(rapid) || !fed.iter().all(|m| over(m) && at_feed(m)) {
        return None;
    }
    let crossing = join
        .iter()
        .map(|m| m.to.z)
        .fold(f64::NEG_INFINITY, f64::max);
    Some(Drilled {
        first: 0,
        last: 0,
        at,
        bottom,
        retract: rapid.to.z.max(retract),
        crossing,
    })
}

/// Each hole as one canned cycle: across at the clearance height to the first,
/// then each cycle returning there (`G98`) before the next, and `G80` after;
/// the path's `n`th. Each cycle's source is its hole's pass, and the way
/// across to the first is the first's.
fn cycles(
    d: &DrillCycles,
    holes: &[Drilled],
    (n, out, from): (usize, &mut Vec<Op>, &mut Vec<Option<Source>>),
) {
    let Some(first) = holes.first() else {
        return;
    };
    let pass = |h: &Drilled| Some(Source::span(n, h.first, h.last));
    out.push(Op::Rapid {
        to: dvec3(first.at.x, first.at.y, d.clearance),
    });
    from.push(pass(first));
    out.push(Op::CycleStart);
    from.push(None);
    let kind = match (d.peck, d.dwell) {
        (Some(_), _) => CycleKind::Peck,
        (None, Some(_)) => CycleKind::DrillDwell,
        (None, None) => CycleKind::Drill,
    };
    for h in holes {
        out.push(Op::Cycle {
            kind,
            at: h.at,
            depth: h.bottom,
            retract: h.retract,
            peck: d.peck,
            dwell: if kind == CycleKind::DrillDwell {
                d.dwell
            } else {
                None
            },
            feed: d.feed,
        });
        from.push(pass(h));
    }
    out.push(Op::CycleEnd);
    from.push(None);
}

/// `path`, the `n`th, as its moves, a pause of `dwell` seconds, where given,
/// at the bottom of each hole it drills. Each move's source is itself; a
/// pause's is none, as it moves nothing.
fn moves(
    path: &Toolpath,
    dwell: Option<f64>,
    (n, out, from): (usize, &mut Vec<Op>, &mut Vec<Option<Source>>),
) -> Result<(), LowerError> {
    // In order, so the next is the only one the move can be.
    let mut bottoms = dwell
        .map(|_| hole_bottoms(path))
        .unwrap_or_default()
        .into_iter()
        .peekable();
    for (i, m) in path.moves().iter().enumerate() {
        match (m.kind, m.role, m.feed) {
            (MoveKind::Linear, MoveRole::Rapid, _) => out.push(Op::Rapid { to: m.to }),
            (MoveKind::Linear, role, Some(feed)) => out.push(Op::Feed {
                to: m.to,
                feed,
                role,
            }),
            (MoveKind::Arc(arc), role, Some(feed)) => out.push(Op::Arc {
                to: m.to,
                arc,
                feed,
                role,
            }),
            // Toolpath::push refuses these, so a path never has one; were it
            // to, a rapid in its place would be the dangerous guess.
            (_, _, None) => return Err(LowerError::NoFeed(m.to)),
        }
        from.push(Some(Source::of(n, i)));
        if let Some(s) = dwell
            && bottoms.next_if_eq(&i).is_some()
        {
            out.push(Op::Dwell(s));
            from.push(None);
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests {
    use super::*;
    use glam::dvec3;

    fn linked_path() -> Toolpath {
        let mut t = Toolpath::new();
        t.rapid_to(dvec3(0.0, 0.0, 10.0)).unwrap();
        t.feed_to(dvec3(0.0, 0.0, 0.0), MoveRole::Plunge, 300.0)
            .unwrap();
        t.feed_to(dvec3(10.0, 0.0, 0.0), MoveRole::Cut, 1200.0)
            .unwrap();
        t
    }

    #[test]
    fn wraps_the_path_in_a_program() {
        let ops = lower(&linked_path(), &ProgramSpec::default()).unwrap();
        assert_eq!(ops.first(), Some(&Op::Units(ProgramUnits::Mm)));
        assert!(ops.contains(&Op::WorkOffset(54)));
        assert!(ops.contains(&Op::SpindleOff));
        assert_eq!(ops.last(), Some(&Op::ProgramEnd));
        assert!(matches!(
            ops.iter().find(|o| matches!(o, Op::SectionStart { .. })),
            Some(Op::SectionStart {
                tool: 1,
                wcs: 54,
                ..
            })
        ));
    }

    /// A link is "get here somehow". A post that rendered one would be inventing a
    /// traverse nobody planned, so lowering refuses instead.
    #[test]
    fn refuses_a_path_with_unresolved_links() {
        let mut t = linked_path();
        t.feed_to(dvec3(5.0, 5.0, 0.0), MoveRole::Link, 100.0)
            .unwrap();
        assert_eq!(
            lower(&t, &ProgramSpec::default()),
            Err(LowerError::UnresolvedLinks(1))
        );
    }

    #[test]
    fn rejects_an_impossible_work_offset() {
        let spec = ProgramSpec {
            wcs: 99,
            ..Default::default()
        };
        assert_eq!(
            lower(&linked_path(), &spec),
            Err(LowerError::BadWorkOffset(99))
        );
    }

    #[test]
    fn moves_keep_their_role_and_feed() {
        let ops = lower(&linked_path(), &ProgramSpec::default()).unwrap();
        let feeds: Vec<_> = ops
            .iter()
            .filter_map(|o| match o {
                Op::Feed { role, feed, .. } => Some((*role, *feed)),
                _ => None,
            })
            .collect();
        assert_eq!(
            feeds,
            vec![(MoveRole::Plunge, 300.0), (MoveRole::Cut, 1200.0)]
        );
        assert_eq!(
            ops.iter().filter(|o| matches!(o, Op::Rapid { .. })).count(),
            1
        );
    }

    /// Each instruction knows the move it comes from: every move of each
    /// path its own, by the path's place in the program; a pause at a hole's
    /// bottom, a tool change and everything between two paths none. The
    /// instructions are those of the program posted without them.
    #[test]
    fn each_instruction_knows_its_move() {
        let path = linked_path();
        let spec = ProgramSpec {
            hole_dwell: Some(0.5),
            ..Default::default()
        };
        let other = ProgramSpec {
            tool: 2,
            ..Default::default()
        };
        let parts = [(&path, &spec), (&path, &other)];
        let (ops, from) = lower_traced(&parts).unwrap();
        assert_eq!(ops, lower_all(&parts).unwrap());
        assert_eq!(ops.len(), from.len());
        let moved: Vec<Source> = ops
            .iter()
            .zip(&from)
            .filter(|(o, _)| matches!(o, Op::Rapid { .. } | Op::Feed { .. } | Op::Arc { .. }))
            .map(|(_, s)| s.unwrap())
            .collect();
        let want: Vec<Source> = (0..2)
            .flat_map(|n| (0..path.len()).map(move |k| Source::of(n, k)))
            .collect();
        assert_eq!(moved, want);
        for (o, s) in ops.iter().zip(&from) {
            if !matches!(o, Op::Rapid { .. } | Op::Feed { .. } | Op::Arc { .. }) {
                assert_eq!(*s, None, "{o:?}");
            }
        }
    }

    #[test]
    fn coolant_is_paired() {
        let spec = ProgramSpec {
            coolant: Coolant::Flood,
            ..Default::default()
        };
        let ops = lower(&linked_path(), &spec).unwrap();
        assert!(ops.contains(&Op::CoolantOn(Coolant::Flood)));
        assert!(ops.contains(&Op::CoolantOff));

        let dry = lower(&linked_path(), &ProgramSpec::default()).unwrap();
        assert!(!dry.iter().any(|o| matches!(o, Op::CoolantOn(_))));
        assert!(!dry.contains(&Op::CoolantOff));
    }
}
