//! Each node's lines laid on the part: kept to the slope range and the area,
//! the field's lines and the ground's edges placed by the field, height and
//! all ([`guided`](crate::ground::guided)), the area's edge dropped onto the part seen from above.
//! Each line is laid on its [`Side`] of its region, which decides when it is
//! cut ([`order`](super::order)).

use camcraft_geom::contour::{Region, Traced, polyline_length, simplify};
use camcraft_geom::isoline::Mark;
use camcraft_job::tool_shape::ToolProfile;
use camcraft_toolpath::cutter::surfaces::Seat;
use camcraft_toolpath::path::toolpath::PLUNGE_RATIO;
use glam::DVec2;

use crate::StrategyError;
use crate::emit::Run;
use crate::lay::{LayParams, LayReport, sweep_polyline};
use crate::slope::{Point, SlopeCounts, Sloped};

use super::distance::at;
use super::order::Side;
use super::rings::Plan;
use super::{length, turns_left};
use crate::ground::Ground;
use crate::ground::guided;

/// A line laid on the part, and whether it lies wholly on the flank beside
/// the part, where nothing is under the tool, as the surface knows it
/// ([`Ground::on_the_flank`]).
pub(super) struct Laid {
    pub(super) run: Run,
    pub(super) flank: bool,
}

/// A node's lines, laid on the part, and what was left out.
#[derive(Default)]
pub(super) struct Worked {
    /// Its lines on [`Side::Outer`] of its region.
    pub(super) outer: Vec<Laid>,
    /// Its lines on [`Side::Hole`].
    pub(super) holes: Vec<Laid>,
    /// Its sequence's rings, each one's runs, listed from the boundary in.
    pub(super) sequence: Vec<Vec<Laid>>,
    pub(super) sweep: LayReport,
    pub(super) slopes: SlopeCounts,
    pub(super) fragments: u64,
}

/// What laying lines on the part needs.
pub(super) struct Layer<'a> {
    pub(super) seat: &'a Seat<'a>,
    /// The ground the field runs over: the tool's surface, cut where it ends.
    pub(super) ground: &'a Ground,
    /// The area, its own edge counted in: a point on it is in, or clipping
    /// to the area would cut it into bits ([`with_edge`](crate::with_edge)).
    pub(super) within: Region,
    /// Measured out from the inner edges, each node's distance along the
    /// surface from the outer boundary.
    pub(super) beyond: Option<Vec<f64>>,
    /// How each is sampled on the part, as a parallel pass is.
    pub(super) sweep: LayParams,
    /// How near the line through its neighbours a point is thinned out.
    pub(super) thin: f64,
    /// The slopes cut, from and to, in radians from level.
    pub(super) slopes: (f64, f64),
}

impl Layer<'_> {
    /// `plan`'s lines, its own taken, laid on the part, each on its side of
    /// its region, `side` that of every line of a field measured out from
    /// inner edges, where every ring grows out from a hole and so do its
    /// pieces where the boundary cuts it; and its sequence, ring by ring.
    pub(super) fn lay(&self, plan: &mut Plan, side: Side) -> Result<Worked, StrategyError> {
        let mut w = Worked::default();
        // A line has its region on its left, so a closed one turning right
        // goes round a hole of it.
        fn families<P: Point>(
            lines: Vec<Sloped<P>>,
            side: Side,
        ) -> (Vec<Sloped<P>>, Vec<Sloped<P>>) {
            lines.into_iter().partition(|line| {
                side == Side::Outer && !(line.closed && !turns_left(&line.points))
            })
        }
        let (lines, hole_lines) = families(std::mem::take(&mut plan.lines), side);
        let (edges, hole_edges) = families(std::mem::take(&mut plan.edges), side);
        let (found, hole_found) = families(std::mem::take(&mut plan.found), side);
        let mut outer = Vec::new();
        self.lay_into((lines, found, edges), &mut outer, &mut w)?;
        let mut holes = Vec::new();
        self.lay_into((hole_lines, hole_found, hole_edges), &mut holes, &mut w)?;
        w.outer = outer;
        w.holes = holes;
        // Each ring of the sequence, all its runs one group, cut in turn.
        for mut ring in std::mem::take(&mut plan.sequence) {
            let mut runs = Vec::new();
            let lines = (
                std::mem::take(&mut ring.lines),
                std::mem::take(&mut ring.found),
                std::mem::take(&mut ring.edges),
            );
            self.lay_into(lines, &mut runs, &mut w)?;
            w.sequence.push(runs);
        }
        Ok(w)
    }

    /// The field's `lines`, and the ground's edges `found` on its mesh, placed
    /// by it; the area's `edges`, seen from above: laid into `runs`.
    fn lay_into(
        &self,
        (lines, found, edges): (Vec<Sloped<Mark>>, Vec<Sloped<Mark>>, Vec<Sloped>),
        runs: &mut Vec<Laid>,
        w: &mut Worked,
    ) -> Result<(), StrategyError> {
        let (from, to) = self.slopes;
        let lines = kept(lines, (from, to), w);
        let edges = kept(edges, (from, to), w);
        let found = kept(found, (from, to), w);
        let lines = lines
            .into_iter()
            .filter(|(p, _)| self.clear_of_the_boundary(p))
            .collect();
        let short = |points: &[DVec2], closed: bool| {
            !closed && polyline_length(points) < 2.0 * self.ground.mesh.spacing()
        };
        // The field's lines, and the edges of the ground found on its mesh,
        // placed by it; the area's edge, seen from above.
        for stretches in [lines, found] {
            for (points, closed) in clip_on_the_ground(&self.within, &stretches)? {
                let flat: Vec<DVec2> = points.iter().map(Mark::xy).collect();
                if short(&flat, closed) {
                    w.fragments += 1;
                    continue;
                }
                self.by_field((points.as_slice(), closed), runs, w);
            }
        }
        for (points, closed) in self.within.clip_lines(&edges)? {
            if short(&points, closed) {
                w.fragments += 1;
                continue;
            }
            // Placed seen from above: the tool dropped along it.
            let points = simplify(&points, closed, self.thin);
            runs.extend(
                sweep_polyline(self.seat, &points, closed, &self.sweep, &mut w.sweep)
                    .into_iter()
                    .map(|run| Laid { run, flank: false }),
            );
        }
        Ok(())
    }

    /// `line`, placed by the field, height and all, into `runs`: round a wall
    /// at its height where the ground is steep. Broken where the part ends
    /// under the tool, along the area's edge, a line may leave bits shorter
    /// than the tool's radius: dimples between the passes either side, each
    /// lifted to and from, so left out. Not one at a wall, broken from the run
    /// next to it where the tool goes straight up or down it, or by a hair at
    /// its foot: on a floor between two walls little wider than the tool every
    /// line across is that short, and left out they leave the floor uncut.
    /// Each run is on the flank where every point of the line is.
    fn by_field(&self, line: (&[Mark], bool), runs: &mut Vec<Laid>, w: &mut Worked) {
        let flank = line.0.iter().all(|m| self.ground.on_the_flank(m));
        let laid = guided::sweep(
            self.seat,
            self.ground,
            line,
            self.thin,
            &self.sweep,
            &mut w.sweep,
        );
        // Whether the line goes from the end of run `i` to the start of the
        // next along it up or down a wall, steeper than a plunge, or by no
        // more than two of the mesh's cells.
        let near = 2.0 * self.ground.mesh.spacing();
        let n = laid.len();
        let goes_on: Vec<bool> = (0..n)
            .map(|i| {
                let next = if line.1 { (i + 1) % n } else { i + 1 };
                let ends = laid.get(i).and_then(|r| r.points.last());
                let starts = laid.get(next).and_then(|r| r.points.first());
                ends.zip(starts).is_some_and(|(a, b)| {
                    a.distance(*b) <= near
                        || (a.z - b.z).abs() > a.truncate().distance(b.truncate()) * PLUNGE_RATIO
                })
            })
            .collect();
        let joined = |i: usize| {
            let before = i.checked_sub(1).or(line.1.then_some(n - 1));
            [Some(i), before]
                .into_iter()
                .flatten()
                .any(|i| goes_on.get(i).copied().unwrap_or(false))
        };
        let radius = self.seat.tool().max_radius();
        for (i, run) in laid.into_iter().enumerate() {
            if run.closed || joined(i) || length(&run.points) >= radius {
                runs.push(Laid { run, flank });
            } else {
                w.fragments += 1;
            }
        }
    }
    /// Whether a line of the field with `points` is clear of the outer
    /// boundary, measured out from the inner edges. There the field runs on
    /// to the boundary at any distance, so some of its lines near it are
    /// slivers along it, in bits where the distance there wavers. A line all
    /// of whose points are within half a stepover of the boundary along the
    /// surface is left to the boundary's ring, cut last; any other is kept
    /// whole, cutting none into bits where it runs along the boundary at
    /// about that distance.
    fn clear_of_the_boundary(&self, points: &[Mark]) -> bool {
        let Some(beyond) = &self.beyond else {
            return true;
        };
        let grid = &self.ground.mesh;
        // A line's point is on an edge of the mesh: as far as the field says along
        // it, between the edge's two nodes.
        points.iter().any(|p| {
            p.value(grid, |n| at(beyond, n))
                .is_none_or(|v| v >= 0.5 * self.sweep.seed)
        })
    }
}

/// `lines`, each kept to the slopes `from` to `to`, in stretches.
fn kept<P: Point>(
    lines: Vec<Sloped<P>>,
    (from, to): (f64, f64),
    w: &mut Worked,
) -> Vec<(Vec<P>, bool)> {
    lines
        .into_iter()
        .flat_map(|line| line.within(from, to, to, &mut w.slopes))
        .collect()
}

/// The stretches of `lines`, lines on the ground, inside `within` seen from
/// above, each point as it was or, where a line crosses the area's edge, on
/// its piece there ([`Mark::at_place`]).
fn clip_on_the_ground(
    within: &Region,
    lines: &[(Vec<Mark>, bool)],
) -> Result<Vec<(Vec<Mark>, bool)>, StrategyError> {
    let flat: Vec<(Vec<DVec2>, bool)> = lines
        .iter()
        .map(|(points, closed)| (points.iter().map(Mark::xy).collect(), *closed))
        .collect();
    let mark = |t: &Traced| match *t {
        Traced::Given { line, index } => lines.get(line)?.0.get(index).copied(),
        Traced::Crossing { at, line, from } => {
            let points = &lines.get(line)?.0;
            let a = points.get(from)?;
            let b = points.get((from + 1) % points.len())?;
            Some(a.at_place(b, at))
        }
    };
    Ok(within
        .clip_traced(&flat)?
        .into_iter()
        .map(|(traced, closed)| (traced.iter().filter_map(mark).collect(), closed))
        .collect())
}
