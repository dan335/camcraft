//! What a run says of a setup cut tool by tool (CC262, [decision 0122]).
//!
//! [decision 0122]: ../../../../docs/decisions/0122-group-operations-by-tool.md

use camcraft_core::job::{Job, Operation};
use camcraft_core::run::{SetupResult, moved_up};

use crate::checks::{Finding, Level};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::float_cmp
)]
mod tests;

/// CC262: setup `index` of `job`, its operations in the order `result` cut
/// them ([`SetupResult::as_cut`]), cut tool by tool in an order other than
/// listed: each operation moved up, with the one it now comes after, and
/// how many fewer times the tool is changed. `None` where they were cut as
/// listed.
pub(crate) fn grouped(job: &Job, index: usize, result: &SetupResult) -> Option<Finding> {
    if result.order.is_empty() {
        return None;
    }
    let cut = &job.setups.get(index)?.operations;
    let listed = |k: usize| cut.get(result.place_of(k));
    let name = |k: usize| listed(k).map_or("?", |op| op.name.as_str());
    let moved: Vec<String> = moved_up(&result.order)
        .into_iter()
        .enumerate()
        .map(|(n, (op, after))| match (n, after) {
            (0, Some(a)) => format!("'{}' now runs after '{}'", name(op), name(a)),
            (_, Some(a)) => format!("'{}' after '{}'", name(op), name(a)),
            (0, None) => format!("'{}' now runs first", name(op)),
            (_, None) => format!("'{}' first", name(op)),
        })
        .collect();
    let fewer = changes((0..cut.len()).filter_map(listed)).saturating_sub(changes(cut.iter()));
    let order: Vec<&str> = cut.iter().map(|op| op.name.as_str()).collect();
    Some(Finding {
        level: Level::Note,
        code: "CC262",
        message: format!(
            "The operations are cut tool by tool, with {} fewer tool {}: {}.",
            fewer,
            if fewer == 1 { "change" } else { "changes" },
            joined(&moved)
        ),
        detail: format!("cut in this order: {}", order.join(", ")),
        at_move: None,
    })
}

/// The line a run's notes give `found`, a CC262.
pub(crate) fn note(found: &Finding) -> String {
    format!(
        "cut tool by tool: {}",
        found.detail.trim_start_matches("cut in this order: ")
    )
}

/// How many times the tool is changed cutting `ops` in turn: those turned
/// off change nothing.
fn changes<'a>(ops: impl Iterator<Item = &'a Operation>) -> usize {
    let mut last: Option<Option<&str>> = None;
    let mut changes = 0;
    for op in ops.filter(|op| op.enabled) {
        let tool = op.tool.as_deref();
        if last.is_some_and(|t| t != tool) {
            changes += 1;
        }
        last = Some(tool);
    }
    changes
}

/// `items` joined into a list: commas, then "and" before the last.
fn joined(items: &[String]) -> String {
    match items.split_last() {
        Some((last, [one])) => format!("{one} and {last}"),
        Some((last, rest)) if !rest.is_empty() => format!("{}, and {last}", rest.join(", ")),
        _ => items.concat(),
    }
}
