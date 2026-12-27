//! The dowel pins a block turned over is located on ([decision 0125]):
//! CC122, where the holes cannot be bored as the pins ask, and CC263, where
//! a hole or a pin would meet a fixture.
//!
//! [decision 0125]: ../../../../docs/decisions/0125-locating-a-block-turned-over.md

use camcraft_core::job::{Job, TurnAbout};
use camcraft_core::say::Lengths;
use camcraft_core::setup::Prepared;
use camcraft_core::setup::pins::{PIN_WALL, Pinning};
use glam::DVec2;

use crate::checks::{Finding, Level, finding};
use crate::files::model::quoted;

/// What the checks say of the pins setup `index` of `job`, laid out as
/// `prepared`, bores the holes for or is located on, each with the
/// operation it is said of by its place in the setup: the one boring the
/// holes, or `None` for the setup.
pub(crate) fn findings(
    job: &Job,
    index: usize,
    prepared: &Prepared,
    u: Lengths,
) -> Vec<(Option<usize>, Finding)> {
    let Some(pins) = &prepared.pins else {
        return Vec::new();
    };
    let Some(setup) = job.setups.get(index) else {
        return Vec::new();
    };
    let boring = pins.bored_in == setup.name;
    let op = if boring {
        job.pin_holes_of(index).map(|(i, _)| i)
    } else {
        None
    };
    let mut out = Vec::new();
    match &pins.holes {
        Err(no) if boring => out.push((op, no_room(pins, &no.free, no.apart, u))),
        // Said where they are bored; the setup located on them fails as it
        // starts from a setup that failed (CC116).
        Err(_) => {}
        Ok(centres) => {
            if boring {
                let tool = op
                    .and_then(|i| setup.operations.get(i))
                    .and_then(|o| job.tool_for(o));
                if let Some(flutes) = tool.and_then(|t| t.flute_length)
                    && pins.depth() > flutes + job.tolerance
                {
                    out.push((op, too_deep(pins, flutes, u)));
                }
            }
            out.extend(met(pins, centres, prepared, boring, u).map(|f| (op, f)));
        }
    }
    out
}

/// CC122: no room on the line for the two holes.
fn no_room(pins: &Pinning, free: &[[f64; 2]], apart: f64, u: Lengths) -> Finding {
    let (along, across) = match pins.about {
        TurnAbout::X => ("X", "Y"),
        TurnAbout::Y => ("Y", "X"),
    };
    let free = match free {
        [] => "Nowhere on it is free.".to_string(),
        some => {
            let each: Vec<String> = some
                .iter()
                .map(|[a, b]| format!("{} to {}", u.len(*a, 1), u.len(*b, 1)))
                .collect();
            format!(
                "Only {} along {along} is free, less than the {} they must be apart.",
                each.join(" and "),
                u.len(apart, 1)
            )
        }
    };
    finding(
        Level::Fail,
        "CC122",
        format!(
            "There is no room for the pin holes that setup {} is located on.",
            quoted([pins.located.as_str()])
        ),
        format!(
            "They go on the line the block turns about, along {along} through the middle of \
             the block at {across} {}, each at least {} from every model and {} inside the \
             block's ends, and {} apart. {free} Make the stock longer along the line, choose a \
             smaller pin, or locate {} by the edges.",
            u.len(pins.at, 2),
            u.len(pins.clear, 2),
            u.len(0.5 * pins.hole + PIN_WALL, 2),
            u.len(apart, 1),
            quoted([pins.located.as_str()]),
        ),
    )
}

/// CC122: the holes deeper than the tool's flutes reach.
fn too_deep(pins: &Pinning, flutes: f64, u: Lengths) -> Finding {
    finding(
        Level::Fail,
        "CC122",
        format!(
            "The pin holes are {} deep, deeper than the tool's flutes, {} long.",
            u.len(pins.depth(), 2),
            u.len(flutes, 2)
        ),
        format!(
            "They go through the stock and {} into the spoilboard. Bore them with a tool whose \
             flutes are longer, or set them less far into the spoilboard.",
            u.len(pins.stock_bottom - pins.bottom, 2)
        ),
    )
}

/// CC263: each hole that would meet a fixture, coming within its clearance
/// of it seen from above; where `boring`, the holes this setup bores,
/// otherwise the pins it stands on. A hole never goes on a model: where it
/// cannot keep clear of every one, there is no room for it (CC122).
fn met<'a>(
    pins: &'a Pinning,
    centres: &'a [DVec2; 2],
    prepared: &'a Prepared,
    boring: bool,
    u: Lengths,
) -> impl Iterator<Item = Finding> + 'a {
    let r = 0.5 * pins.hole;
    centres.iter().flat_map(move |&c| {
        prepared.fixtures.iter().filter_map(move |f| {
            let reach = r + f.clearance;
            let hit = (0..f.mesh.len())
                .filter_map(|i| f.mesh.triangle(i))
                .any(|t| near(c, t.map(|p| p.truncate())) < reach);
            hit.then(|| {
                let (message, detail) = if boring {
                    (
                        format!(
                            "The pin hole at {} would hit the fixture {}.",
                            u.xy(c.x, c.y),
                            quoted([f.name.as_str()])
                        ),
                        format!(
                            "The holes go on the line the block turns about, for the setup \
                             turned over, {}, to be located on. Move the fixture clear of that \
                             line.",
                            quoted([pins.located.as_str()])
                        ),
                    )
                } else {
                    (
                        format!(
                            "The pin at {} stands where the fixture {} is.",
                            u.xy(c.x, c.y),
                            quoted([f.name.as_str()])
                        ),
                        "Move the fixture clear of the pins and the line between them.".into(),
                    )
                };
                finding(Level::Warn, "CC263", message, detail)
            })
        })
    })
}

/// How far point `p` is from triangle `t`, seen from above: nought inside
/// it.
fn near(p: DVec2, t: [DVec2; 3]) -> f64 {
    let [a, b, c] = t;
    let side = |u: DVec2, v: DVec2| (v - u).perp_dot(p - u);
    let (s, q, w) = (side(a, b), side(b, c), side(c, a));
    let inside = (s >= 0.0 && q >= 0.0 && w >= 0.0) || (s <= 0.0 && q <= 0.0 && w <= 0.0);
    if inside && (b - a).perp_dot(c - a) != 0.0 {
        return 0.0;
    }
    let seg = |u: DVec2, v: DVec2| {
        let d = v - u;
        let len = d.length_squared();
        let t = if len > 0.0 {
            ((p - u).dot(d) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(u + d * t)
    };
    seg(a, b).min(seg(b, c)).min(seg(c, a))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
