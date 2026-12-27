//! CC256: a program that goes below the stock's bottom, into what the stock
//! stands on, where the job does not ask it to (decision 0104). The bed, a
//! spoilboard or a vise under the stock is not in the job, so nothing else
//! sees the tool going into it.
//!
//! An operation is asked to go below the stock's bottom by a setting that
//! takes it there: a Bottom given below it, as a cut-out's that goes through
//! the stock, or a drilling's `break_through`, which takes a hole through the
//! part past its far face. Down to there it says nothing; a drilling says how
//! far its holes go below the stock's bottom itself, as a warning of its run.
//! Read from the path itself, every move of it and an arc's lowest point, as
//! the tool's tip goes.

use camcraft_core::job::{Bound, HeightContext};
use camcraft_core::path::toolpath::{MoveKind, Toolpath};
use camcraft_core::run::{OperationResult, StrategyDetail};
use glam::DVec3;

use crate::checks::{Finding, Level, finding};
use camcraft_core::say::Lengths;

/// How low `op` may go without the job having asked it to go lower: the
/// stock's bottom, or what the operation is asked to go down to where that
/// is lower. `heights` are its setup's.
pub(crate) fn floor(op: &OperationResult, heights: &HeightContext) -> f64 {
    let stock = heights.stock_bottom;
    let given = op
        .resolved
        .as_ref()
        .and_then(|r| match r.heights.bottom {
            Bound::Given(h) => Some(h.resolve_bottom(heights)),
            Bound::Own(_) => None,
        })
        .unwrap_or(stock);
    let holes = match &op.detail {
        StrategyDetail::Drill(r) => r.holes.iter().map(|h| h.bottom).fold(stock, f64::min),
        _ => stock,
    };
    stock.min(given).min(holes)
}

/// CC256 of `path`, an operation's, against `floor` ([`floor`]) and
/// `stock_bottom`: none where no move of it goes below the floor by more
/// than `tolerance`, or a hundredth where that is less.
pub(crate) fn finding_of(
    path: &Toolpath,
    (floor, stock_bottom): (f64, f64),
    tolerance: f64,
    u: Lengths,
) -> Option<Finding> {
    let limit = floor - tolerance.max(0.01);
    let mut first = None;
    let (mut deepest, mut length) = (f64::INFINITY, 0.0);
    for (i, (from, m)) in path.steps().enumerate() {
        let low = match (from, m.kind) {
            (Some(from), MoveKind::Arc(arc)) => arc.lowest(from, m.to),
            (Some(from), MoveKind::Linear) => from.z.min(m.to.z),
            (None, _) => m.to.z,
        };
        if low >= limit {
            continue;
        }
        deepest = deepest.min(low);
        if first.is_none() {
            first = Some((i, m.to));
        }
        if let Some(from) = from {
            length += below(from, m.to, limit);
        }
    }
    let (at, to) = first?;
    let depth = stock_bottom - deepest;
    Some(
        finding(
            Level::Warn,
            "CC256",
            format!(
                "The tool goes up to {} below the bottom of the stock, into what the stock \
                 stands on.",
                u.len(depth, 2)
            ),
            format!(
                "Nothing in the job asks it to go there. About {} of its moves go below the \
                 bottom of the stock. The first of them goes to {}. Look at the toolpath there, \
                 and give the operation a Bottom no lower than the bottom of the stock.",
                u.len(length, 0),
                u.xyz(to)
            ),
        )
        .at(at),
    )
}

/// How much of the straight from `a` to `b` is below `z`, in millimetres:
/// an arc is taken by its chord, a figure only.
fn below(a: DVec3, b: DVec3, z: f64) -> f64 {
    let whole = a.distance(b);
    match (a.z < z, b.z < z) {
        (true, true) => whole,
        (false, false) => 0.0,
        _ => {
            let (lo, hi) = (a.z.min(b.z), a.z.max(b.z));
            if hi - lo <= 0.0 {
                0.0
            } else {
                whole * (z - lo) / (hi - lo)
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
