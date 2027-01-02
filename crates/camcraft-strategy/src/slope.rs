//! Slopes: where a pass is kept to the range of steepness asked for. What
//! scallop and the other 3D finishing strategies share.
//!
//! A slope is the cutter location's: how steep the surface the tool's tip rides
//! is, in radians from level, as scallop's grid measures it (decision 0009).
//! Under a ball that is the part's own slope where the tool touches it.
//!
//! A line is kept to the slopes seen from above, where it is split and
//! judged; its points may carry more than where they are (`Point`). The
//! finishes laid over the part from above keep only that; scallop's lines
//! lie on the surface its field runs over, each point knowing what of it the
//! point lies on, and a point put between two is put on the surface too.

use camcraft_geom::contour::{Contour, Region};
use camcraft_geom::isoline::Mark;
use camcraft_geom::steps::bounded_count;
use camcraft_geom::trigrid::{TriGrid, TriSurface};
use camcraft_job::tool_shape::ToolProfile;
use camcraft_toolpath::control::Watch;
use camcraft_toolpath::cutter::surfaces::Seat;
use camcraft_toolpath::path::toolpath::PLUNGE_RATIO;
use glam::DVec2;
use rayon::prelude::*;

use crate::StrategyError;
use crate::field::{self, AreaGrid};

/// Stretches left out, and why.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SlopeCounts {
    /// Steeper than a plunge, where a waterline pass is to finish.
    pub(crate) too_steep: u64,
    /// Outside the range asked for.
    pub(crate) outside_slope: u64,
}

/// A slope range in radians, `[from, to]`, checked: `0 <= from < to <= 90°`.
pub(crate) fn check_range(from: f64, to: f64) -> Result<(), StrategyError> {
    let right = std::f64::consts::FRAC_PI_2 + 1e-9;
    if from >= 0.0 && from < to && to <= right {
        Ok(())
    } else {
        Err(StrategyError::BadParameter {
            name: "slope range",
            value: to,
        })
    }
}

/// Whether `[from, to]` is every slope there is, so nothing need be measured.
fn is_everything(from: f64, to: f64) -> bool {
    from <= 0.0 && to >= std::f64::consts::FRAC_PI_2 - 1e-9
}

/// Where, as the tool's centre goes, the surface it rides on `grid` is steeper
/// than a plunge: the band a pass laid on that surface leaves out, for rings
/// round the walls there to finish.
///
/// One region, decided once, so every pass is judged by the same thing and
/// none flickers in and out of it where the surface stands near the plunge's
/// slope, as judging each segment alone does.
///
/// A face that stands near the plunge's slope all along, as the bottom of a
/// roundover turning in under the part does, has its slope measured on the
/// grid a little either side of it: a row of specks above it, with gaps
/// between. So the band is found as edges are in a picture, by two
/// thresholds: it starts on ground steeper than a plunge, and spreads from
/// there across the triangles next to it that are at least half that steep
/// ([`SPREAD_RATIO`]), so a face that steep all along is one wall. Ground that
/// is nowhere as steep as a plunge is never a wall, however steep it is
/// measured nearby. Then its gaps no wider than `stepover` are closed: a strip
/// that narrow between steep ground is no pass's to cut, but the rings'. A
/// wider one is the passes': the rings run along the feet of the walls either
/// side of it, and a ball between two of them further apart than a stepover
/// leaves a ridge along the middle of the floor, taller than any pass's.
///
/// Where the tool leaves the part, at `leaving`'s cells
/// ([`AreaGrid::leaving_part`]), it would fall: ground as steep as any. So a
/// wall is found from there too, and closed out to it, as between two walls.
/// Past there the band goes on, the tool's `radius` beyond `area`: nothing is
/// cut out there, but a pass along the area's edge, as its first is, is then
/// well inside the band, not on the edge of it.
///
/// It is found on the grid of drops itself, seen from above, as the passes it
/// is for are laid: Scallop's field runs on a mesh of its own (decision 0042),
/// and this, as Pencil's and Morphed Spiral's fields, stays on the grid.
///
/// Leaving ground out of it never lets a pass ride down a wall: every pass is
/// broken where it falls steeper than a plunge further than the operation
/// allows, wherever it runs ([`crate::parallel`]).
///
/// [`AreaGrid::leaving_part`]: crate::field::AreaGrid::leaving_part
pub(crate) fn steep_band(
    grid: &TriGrid,
    (stepover, radius): (f64, f64),
    area: &Region,
    leaving: &[[u32; 4]],
) -> Result<Region, StrategyError> {
    let steep = PLUNGE_RATIO.atan();
    let spread = SPREAD_RATIO.atan();
    let slope = |t: u32| grid.slope(t).unwrap_or(0.0);
    // Started on ground steeper than a plunge, and beside where the tool leaves
    // the part, on ground steep enough to spread across.
    let mut queue: Vec<(u32, [u32; 3])> = grid
        .triangles()
        .filter(|(t, _)| slope(*t) > steep)
        .collect();
    queue.extend(
        leaving
            .iter()
            .flatten()
            .flat_map(|&n| grid.triangles_at(n))
            .filter(|(t, _)| slope(*t) > spread),
    );
    let mut wall: std::collections::HashSet<u32> = queue.iter().map(|(t, _)| *t).collect();
    while let Some((_, nodes)) = queue.pop() {
        for n in nodes {
            for (t, next) in grid.triangles_at(n) {
                if slope(t) > spread && wall.insert(t) {
                    queue.push((t, next));
                }
            }
        }
    }
    let outline = |nodes: &[u32]| {
        let corners: Option<Vec<DVec2>> = nodes.iter().map(|&n| grid.xy(n)).collect();
        Contour::new(corners?)
    };
    let falls: Vec<Contour> = leaving.iter().filter_map(|cell| outline(cell)).collect();
    let mut pieces: Vec<Contour> = grid
        .triangles()
        .filter(|(t, _)| wall.contains(t))
        .filter_map(|(_, nodes)| outline(&nodes))
        .collect();
    pieces.extend(falls.iter().cloned());
    if pieces.is_empty() {
        return Ok(Region::default());
    }
    let band = Region::union_of(&pieces)?;
    // Grown and shrunk back: what the closing adds is gaps no wider than a
    // stepover, and corners within it; the steep ground is all still in it.
    let arc = (0.05 * grid.pitch()).max(1e-4);
    let half = 0.5 * stepover;
    let closed = band.offset(half, arc).offset(-half, arc).union(&band)?;
    if falls.is_empty() {
        return Ok(closed);
    }
    let beyond = Region::union_of(&falls)?
        .offset(radius, arc)
        .difference(area)?;
    Ok(closed.union(&beyond)?)
}

/// Where, as the tool's centre goes over `area`, the surface it rides is
/// steeper than a plunge (`steep_band`), found on a grid of drops over it:
/// for passes laid over the part without a field of their own, as parallel's
/// and the patterns' are, to leave to rings round the walls. The grid is as
/// fine as scallop's for `stepover`, coarsened to stay within `max_nodes`
/// but no further than half the tool, telling `watch` row by row.
pub fn steep_ground(
    seat: &Seat<'_>,
    area: &Region,
    stepover: f64,
    max_nodes: u32,
    watch: &Watch,
) -> Result<Region, StrategyError> {
    let Some(bounds) = area.bounds() else {
        return Ok(Region::default());
    };
    let radius = seat.tool().max_radius();
    let on = AreaGrid::over(
        area,
        bounds,
        field::pitch(stepover, radius),
        (stepover / 2.0).max(radius / 2.0),
        max_nodes,
        watch,
        |x, y, scratch| seat.drop_at_in(x, y, scratch),
    )?;
    steep_band(&on.grid, (stepover, radius), area, &on.leaving_part())
}

/// Where, as the tool's centre goes over `area`, the surface it rides is
/// gentler than `angle`, in radians from level: for the grain finish, which
/// cuts the gentler ground by lines and the steeper by turns going round
/// ([decision 0067]). Where the tool is off the part is not gentle.
///
/// Found on a grid of drops over the area, as [`steep_ground`]'s is, but its
/// edge is a level line of the slope, not the edges of the triangles found
/// steep: the slope at each node of the grid, from the heights either side of
/// it across and along, taken linear across each triangle, and of each
/// triangle the part below `angle`, all made one region. Its edge is then as
/// smooth as the surface's slope is, wherever the slope hovers about the angle,
/// with no step of the grid's in it and no smoothing of its own.
///
/// [decision 0067]: ../../../docs/decisions/0067-grain-finish.md
pub(crate) fn gentler_than(
    seat: &Seat<'_>,
    area: &Region,
    stepover: f64,
    angle: f64,
    max_nodes: u32,
    watch: &Watch,
) -> Result<Region, StrategyError> {
    let Some(bounds) = area.bounds() else {
        return Ok(Region::default());
    };
    let radius = seat.tool().max_radius();
    let on = AreaGrid::over(
        area,
        bounds,
        field::pitch(stepover, radius),
        (stepover / 2.0).max(radius / 2.0),
        max_nodes,
        watch,
        |x, y, scratch| seat.drop_at_in(x, y, scratch),
    )?;
    let grid = &on.grid;
    let slopes = node_slopes(grid, &on.heights);
    let level = angle.tan();
    let pieces: Vec<Contour> = grid
        .triangles()
        .filter_map(|(_, nodes)| {
            let corners: Option<Vec<(DVec2, f64)>> = nodes
                .iter()
                .map(|&n| Some((grid.xy(n)?, *slopes.get(n as usize)?)))
                .collect();
            Contour::new(below(&corners?, level))
        })
        .collect();
    if pieces.is_empty() {
        return Ok(Region::default());
    }
    Ok(Region::union_of(&pieces)?)
}

/// Each node's slope as a rise over a run: the size of the heights'
/// gradient, from the nodes either side across and along, where both are
/// defined, else from the node and the one that is; NaN where neither is, or
/// the node has no height.
fn node_slopes(grid: &TriGrid, heights: &[f64]) -> Vec<f64> {
    let h = |ix: u32, iy: u32| {
        grid.node(ix, iy)
            .and_then(|n| heights.get(n as usize).copied())
            .filter(|z| z.is_finite())
    };
    let pitch = grid.pitch();
    let along = |here: f64, before: Option<f64>, after: Option<f64>| match (before, after) {
        (Some(b), Some(a)) => Some((a - b) / (2.0 * pitch)),
        (Some(b), None) => Some((here - b) / pitch),
        (None, Some(a)) => Some((a - here) / pitch),
        (None, None) => None,
    };
    let mut out = vec![f64::NAN; grid.nodes() as usize];
    for iy in 0..grid.ny() {
        for ix in 0..grid.nx() {
            let (Some(n), Some(z)) = (grid.node(ix, iy), h(ix, iy)) else {
                continue;
            };
            let dx = along(z, ix.checked_sub(1).and_then(|i| h(i, iy)), h(ix + 1, iy));
            let dy = along(z, iy.checked_sub(1).and_then(|j| h(ix, j)), h(ix, iy + 1));
            if let (Some(dx), Some(dy), Some(slot)) = (dx, dy, out.get_mut(n as usize)) {
                *slot = dx.hypot(dy);
            }
        }
    }
    out
}

/// The part of a triangle, its corners each with a value linear across it,
/// where the value is not above `level`: a polygon, empty where none is.
fn below(corners: &[(DVec2, f64)], level: f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(4);
    let n = corners.len();
    for k in 0..n {
        let (Some(&(p, a)), Some(&(q, b))) = (corners.get(k), corners.get((k + 1) % n)) else {
            continue;
        };
        if !(a.is_finite() && b.is_finite()) {
            return Vec::new();
        }
        if a <= level {
            out.push(p);
        }
        if (a > level) != (b > level) {
            out.push(p + (q - p) * ((level - a) / (b - a)));
        }
    }
    out
}
/// How steep, as a rise over a run, ground next to a wall may be and still be
/// part of it: half a plunge's, about 79°.
const SPREAD_RATIO: f64 = PLUNGE_RATIO / 2.0;

/// How steep the surface the tool's tip rides is at `p`, in radians from level:
/// from the drop-cutter's heights `h` either side, across and along. Where the
/// tool leaves the part on a side, as beside an outside wall, it would fall
/// there: ground as steep as any, as [`steep_band`] has it.
fn cl_slope(seat: &Seat<'_>, p: DVec2, h: f64, scratch: &mut Vec<u32>) -> f64 {
    let mut z = |q: DVec2| seat.drop_at_in(q.x, q.y, scratch);
    let mut rise = |way: DVec2| Some(z(p + way * h)? - z(p - way * h)?);
    match (rise(DVec2::X), rise(DVec2::Y)) {
        (Some(dx), Some(dy)) => (dx.hypot(dy) / (2.0 * h)).atan(),
        _ => std::f64::consts::FRAC_PI_2,
    }
}

/// The stretches of `line`, closed back to its start if `closed`, whose slope
/// under the tool is in `[from, to]` and not past `ceiling`, judged every `pitch`
/// ([`Sloped::within`]): all of it when the range is every slope.
pub(crate) fn keep(
    seat: &Seat<'_>,
    (line, closed): (Vec<DVec2>, bool),
    pitch: f64,
    (from, ceiling, to): (f64, f64, f64),
    counts: &mut SlopeCounts,
) -> Vec<(Vec<DVec2>, bool)> {
    if is_everything(from, to) {
        return vec![(line, closed)];
    }
    Sloped::split(&line, closed, pitch, |a, b, scratch| {
        Some(cl_slope(seat, a.midpoint(*b), pitch / 2.0, scratch))
    })
    .within(from, ceiling, to, counts)
}

/// A point of a line to cut, kept to the slopes asked for seen from above:
/// where it is seen from above, and how a point between it and the next is
/// put.
pub(crate) trait Point: Copy + Send + Sync {
    /// Where it is, seen from above.
    fn xy(&self) -> DVec2;
    /// The point `f` of the way along the straight piece from it to `next`.
    fn split(&self, next: &Self, f: f64) -> Self;
}

/// A point seen from above, and no more: as a pass laid over the part from
/// above is, before it is dropped onto it.
impl Point for DVec2 {
    fn xy(&self) -> DVec2 {
        *self
    }

    fn split(&self, next: &Self, f: f64) -> Self {
        self.lerp(*next, f)
    }
}

/// A point of a line lying on a field's surface, as scallop's are: a point
/// put between two is in the triangle the line runs through there, at its
/// height ([`Mark::between`]).
impl Point for Mark {
    fn xy(&self) -> DVec2 {
        Mark::xy(self)
    }

    fn split(&self, next: &Self, f: f64) -> Self {
        self.between(next, f)
    }
}

/// A line to cut, with the slope under each of its segments.
pub(crate) struct Sloped<P: Point = DVec2> {
    pub(crate) points: Vec<P>,
    pub(crate) closed: bool,
    /// One a segment: `points[i]` to the next. `None` where nothing is known.
    pub(crate) slopes: Vec<Option<f64>>,
    /// One a point: whether it is the line's own, not one it was only split at.
    pub(crate) own: Vec<bool>,
}

impl<P: Point> Sloped<P> {
    /// `line`, closed back to its first point if `closed`, split so no segment is
    /// longer than `pitch` seen from above, with `slope_of` each segment by its
    /// two ends: asked in parallel, each thread with scratch space of its own.
    /// The points it is split at are not its own.
    pub(crate) fn split(
        line: &[P],
        closed: bool,
        pitch: f64,
        slope_of: impl Fn(&P, &P, &mut Vec<u32>) -> Option<f64> + Sync,
    ) -> Self {
        let (mut points, mut own) = (Vec::new(), Vec::new());
        let segments = if closed {
            line.len()
        } else {
            line.len().saturating_sub(1)
        };
        for (a, b) in line.iter().zip(line.iter().cycle().skip(1)).take(segments) {
            let pieces = bounded_count((a.xy().distance(b.xy()) / pitch).ceil());
            // The line's own point as it is, then those it is split at.
            points.push(*a);
            own.push(true);
            for k in 1..pieces {
                points.push(a.split(b, f64::from(k) / f64::from(pieces)));
                own.push(false);
            }
        }
        if !closed && let Some(&last) = line.last() {
            points.push(last);
            own.push(true);
        }
        let segments = if closed {
            points.len()
        } else {
            points.len().saturating_sub(1)
        };
        let slopes = (0..segments)
            .into_par_iter()
            .map_init(Vec::new, |scratch, i| {
                let a = points.get(i)?;
                let b = points.get((i + 1) % points.len())?;
                slope_of(a, b, scratch)
            })
            .collect();
        Self {
            points,
            closed,
            slopes,
            own,
        }
    }

    /// The stretches of it whose slope is in `[from, to]` and not past `ceiling`,
    /// each its two ends and the line's own points between; counting each
    /// stretch left out, as too steep or out of the range asked for.
    pub(crate) fn within(
        self,
        from: f64,
        ceiling: f64,
        to: f64,
        w: &mut SlopeCounts,
    ) -> Vec<(Vec<P>, bool)> {
        let keep = |s: &Option<f64>| s.is_none_or(|s| s >= from - 1e-12 && s <= ceiling + 1e-12);
        let segments = self.slopes.len();
        let kept = |i: usize| self.slopes.get(i).is_none_or(keep);
        if (0..segments).all(kept) {
            let points = self
                .points
                .into_iter()
                .zip(self.own)
                .filter_map(|(p, own)| own.then_some(p))
                .collect();
            return vec![(points, self.closed)];
        }
        let own = |i: usize| self.own.get(i).copied().unwrap_or(true);
        // A closed line is started where a stretch left out ends, so no stretch
        // runs round its join.
        let start = if self.closed {
            (0..segments)
                .find(|&i| !kept(i) && kept((i + 1) % segments))
                .map_or(0, |i| (i + 1) % segments)
        } else {
            0
        };
        let mut out = Vec::new();
        let mut run: Vec<P> = Vec::new();
        let mut leaving = false;
        for step in 0..segments {
            let i = (start + step) % segments;
            let (Some(&a), Some(&b), Some(slope)) = (
                self.points.get(i),
                self.points.get((i + 1) % self.points.len()),
                self.slopes.get(i),
            ) else {
                continue;
            };
            if keep(slope) {
                if run.is_empty() {
                    run.push(a);
                } else if !own(i) {
                    // Only split at, and the stretch runs on past it.
                    run.pop();
                }
                run.push(b);
                leaving = false;
                continue;
            }
            if !leaving {
                match slope {
                    Some(s) if *s > ceiling && *s <= to + 1e-12 => w.too_steep += 1,
                    _ => w.outside_slope += 1,
                }
            }
            leaving = true;
            if run.len() >= 2 {
                out.push((std::mem::take(&mut run), false));
            }
            run.clear();
        }
        if run.len() >= 2 {
            out.push((run, false));
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use camcraft_geom::mesh::TriMesh;
    use camcraft_geom::synthetic;
    use camcraft_toolpath::cutter::dropcutter::DropCutter;
    use camcraft_toolpath::cutter::surfaces::PartSurfaces;
    use camcraft_toolpath::testing::ball;
    use glam::{DVec3, dvec2};

    /// `line`, judged every millimetre, the slope `at` the middle of each piece.
    fn judged(line: &[DVec2], closed: bool, at: impl Fn(DVec2) -> f64 + Sync) -> Sloped {
        Sloped::split(line, closed, 1.0, |a, b, _| Some(at(a.midpoint(*b))))
    }

    /// A stretch is the line's own points and the two it is cut at, not every
    /// point the line was split at to judge its slope.
    #[test]
    fn a_stretch_keeps_the_lines_own_points_and_its_ends() {
        let l = [dvec2(0.0, 0.0), dvec2(8.0, 0.0), dvec2(8.0, 8.0)];
        let mut counts = SlopeCounts::default();
        // All of it within the range: the line as it was.
        let all = judged(&l, false, |_| 0.5).within(0.2, 1.0, 1.0, &mut counts);
        assert_eq!(all, vec![(l.to_vec(), false)]);
        // Level short of x = 5: from there, round the corner.
        let rest = judged(&l, false, |m| if m.x < 5.0 { 0.0 } else { 0.5 }).within(
            0.2,
            1.0,
            1.0,
            &mut counts,
        );
        assert_eq!(
            rest,
            vec![(
                vec![dvec2(5.0, 0.0), dvec2(8.0, 0.0), dvec2(8.0, 8.0)],
                false
            )]
        );
        // Within the range between x = 2 and 5 only: its ends alone.
        let middle = judged(
            &l,
            false,
            |m| if m.x > 2.0 && m.x < 5.0 { 0.5 } else { 0.0 },
        )
        .within(0.2, 1.0, 1.0, &mut counts);
        assert_eq!(
            middle,
            vec![(vec![dvec2(2.0, 0.0), dvec2(5.0, 0.0)], false)]
        );
        // A closed square, level above y = 6: open, from where that ends.
        let square = [
            dvec2(0.0, 0.0),
            dvec2(8.0, 0.0),
            dvec2(8.0, 8.0),
            dvec2(0.0, 8.0),
        ];
        let below = judged(&square, true, |m| if m.y > 6.0 { 0.0 } else { 0.5 }).within(
            0.2,
            1.0,
            1.0,
            &mut counts,
        );
        assert_eq!(
            below,
            vec![(
                vec![
                    dvec2(0.0, 6.0),
                    dvec2(0.0, 0.0),
                    dvec2(8.0, 0.0),
                    dvec2(8.0, 6.0)
                ],
                false
            )]
        );
        assert_eq!(counts.outside_slope, 4);
    }

    /// The steep ground a 6 mm ball's passes `stepover` apart leave to rings, over
    /// a channel `wide` between two blocks, its floor at 0 and its walls upright
    /// along Y at X = 0 and X = `wide`.
    fn beside_a_channel(wide: f64, stepover: f64) -> Region {
        let of = |x: [f64; 2], z: [f64; 2]| {
            synthetic::cuboid(DVec3::new(x[0], -10.0, z[0]), DVec3::new(x[1], 10.0, z[1]))
        };
        let mesh = TriMesh::merged(&[
            &of([-10.0, wide + 10.0], [-2.0, 0.0]),
            &of([-10.0, 0.0], [0.0, 6.0]),
            &of([wide, wide + 10.0], [0.0, 6.0]),
        ])
        .unwrap();
        let part = PartSurfaces::whole(DropCutter::new(&mesh));
        let tool = ball(3.0);
        let area = Region::rectangle(dvec2(-8.0, -8.0), dvec2(wide + 8.0, 8.0));
        steep_ground(
            &part.under(&tool).unwrap(),
            &area,
            stepover,
            1_000_000,
            &Watch::default(),
        )
        .unwrap()
    }

    /// A floor between two walls is the passes' to cut where it is wider than a
    /// stepover, however much narrower than the tool: the rings round the walls
    /// run along its two sides only, and left to them a ridge stood along its
    /// middle. One no wider than a stepover is the rings', who leave no more there
    /// than the passes would.
    #[test]
    fn a_floor_wider_than_a_stepover_between_walls_is_the_passes() {
        // The ball's centre goes 3 mm across the floor of the one, 0.4 mm across
        // the other's.
        let wide = beside_a_channel(9.0, 0.6);
        assert!(!wide.contains(dvec2(4.5, 0.0)));
        assert!(wide.contains(dvec2(3.0 - 0.1, 0.0)) && wide.contains(dvec2(6.0 + 0.1, 0.0)));
        let narrow = beside_a_channel(6.4, 0.6);
        assert!(narrow.contains(dvec2(3.2, 0.0)));
    }
}
