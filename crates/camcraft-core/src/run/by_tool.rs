//! A setup's operations cut tool by tool, where they do not depend on each
//! other ([`Setup::group_by_tool`], [decision 0122]).
//!
//! One operation depends on another, and keeps its place after it, where it
//! reads the stock the other leaves, or where either may cut where the other
//! does. So before any is cut, every operation whose passes are worked out
//! from the part alone is worked out, and where its tool may go below the top
//! of the stock is marked, seen from above ([`Reach`]): the cells its passes
//! cross, grown by the tool's radius and as much again for the leads, ramps
//! and links that are added as it is cut, and every place they close round,
//! as a part cut free from the stock is. Two operations whose places meet
//! nowhere cannot meet each other's cuts, so either order leaves the same
//! stock, and neither frees a part the other still cuts. An operation that
//! reads the stock the others leave ([`Uses::rest`](camcraft_job::Uses::rest))
//! cannot be marked before it is cut, nor can one whose passes could not be
//! worked out: each keeps its place among every operation that cuts. One
//! that cuts nothing, turned off or left out of the run, depends on nothing.
//!
//! The operations of one tool keep their order between them. They are then
//! taken in turn ([`tool_by_tool`]): the first listed that may come next of
//! the tool in the spindle, or where none may, the first listed that may
//! come next of any. The order is taken only where it changes tools fewer
//! times than the order listed; otherwise they are cut as listed.
//!
//! [decision 0122]: ../../../../docs/decisions/0122-group-operations-by-tool.md

use camcraft_job::{Job, Operation, Setup};
use camcraft_sim::stock::Stock;
use camcraft_toolpath::control::Control;
use camcraft_toolpath::path::toolpath::{Move, Toolpath, starting_at};
use glam::DVec2;
use rayon::prelude::*;

use super::{PLANNING, Planning, Shared, cutting_tool};

use super::result::Plan;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;

/// Where an operation's tool may cut, seen from above, as far as is known
/// before it is cut.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Reach {
    /// Nowhere: it cuts nothing.
    Nowhere,
    /// Not known: it may cut anywhere.
    Anywhere,
    /// The cells of the grid it may cut in.
    Cells(Vec<bool>),
}

impl Reach {
    /// Whether it and `other` may cut in the same place.
    pub(crate) fn meets(&self, other: &Reach) -> bool {
        match (self, other) {
            (Reach::Nowhere, _) | (_, Reach::Nowhere) => false,
            (Reach::Anywhere, _) | (_, Reach::Anywhere) => true,
            (Reach::Cells(a), Reach::Cells(b)) => a.iter().zip(b).any(|(p, q)| *p && *q),
        }
    }
}

/// A grid over the stock seen from above, for marking where tools reach.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    lo: DVec2,
    pitch: f64,
    nx: usize,
    ny: usize,
}

impl Grid {
    /// About 400 cells along the longer side of `lo..hi`, and none finer
    /// than half a millimetre: finer than any tool's reach is told apart
    /// by, and coarse cells only mark more.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn over(lo: DVec2, hi: DVec2) -> Self {
        let size = (hi - lo).max(DVec2::splat(1e-6));
        let pitch = (size.max_element() / 400.0).max(0.5);
        let cells = |along: f64| (along / pitch).ceil().max(1.0) as usize + 1;
        Self {
            lo,
            pitch,
            nx: cells(size.x),
            ny: cells(size.y),
        }
    }

    /// The cell `p` falls in, those beyond the grid taken to its edge.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn cell(&self, p: DVec2) -> (usize, usize) {
        let at = |v: f64, n: usize| {
            let k = (v / self.pitch).floor();
            if k <= 0.0 { 0 } else { (k as usize).min(n - 1) }
        };
        let d = p - self.lo;
        (at(d.x, self.nx), at(d.y, self.ny))
    }

    /// Where `moves`, each from where the one before ends and the first
    /// from `start`, take a tool tip below `top`, grown by `reach`
    /// millimetres round, with every place that closes round filled.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(crate) fn reach<'m>(
        &self,
        passes: impl Iterator<Item = (glam::DVec3, &'m [Move])>,
        top: f64,
        reach: f64,
    ) -> Reach {
        let mut marked = vec![false; self.nx * self.ny];
        let step = self.pitch * 0.5;
        let mut any = false;
        for (start, moves) in passes {
            for (from, m) in starting_at(start, moves) {
                let length = (m.to - from).length();
                let n = (length / step).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let p = m.point_at(from, k as f64 / n as f64);
                    if p.z < top {
                        let (x, y) = self.cell(p.truncate());
                        if let Some(c) = marked.get_mut(y * self.nx + x) {
                            *c = true;
                            any = true;
                        }
                    }
                }
            }
        }
        if !any {
            return Reach::Nowhere;
        }
        // Grown square, which holds the round reach and a cell more.
        let k = (reach / self.pitch).ceil() as usize + 1;
        let marked = self.grown(&marked, k);
        Reach::Cells(self.filled(marked))
    }

    /// `marked` grown by `k` cells each way, along rows then columns.
    fn grown(&self, marked: &[bool], k: usize) -> Vec<bool> {
        let (nx, ny) = (self.nx, self.ny);
        // Whether any of `line`'s cells within `k` of each is marked.
        let near = |line: &[bool]| -> Vec<bool> {
            let mut sums = Vec::with_capacity(line.len() + 1);
            sums.push(0usize);
            let mut total = 0;
            for &c in line {
                total += usize::from(c);
                sums.push(total);
            }
            let sum = |i: usize| sums.get(i).copied().unwrap_or(total);
            (0..line.len())
                .map(|i| sum((i + k + 1).min(line.len())) > sum(i.saturating_sub(k)))
                .collect()
        };
        let rows: Vec<bool> = marked.chunks(nx).flat_map(&near).collect();
        let mut out = vec![false; nx * ny];
        for x in 0..nx {
            let column: Vec<bool> = rows.iter().skip(x).step_by(nx).copied().collect();
            for (c, near) in out.iter_mut().skip(x).step_by(nx).zip(near(&column)) {
                *c = near;
            }
        }
        out
    }

    /// `marked` with every cell it closes round marked too: those not
    /// reached from the grid's edge without crossing it.
    fn filled(&self, marked: Vec<bool>) -> Vec<bool> {
        let (nx, ny) = (self.nx, self.ny);
        let mut outside = vec![false; nx * ny];
        let mut todo: Vec<(usize, usize)> = Vec::new();
        for x in 0..nx {
            todo.push((x, 0));
            todo.push((x, ny - 1));
        }
        for y in 0..ny {
            todo.push((0, y));
            todo.push((nx - 1, y));
        }
        while let Some((x, y)) = todo.pop() {
            let i = y * nx + x;
            let crossed = marked.get(i).copied().unwrap_or(true);
            match outside.get_mut(i) {
                Some(o) if !*o && !crossed => *o = true,
                _ => continue,
            }
            if x > 0 {
                todo.push((x - 1, y));
            }
            if x + 1 < nx {
                todo.push((x + 1, y));
            }
            if y > 0 {
                todo.push((x, y - 1));
            }
            if y + 1 < ny {
                todo.push((x, y + 1));
            }
        }
        outside.into_iter().map(|o| !o).collect()
    }
}

/// The order to cut operations in, each by its place as listed, tool by
/// tool, where `tools` says each one's tool, `cuts` whether it cuts at all,
/// and `depends(i, j)`, for `i` listed before `j`, whether `j` must stay
/// after `i`. Operations of one tool always keep their order. `None` where
/// it would change tools no fewer times than the order listed.
pub(crate) fn tool_by_tool(
    tools: &[Option<&str>],
    cuts: &[bool],
    depends: impl Fn(usize, usize) -> bool,
) -> Option<Vec<usize>> {
    let n = tools.len();
    let tool = |i: usize| tools.get(i).copied().flatten();
    let cutting = |i: usize| cuts.get(i).copied().unwrap_or(false);
    let mut placed = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut current: Option<Option<&str>> = None;
    while order.len() < n {
        let done = |i: usize| placed.get(i).copied().unwrap_or(true);
        let ready = |j: usize| {
            !done(j) && (0..j).all(|i| done(i) || (tool(i) != tool(j) && !depends(i, j)))
        };
        let same = current.and_then(|t| (0..n).find(|&j| ready(j) && tool(j) == t));
        // The first left is always ready, as all before it are placed.
        let next = same.or_else(|| (0..n).find(|&j| ready(j)))?;
        if let Some(p) = placed.get_mut(next) {
            *p = true;
        }
        order.push(next);
        if cutting(next) {
            current = Some(tool(next));
        }
    }
    let changes = |order: &mut dyn Iterator<Item = usize>| {
        let mut last: Option<Option<&str>> = None;
        let mut changes = 0;
        for i in order.filter(|&i| cutting(i)) {
            if last.is_some_and(|t| t != tool(i)) {
                changes += 1;
            }
            last = Some(tool(i));
        }
        changes
    };
    (changes(&mut order.iter().copied()) < changes(&mut (0..n))).then_some(order)
}

/// Each operation `order` moves up, by its place as listed, with the one it
/// now comes after, `None` where it now comes first: those cut before an
/// operation listed before them.
pub fn moved_up(order: &[usize]) -> Vec<(usize, Option<usize>)> {
    order
        .iter()
        .enumerate()
        .filter(|&(p, &j)| order.iter().skip(p + 1).any(|&i| i < j))
        .map(|(p, &j)| (j, p.checked_sub(1).and_then(|q| order.get(q).copied())))
        .collect()
}

/// What grouping by tool found before any operation is cut: the order to
/// cut them in, and the passes of those worked out to find it, by their
/// place as listed, for the run to cut rather than work out again.
pub(super) struct Grouped<'a> {
    /// Each operation by its place as listed, in the order cut: as listed
    /// where grouping changes nothing.
    pub order: Vec<usize>,
    /// The passes worked out, by place as listed.
    pub ready: Vec<Option<Planning<'a>>>,
}

/// Group `setup`'s operations by tool ([`tool_by_tool`]), with `plan_of`
/// saying what the run does with each, by its place, `uncut` the stock as
/// the setup starts, telling `control` as each is worked out.
pub(super) fn group<'a, 'p>(
    shared: &Shared<'a>,
    setup: &'a Setup,
    plan_of: &(dyn Fn(usize) -> &'p Plan + Sync),
    uncut: &Stock,
    control: &Control,
) -> Grouped<'a> {
    let n = setup.operations.len();
    // Every operation worked out from the part alone, worked out now.
    let ready: Vec<Option<Planning<'a>>> = shared.threads.install(|| {
        (0..n)
            .into_par_iter()
            .map(|i| {
                let op = setup.operations.get(i)?;
                let made_here = op.enabled && plan_of(i).makes();
                if !made_here || op.strategy.uses().rest {
                    return None;
                }
                // Cut tool by tool, under no key: see `staged`.
                Some(shared.plan(op, None, control.watch(i).part(0.0, PLANNING), uncut, &[]))
            })
            .collect()
    });
    let grid = Grid::over(shared.bounds.0, shared.bounds.1);
    // The top of the stock as it stands: no tip above it cuts anything.
    let top = shared
        .blocks
        .iter()
        .map(|b| b.2)
        .fold(f64::NEG_INFINITY, f64::max)
        + shared.job.tolerance;
    let reaches: Vec<Reach> = shared.threads.install(|| {
        (0..n)
            .into_par_iter()
            .map(|i| {
                let Some(op) = setup.operations.get(i) else {
                    return Reach::Nowhere;
                };
                let plan = plan_of(i);
                if !op.enabled || matches!(plan, Plan::Skip) {
                    return Reach::Nowhere;
                }
                match (ready.get(i).and_then(Option::as_ref), plan) {
                    (Some(Ok((tooled, planned, _))), _) => {
                        passes_reach(&grid, planned.passes(), top, tooled.tool.cutter_radius())
                    }
                    (Some(Err(_)), _) => Reach::Anywhere,
                    (None, Plan::Keep(kept)) => match radius(shared.job, op) {
                        Some(r) => {
                            let moves = kept.result.path.moves();
                            let start = moves.first().map(|m| m.to);
                            start.map_or(Reach::Nowhere, |s| {
                                grid.reach(std::iter::once((s, moves)), top, 2.0 * r + 1.0)
                            })
                        }
                        None => Reach::Anywhere,
                    },
                    (None, Plan::Relink(planned, _)) => match radius(shared.job, op) {
                        Some(r) => passes_reach(&grid, planned.passes(), top, r),
                        None => Reach::Anywhere,
                    },
                    // Worked out from what the others leave: not known yet.
                    (None, _) => Reach::Anywhere,
                }
            })
            .collect()
    });
    let tools: Vec<Option<&str>> = setup.operations.iter().map(|o| o.tool.as_deref()).collect();
    let cuts: Vec<bool> = reaches.iter().map(|r| *r != Reach::Nowhere).collect();
    let order = tool_by_tool(&tools, &cuts, |i, j| {
        match (reaches.get(i), reaches.get(j)) {
            (Some(a), Some(b)) => a.meets(b),
            _ => true,
        }
    })
    .unwrap_or_else(|| (0..n).collect());
    Grouped { order, ready }
}

/// Where passes worked out but not yet linked reach, cut by a tool of
/// `radius`: grown by the radius, and as much again and a millimetre for
/// what linking adds round them.
fn passes_reach(grid: &Grid, passes: &Toolpath, top: f64, radius: f64) -> Reach {
    let each = passes.passes().filter_map(|p| p.first().map(|m| (m.to, p)));
    grid.reach(each, top, 2.0 * radius + 1.0)
}

/// The radius `op` cuts with, as the run sweeps it.
fn radius(job: &Job, op: &Operation) -> Option<f64> {
    cutting_tool(job, op).ok().map(|t| t.cutter_radius())
}
