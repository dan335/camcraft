//! A grid over an area, for a field worked out across it: scallop's and
//! pencil's distances along the part, a morphed spiral's blend from the
//! boundary to its centre, and the steep ground the finishes over the part
//! leave to rings round the walls.
//!
//! The grid only places passes, seen from above (decision 0009): each node is
//! inside the area or beside it, and has a height, the tool's over the part or
//! none, and the field's lines are passes that are then cut on the part exactly.

use camcraft_geom::contour::Region;
use camcraft_geom::cut::UNKNOWN;
use camcraft_geom::heightmap::narrow;
use camcraft_geom::isoline::{IsoLine, crossings, lines};
use camcraft_geom::mesh::closest_point_on_segment;
use camcraft_geom::tool_surface::{Crossing, Moves};
use camcraft_geom::trigrid::{TriGrid, TriSurface};
use camcraft_toolpath::control::Watch;
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use crate::strategy::StrategyError;
use crate::strategy::sparse::{self, Coarse, Counts, Slot};

/// What a wall is found by ([`AreaGrid::sampled_as`]): the Bottom, how near
/// a place is to be the same as another, and a level move from a place to
/// another.
pub(crate) type WallsBy<'a> = (f64, f64, &'a (dyn Fn(DVec3, DVec3) -> Crossing + Sync));

/// What a lattice is sampled coarsely by ([`AreaGrid::sampled_as`]): the
/// tool's widest radius, how far a square kept whole may be from flat, and
/// the Bottom ([`Coarse::for_tool`]).
pub(crate) type CoarseBy = (f64, f64, f64);

/// A grid sampled ([`AreaGrid::sampled_as`]): the grid, each node's class,
/// and, sampled coarsely, its lattice triangles to mesh, whether each is
/// plain, what the sampling did and the level moves it made.
pub(crate) type Sampled = (
    AreaGrid,
    Vec<u32>,
    Option<(Vec<Slot>, Vec<bool>, Counts, Moves)>,
);

/// How many nodes a lattice sampled coarsely may have for each the tool may
/// be dropped at. A node dropped at is a vertex of the surface, with its
/// triangles and all that is worked out on them, some hundreds of bytes; a
/// node of the lattice nothing is asked at is its address, some thirty. So
/// the lattice may be twice as fine each way as one dropped at everywhere
/// before it is made coarser to keep within the memory its budget stands
/// for.
const ADDRESSES: u64 = 4;

/// The pitch of a grid that places passes `stepover` apart for a tool
/// `max_radius` wide: a third of a stepover, and fine enough for the tool's own
/// curvature.
pub(crate) fn pitch(stepover: f64, max_radius: f64) -> f64 {
    (stepover / 3.0).min(max_radius / 2.0).max(1e-3)
}

/// The class of a node asked its height that has none: nothing is under the
/// tool there ([`AreaGrid::sampled`]).
pub(crate) const OFF_PART: u32 = u32::MAX - 2;

/// The lines of the field `d` over `grid` at each whole `step`, up to `max` of
/// them, found level by level in parallel: level `k`'s at index `k`, none at 0.
pub(crate) fn level_lines(
    grid: &(impl TriSurface + Sync),
    d: &[f64],
    step: f64,
    max: u32,
) -> Vec<Vec<IsoLine>> {
    crossings(grid, d, step, max)
        .par_iter()
        .enumerate()
        .map(|(k, tris)| {
            if k == 0 {
                return Vec::new();
            }
            let level = f64::from(u32::try_from(k).unwrap_or(0)) * step;
            lines(grid, d, level, tris.iter().copied())
        })
        .collect()
}

/// A grid over an area: which of its nodes are inside, and whether it was
/// coarsened.
#[derive(Clone)]
pub(crate) struct AreaGrid {
    /// The grid, a node's height given only inside the area and beside it.
    pub(crate) grid: TriGrid,
    /// Each node's height as the drop found it, where the grid holds it
    /// narrowed to single precision; NaN where it has none.
    pub(crate) heights: Vec<f64>,
    /// Whether each node is inside the area.
    pub(crate) inside: Vec<bool>,
    /// Whether each node was asked its height: inside the area or beside it.
    /// One asked that has none has nothing under the tool there.
    asked: Vec<bool>,
    /// Whether it was coarsened to stay within its budget.
    pub(crate) coarsened: bool,
    /// The nodes its budget counted: every one, or, sampled coarsely, those
    /// the tool was dropped at.
    pub(crate) counted: u64,
}

impl AreaGrid {
    /// A grid over `area`, whose bounds are `lo` to `hi`, `pitch` apart, coarsened
    /// a tenth at a time until it has no more than `max_nodes`, and too large past
    /// `coarsest`. Each node inside the area and beside it has `height` there,
    /// asked row by row in parallel, each row with scratch space of its own:
    /// each row told to `watch` as it is done, and none asked once it is to
    /// stop.
    pub(crate) fn over(
        area: &Region,
        bounds: (DVec2, DVec2),
        pitch: f64,
        coarsest: f64,
        max_nodes: u32,
        watch: &Watch,
        height: impl Fn(f64, f64, &mut Vec<u32>) -> Option<f64> + Sync,
    ) -> Result<Self, StrategyError> {
        let sample = |x: f64, y: f64, scratch: &mut Vec<u32>| height(x, y, scratch).map(|z| (z, 0));
        Self::sampled(area, bounds, pitch, coarsest, max_nodes, watch, sample).map(|(on, _)| on)
    }

    /// As [`over`](Self::over), `sample` giving each node asked a height and
    /// a class of the caller's: with each node's class, [`UNKNOWN`] where it
    /// was not asked and [`OFF_PART`] where it has no height.
    pub(crate) fn sampled(
        area: &Region,
        bounds: (DVec2, DVec2),
        pitch: f64,
        coarsest: f64,
        max_nodes: u32,
        watch: &Watch,
        sample: impl Fn(f64, f64, &mut Vec<u32>) -> Option<(f64, u32)> + Sync,
    ) -> Result<(Self, Vec<u32>), StrategyError> {
        Self::sampled_as(
            area,
            bounds,
            (pitch, coarsest, max_nodes),
            (None, None),
            watch,
            sample,
        )
        .map(|(on, class, _)| (on, class))
    }

    /// As [`sampled`](Self::sampled), and, where `coarse` is given, only as
    /// finely as the surface needs ([`sparse`]): a node is then asked only
    /// where a lattice cell or a square kept whole has it for a corner, the
    /// rest have no height, and the lattice triangles to mesh come with it,
    /// whether each is plain, what the sampling did and the level moves it
    /// made. `walls`, where given, is the Bottom, how near a place is to be
    /// the same as another, and a level move: with them a square is kept
    /// whole as a wall too.
    ///
    /// Sampled coarsely, it is the nodes the tool is dropped at that
    /// `max_nodes` bounds, the lattice's own being no more than an address
    /// ([`ADDRESSES`]): the lattice is made coarser only where the surface
    /// needs more drops than that.
    pub(crate) fn sampled_as(
        area: &Region,
        bounds: (DVec2, DVec2),
        (mut pitch, coarsest, max_nodes): (f64, f64, u32),
        (coarse, walls): (Option<CoarseBy>, Option<WallsBy<'_>>),
        watch: &Watch,
        sample: impl Fn(f64, f64, &mut Vec<u32>) -> Option<(f64, u32)> + Sync,
    ) -> Result<Sampled, StrategyError> {
        // Coarser until it fits; bounded, as the pitch grows past the coarsest.
        let mut coarsened = false;
        loop {
            if pitch > coarsest {
                return Err(StrategyError::FieldTooLarge { pitch });
            }
            let coarse = coarse
                .and_then(|(radius, error, bottom)| Coarse::for_tool(pitch, radius, error, bottom));
            let fit = Self::at_pitch(
                area,
                bounds,
                (pitch, max_nodes, coarsened),
                (coarse, walls),
                watch,
                &sample,
            )?;
            if let Some(found) = fit {
                return Ok(found);
            }
            pitch *= 1.1;
            coarsened = true;
        }
    }

    /// [`sampled_as`](Self::sampled_as) at one pitch: `None` where the
    /// lattice has more nodes there than it may, or the surface needs the
    /// tool dropped at more.
    fn at_pitch(
        area: &Region,
        (lo, hi): (DVec2, DVec2),
        (pitch, max_nodes, coarsened): (f64, u32, bool),
        (coarse, walls): (Option<Coarse>, Option<WallsBy<'_>>),
        watch: &Watch,
        sample: &(impl Fn(f64, f64, &mut Vec<u32>) -> Option<(f64, u32)> + Sync),
    ) -> Result<Option<Sampled>, StrategyError> {
        // Nodes beyond the bounds each way: two, and with walls as many as
        // the largest square is across, so that one may lie across the
        // area's edge where it is the bounds' own.
        let margin = match (&coarse, &walls) {
            (Some(coarse), Some(_)) => 2.0 + f64::from(1u32 << coarse.top.min(8)),
            _ => 2.0,
        };
        let most = u64::from(max_nodes) * if coarse.is_some() { ADDRESSES } else { 1 };
        let span = hi - lo + DVec2::splat(2.0 * margin * pitch);
        let shape = count((span.x / pitch).ceil() + 1.0)
            .zip(count((span.y / pitch).ceil() + 1.0))
            .map(|(nx, ny)| (nx, ny, u64::from(nx) * u64::from(ny)))
            .filter(|&(_, _, n)| n <= most);
        let Some((nx, ny, total)) = shape else {
            return Ok(None);
        };
        let origin = lo - DVec2::splat(margin * pitch);
        let (wide, count_nodes) = (
            usize::try_from(nx).unwrap_or(0),
            usize::try_from(total).unwrap_or(0),
        );

        // Inside the area, row by row in parallel; and the nodes beside them.
        let mut inside = vec![false; count_nodes];
        inside
            .par_chunks_mut(wide.max(1))
            .enumerate()
            .for_each(|(iy, row)| {
                let y = origin.y + f64::from(u32::try_from(iy).unwrap_or(0)) * pitch;
                for (a, b) in area.spans(DVec2::X, y) {
                    let first = count(((a - origin.x) / pitch).ceil().max(0.0)).unwrap_or(0);
                    let last = count(((b - origin.x) / pitch).floor())
                        .unwrap_or(0)
                        .min(nx - 1);
                    for ix in first..=last {
                        if let Some(cell) = index(u64::from(ix)).and_then(|i| row.get_mut(i)) {
                            *cell = true;
                        }
                    }
                }
            });
        let is_inside = |ix: i64, iy: i64| {
            let (Ok(x), Ok(y)) = (u32::try_from(ix), u32::try_from(iy)) else {
                return false;
            };
            x < nx
                && y < ny
                && index(u64::from(y * nx + x))
                    .and_then(|i| inside.get(i))
                    .copied()
                    .unwrap_or(false)
        };
        let mut asked = vec![false; count_nodes];
        asked
            .par_chunks_mut(wide.max(1))
            .enumerate()
            .for_each(|(iy, row)| {
                let iy = i64::try_from(iy).unwrap_or(0);
                for (ix, cell) in row.iter_mut().enumerate() {
                    let ix = i64::try_from(ix).unwrap_or(0);
                    *cell = (-1..=1).any(|dy| (-1..=1).any(|dx| is_inside(ix + dx, iy + dy)));
                }
            });

        if let Some(coarse) = coarse {
            // Only where the surface needs them (the sparse module).
            let drop_at = |at: DVec2, scratch: &mut Vec<u32>| sample(at.x, at.y, scratch);
            let inside_area = |at: DVec2| area.contains(at);
            let walls = walls.map(|(bottom, close, cross)| sparse::Walls {
                levels: (bottom, pitch),
                origin,
                close,
                cross,
                drop_at: &drop_at,
                inside: &inside_area,
            });
            // Timed as the stage `drops`, as the drops at every node are,
            // its rounds within it (decision 0126).
            let drops = watch.timer().start("drops");
            let found = sparse::sampled(
                (nx, ny, pitch),
                (&inside, &asked),
                (coarse, walls, u64::from(max_nodes)),
                UNKNOWN,
                &watch.within("drops"),
                |ix, iy, scratch| {
                    let at = origin + DVec2::new(f64::from(ix), f64::from(iy)) * pitch;
                    sample(at.x, at.y, scratch)
                },
            )?;
            drops.end();
            let Some(found) = found else {
                return Ok(None);
            };
            let z = found.heights.iter().map(|&v| narrow(v)).collect();
            let grid = TriGrid::new(origin, pitch, nx, ny, z).ok_or_else(|| {
                StrategyError::Region("the field's grid could not be made".into())
            })?;
            let (triangles, plain) = found.triangles(&grid, &asked);
            let counts = found.counts.clone();
            let moves = found.moves;
            return Ok(Some((
                Self {
                    grid,
                    heights: found.heights,
                    inside,
                    asked,
                    coarsened,
                    counted: counts.sampled,
                },
                found.classes,
                Some((triangles, plain, counts, moves)),
            )));
        }

        // The height and class at each, row by row in parallel: timed as
        // the stage `drops`, each row a piece of it (decision 0126).
        let drops = watch.timer().start("drops");
        let mut heights = vec![f64::NAN; count_nodes];
        let mut class = vec![UNKNOWN; count_nodes];
        let rows = 1.0 / f64::from(ny.max(1));
        heights
            .par_chunks_mut(wide.max(1))
            .zip(class.par_chunks_mut(wide.max(1)))
            .enumerate()
            .for_each_init(Vec::new, |scratch, (iy, (row, classes))| {
                if watch.stopped() {
                    return;
                }
                watch.add(rows);
                let y = origin.y + f64::from(u32::try_from(iy).unwrap_or(0)) * pitch;
                drops.busy(|| {
                    for (ix, (cell, k)) in row.iter_mut().zip(classes.iter_mut()).enumerate() {
                        if !asked.get(iy * wide + ix).copied().unwrap_or(false) {
                            continue;
                        }
                        let x = origin.x + f64::from(u32::try_from(ix).unwrap_or(0)) * pitch;
                        match sample(x, y, scratch) {
                            Some((v, c)) => {
                                *cell = v;
                                *k = c;
                            }
                            None => *k = OFF_PART,
                        }
                    }
                });
            });
        drops.end();
        watch.check()?;
        let z = heights.iter().map(|&v| narrow(v)).collect();
        // A node not beside the area was given no height, so takes no part.
        let grid = TriGrid::new(origin, pitch, nx, ny, z)
            .ok_or_else(|| StrategyError::Region("the field's grid could not be made".into()))?;
        Ok(Some((
            Self {
                grid,
                heights,
                inside,
                asked,
                coarsened,
                counted: total,
            },
            class,
            None,
        )))
    }

    /// Whether each node was asked its height: inside the area or beside it.
    pub(crate) fn asked(&self) -> &[bool] {
        &self.asked
    }

    /// The cells where the tool leaves the part, each by its corners: a corner
    /// the tool has a height at, and one it was asked for and has none, since
    /// nothing is under the tool there. Past it the tool would fall.
    pub(crate) fn leaving_part(&self) -> Vec<[u32; 4]> {
        let grid = &self.grid;
        let (nx, ny) = (grid.nx(), grid.ny());
        let off = |n: u32| {
            index(u64::from(n))
                .and_then(|i| self.asked.get(i))
                .copied()
                .unwrap_or(false)
                && !grid.defined(n)
        };
        (0..ny.saturating_sub(1))
            .into_par_iter()
            .flat_map_iter(|iy| {
                (0..nx.saturating_sub(1)).filter_map(move |ix| {
                    let corners = [
                        grid.node(ix, iy)?,
                        grid.node(ix + 1, iy)?,
                        grid.node(ix + 1, iy + 1)?,
                        grid.node(ix, iy + 1)?,
                    ];
                    let on = corners.iter().any(|&n| grid.defined(n));
                    (on && corners.iter().any(|&n| off(n))).then_some(corners)
                })
            })
            .collect()
    }

    /// The nodes of the cells that the box from `min` to `max` touches, seen
    /// from above: row by row, so in order.
    pub(crate) fn nodes_near(&self, min: DVec2, max: DVec2) -> impl Iterator<Item = u32> + '_ {
        let grid = &self.grid;
        let (origin, pitch) = (grid.origin(), grid.pitch());
        let x0 = count(((min.x - origin.x) / pitch).floor().max(0.0)).unwrap_or(0);
        let y0 = count(((min.y - origin.y) / pitch).floor().max(0.0)).unwrap_or(0);
        let x1 = count(((max.x - origin.x) / pitch).ceil())
            .unwrap_or(0)
            .min(grid.nx() - 1);
        let y1 = count(((max.y - origin.y) / pitch).ceil())
            .unwrap_or(0)
            .min(grid.ny() - 1);
        (y0..=y1).flat_map(move |iy| (x0..=x1).filter_map(move |ix| grid.node(ix, iy)))
    }

    /// Each node within a cell's diagonal of `area`'s boundary, with a height, in
    /// order: how far it is from the boundary, seen from above, and the nearest
    /// point of the boundary to it.
    pub(crate) fn boundary_feet(&self, area: &Region) -> Vec<(u32, f64, DVec2)> {
        let grid = &self.grid;
        let pitch = grid.pitch();
        let reach = std::f64::consts::SQRT_2 * pitch + 1e-9;
        let segments: Vec<(DVec2, DVec2)> = area
            .rings()
            .iter()
            .flat_map(|r| {
                let p = r.points();
                p.iter()
                    .copied()
                    .zip(p.iter().copied().cycle().skip(1))
                    .take(p.len())
            })
            .collect();
        let mut near: Vec<(u32, f64, DVec2)> = segments
            .par_iter()
            .flat_map_iter(|&(a, b)| {
                let (min, max) = (
                    a.min(b) - DVec2::splat(1.5 * pitch),
                    a.max(b) + DVec2::splat(1.5 * pitch),
                );
                self.nodes_near(min, max).filter_map(move |n| {
                    let p = grid.xy(n).filter(|_| grid.defined(n))?;
                    let foot =
                        closest_point_on_segment(p.extend(0.0), a.extend(0.0), b.extend(0.0))
                            .truncate();
                    let flat = p.distance(foot);
                    (flat <= reach).then_some((n, flat, foot))
                })
            })
            .collect();
        // Each node's nearest point of the boundary: of those as near, the one
        // found first.
        near.par_sort_by_key(|&(n, ..)| n);
        near.dedup_by(|later, kept| {
            if later.0 != kept.0 {
                return false;
            }
            if later.1 < kept.1 {
                *kept = *later;
            }
            true
        });
        near
    }
}

/// A whole, non-negative count that fits a `u32`.
pub(crate) fn count(v: f64) -> Option<u32> {
    // Checked in range first, so the narrowing is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (v.is_finite() && (0.0..=f64::from(u32::MAX)).contains(&v)).then_some(v as u32)
}

/// `n` as an index.
fn index(n: u64) -> Option<usize> {
    usize::try_from(n).ok()
}
