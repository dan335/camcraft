//! What a setup's fixtures ask of each operation ([decision 0080]): that
//! nothing of the tool comes within their clearance (CC117), and what they
//! made it leave (CC249).
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use camcraft_core::cutter::assembly::Assembly;
use camcraft_core::fixtures::{Fixtures, Inside};
use camcraft_core::job::tool_shape::{Cutter, ToolProfile};
use camcraft_core::job::{Job, Operation};
use camcraft_core::run::OperationResult;
use rayon::prelude::*;

use crate::checks::{Finding, Level, finding};
use crate::files::model::quoted;
use camcraft_core::say::Lengths;

/// The tool operation `spec` cuts `op` with, as the fixtures are asked of
/// it: its cutter as the job gives it, and its assembly as the run held it,
/// or as the tool alone gives it where the run held none. Why not, where it
/// cannot be built.
pub(crate) fn tool(
    job: &Job,
    spec: &Operation,
    op: &OperationResult,
) -> Result<(Cutter, Assembly), String> {
    let tool = job
        .tool_for(spec)
        .ok_or_else(|| "the operation has no tool".to_string())?;
    let cutter = tool.build().map_err(|e| e.to_string())?;
    let assembly = op
        .assembly
        .clone()
        .unwrap_or_else(|| Assembly::of(tool, None));
    Ok((cutter, assembly))
}

/// CC249: what the setup's fixtures made the operation leave
/// ([decision 0080]), a note for each fixture that made it leave anything:
/// that a clearing went round it, how long a stretch of passes was cut out
/// within its clearance, and the features not cut for it, each where it is.
/// The material left stands in the simulation and in CC206 as any other;
/// this says why it was left. It never fails a job: a fixture in the way
/// that nothing could keep out of fails CC117.
///
/// [decision 0080]: ../../../../docs/decisions/0080-fixtures.md
pub(crate) fn left(op: &OperationResult, u: Lengths) -> Option<Finding> {
    if op.fixtures.is_empty() {
        return None;
    }
    let each: Vec<String> = op
        .fixtures
        .iter()
        .map(|l| {
            let mut said = Vec::new();
            if l.went_round {
                said.push("went round it".to_string());
            }
            if l.left_out > 0.0 {
                said.push(format!(
                    "left out {} of passes within its clearance",
                    u.len(l.left_out, 1)
                ));
            }
            if !l.skipped.is_empty() {
                let where_: Vec<String> = l
                    .skipped
                    .iter()
                    .map(|s| format!("the {} at {}", s.what, u.xy(s.at[0], s.at[1])))
                    .collect();
                said.push(format!("did not cut {}", where_.join(", ")));
            }
            format!("{}: {}", quoted([l.name.as_str()]), said.join(", "))
        })
        .collect();
    let skipped: usize = op.fixtures.iter().map(|l| l.skipped.len()).sum();
    let left_out: f64 = op.fixtures.iter().map(|l| l.left_out).sum();
    let round = op.fixtures.iter().filter(|l| l.went_round).count();
    let mut what = Vec::new();
    if round > 0 {
        what.push(match (round, op.fixtures.len()) {
            (1, 1) => "went round it".to_string(),
            (r, n) if r == n => "went round them".to_string(),
            (r, _) => format!("went round {r} of them"),
        });
    }
    if left_out > 0.0 {
        what.push(format!("left out {} of passes", u.len(left_out, 1)));
    }
    if skipped > 0 {
        what.push(format!(
            "did not cut {}",
            camcraft_core::say::many(skipped, "feature", "features")
        ));
    }
    let what = match what.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => what.concat(),
    };
    Some(finding(
        Level::Note,
        "CC249",
        format!(
            "This operation leaves stock to keep clear of {}: it {what}.",
            quoted(op.fixtures.iter().map(|l| l.name.as_str()))
        ),
        format!(
            "{}. The stock left there shows in the simulation.",
            each.join("; ")
        ),
    ))
}

/// CC117. Nothing of the tool, the cutter, its shank, its holder or the
/// spindle's nose as its assembly gives them, may come within a fixture's
/// clearance, less the tolerance and the smoothing tolerance, as CC112
/// shrinks the cutter, on any move the program makes: every move from where
/// the one before it ended, rapids, links, leads and plunges with the cuts,
/// exactly along a straight move, and along an arc as CC112 asks one
/// ([`Fixtures::held`]). The program's first move comes from wherever the
/// machine was, and after its last it goes on to wherever it goes next,
/// across at the height it is at: so the first and the last are held no
/// lower than every fixture's top and its clearance above it
/// ([`Fixtures::above_all`]), less the same.
///
/// Re-derived, as the others are: the fixtures as the setup placed them, the
/// tool as the job gives it, held as the operation's assembly says it was,
/// with the lengths it assumed where the tool gives none (CC216), and the
/// program as it is posted. It asks nothing of how the moves were made, so it
/// holds whatever made them.
pub(crate) fn kept(
    job: &Job,
    spec: Option<&Operation>,
    op: &OperationResult,
    fixtures: &Fixtures,
) -> Finding {
    let u = Lengths(job.unit);
    let cannot = |why: String| {
        finding(
            Level::Fail,
            "CC117",
            "The tool could not be placed over the fixtures, so this operation cannot be checked \
             against them."
                .into(),
            why,
        )
    };
    let Some(spec) = spec else {
        return cannot("The operation has no tool.".into());
    };
    let (cutter, assembly) = match tool(job, spec, op) {
        Ok(tool) => tool,
        Err(why) => return cannot(why),
    };
    // What it was held to, as its run resolved it.
    let Some(slack) = op
        .resolved
        .as_ref()
        .map(|r| r.total_tolerance(job.tolerance))
    else {
        return cannot("The operation has no tool.".into());
    };
    let held = match fixtures.held(&cutter, &assembly.body(0.0, 0.0), slack, slack) {
        Ok(held) => held,
        Err(e) => return cannot(e.to_string()),
    };
    let moves = op.path.moves();
    // Each move from where the one before it ended.
    let mut inside: Vec<(usize, Inside)> = moves
        .par_iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, m)| {
            let from = moves.get(i - 1)?.to;
            Some((i, held.along(from, m)?))
        })
        .collect();
    // The first and the last, gone across from and to anywhere at their
    // height: under every fixture's clearance, in by as much as they are
    // under it, into the tallest's.
    let above = |k: usize| {
        fixtures
            .get(k)
            .map_or(f64::NEG_INFINITY, |f| f.top() + f.clearance())
    };
    let tallest = (0..fixtures.len())
        .max_by(|&a, &b| above(a).total_cmp(&above(b)))
        .unwrap_or(0);
    let lowest = above(tallest) - slack;
    let last = moves.len().saturating_sub(1);
    for i in [0, last] {
        let Some(p) = moves.get(i).map(|m| m.to) else {
            continue;
        };
        if p.z < lowest && !inside.iter().any(|(k, _)| *k == i) {
            inside.push((
                i,
                Inside {
                    fixture: tallest,
                    depth: lowest - p.z,
                    at: p,
                },
            ));
        }
    }
    inside.sort_by_key(|(i, _)| *i);
    let name = |k: usize| quoted([fixtures.get(k).map_or("", |f| f.name())]);
    let Some(&(first, at)) = inside.first() else {
        let what = if assembly.is_held() {
            "its shank and holder"
        } else {
            "its shank"
        };
        return finding(
            Level::Pass,
            "CC117",
            format!(
                "The tool keeps clear of {}.",
                quoted(fixtures.iter().map(|f| f.name()))
            ),
            format!(
                "The ⌀{} tool and {what} were checked along each move, to within {}. The \
                 program starts and ends at Z{} or higher.",
                u.len(2.0 * cutter.max_radius(), 2),
                u.len(slack, 3),
                u.number(lowest + slack, 3)
            ),
        );
    };
    let deepest = inside
        .iter()
        .map(|(_, i)| *i)
        .max_by(|a, b| a.depth.total_cmp(&b.depth))
        .unwrap_or(at);
    // An end under where it may go across from or to anywhere, but in no
    // fixture where it is.
    let low_end = (first == 0 || first == last) && held.inside_at(at.at).is_none();
    let how = if low_end {
        format!(
            "The program {} at Z{}, below Z{}, the height that clears every fixture, and the \
             machine may come from or go to anywhere at that height. Raise the operation's \
             heights.",
            if first == 0 { "starts" } else { "ends" },
            u.number(at.at.z, 3),
            u.number(lowest + slack, 3)
        )
    } else {
        format!(
            "It first comes {} inside the {} clearance of {}, at {}. Move the fixture, or \
             keep the cut clear of it.",
            u.len(at.depth, 3),
            u.len(fixtures.get(at.fixture).map_or(0.0, |f| f.clearance()), 2),
            name(at.fixture),
            u.xyz(at.at)
        )
    };
    finding(
        Level::Fail,
        "CC117",
        format!(
            "The tool comes too close to a fixture on {}, first to {}. Do not run this \
             program.",
            camcraft_core::say::many(inside.len(), "move", "moves"),
            name(at.fixture)
        ),
        format!(
            "{how} It goes up to {} into the clearance of {}, past the {} tolerance.",
            u.len(deepest.depth, 3),
            name(deepest.fixture),
            u.len(slack, 3)
        ),
    )
    .at(first)
}
