//! The dowel pins a block turned over is located on ([decision 0125]):
//! CC122, where the holes cannot be bored as the pins ask, CC263, where a
//! hole or a pin would meet a fixture, and CC265, where an operation cuts over
//! a pin ([decision 0144]).
//!
//! [decision 0125]: ../../../../docs/decisions/0125-locating-a-block-turned-over.md
//! [decision 0144]: ../../../../docs/decisions/0144-what-a-job-is-told-it-does-not-do.md

use camcraft_engine::run::OperationResult;
use camcraft_engine::setup::Prepared;
use camcraft_engine::setup::pins::{PIN_WALL, Pinning};
use camcraft_job::say::Lengths;
use camcraft_job::tool_shape::ToolProfile;
use camcraft_job::{Job, TurnAbout};
use glam::{DVec2, DVec3};

use crate::checks::{Finding, Level, finding};
use crate::files::model::quoted;

/// What the checks say of the pins setup `index` of `job`, laid out as
/// `prepared`, bores the holes for or is located on, each with the
/// operation it is said of by its place in the setup: the one boring the
/// holes, one of `operations`, as the run made them, that cuts over a pin, or
/// `None` for the setup.
pub(crate) fn findings(
    job: &Job,
    index: usize,
    prepared: &Prepared,
    operations: &[OperationResult],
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
            if !boring {
                let heights = prepared.heights();
                let radii = setup.operations.iter().map(|spec| {
                    let tool = job.tool_for(spec)?.build().ok()?;
                    Some(tool.max_radius())
                });
                out.extend((operations.iter().zip(radii).enumerate()).filter_map(
                    |(i, (op, r))| {
                        let low = each_over(op, r?, pins, centres, heights.stock_top);
                        Some((Some(i), over(&low, heights.stock_bottom, u)?))
                    },
                ));
            }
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

/// How low a tool goes over a pin, and on which move.
#[derive(Debug, Clone, Copy)]
struct Low {
    /// The pin's middle.
    pin: DVec2,
    /// The lowest the tool's tip goes while any of the tool is over the pin.
    z: f64,
    /// The first move that goes there.
    at: usize,
}

/// How low `op`, its tool reaching `radius` from its axis, goes over each pin
/// standing at `centres`, of the two those it goes over below `top`, the
/// stock's: every move as it is posted, a lift and a link with the cuts, as
/// each meets a pin standing there. The shank and the holder are wider and
/// higher: where one would meet a pin the cutter does not go over, it is in
/// the stock round the pin, which CC108 fails.
fn each_over(
    op: &OperationResult,
    radius: f64,
    pins: &Pinning,
    centres: &[DVec2; 2],
    top: f64,
) -> Vec<Low> {
    let reach = radius + 0.5 * pins.pin;
    let lowest = |pin: DVec2| {
        let mut low: Option<Low> = None;
        for (at, (from, m)) in op.path.steps().enumerate() {
            let from = from.unwrap_or(m.to);
            let mut a = from;
            for b in m.chords(from, CHORD) {
                if let Some(z) = lowest_within(a, b, pin, reach)
                    && z < low.map_or(top - CHORD, |l| l.z)
                {
                    low = Some(Low { pin, z, at });
                }
                a = b;
            }
        }
        low
    };
    centres.iter().filter_map(|&c| lowest(c)).collect()
}

/// How closely an arc is followed over a pin, and how far below the stock's
/// top a move over one must go to be said: a hundredth of a millimetre.
const CHORD: f64 = 0.01;

/// The lowest the straight from `a` to `b` goes where it is nearer `c` than
/// `reach`, seen from above: none where it never is.
fn lowest_within(a: DVec3, b: DVec3, c: DVec2, reach: f64) -> Option<f64> {
    let (d, f) = ((b - a).truncate(), a.truncate() - c);
    let (len, inside) = (d.length_squared(), f.length_squared() - reach * reach);
    // Straight up or down, or not at all: all of it, or none.
    if len <= 0.0 {
        return (inside < 0.0).then_some(a.z.min(b.z));
    }
    // Where it enters and leaves the circle, along it.
    let half = f.dot(d) / len;
    let root = half * half - inside / len;
    if root <= 0.0 {
        return None;
    }
    let (from, to) = (-half - root.sqrt(), -half + root.sqrt());
    if from >= 1.0 || to <= 0.0 {
        return None;
    }
    let z = |t: f64| a.z + (b.z - a.z) * t.clamp(0.0, 1.0);
    Some(z(from).min(z(to)))
}

/// CC265: an operation that goes over the pins `low` says, each as low as it
/// says, in a block standing on `bottom`. None where it goes over none.
fn over(low: &[Low], bottom: f64, u: Lengths) -> Option<Finding> {
    let lowest = low.iter().min_by(|a, b| a.z.total_cmp(&b.z))?;
    let each: Vec<String> = low
        .iter()
        .map(|l| {
            format!(
                "down to Z{} over the pin at {}",
                u.number(l.z, 3),
                u.xy(l.pin.x, l.pin.y)
            )
        })
        .collect();
    let left = lowest.z - bottom;
    let (stand, way) = if left > 0.0 {
        (
            format!(
                "Every pin must stand less than {} above what the stock sits on.",
                u.len(left, 2)
            ),
            "Use shorter pins, or keep",
        )
    } else {
        (
            "That is the bottom of the stock or lower, so no pin can stand there.".to_string(),
            "Keep",
        )
    };
    Some(
        finding(
            Level::Warn,
            "CC265",
            format!(
                "The tool cuts over {} the stock is located on, as low as Z{}. It hits a pin \
                 that stands higher than that.",
                if low.len() == 1 { "a pin" } else { "both pins" },
                u.number(lowest.z, 3)
            ),
            format!(
                "It goes {}. {stand} The toolpath does not keep clear of the pins, and the \
                 simulation does not show them. {way} the operation away from them with its \
                 boundary or its heights.",
                each.join(" and ")
            ),
        )
        .at(lowest.at),
    )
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
