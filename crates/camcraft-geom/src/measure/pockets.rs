//! Pockets: places walled in on every side, seen from above.
//!
//! The model's height seen from above, on a grid, is filled as rain fills
//! ground: from the grid's edge and from every column with nothing of the
//! model in it inwards, lowest first, each column rising to the higher of its
//! own height and the level it was reached at (priority-flood depression
//! filling, Barnes, Lehman and Mulla, 2014). A column the water stands over
//! is in a pocket; how deep it stands is the pocket's depth there, below the
//! lowest point of its rim. A place open at a side drains there and is no
//! pocket; nor is a hole through the model, whose columns hold nothing.
//!
//! A pocket's width is that of the widest circle that fits in it, seen from
//! above, at half its depth: from the distance of each column to the nearest
//! outside it (the exact squared distance transform of Felzenszwalb and
//! Huttenlocher, 2012).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{DVec2, DVec3};

use super::Frame;

/// About the most columns a grid has.
const MOST_COLUMNS: f64 = 1_000_000.0;

/// Water shallower than this, in millimetres, is no pocket.
const SHALLOWEST: f64 = 0.1;

/// Columns covered by less water than this are not in a pocket.
const WET: f64 = 0.01;

/// A pocket.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pocket {
    /// How deep it is below the lowest point of its rim, in millimetres.
    pub depth: f64,
    /// The widest circle that fits in it at half its depth, seen from above,
    /// in millimetres.
    pub width: f64,
    /// Its deepest point.
    pub at: DVec3,
    /// The lowest point of its rim, where it would overflow.
    pub rim: DVec3,
}

/// What the grid found.
pub struct Found {
    /// The deepest pocket, in the frame.
    pub deepest: Option<Pocket>,
    /// Every pocket, deepest first, in the frame.
    pub all: Vec<Pocket>,
    /// How many there are.
    pub count: u32,
    /// How far the lowest column is below the highest.
    pub below_top: f64,
    /// The pitch the grid was made at.
    pub pitch: f64,
    grid: Grid,
}

impl Found {
    /// Whether the column at `p`, in the frame, holds nothing of the model.
    pub fn empty_at(&self, p: DVec3) -> bool {
        self.grid
            .cell(p.truncate())
            .is_some_and(|i| self.grid.height(i) == f64::NEG_INFINITY)
    }
}

/// The model's height on a grid: [`f64::NEG_INFINITY`] where nothing.
struct Grid {
    origin: DVec2,
    pitch: f64,
    nx: usize,
    ny: usize,
    height: Vec<f64>,
}

impl Grid {
    fn at(&self, i: usize) -> DVec2 {
        #[allow(clippy::cast_precision_loss)]
        let (x, y) = ((i % self.nx) as f64, (i / self.nx) as f64);
        self.origin + DVec2::new(x, y) * self.pitch
    }

    /// The model's height at column `i`; nothing outside the grid.
    fn height(&self, i: usize) -> f64 {
        self.height.get(i).copied().unwrap_or(f64::NEG_INFINITY)
    }

    fn cell(&self, p: DVec2) -> Option<usize> {
        let q = ((p - self.origin) / self.pitch).round();
        #[allow(clippy::cast_possible_truncation)]
        let (x, y) = (q.x as i64, q.y as i64);
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.nx && y < self.ny).then(|| y * self.nx + x)
    }

    fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = (i % self.nx, i / self.nx);
        (-1isize..=1).flat_map(move |dy| {
            (-1isize..=1).filter_map(move |dx| {
                if dx == 0 && dy == 0 {
                    return None;
                }
                let (nx, ny) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
                (nx < self.nx && ny < self.ny).then(|| ny * self.nx + nx)
            })
        })
    }
}

/// The model in `frame` seen from above on a grid of `pitch`.
fn grid(frame: &Frame, pitch: f64) -> Option<Grid> {
    let bounds = frame.mesh.bounds()?;
    // No finer than a million columns or so: a large part is seen coarser.
    let area = bounds.extent().x * bounds.extent().y;
    let pitch = pitch.max((area / MOST_COLUMNS).sqrt());
    let origin = bounds.min.truncate() - DVec2::splat(pitch);
    let extent = bounds.extent().truncate();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (nx, ny) = (
        (extent.x / pitch).ceil() as usize + 3,
        (extent.y / pitch).ceil() as usize + 3,
    );
    if nx.checked_mul(ny)? > 1 << 26 {
        return None;
    }
    let mut height = vec![f64::NEG_INFINITY; nx * ny];
    for t in 0..frame.mesh.len() {
        let Some([a, b, c]) = frame.mesh.triangle(t) else {
            continue;
        };
        let det = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if det.abs() < 1e-18 {
            continue;
        }
        let lo = a.truncate().min(b.truncate()).min(c.truncate());
        let hi = a.truncate().max(b.truncate()).max(c.truncate());
        let first = ((lo - origin) / pitch).ceil().max(DVec2::ZERO);
        let last = ((hi - origin) / pitch).floor();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x0, y0, x1, y1) = (
            first.x as usize,
            first.y as usize,
            (last.x as usize).min(nx - 1),
            (last.y as usize).min(ny - 1),
        );
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                #[allow(clippy::cast_precision_loss)]
                let p = origin + DVec2::new(ix as f64, iy as f64) * pitch;
                // Barycentric, with a sliver of slack so a column on a shared
                // side is not missed by both.
                let u = ((b.x - p.x) * (c.y - p.y) - (b.y - p.y) * (c.x - p.x)) / det;
                let v = ((c.x - p.x) * (a.y - p.y) - (c.y - p.y) * (a.x - p.x)) / det;
                let w = 1.0 - u - v;
                let slack = -1e-9;
                if u < slack || v < slack || w < slack {
                    continue;
                }
                let z = u * a.z + v * b.z + w * c.z;
                if let Some(cell) = height.get_mut(iy * nx + ix)
                    && z > *cell
                {
                    *cell = z;
                }
            }
        }
    }
    Some(Grid {
        origin,
        pitch,
        nx,
        ny,
        height,
    })
}

/// A height that orders totally, for the queue.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Level(f64);
impl Eq for Level {}
impl PartialOrd for Level {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Level {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The pockets of the model in `frame`, seen from above on a grid of
/// `pitch`.
pub fn pockets(frame: &Frame, pitch: f64) -> Option<Found> {
    let grid = grid(frame, pitch)?;
    let n = grid.height.len();
    // Filled from every column with nothing in it, the grid's edge among
    // them, lowest first; ties by column, so the order is fixed.
    let mut filled = grid.height.clone();
    let mut done: Vec<bool> = grid
        .height
        .iter()
        .map(|h| *h == f64::NEG_INFINITY)
        .collect();
    let mut queue: BinaryHeap<Reverse<(Level, usize)>> = done
        .iter()
        .enumerate()
        .filter(|&(_, d)| *d)
        .map(|(i, _)| Reverse((Level(f64::NEG_INFINITY), i)))
        .collect();
    while let Some(Reverse((Level(level), i))) = queue.pop() {
        for j in grid.neighbours(i) {
            let Some(d) = done.get_mut(j) else { continue };
            if *d {
                continue;
            }
            *d = true;
            let up = grid.height(j).max(level);
            if let Some(f) = filled.get_mut(j) {
                *f = up;
            }
            queue.push(Reverse((Level(up), j)));
        }
    }
    let depth: Vec<f64> = grid
        .height
        .iter()
        .zip(&filled)
        .map(|(&h, &f)| if h == f64::NEG_INFINITY { 0.0 } else { f - h })
        .collect();
    let depth_at = |i: usize| depth.get(i).copied().unwrap_or(0.0);
    let covered = grid.height.iter().copied().filter(|h| h.is_finite());
    let (low, high) = covered.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| {
        (l.min(z), h.max(z))
    });
    let below_top = if low.is_finite() { high - low } else { 0.0 };

    // Each pocket: the wet columns joined side by side or corner to corner.
    let mut seen = vec![false; n];
    let mut all = Vec::new();
    for start in 0..n {
        if seen.get(start).copied().unwrap_or(true) || depth_at(start) < WET {
            continue;
        }
        let mut cells = vec![start];
        if let Some(s) = seen.get_mut(start) {
            *s = true;
        }
        let mut k = 0;
        while let Some(&i) = cells.get(k) {
            k += 1;
            for j in grid.neighbours(i) {
                if let Some(s) = seen.get_mut(j)
                    && !*s
                    && depth_at(j) >= WET
                {
                    *s = true;
                    cells.push(j);
                }
            }
        }
        let deepest = cells
            .iter()
            .copied()
            .max_by(|&a, &b| depth_at(a).total_cmp(&depth_at(b)).then(b.cmp(&a)))
            .unwrap_or(start);
        let most = depth_at(deepest);
        if most < SHALLOWEST {
            continue;
        }
        cells.sort_unstable();
        let rim = cells
            .iter()
            .flat_map(|&i| grid.neighbours(i))
            .filter(|&j| depth_at(j) < WET && grid.height(j).is_finite())
            .min_by(|&a, &b| grid.height(a).total_cmp(&grid.height(b)).then(a.cmp(&b)));
        let level = filled.get(deepest).copied().unwrap_or(0.0);
        let rim = rim.map_or(grid.at(deepest).extend(level), |j| {
            grid.at(j).extend(grid.height(j))
        });
        let width = widest(&grid, &cells, |i| depth_at(i) >= most * 0.5);
        all.push(Pocket {
            depth: most,
            width,
            at: grid.at(deepest).extend(grid.height(deepest)),
            rim,
        });
    }
    all.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    let all: Vec<Pocket> = all
        .into_iter()
        .map(|p| Pocket {
            at: frame.back(p.at),
            rim: frame.back(p.rim),
            ..p
        })
        .collect();
    Some(Found {
        deepest: all.first().copied(),
        count: u32::try_from(all.len()).unwrap_or(u32::MAX),
        all,
        below_top,
        pitch: grid.pitch,
        grid,
    })
}

/// The diameter of the widest circle that fits among `cells` that are `in_`,
/// seen from above: twice the farthest any of them is from the nearest
/// column outside, less half a column at each side.
fn widest(grid: &Grid, cells: &[usize], in_: impl Fn(usize) -> bool) -> f64 {
    let inside: Vec<usize> = cells.iter().copied().filter(|&i| in_(i)).collect();
    if inside.is_empty() {
        return 0.0;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for &i in &inside {
        let (x, y) = (i % grid.nx, i / grid.nx);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    // A window one column wider every way, so its edge is outside.
    let (w, h) = (x1 - x0 + 3, y1 - y0 + 3);
    let big = 1e20;
    let mut f = vec![0.0; w * h];
    for &i in &inside {
        let (x, y) = (i % grid.nx - x0 + 1, i / grid.nx - y0 + 1);
        if let Some(v) = f.get_mut(y * w + x) {
            *v = big;
        }
    }
    // Squared distance, by columns then rows.
    let mut line = Vec::new();
    for x in 0..w {
        line.clear();
        line.extend(f.iter().skip(x).step_by(w).copied());
        let d = distance_1d(&line);
        for (v, out) in d.into_iter().zip(f.iter_mut().skip(x).step_by(w)) {
            *out = v;
        }
    }
    let most = f.chunks(w).flat_map(distance_1d).fold(0.0, f64::max);
    (2.0 * most.sqrt() - 1.0).max(0.0) * grid.pitch
}

/// The squared distance transform of `f` along one line: for each place, the
/// least of `f[q] + (place - q)²` (Felzenszwalb and Huttenlocher).
#[allow(clippy::cast_precision_loss)]
fn distance_1d(f: &[f64]) -> Vec<f64> {
    // The lower envelope of the parabolas `f[p] + (x - p)²`: each with its
    // place, its height and where it starts to be the lowest.
    let mut hull: Vec<(f64, f64, f64)> = Vec::with_capacity(f.len());
    for (q, &fq) in f.iter().enumerate() {
        let qf = q as f64;
        loop {
            let Some(&(p, fp, start)) = hull.last() else {
                hull.push((qf, fq, f64::NEG_INFINITY));
                break;
            };
            let s = ((fq + qf * qf) - (fp + p * p)) / (2.0 * qf - 2.0 * p);
            // The first starts at minus infinity, so this stops at it.
            if s <= start {
                hull.pop();
                continue;
            }
            hull.push((qf, fq, s));
            break;
        }
    }
    let mut k = 0;
    (0..f.len())
        .map(|q| {
            let qf = q as f64;
            while hull.get(k + 1).is_some_and(|next| next.2 < qf) {
                k += 1;
            }
            hull.get(k)
                .map_or(0.0, |&(p, fp, _)| (qf - p) * (qf - p) + fp)
        })
        .collect()
}
