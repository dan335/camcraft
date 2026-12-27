//! Resuming a program partway ([decision 0124]): where a program asked to
//! start at a move of an operation's path starts, and the path it cuts from
//! there, the way down to it included.
//!
//! A resumed program is posted as any program is ([`crate::op::lower_traced`]),
//! of this path and the operations after it, so its preamble is every
//! program's: units, work offset, the tool and its length offset, the spindle
//! and coolant, the tool raised to the top of its travel. The path's first
//! move is always at the operation's clearance height or above, as every
//! path's is, since a renderer comes to a program's first move in whichever
//! order is safe for what it knows: across at the top of travel then down,
//! or, where the tool's place is not known (after a tool fitted by hand),
//! down to that height then across. From there the path comes down to
//! where the cut resumes, by the path's own rapid or a feed at the plunge
//! feed. Everything after is the path's own moves, written as the whole
//! program writes them.
//!
//! [decision 0124]: ../../../docs/decisions/0124-resuming-a-program.md

use camcraft_toolpath::path::toolpath::{
    Lay, Move, MoveRole, PassRef, PassSpan, Toolpath, ToolpathError,
};
use glam::dvec3;

/// Whether a move is part of a way down into the work: a plunge, or a ramp
/// or helix, which spread the depth along the way.
fn descends(m: &Move) -> bool {
    matches!(m.role, MoveRole::Plunge | MoveRole::Ramp)
}

/// Whether a pass is a hole a drilling drills
/// ([`camcraft_toolpath::path::drilling::hole_facts`]).
fn is_hole(span: &PassSpan) -> bool {
    span.facts.target.is_some() && span.facts.lay == Some(Lay::Other)
}

/// Where a program asked to resume at move `asked` of `path` starts: the
/// index of the first move of the path it cuts, from 0.
///
/// - In a hole a drilling drills, at the first rapid of the way to it that
///   ends over it, or where there is none, at the start of the way to it:
///   the hole is drilled again from the top, come to from above it as the
///   program comes to its first move.
/// - In a way down into the work, a plunge, ramp or helix, at the move where
///   that way down began: the descent is made again as planned, never
///   replaced by a feed straight down partway along it.
/// - Then, where the tool got to that point by a rapid, at that rapid: the
///   program comes to it the path's own way.
///
/// Anywhere else it starts at `asked` itself. Past the path's end it is the
/// last move. Moving back never skips a move: whatever the moves it adds
/// again cut was cut already, so they cut air.
pub fn start(path: &Toolpath, asked: usize) -> usize {
    let moves = path.moves();
    let Some(last) = moves.len().checked_sub(1) else {
        return 0;
    };
    let asked = asked.min(last);
    if let Some(span) = path
        .spans()
        .iter()
        .find(|s| s.join.start <= asked && asked < s.body.end)
        && is_hole(span)
    {
        return over_the_hole(moves, span).unwrap_or(span.join.start);
    }
    let mut s = asked;
    if moves.get(s).is_some_and(descends) {
        while s > 0 && moves.get(s - 1).is_some_and(descends) {
            s -= 1;
        }
    }
    if s > 0 && moves.get(s - 1).is_some_and(|m| m.role == MoveRole::Rapid) {
        s -= 1;
    }
    s
}

/// The first move of the way to hole `span` that is a rapid ending over the
/// hole, where its drilling starts down.
fn over_the_hole(moves: &[Move], span: &PassSpan) -> Option<usize> {
    let at = moves.get(span.body.start)?.to.truncate();
    (span.join.start..span.body.start).find(|&k| {
        moves
            .get(k)
            .is_some_and(|m| m.role == MoveRole::Rapid && m.to.truncate().distance(at) < 1e-9)
    })
}

/// The path a program resumed at move `from` of a path cuts ([`resumed`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Resumed {
    /// Its moves: the way down to where it resumes, then the path's from
    /// `from` on, its passes after the one `from` is in kept as they are.
    pub path: Toolpath,
    /// How many of its first moves are the way down, none of the path's:
    /// none, one or two.
    pub approach: usize,
    /// How many of its first moves bring the tool down to where the cut
    /// resumes: the way down, and the path's own rapid where it starts at
    /// one.
    pub down: usize,
    /// The move of the path it resumes at, from 0.
    pub from: usize,
}

impl Resumed {
    /// The move of the path that its move `k` is, from 0: none for a move
    /// of the way down.
    pub fn original(&self, k: usize) -> Option<usize> {
        k.checked_sub(self.approach).map(|k| self.from + k)
    }
}

/// The path a program that resumes `path` at move `from` cuts.
///
/// From its start, `from` being 0, the path itself. From a rapid, first a
/// rapid to over its end at `clearance`, the height the operation arrives
/// at, clear of the stock and every fixture, then that rapid, straight down
/// to its end; where its end is no lower than `clearance`, the rapid alone.
/// From any other move, first the way down to where that move starts, the
/// end of the one before it: a rapid to over it at `clearance`, and a feed
/// down at `plunge`, in mm/min, to it. Where it is no lower than
/// `clearance`, the rapid goes to it and nothing feeds. So the path's first
/// move is never below `clearance`: a control that comes to a program's
/// first move down then across goes across at that height.
///
/// The passes after the one `from` is in are kept as they are, with what
/// each is, so a drilling's holes are still its holes. From the way to a
/// pass, the pass is kept too, come to by what is left of that way; from
/// inside a pass, its moves left carry on from the way down.
pub fn resumed(
    path: &Toolpath,
    from: usize,
    clearance: f64,
    plunge: f64,
) -> Result<Resumed, ToolpathError> {
    let moves = path.moves();
    if from == 0 || moves.len() <= from {
        return Ok(Resumed {
            path: path.clone(),
            approach: 0,
            down: 0,
            from: 0,
        });
    }
    let mut out = Toolpath::new();
    let starts_at_rapid = moves.get(from).is_some_and(|m| m.role == MoveRole::Rapid);
    let approach = match (moves.get(from - 1), moves.get(from)) {
        (_, Some(rapid)) if starts_at_rapid => {
            let end = rapid.to;
            if end.z < clearance {
                out.rapid_to(dvec3(end.x, end.y, clearance))?;
                1
            } else {
                0
            }
        }
        (Some(before), _) => {
            let p = before.to;
            let top = clearance.max(p.z);
            out.rapid_to(dvec3(p.x, p.y, top))?;
            if top > p.z {
                out.feed_to(p, MoveRole::Plunge, plunge)?;
                2
            } else {
                1
            }
        }
        _ => 0,
    };
    let spans = path.spans();
    let k = spans.iter().position(|s| from < s.body.end);
    match k.and_then(|k| Some((k, spans.get(k)?))) {
        Some((_, span)) if span.join.start <= from && from < span.body.start => {
            out.append_pass(PassRef {
                way_in: span.way_in,
                join_moves: moves.get(from..span.body.start).unwrap_or_default(),
                body: moves.get(span.body.clone()).unwrap_or_default(),
                facts: span.facts,
            })?;
        }
        Some((_, span)) => out.append(moves.get(from..span.body.end).unwrap_or_default())?,
        None => out.append(moves.get(from..).unwrap_or_default())?,
    }
    if let Some(k) = k {
        for pass in path.pass_list().skip(k + 1) {
            out.append_pass(pass)?;
        }
    }
    Ok(Resumed {
        path: out,
        approach,
        down: approach + usize::from(starts_at_rapid),
        from,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
