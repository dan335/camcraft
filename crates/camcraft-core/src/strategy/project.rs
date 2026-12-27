//! Project finishing: picked curves dropped onto the part, the tool run along
//! each where it rests on the part below it.
//!
//! Each curve is seen from above, as its points are wherever it lies: an edge
//! of the part's top or of its floor is followed alike, at the height the tool
//! comes to rest on the part over it. That is a pattern dropped onto the part,
//! as a spiral's is, one line a curve, in the order picked
//! ([`crate::strategy::projected::project`]); what is Project's own is which
//! way each runs, where it starts, and how far above the part.
//!
//! # Which way
//!
//! A closed curve is run clockwise seen from above (decision 0029), and an
//! open one from its first edge's start; *Other Way* the reverse of both.
//! *Both Ways* runs each as *One Way* does, but an open curve from whichever
//! end is nearer where the last one left the tool. A closed curve starts where
//! the last left off, at its nearest point; the first at its own start.

use camcraft_job::ProjectDirection;
use glam::DVec2;

use crate::strategy::curve::Curve as Picked;
use crate::strategy::projected::Curve;

/// `curves`, in the order picked, seen from above, each within `tol` of its
/// arcs, run the way `way` asks; an open one, with both ways, from the end
/// nearer where the one before left the tool.
pub fn picked_lines(curves: &[Picked], tol: f64, way: ProjectDirection) -> Vec<Curve> {
    let mut at: Option<DVec2> = None;
    let mut out = Vec::with_capacity(curves.len());
    for picked in curves {
        let closed = picked.is_closed(tol);
        let shaped = if closed {
            picked.wound(way == ProjectDirection::OtherWay)
        } else if way == ProjectDirection::OtherWay {
            picked.reversed()
        } else {
            picked.clone()
        };
        let mut points: Vec<DVec2> = shaped.sample(tol).iter().map(|p| p.truncate()).collect();
        if closed {
            // A closed curve does not repeat its first point.
            points.pop();
        }
        if !closed
            && way == ProjectDirection::BothWays
            && let (Some(from), Some(first), Some(last)) = (at, points.first(), points.last())
            && from.distance(*last) < from.distance(*first)
        {
            points.reverse();
        }
        // Where it leaves the tool: an open curve at its end, a closed one
        // where it started, nearest where the tool was.
        at = if closed {
            match at {
                Some(from) => points
                    .iter()
                    .copied()
                    .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from))),
                None => points.first().copied(),
            }
        } else {
            points.last().copied()
        }
        .or(at);
        out.push(if closed {
            Curve::closed(points)
        } else {
            Curve::open(points)
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
