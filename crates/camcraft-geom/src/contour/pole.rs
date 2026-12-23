//! The point deepest inside a region: furthest from every edge of it, its pole
//! of inaccessibility. The centre of the largest circle that fits.
//!
//! Found by searching square cells, best first, as Mapbox's polylabel does: a
//! cell whose centre is `d` inside can hold no point deeper than `d` plus half
//! its diagonal, so a cell that cannot beat the best found by more than the
//! precision asked for is never split. The distances are exact, to the edges
//! themselves, so nothing is offset and nothing rounded to ticks: the answer is
//! within the precision of the true deepest point's depth, whatever the shape.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::DVec2;

use super::{Contour, Region};
use crate::mesh::distance_to_segment;

/// The most cells searched, so a pathological shape asked for a tiny precision
/// cannot run away: the best found by then is given.
const MAX_CELLS: usize = 1 << 20;

/// The most cells the search starts from along the longer side of the bounds.
const SEED_ROWS: u32 = 1024;

/// [`SEED_ROWS`], to divide by.
const MOST_SEEDS: f64 = SEED_ROWS as f64;

/// A square cell: its centre, half its side, how far inside its centre is
/// (negative outside), and the most any point of it could be.
#[derive(Debug, Clone, Copy)]
struct Cell {
    centre: DVec2,
    half: f64,
    depth: f64,
    most: f64,
}

impl Cell {
    fn new(centre: DVec2, half: f64, edges: &Indexed) -> Self {
        let depth = edges.depth_at(centre);
        Self {
            centre,
            half,
            depth,
            most: depth + half * std::f64::consts::SQRT_2,
        }
    }
}

impl PartialEq for Cell {
    fn eq(&self, other: &Self) -> bool {
        self.most.total_cmp(&other.most) == Ordering::Equal
    }
}

impl Eq for Cell {}

impl PartialOrd for Cell {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cell {
    /// The cell that could hold the deepest point first.
    fn cmp(&self, other: &Self) -> Ordering {
        self.most.total_cmp(&other.most)
    }
}

impl Region {
    /// How far `p` is inside: the distance to the nearest edge of any ring,
    /// negative outside.
    pub fn depth_at(&self, p: DVec2) -> f64 {
        let nearest = self
            .rings
            .iter()
            .flat_map(Contour::edges)
            .map(|(a, b)| distance_to_segment(p, a, b))
            .fold(f64::INFINITY, f64::min);
        if self.contains(p) { nearest } else { -nearest }
    }

    /// The point deepest inside, and how deep it is: no shallower than the
    /// deepest point there is by more than `precision`, unless a shape so
    /// awkward it needs more than a million cells searched, when it is the
    /// deepest found by then. `None` for a region with no area, or a precision
    /// that is not a positive number.
    pub fn deepest_point(&self, precision: f64) -> Option<(DVec2, f64)> {
        if !(precision.is_finite() && precision > 0.0) {
            return None;
        }
        let (lo, hi) = self.bounds()?;
        let size = hi - lo;
        let side = size.x.min(size.y);
        // Not a number is no side either.
        if side.is_nan() || side <= 0.0 {
            return None;
        }
        // Square cells as wide as the bounds are narrow, to start: no more
        // than so many along the bounds, which a sliver would otherwise need
        // as many of as it is long for wide.
        let side = side.max(size.x.max(size.y) / MOST_SEEDS);
        let half = side / 2.0;
        let edges = Indexed::of(self);
        let mut queue = BinaryHeap::new();
        // Counted too, so bounds far from the origin, where a step is lost
        // to rounding, cannot run away either.
        let mut y = lo.y;
        for _ in 0..SEED_ROWS {
            if y >= hi.y {
                break;
            }
            let mut x = lo.x;
            for _ in 0..SEED_ROWS {
                if x >= hi.x {
                    break;
                }
                queue.push(Cell::new(DVec2::new(x + half, y + half), half, &edges));
                x += side;
            }
            y += side;
        }
        // A first guess: the middle of the bounds.
        let mut best = Cell::new((lo + hi) / 2.0, 0.0, &edges);
        let mut searched = queue.len();
        while let Some(cell) = queue.pop() {
            if cell.depth > best.depth {
                best = cell;
            }
            if cell.most - best.depth <= precision || searched >= MAX_CELLS {
                continue;
            }
            let h = cell.half / 2.0;
            for d in [
                DVec2::new(-h, -h),
                DVec2::new(h, -h),
                DVec2::new(-h, h),
                DVec2::new(h, h),
            ] {
                queue.push(Cell::new(cell.centre + d, h, &edges));
            }
            searched += 4;
        }
        (best.depth > 0.0).then_some((best.centre, best.depth))
    }
}

/// A region's edges, indexed for asking how far inside a point is: in square
/// cells, each holding the edges that cross it, so the nearest is found by
/// looking outwards from the point a ring of cells at a time; and in rows, each
/// holding the edges whose heights span it, so inside or out is counted from
/// those alone. The same answers as looking at every edge.
#[derive(Debug, Clone, Default)]
pub struct Indexed {
    edges: Vec<(DVec2, DVec2)>,
    lo: DVec2,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
    rows: Vec<Vec<u32>>,
}

impl Indexed {
    /// `region`'s edges, indexed.
    pub fn of(region: &Region) -> Self {
        Self::of_edges(region.rings.iter().flat_map(Contour::edges).collect())
    }

    /// Any `edges`, indexed: for the nearest of them to a point, as for a
    /// region's ([`Indexed::nearest_point`]); inside or out means nothing
    /// unless they close.
    pub fn of_edges(edges: Vec<(DVec2, DVec2)>) -> Self {
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        for &(a, b) in &edges {
            lo = lo.min(a).min(b);
            hi = hi.max(a).max(b);
        }
        if !(lo.is_finite() && hi.is_finite()) {
            (lo, hi) = (DVec2::ZERO, DVec2::ONE);
        }
        let size = (hi - lo).max(DVec2::splat(1e-9));
        // About two edges to a cell, and no more than 4096 cells across.
        #[allow(clippy::cast_precision_loss)]
        let n = edges.len().max(1) as f64;
        let cell = (size.x * size.y / n)
            .sqrt()
            .max(size.x.max(size.y) / 4096.0)
            * 1.5;
        let count = |l: f64| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let c = (l / cell).ceil().clamp(1.0, 4096.0) as usize;
            c
        };
        let (nx, ny) = (count(size.x), count(size.y));
        let mut cells = vec![Vec::new(); nx * ny];
        let mut rows = vec![Vec::new(); ny];
        let index = |v: f64, n: usize| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let i = (v / cell).floor().clamp(0.0, (n - 1) as f64) as usize;
            i
        };
        for (k, &(a, b)) in edges.iter().enumerate() {
            let Ok(k) = u32::try_from(k) else {
                break;
            };
            let (x0, x1) = (
                index(a.x.min(b.x) - lo.x, nx),
                index(a.x.max(b.x) - lo.x, nx),
            );
            let (y0, y1) = (
                index(a.y.min(b.y) - lo.y, ny),
                index(a.y.max(b.y) - lo.y, ny),
            );
            for y in y0..=y1 {
                if let Some(row) = rows.get_mut(y) {
                    row.push(k);
                }
                for x in x0..=x1 {
                    if let Some(c) = cells.get_mut(y * nx + x) {
                        c.push(k);
                    }
                }
            }
        }
        Self {
            edges,
            lo,
            cell,
            nx,
            ny,
            cells,
            rows,
        }
    }

    /// Each edge with a part in the box `lo`-`hi`, once, by `each`: those in
    /// the cells the box covers, which hold every edge crossing them.
    pub fn edges_in(&self, lo: DVec2, hi: DVec2, each: &mut dyn FnMut(DVec2, DVec2)) {
        let span = |v: f64, n: usize| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let i = (v / self.cell).floor().clamp(0.0, (n - 1) as f64) as usize;
            i
        };
        if hi.x < self.lo.x || hi.y < self.lo.y || self.nx == 0 || self.ny == 0 {
            return;
        }
        let (x0, x1) = (
            span(lo.x - self.lo.x, self.nx),
            span(hi.x - self.lo.x, self.nx),
        );
        let (y0, y1) = (
            span(lo.y - self.lo.y, self.ny),
            span(hi.y - self.lo.y, self.ny),
        );
        thread_local! {
            static SEEN: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let mut gather = |seen: &mut Vec<u32>| {
            seen.clear();
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if let Some(c) = self.cells.get(y * self.nx + x) {
                        seen.extend_from_slice(c);
                    }
                }
            }
            seen.sort_unstable();
            seen.dedup();
            for &k in seen.iter() {
                if let Some(&(a, b)) = self.edges.get(k as usize) {
                    each(a, b);
                }
            }
        };
        SEEN.with(|s| match s.try_borrow_mut() {
            Ok(mut seen) => gather(&mut seen),
            Err(_) => gather(&mut Vec::new()),
        });
    }

    /// Whether the whole segment `a`-`b` lies inside, as
    /// [`Region::contains_segment`] says: both ends inside, and no edge near it
    /// crossing it.
    pub fn contains_segment(&self, a: DVec2, b: DVec2) -> bool {
        if !self.contains(a) || !self.contains(b) {
            return false;
        }
        let (lo, hi) = (a.min(b), a.max(b));
        let cross = |o: DVec2, p: DVec2, q: DVec2| (p - o).perp_dot(q - o);
        let mut clear = true;
        self.edges_in(lo, hi, &mut |c, d| {
            if !clear || c.max(d).cmplt(lo).any() || c.min(d).cmpgt(hi).any() {
                return;
            }
            let (d1, d2) = (cross(a, b, c), cross(a, b, d));
            let (d3, d4) = (cross(c, d, a), cross(c, d, b));
            if (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0) {
                clear = false;
            }
        });
        clear
    }

    /// How far `p` is inside, as [`Region::depth_at`] says.
    pub fn depth_at(&self, p: DVec2) -> f64 {
        let nearest = self.nearest(p);
        if self.contains(p) { nearest } else { -nearest }
    }

    /// Whether `p` is inside, by the even-odd rule, as [`Region::contains`]
    /// counts it: from the edges spanning its row, the only ones a line
    /// across from it can cross.
    ///
    /// The row is worked out as an edge's are, so it is one the edge is in, a
    /// rounding under the top of them all included, where it comes out past the
    /// last.
    pub fn contains(&self, p: DVec2) -> bool {
        let t = (p.y - self.lo.y) / self.cell;
        if t.is_nan() || t < 0.0 {
            return false;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = (t.floor() as usize).min(self.rows.len().saturating_sub(1));
        let Some(row) = self.rows.get(at) else {
            return false;
        };
        let mut inside = false;
        for &k in row {
            let Some(&(a, b)) = self.edges.get(k as usize) else {
                continue;
            };
            if (a.y > p.y) != (b.y > p.y) {
                let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if p.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// How far `p` is from the nearest edge.
    fn nearest(&self, p: DVec2) -> f64 {
        self.nearest_with(p).0
    }

    /// The point of the edges nearest `p`. `None` with no edges.
    pub fn nearest_point(&self, p: DVec2) -> Option<DVec2> {
        self.nearest_with(p).1
    }

    /// How far `p` is from the nearest edge, and the point of it nearest: the
    /// cells round it a ring at a time, until no edge in a further ring could
    /// be nearer.
    fn nearest_with(&self, p: DVec2) -> (f64, Option<DVec2>) {
        let (nx, ny) = (
            i64::try_from(self.nx).unwrap_or(i64::MAX),
            i64::try_from(self.ny).unwrap_or(i64::MAX),
        );
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let at = |v: f64, n: i64| ((v / self.cell).floor() as i64).clamp(-1, n);
        let (cx, cy) = (at(p.x - self.lo.x, nx), at(p.y - self.lo.y, ny));
        let mut best = f64::INFINITY;
        let mut point = None;
        for ring in 0..=nx.max(ny) + 1 {
            for y in (cy - ring)..=(cy + ring) {
                for x in (cx - ring)..=(cx + ring) {
                    let on_ring = (y - cy).abs() == ring || (x - cx).abs() == ring;
                    if !on_ring || x < 0 || y < 0 || x >= nx || y >= ny {
                        continue;
                    }
                    let Some(cell) = usize::try_from(y * nx + x)
                        .ok()
                        .and_then(|i| self.cells.get(i))
                    else {
                        continue;
                    };
                    for &k in cell {
                        if let Some(&(a, b)) = self.edges.get(k as usize) {
                            let d = distance_to_segment(p, a, b);
                            if d < best {
                                best = d;
                                point = Some((a, b));
                            }
                        }
                    }
                }
            }
            // Anything in a ring further out is at least this far away.
            #[allow(clippy::cast_precision_loss)]
            if best <= ring as f64 * self.cell {
                break;
            }
        }
        (best, point.map(|(a, b)| closest_on(p, a, b)))
    }
}

/// The point of the segment `a`-`b` nearest `p`.
fn closest_on(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2.is_nan() || len2 <= 0.0 {
        return a;
    }
    a + ab * ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A rectangle's deepest point is its middle, half its short side in.
    #[test]
    fn a_rectangle_is_deepest_in_the_middle() {
        let r = Region::rectangle(DVec2::new(0.0, 0.0), DVec2::new(40.0, 10.0));
        let (p, depth) = r.deepest_point(1e-3).unwrap();
        assert!((depth - 5.0).abs() < 1e-3, "{depth}");
        assert!((p.y - 5.0).abs() < 1e-2, "{p}");
        assert!((5.0..=35.0).contains(&p.x), "{p}");
    }

    /// An L: the deepest point is in its wider arm, not where the middle of its
    /// bounds or its points fall, which is outside it.
    #[test]
    fn an_l_is_deepest_in_its_wide_arm() {
        // Wide arm 0..30 x 0..20; narrow arm up to 0..6 x 20..60.
        let l = Contour::new(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(30.0, 0.0),
            DVec2::new(30.0, 20.0),
            DVec2::new(6.0, 20.0),
            DVec2::new(6.0, 60.0),
            DVec2::new(0.0, 60.0),
        ])
        .unwrap();
        let r = Region::new(vec![l]);
        assert!(
            !r.contains(DVec2::new(15.0, 30.0)),
            "the bounds' middle is outside"
        );
        let (p, depth) = r.deepest_point(1e-3).unwrap();
        assert!((depth - 10.0).abs() < 1e-3, "{depth} at {p}");
        assert!(r.contains(p));
        assert!((p.y - 10.0).abs() < 1e-2, "{p}");
    }

    /// A square band round a square hole: deepest in a corner of the band, as
    /// far from the outer corner's two sides as from the hole's corner, and
    /// never in the hole.
    #[test]
    fn a_ring_is_deepest_across_its_band() {
        let outer = Region::rectangle(DVec2::new(-20.0, -20.0), DVec2::new(20.0, 20.0));
        let hole = Region::rectangle(DVec2::new(-12.0, -12.0), DVec2::new(12.0, 12.0));
        let band = outer.difference(&hole).unwrap();
        let (p, depth) = band.deepest_point(1e-3).unwrap();
        // On the diagonal at c: 20 - c = √2 (c - 12).
        let s = std::f64::consts::SQRT_2;
        let c = (20.0 + 12.0 * s) / (1.0 + s);
        assert!((depth - (20.0 - c)).abs() < 1e-3, "{depth} at {p}");
        assert!(
            (p.x.abs() - c).abs() < 1e-2 && (p.y.abs() - c).abs() < 1e-2,
            "{p}"
        );
        assert!(!hole.contains(p));
        assert!(band.depth_at(DVec2::ZERO) < 0.0, "the hole is outside");
    }

    /// Indexed, a region's depths are what every edge says, inside and out,
    /// near and far from it.
    #[test]
    fn the_index_answers_as_every_edge_does() {
        let outer = Region::rectangle(DVec2::new(-20.0, -20.0), DVec2::new(20.0, 20.0));
        let hole = Region::rectangle(DVec2::new(-12.0, -3.0), DVec2::new(9.0, 12.0));
        let band = outer.difference(&hole).unwrap().offset(-0.7, 0.01);
        let edges = Indexed::of(&band);
        for i in 0..400 {
            let t = f64::from(i);
            let p = DVec2::new((t * 0.37).sin() * 30.0, (t * 0.61).cos() * 30.0);
            let (want, got) = (band.depth_at(p), edges.depth_at(p));
            assert!((want - got).abs() < 1e-9, "{p}: {want} against {got}");
        }
    }

    /// Nothing to be inside, or no precision to find it to: none.
    #[test]
    fn no_area_has_no_deepest_point() {
        assert!(Region::default().deepest_point(1e-3).is_none());
        let r = Region::rectangle(DVec2::ZERO, DVec2::ONE);
        assert!(r.deepest_point(0.0).is_none());
        assert!(r.deepest_point(f64::NAN).is_none());
    }

    /// Indexed, a region holds the points it holds asked of every edge: with
    /// edges that are level, that end on a row's line and that cross many, and
    /// holes, two of them sharing a side; at points on those lines and at the corners, a
    /// rounding either side of them, and between.
    #[test]
    fn indexed_it_holds_the_same_points() {
        // Kept as given: [`Region::new`] would join holes that share a side.
        let region = |rings: Vec<Contour>| Region { rings };
        let ring = |points: &[(f64, f64)]| {
            Contour::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()).unwrap()
        };
        let round = |n: u32, r: f64, x: f64, y: f64| {
            let at = |i| std::f64::consts::TAU * f64::from(i) / f64::from(n);
            let p: Vec<_> = (0..n)
                .map(|i| (x + r * at(i).cos(), y + r * at(i).sin()))
                .collect();
            ring(&p)
        };
        // Steps up one side and down the other, `by` high each.
        let steps = |n: u32, wide: f64, by: f64| {
            let mut p = Vec::new();
            for i in 0..n {
                let y = by * f64::from(i);
                p.push((wide - 0.1 * f64::from(i), y));
                p.push((wide - 0.1 * f64::from(i), y + by));
            }
            for i in (0..n).rev() {
                let y = by * f64::from(i);
                p.push((0.1 * f64::from(i), y + by));
                p.push((0.1 * f64::from(i), y));
            }
            ring(&p)
        };
        let mut regions = vec![
            region(vec![round(400, 30.0, 0.3, -0.7), round(50, 9.0, 1.0, 2.0)]),
            region(vec![ring(&[
                (0.0, 0.0),
                (7.0, 0.0),
                (7.0, 3.0),
                (0.0, 3.0),
            ])]),
            // A spike with its foot a rounding above a level side, and a hole.
            region(vec![
                ring(&[(0.0, 0.0), (9.0, 0.0), (9.0, 6.0), (4.0, 1e-9), (0.0, 6.0)]),
                ring(&[(1.0, 1.0), (1.0, 3.0), (2.0, 3.0), (2.0, 1.0)]),
            ]),
            // Tall and narrow, side by side.
            region(
                (0..60)
                    .map(|i| {
                        let x = 0.5 * f64::from(i);
                        ring(&[(x, -40.0), (x + 0.3, -40.0), (x + 0.3, 41.5), (x, 41.5)])
                    })
                    .collect(),
            ),
            region(Vec::new()),
            // 36 edges in a square of 12, so rows of just 3, and eight holes with
            // corners and level sides on their lines. From -6, a rounding under
            // the top comes out in a row past the last.
            region(
                std::iter::once((-6.0, -6.0, 12.0, 12.0))
                    .chain((0..8).map(|i| {
                        let (across, up) = (f64::from(i % 4), f64::from(i / 4));
                        (-5.0 + 3.0 * across, -3.0 + 3.0 * up, 1.0, 3.0)
                    }))
                    .map(|(x, y, w, h)| ring(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)]))
                    .collect(),
            ),
        ];
        for n in 2..40 {
            for (wide, by) in [(12.0, 1.0), (30.0, 0.75), (9.0, 0.1)] {
                regions.push(region(vec![steps(n, wide, by)]));
            }
        }
        let (mut on_line, mut inside, mut past) = (0u32, 0u32, 0u32);
        for region in &regions {
            let filed = Indexed::of(region);
            let corners: Vec<DVec2> = region
                .rings()
                .iter()
                .flat_map(Contour::points)
                .copied()
                .collect();
            let mut ys: Vec<f64> = corners.iter().map(|p| p.y).collect();
            for y in &ys {
                let t = (y - filed.lo.y) / filed.cell;
                on_line += u32::from(t > 0.0 && t.fract() == 0.0);
            }
            let row = |k: usize| filed.lo.y + filed.cell * f64::from(u32::try_from(k).unwrap());
            ys.extend((0..=filed.rows.len()).map(row));
            let mids: Vec<f64> = ys
                .iter()
                .zip(ys.iter().skip(1))
                .map(|(a, b)| 0.5 * (a + b))
                .collect();
            ys.extend(ys.clone().iter().flat_map(|y| [y.next_down(), y.next_up()]));
            ys.extend(mids);
            ys.sort_by(f64::total_cmp);
            ys.dedup();
            let mut xs: Vec<f64> = corners
                .iter()
                .step_by(1 + corners.len() / 40)
                .map(|p| p.x)
                .collect();
            xs.extend(xs.clone().iter().map(|x| x + 0.05));
            for &y in &ys {
                for &x in &xs {
                    let p = DVec2::new(x, y);
                    let want = region.contains(p);
                    assert_eq!(filed.contains(p), want, "{p:?} of {region:?}");
                    inside += u32::from(want);
                    let rows = f64::from(u32::try_from(filed.rows.len()).unwrap());
                    past += u32::from(want && (y - filed.lo.y) / filed.cell >= rows);
                }
            }
        }
        // The hard places are among them.
        assert!(
            on_line >= 24 && inside > 10_000 && past > 0,
            "{on_line} {inside} {past}"
        );
    }
}
