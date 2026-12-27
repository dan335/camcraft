//! Whether the setup's models stay held while they are cut, and whether its
//! fixtures stand on stock ([decision 0123]): CC121 and CC261, read off
//! what the run found in the stock before its first operation and after
//! each ([`Workholding`]).
//!
//! [decision 0123]: ../../../../docs/decisions/0123-workholding-checks.md

use camcraft_engine::run::{Foot, Loose, LooseModel, Workholding};
use camcraft_job::say::Lengths;
use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
use glam::DVec3;

use crate::checks::{Finding, Level, finding};
use crate::files::model::quoted;

/// What the checks say of `held`, each with the operation it is said of by
/// its place in the setup, `None` for the setup as it starts; the setup is
/// held down from below where `from_below`, each operation's path in
/// `paths`, the first of its cutting moves nearest a loose piece shown.
pub(crate) fn findings(
    held: &Workholding,
    from_below: bool,
    paths: &[&Toolpath],
    u: Lengths,
) -> Vec<(Option<usize>, Finding)> {
    let mut out: Vec<(Option<usize>, Finding)> = held
        .loose
        .iter()
        .map(|l| {
            let f = loose(l, from_below, u);
            let near = paths.get(l.after).and_then(|p| nearest(p, l.at));
            (
                Some(l.after),
                match near {
                    Some(i) => f.at(i),
                    None => f,
                },
            )
        })
        .collect();
    out.extend(held.feet.iter().map(|f| (f.after, foot(f))));
    out
}

/// CC121: a piece of the part an operation cut loose, which nothing holds
/// but, where `from_below`, what holds the stock down from below.
fn loose(l: &Loose, from_below: bool, u: Lengths) -> Finding {
    let what = named(&l.models);
    let it = if l.models.len() > 1 { "them" } else { "it" };
    let place = format!(
        "It is at {}, about {} seen from above.",
        u.xy(l.at[0], l.at[1]),
        u.area(l.area, 0)
    );
    if from_below {
        finding(
            Level::Note,
            "CC121",
            format!(
                "This operation cuts {what} loose from the stock. Only the hold from below \
                 keeps {it} in place then."
            ),
            format!(
                "{place} This setup says the stock is held down from below, so this is not a \
                 failure. Make sure the vacuum, tape, glue or screws hold {it} too."
            ),
        )
    } else {
        finding(
            Level::Fail,
            "CC121",
            format!(
                "This operation cuts {what} loose from the stock, and nothing holds {it} \
                 then. The tool can catch {it} and throw {it}."
            ),
            format!(
                "{place} Add tabs on the layout, or a fixture that holds {it}. If the stock is \
                 held down from below by a vacuum table, tape, glue or screws, say so on the \
                 setup's Fixtures tab."
            ),
        )
    }
}

/// The models in a loose piece, as a sentence says them: each named, with
/// which copy where the setup holds more than one.
fn named(models: &[LooseModel]) -> String {
    if models.is_empty() {
        return "a piece of the part".to_string();
    }
    let each: Vec<String> = models
        .iter()
        .map(|m| {
            let name = quoted([m.name.as_str()]);
            if m.copies > 1 {
                format!("copy {} of {name}", m.copy + 1)
            } else {
                name
            }
        })
        .collect();
    match each.as_slice() {
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

/// CC261: a fixture standing over stock cut away, or over a thin web.
fn foot(f: &Foot) -> Finding {
    let share = |a: f64| {
        if f.over > 0.0 {
            (100.0 * a / f.over).ceil().min(100.0)
        } else {
            0.0
        }
    };
    let when = match f.after {
        None => "The stock this setup starts from",
        Some(_) => "After this operation, the stock",
    };
    let mut said = Vec::new();
    if f.air > 0.0 {
        said.push(format!(
            "{}% of it has nothing under it to press on",
            share(f.air)
        ));
    }
    if let Some(thinnest) = f.thinnest.filter(|_| f.web > 0.0) {
        said.push(format!(
            "{}% of it presses on stock as thin as {thinnest:.1} mm, less than half the \
             stock's thickness",
            share(f.web)
        ));
    }
    finding(
        Level::Warn,
        "CC261",
        format!(
            "{when} was cut away under the fixture {}, so it may not hold.",
            quoted([f.name.as_str()])
        ),
        format!(
            "Of where it stands over the stock, {}. Move it onto solid stock, or check that it \
             still holds before you run this.",
            said.join(", and ")
        ),
    )
}

/// The cut of `path` that ends nearest `at`, seen from above, where it has
/// one.
fn nearest(path: &Toolpath, at: [f64; 3]) -> Option<usize> {
    let p = DVec3::from_array(at).truncate();
    path.moves()
        .iter()
        .enumerate()
        .filter(|(_, m)| m.role == MoveRole::Cut)
        .min_by(|(_, a), (_, b)| {
            a.to.truncate()
                .distance_squared(p)
                .total_cmp(&b.to.truncate().distance_squared(p))
        })
        .map(|(i, _)| i)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
