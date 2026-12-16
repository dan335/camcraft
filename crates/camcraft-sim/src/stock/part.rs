//! The part a program is meant to leave, sampled on the stock's grid, which the
//! material is judged against.

use camcraft_geom::heightmap::{HeightMap, HeightMapError, cell_index, narrow};
use camcraft_geom::mesh::TriMesh;
use glam::{DVec2, DVec3, dvec2};
use rayon::prelude::*;

use super::{CellRect, StockError};

/// The part's own upper surface, sampled per column.
///
/// Not a cutter-location surface: this is the shape the program is supposed to
/// leave behind, which is what a gouge is measured against.
///
/// # Gouges beside walls
///
/// A column's height alone cannot judge material beside a vertical wall. The
/// meshed part and the cut differ sideways by up to the tolerance (a hole meshed
/// as a polygon inside its circle, a cell straddling a wall), and sideways beside
/// a wall is the wall's whole height down. So a surface given a reach
/// ([`PartSurface::reaching`]) judges material against the lowest the part comes
/// within that distance across: material is gouged only when it is below that by
/// more than the budget, which holds the tolerance in every direction rather than
/// only downwards. A real gouge into a wall, deeper than that distance, is still
/// below the wall's foot and still found. The lowest nearby is looked for only
/// where material is already that far below the column's own height, which is
/// rare, so it is not kept for every column.
///
/// Leftover is judged across too, within the same reach, the other way up: a
/// cell straddling the top of a steep wall holds the height of the wall's top,
/// though the material in it is less than a cell wide, while its own height is
/// a point down the wall's face. Beside a wall, where the part within the reach
/// stands more than the leftover limit above the column, material is measured
/// above the highest the part comes there; elsewhere above the column itself.
/// Material standing above the wall's top, or wider than the reach beside it,
/// is still found.
#[derive(Debug, Clone)]
pub struct PartSurface {
    /// The part's window of the grid: its heights, unset where there is none.
    field: HeightMap,
    /// The window's first cell, in the grid.
    at: (u32, u32),
    /// The grid it is judged on: its first cell, pitch, columns and rows.
    grid: Grid,
    /// Offsets, in cells, to every cell within the reach across.
    disc: Vec<(i64, i64)>,
}

impl PartSurface {
    /// Rasterise the top surface of a mesh over `[min, max]`.
    pub fn from_mesh(
        mesh: &TriMesh,
        min: DVec2,
        max: DVec2,
        pitch: f64,
    ) -> Result<Self, StockError> {
        // The grid it is judged on, the stock's: as `HeightMap::covering` lays one
        // out, but not allocated, since the part may cover little of it.
        if !pitch.is_finite() || pitch <= 0.0 {
            return Err(HeightMapError::BadPitch(pitch).into());
        }
        let (nx, ny) = HeightMap::covering_size(min, max, pitch);
        let grid = (min, pitch, nx, ny);
        let window = window(mesh, grid);
        let mut field = HeightMap::filled(
            min + dvec2(f64::from(window.x0) * pitch, f64::from(window.y0) * pitch),
            pitch,
            window.width(),
            window.height(),
            f64::NAN,
        )?;
        let rows = rows_of(mesh, grid, window);
        rasterise(&mut field, mesh, &rows, grid, window);
        Ok(Self {
            field,
            at: (window.x0, window.y0),
            grid,
            disc: Vec::new(),
        })
    }

    /// The part's top in cell `(ix, iy)` of the grid it was laid on, as it
    /// was rasterised, or `None` where the part is absent: no blend of its
    /// neighbours, which [`PartSurface::height_at`] refuses where one is
    /// absent.
    pub fn top_at(&self, ix: u32, iy: u32) -> Option<f64> {
        let (x0, y0) = self.at;
        self.field.get(ix.checked_sub(x0)?, iy.checked_sub(y0)?)
    }

    /// The pitch of the grid it is judged on, and its columns and rows.
    pub(super) fn grid_size(&self) -> (f64, u32, u32) {
        let (_, pitch, nx, ny) = self.grid;
        (pitch, nx, ny)
    }

    /// Its window of the grid: the first cell's column and row, and how
    /// many columns and rows.
    pub(super) fn window_cells(&self) -> (u32, u32, u32, u32) {
        (self.at.0, self.at.1, self.field.nx(), self.field.ny())
    }

    /// Whether the part covers cell `(wx, wy)` of its window, as rasterised.
    pub(super) fn covers(&self, wx: u32, wy: u32) -> bool {
        self.field.get(wx, wy).is_some()
    }

    /// Height of the part at a column, or `None` where the part is absent.
    pub fn height_at(&self, x: f64, y: f64) -> Option<f64> {
        self.field.sample(x, y)
    }

    /// Judge gouges allowing `reach` across as well as down: see the type's docs.
    #[must_use]
    pub fn reaching(mut self, reach: f64) -> Self {
        let cells = if reach.is_finite() && reach > 0.0 {
            reach / self.field.pitch()
        } else {
            0.0
        };
        self.disc = disc(cells);
        self
    }

    /// The part as an operation that cuts `radial` past its walls and `axial`
    /// below its floors means to leave it, in the cells of the grid it is judged
    /// on that `cut` says it cut: each the lowest the part comes within `radial`
    /// of it, less `axial`, and no part at all where that reaches past the
    /// part's edge. Negative stock to leave, as asked, is then no gouge, and
    /// only where the operation that asked for it cut.
    ///
    /// Parallel over rows, each reading only the part as it was and writing only
    /// its own cells, so the result does not depend on thread count.
    #[must_use]
    pub fn cut_past(
        mut self,
        radial: f64,
        axial: f64,
        cut: impl Fn(u32, u32) -> bool + Sync,
    ) -> Self {
        let disc = disc(radial.max(0.0) / self.field.pitch());
        let (nx, ny) = (self.field.nx(), self.field.ny());
        let mut out = self.field.data().to_vec();
        out.par_chunks_mut(nx as usize)
            .zip(0..ny)
            .for_each(|(row, wy)| {
                for (wx, slot) in (0..nx).zip(row) {
                    let (gx, gy) = (wx + self.at.0, wy + self.at.1);
                    if self.field.get(wx, wy).is_none() || !cut(gx, gy) {
                        continue;
                    }
                    let low = disc.iter().try_fold(f64::INFINITY, |low, &(dx, dy)| {
                        self.at_cell(i64::from(gx) + dx, i64::from(gy) + dy)
                            .map(|v| low.min(v))
                    });
                    *slot = low.map_or(f32::NAN, |l| narrow(l - axial.max(0.0)));
                }
            });
        self.field.data_mut().copy_from_slice(&out);
        self
    }

    /// The part as an operation that cuts into it on purpose, to `meant`,
    /// means to leave it, in the cells of the grid it is judged on that `cut`
    /// says it cut: each no higher than `meant` says the part is to be at its
    /// position, where it says. What `meant` says is cut is then no gouge,
    /// and nothing else: not deeper than it says, not where it says nothing,
    /// and not where the operation did not cut. A chamfer cut into a sharp
    /// edge is one such cut.
    ///
    /// Parallel over rows, each writing only its own cells, so the result
    /// does not depend on thread count.
    #[must_use]
    pub fn lowered(
        mut self,
        meant: impl Fn(DVec2) -> Option<f64> + Sync,
        cut: impl Fn(u32, u32) -> bool + Sync,
    ) -> Self {
        let (nx, ny, at, origin, pitch) = (
            self.field.nx(),
            self.field.ny(),
            self.at,
            self.field.origin(),
            self.field.pitch(),
        );
        self.field
            .data_mut()
            .par_chunks_mut(nx as usize)
            .zip(0..ny)
            .for_each(|(row, wy)| {
                for (wx, slot) in (0..nx).zip(row) {
                    if slot.is_nan() || !cut(wx + at.0, wy + at.1) {
                        continue;
                    }
                    let p = origin + dvec2(f64::from(wx) * pitch, f64::from(wy) * pitch);
                    if let Some(z) = meant(p) {
                        let z = narrow(z);
                        if z < *slot {
                            *slot = z;
                        }
                    }
                }
            });
        self
    }

    /// The part's height at cell `(ix, iy)` of the grid it is judged on, if it
    /// has one there.
    pub(super) fn at_cell(&self, ix: i64, iy: i64) -> Option<f64> {
        let (x, y) = (ix - i64::from(self.at.0), iy - i64::from(self.at.1));
        self.field
            .get(u32::try_from(x).ok()?, u32::try_from(y).ok()?)
    }

    /// The lowest the part comes within the reach of cell `(ix, iy)`, no higher
    /// than `own`: minus infinity beside a column with no part, or past the grid's
    /// edge, where there is no part either.
    fn floor_at(&self, ix: i64, iy: i64, own: f64) -> f64 {
        let mut low = own;
        for &(dx, dy) in &self.disc {
            match self.at_cell(ix + dx, iy + dy) {
                Some(v) => low = low.min(v),
                None => return f64::NEG_INFINITY,
            }
        }
        low
    }

    /// The highest the part comes within the reach of cell `(ix, iy)`, no
    /// lower than `own`. A cell with no part, or past the grid's edge, has
    /// nothing to stand material against, and is passed over.
    fn ceiling_at(&self, ix: i64, iy: i64, own: f64) -> f64 {
        self.disc
            .iter()
            .filter_map(|&(dx, dy)| self.at_cell(ix + dx, iy + dy))
            .fold(own, f64::max)
    }

    /// The height material over cell `(ix, iy)`, whose own part height is
    /// `own`, is measured above for leftover, `stock` high, by a `limit`:
    /// its own height, but beside a wall, where the part within the reach
    /// stands more than the limit above it, the highest the part comes there.
    /// A column's height cannot tell material a cell's width beside a wall
    /// from material standing that high above the column, as it cannot tell a
    /// hair past a wall from a gouge; elsewhere, on a flat or a slope that
    /// rises less than the limit within the reach, the column's own height
    /// judges it, as it always did. Looked for only where the material is
    /// more than the limit above its own column, which is all leftover could
    /// be.
    fn leftover_from(&self, cell: Option<(i64, i64)>, own: f64, stock: f64, limit: f64) -> f64 {
        if stock - own <= limit {
            return own;
        }
        let ceiling = cell.map_or(own, |(x, y)| self.ceiling_at(x, y, own));
        if ceiling - own > limit { ceiling } else { own }
    }

    /// The grid's cell nearest `(x, y)`.
    fn nearest(&self, x: f64, y: f64) -> Option<(i64, i64)> {
        let (o, pitch, _, _) = self.grid;
        let (fx, fy) = (((x - o.x) / pitch).round(), ((y - o.y) / pitch).round());
        if !(fx.is_finite() && fy.is_finite()) || fx.abs() > 1.0e15 || fy.abs() > 1.0e15 {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        let cell = (fx as i64, fy as i64);
        Some(cell)
    }

    /// The lowest the part comes near `(x, y)`, within the reach it was given
    /// ([`PartSurface::reaching`]), or its own height if it was given none. Minus
    /// infinity beside a column with no part; `None` where there is no part.
    #[cfg(test)]
    pub(crate) fn floor_near(&self, x: f64, y: f64) -> Option<f64> {
        let own = self.height_at(x, y)?;
        Some(match self.nearest(x, y) {
            Some((ix, iy)) => self.floor_at(ix, iy, own),
            None => own,
        })
    }

    /// The position of cell `(ix, iy)` of the grid the part is judged on, worked
    /// out as the grid works it out.
    #[cfg(test)]
    pub(crate) fn position(&self, ix: u32, iy: u32) -> DVec2 {
        let (o, pitch, _, _) = self.grid;
        o + dvec2(f64::from(ix) * pitch, f64::from(iy) * pitch)
    }

    /// Whether this surface is judged on exactly the cells of `field`, so a
    /// column can be read by its index rather than by position.
    fn on_grid_of(&self, field: &HeightMap) -> bool {
        let (o, pitch, nx, ny) = self.grid;
        nx == field.nx()
            && ny == field.ny()
            && pitch.to_bits() == field.pitch().to_bits()
            && o == field.origin()
    }

    /// How to judge material standing on a cell of `field` against the part,
    /// leftover being what stands more than `limit` above it: a function of the
    /// cell, its position and the material's height there, and the budget,
    /// giving the height the material is measured above for leftover and how
    /// far it is below the part, or `None` where there is no part. Both look
    /// across as well as down, within the same reach: below, from the lowest
    /// the part comes nearby, where that could matter; above, from the highest
    /// it comes nearby beside a wall ([`PartSurface::leftover_from`]).
    /// Everything that judges material finds the part this way, so they agree
    /// cell for cell.
    pub fn lookup<'a>(
        &'a self,
        field: &HeightMap,
        limit: f64,
    ) -> impl Fn(u32, u32, DVec2, f64, f64) -> Option<(f64, f64)> + 'a {
        let same = self.on_grid_of(field);
        move |ix, iy, p, stock, budget| {
            let (own, cell) = if same {
                let cell = (i64::from(ix), i64::from(iy));
                (self.at_cell(cell.0, cell.1)?, Some(cell))
            } else {
                (self.height_at(p.x, p.y)?, self.nearest(p.x, p.y))
            };
            let top = self.leftover_from(cell, own, stock, limit);
            let under = own - stock;
            // The lowest nearby is no higher than the column itself, so it only
            // matters where the material is already too deep below the column.
            if under <= budget {
                return Some((top, under));
            }
            let floor = cell.map_or(own, |(x, y)| self.floor_at(x, y, own));
            Some((top, floor - stock))
        }
    }
}

/// Offsets, in cells, to every cell within `cells` across, out to 64 at most.
///
/// Rounded up, so a cell whose distance is within the test's hair of `cells` is
/// in, even where `cells` falls a rounding error short of a whole number (a
/// reach of 0.3 at a pitch of 0.05 is 5.999999999999999 cells).
fn disc(cells: f64) -> Vec<(i64, i64)> {
    #[allow(clippy::cast_possible_truncation)]
    let k = cells.ceil().min(64.0) as i64;
    (-k..=k)
        .flat_map(|dy| (-k..=k).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| {
            #[allow(clippy::cast_precision_loss)]
            let d2 = (dx * dx + dy * dy) as f64;
            d2 <= cells * cells + 1.0e-9
        })
        .collect()
}

/// How much wider than a triangle the part is looked for: a hair, so a column
/// its edge passes through is not missed.
const SLACK: f64 = 1.0e-6;

/// The grid a part is judged on: its first cell, pitch, columns and rows.
type Grid = (DVec2, f64, u32, u32);

/// The cells of `grid` the part's footprint reaches: its window, a hair wider than
/// the triangles. Past the window there is no part.
fn window(mesh: &TriMesh, (origin, pitch, nx, ny): Grid) -> CellRect {
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for i in 0..mesh.len() {
        if let Some(t) = mesh.triangle(i) {
            for p in t {
                lo = lo.min(p.truncate());
                hi = hi.max(p.truncate());
            }
        }
    }
    if !(lo.x <= hi.x && lo.y <= hi.y) {
        return CellRect::cell(0, 0);
    }
    // A column of the grid for an offset `v` from its first cell.
    let index = |v: f64, n: u32, round: fn(f64) -> f64| cell_index(round(v / pitch), n);
    CellRect {
        x0: index(lo.x - SLACK - origin.x, nx, f64::floor),
        x1: index(hi.x + SLACK - origin.x, nx, f64::ceil),
        y0: index(lo.y - SLACK - origin.y, ny, f64::floor),
        y1: index(hi.y + SLACK - origin.y, ny, f64::ceil),
    }
}

/// Each of the window's rows' triangles: those whose extent in Y reaches it.
fn rows_of(mesh: &TriMesh, (origin, pitch, _, _): Grid, window: CellRect) -> Vec<Vec<usize>> {
    let (y0, y1) = (window.y0, window.y1);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); window.height() as usize];
    for i in 0..mesh.len() {
        let Some(t) = mesh.triangle(i) else { continue };
        let lo = t[0].y.min(t[1].y).min(t[2].y) - SLACK;
        let hi = t[0].y.max(t[1].y).max(t[2].y) + SLACK;
        let first = ((lo - origin.y) / pitch).ceil().max(f64::from(y0));
        let last = ((hi - origin.y) / pitch).floor().min(f64::from(y1));
        if !(first.is_finite() && last.is_finite()) || first > last {
            continue;
        }
        // Clamped into the window, so the narrowing is exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (first, last) = ((first as u32 - y0) as usize, (last as u32 - y0) as usize);
        for row in rows.get_mut(first..=last).into_iter().flatten() {
            row.push(i);
        }
    }
    rows
}

/// Set each column of `field`, the window of the grid, to the highest of the
/// triangles covering it, `rows` being each row's triangles, each column at the
/// grid's own position for it.
///
/// Parallel over rows, each writing only its own slice, so the result does not
/// depend on thread count; and the maximum does not depend on the order it is
/// taken.
fn rasterise(
    field: &mut HeightMap,
    mesh: &TriMesh,
    rows: &[Vec<usize>],
    (origin, pitch, _, _): Grid,
    window: CellRect,
) {
    let CellRect { x0, y0, x1, y1 } = window;
    field
        .data_mut()
        .par_chunks_mut(window.width() as usize)
        .zip(rows.par_iter())
        .zip(y0..y1 + 1)
        .for_each(|((row, tris), iy)| {
            let y = origin.y + f64::from(iy) * pitch;
            for &i in tris {
                let Some(t) = mesh.triangle(i) else { continue };
                let lo = t[0].x.min(t[1].x).min(t[2].x) - SLACK;
                let hi = t[0].x.max(t[1].x).max(t[2].x) + SLACK;
                let first = ((lo - origin.x) / pitch).ceil().max(f64::from(x0));
                let last = ((hi - origin.x) / pitch).floor().min(f64::from(x1));
                if !(first.is_finite() && last.is_finite()) || first > last {
                    continue;
                }
                // Clamped into the window, so the narrowing is exact.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (first, last) = (first as u32, last as u32);
                for ix in first..=last {
                    let x = origin.x + f64::from(ix) * pitch;
                    let (Some(z), Some(cell)) =
                        (triangle_height(&t, x, y), row.get_mut((ix - x0) as usize))
                    else {
                        continue;
                    };
                    let z = narrow(z);
                    if cell.is_nan() || z > *cell {
                        *cell = z;
                    }
                }
            }
        });
}

/// Highest point of the mesh directly above `(x, y)`, by looking at every
/// triangle: what [`PartSurface::from_mesh`] must agree with.
#[cfg(test)]
pub(super) fn column_height(mesh: &TriMesh, x: f64, y: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for i in 0..mesh.len() {
        let Some(t) = mesh.triangle(i) else { continue };
        if let Some(z) = triangle_height(&t, x, y) {
            best = Some(match best {
                Some(b) if b >= z => b,
                _ => z,
            });
        }
    }
    best
}

/// Height of a triangle above `(x, y)`, or `None` if it does not cover the column.
fn triangle_height(t: &[DVec3; 3], x: f64, y: f64) -> Option<f64> {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac) = (b - a, c - a);
    let det = ab.x * ac.y - ab.y * ac.x;
    if det.abs() < 1.0e-18 {
        // Vertical or degenerate: contributes no column height of its own, and its
        // edges belong to the neighbouring faces.
        return None;
    }
    let (px, py) = (x - a.x, y - a.y);
    let u = (px * ac.y - py * ac.x) / det;
    let v = (ab.x * py - ab.y * px) / det;
    const E: f64 = 1.0e-9;
    if u >= -E && v >= -E && u + v <= 1.0 + E {
        Some(a.z + ab.z * u + ac.z * v)
    } else {
        None
    }
}
