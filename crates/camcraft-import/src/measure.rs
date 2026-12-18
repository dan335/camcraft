//! camcraft's own measures of a face's mesh, made whichever kernel meshed it:
//! how far its triangles stand off the file's surface for the face, and how far
//! its rim strays from the file's edges round it.
//!
//! A kernel says whether it met the chord it was asked for, but measures its own
//! way, and a mesher's defects are the kind it does not see: a face filled
//! straight across a notch in its boundary lies on its plane and inside every
//! box, and a face meshed coarser than asked at a bound of its planner is still
//! named meshed. So each face is held here to the tolerance asked for, against
//! the file's own geometry as the kernel evaluates it, never against the
//! kernel's account of its mesh.

use std::collections::{BTreeMap, HashMap};

use glam::{DVec3, I64Vec3};
use solidcore::eval::{Starts, SurfaceEval};

use crate::face::FaceMesh;

/// A face's surface as the file states it, to measure against.
pub(crate) struct OnSurface {
    eval: SurfaceEval,
    /// The points a search of the whole surface starts from, kept for the face.
    starts: Starts,
}

impl OnSurface {
    /// The surface `surface`, or why it cannot be evaluated.
    pub(crate) fn new(surface: &solidcore_record::brep::Surface) -> Result<Self, String> {
        let kernel = solidcore_convert::surface(surface).map_err(|e| e.to_string())?;
        let eval = SurfaceEval::new(&kernel).map_err(|e| e.to_string())?;
        Ok(Self {
            eval,
            starts: Starts::default(),
        })
    }

    /// Whether its points are found in closed form, so that where a search
    /// starts makes no difference: a cylinder, cone, sphere or torus.
    fn closed_form(&self) -> bool {
        !matches!(self.eval, SurfaceEval::Eval(..))
    }

    /// The point of the surface at `uv`.
    fn point(&self, uv: [f64; 2]) -> Option<DVec3> {
        self.eval.point(uv).map(at)
    }

    /// The parameters of the foot of `p` on the surface, and how far `p` is
    /// from it: from `near` where given, else over the whole surface. `None`
    /// where no foot within `accept` is found.
    fn foot(&self, p: DVec3, near: Option<[f64; 2]>, accept: f64) -> Option<([f64; 2], f64)> {
        let target = solidcore::Vec3::new(p.x, p.y, p.z);
        let uv = self.eval.project_with(&self.starts, target, near, accept)?;
        let d = self.point(uv)?.distance(p);
        Some((uv, d))
    }

    /// The periods of its parameters, where they are periodic.
    fn periods(&self) -> [Option<f64>; 2] {
        self.eval.domain().period
    }
}

/// What [`stand_off`] measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Measure {
    /// The middles of the triangles and of their sides.
    Triangles,
    /// The points round the mesh's rim, on the file's edges.
    Rim,
}

/// How far, at most, `mesh` lies off `surface`, in millimetres: the distance to
/// the surface from every triangle's middle and every side's middle.
///
/// Each point is projected onto the surface from parameters near its foot: the
/// mesher's own where they are the surface's (its points lie on the surface at
/// them), else found by walking from point to point across the mesh, each
/// projected from its neighbour's foot. A point found further than `tolerance`
/// off is looked for again over the whole surface before it counts, since from
/// a poor start, as beside a cone's apex, a search can stop short of the nearest
/// foot.
///
/// With [`Measure::Rim`], only the points round the mesh's rim are measured
/// instead. They lie on the file's edges, so this is how far the file's own
/// edges stand off the face's surface, which no mesh can do better than.
pub(crate) fn stand_off(
    surface: &OnSurface,
    mesh: &FaceMesh,
    tolerance: f64,
    measure: Measure,
) -> Result<f64, String> {
    let guesses = guesses(surface, mesh, tolerance)?;
    let corner = |i: u32| -> Result<(DVec3, Option<[f64; 2]>), String> {
        match (mesh.positions.get(i as usize), guesses.get(i as usize)) {
            (Some(&p), Some(&g)) => Ok((p, g)),
            _ => Err(format!(
                "a triangle names point {i}, which the face does not have"
            )),
        }
    };
    let periods = surface.periods();
    let mut points: Vec<(DVec3, Option<[f64; 2]>)> = Vec::new();
    match measure {
        Measure::Rim => {
            for (a, b) in rim_sides(mesh) {
                points.push(corner(a)?);
                points.push(corner(b)?);
            }
        }
        Measure::Triangles => {
            for t in &mesh.triangles {
                let [a, b, c] = [corner(t[0])?, corner(t[1])?, corner(t[2])?];
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    points.push(((p.0 + q.0) / 2.0, mean(&[p.1, q.1], periods)));
                }
                points.push(((a.0 + b.0 + c.0) / 3.0, mean(&[a.1, b.1, c.1], periods)));
            }
        }
    }

    let mut worst: f64 = 0.0;
    // Points further off than the tolerance from their guess, to be looked for
    // over the whole surface: (how far, the point).
    let mut far: Vec<(f64, DVec3)> = Vec::new();
    for (p, guess) in points {
        // A point or a distance that is no number is refused, not left out:
        // no comparison with NaN holds, and a maximum passes over it.
        if !p.is_finite() {
            return Err(not_a_number(p));
        }
        match surface.foot(p, guess, f64::INFINITY) {
            Some((_, d)) if d.is_nan() => return Err(not_a_number(p)),
            Some((_, d)) if d <= tolerance => worst = worst.max(d),
            Some((_, d)) => far.push((d, p)),
            None => far.push((f64::INFINITY, p)),
        }
    }
    // The furthest first: the first that no foot within the tolerance is found
    // for is the worst, and the face is over the tolerance.
    far.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (d, p) in far {
        match surface.foot(p, None, tolerance) {
            Some((_, near)) if !near.is_finite() => return Err(not_a_number(p)),
            Some((_, near)) => worst = worst.max(near),
            None if d.is_finite() => return Ok(d),
            None => {
                return Err(format!(
                    "a point of it, at ({:.4}, {:.4}, {:.4}), has no foot on its surface",
                    p.x, p.y, p.z
                ));
            }
        }
    }
    Ok(worst)
}

/// What a measure says of a point whose place, or distance from what it is
/// measured against, is no number.
fn not_a_number(p: DVec3) -> String {
    format!(
        "its point ({:.4}, {:.4}, {:.4}) measures as no number",
        p.x, p.y, p.z
    )
}

/// Parameters near each point's foot on `surface`, or none where where a
/// search starts makes no difference. See [`stand_off`].
fn guesses(
    surface: &OnSurface,
    mesh: &FaceMesh,
    tolerance: f64,
) -> Result<Vec<Option<[f64; 2]>>, String> {
    let n = mesh.positions.len();
    if surface.closed_form() {
        return Ok(vec![None; n]);
    }
    // The mesher's parameters, where the surface puts the point there.
    let mut found: Vec<Option<[f64; 2]>> = (0..n)
        .map(|i| {
            let (p, uv) = mesh.at(u32::try_from(i).ok()?)?;
            surface
                .point(uv)
                .is_some_and(|q| q.distance(p) <= tolerance)
                .then_some(uv)
        })
        .collect();
    if found.iter().all(Option::is_some) {
        return Ok(found);
    }
    // The rest from their neighbours, each projected from a neighbour's foot.
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    for t in &mesh.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (a as usize, b as usize);
            if let Some(list) = next.get_mut(a) {
                list.push(b);
            }
            if let Some(list) = next.get_mut(b) {
                list.push(a);
            }
        }
    }
    let known = |found: &[Option<[f64; 2]>], i: usize| found.get(i).is_some_and(Option::is_some);
    let mut todo: Vec<usize> = (0..n).filter(|&i| known(&found, i)).collect();
    let mut start = 0;
    loop {
        while let Some(i) = todo.pop() {
            let Some(from) = found.get(i).copied().flatten() else {
                continue;
            };
            for &j in next.get(i).map_or(&[][..], Vec::as_slice) {
                let Some(&p) = mesh.positions.get(j) else {
                    continue;
                };
                if known(&found, j) {
                    continue;
                }
                if let Some((uv, _)) = surface.foot(p, Some(from), f64::INFINITY)
                    && let Some(slot) = found.get_mut(j)
                {
                    *slot = Some(uv);
                    todo.push(j);
                }
            }
        }
        // A part of the face that no point found so far reaches: begun from a
        // search of the whole surface.
        while start < n && known(&found, start) {
            start += 1;
        }
        let Some(&p) = mesh.positions.get(start) else {
            return Ok(found);
        };
        let (uv, _) = surface.foot(p, None, f64::INFINITY).ok_or_else(|| {
            format!(
                "its point ({:.4}, {:.4}, {:.4}) has no foot on its surface",
                p.x, p.y, p.z
            )
        })?;
        if let Some(slot) = found.get_mut(start) {
            *slot = Some(uv);
        }
        todo.push(start);
    }
}

/// The mean of `guesses`, each periodic parameter taken round to the first's
/// turn, or none if any is missing.
fn mean(guesses: &[Option<[f64; 2]>], periods: [Option<f64>; 2]) -> Option<[f64; 2]> {
    let first = (*guesses.first()?)?;
    let mut sum = [0.0, 0.0];
    for g in guesses {
        let g = (*g)?;
        for k in 0..2 {
            let (Some(s), Some(&x), Some(&x0)) = (sum.get_mut(k), g.get(k), first.get(k)) else {
                continue;
            };
            let x = match periods.get(k).copied().flatten() {
                Some(period) if period > 0.0 => x - period * ((x - x0) / period).round(),
                _ => x,
            };
            *s += x;
        }
    }
    #[allow(clippy::cast_precision_loss)] // two or three
    let n = guesses.len() as f64;
    Some([sum[0] / n, sum[1] / n])
}

/// The sides of `mesh`'s triangles that only one of them has, once the face's
/// own copies of a point are taken as one (a mesher may give a pole a copy for
/// each triangle round it): the mesh's rim, its drawing of the face's edges, as
/// pairs of points, each named by the first of its copies.
pub(crate) fn rim_sides(mesh: &FaceMesh) -> Vec<(u32, u32)> {
    let mut first: HashMap<[u64; 3], u32> = HashMap::new();
    let id: Vec<u32> = mesh
        .positions
        .iter()
        .zip(0u32..)
        .map(|(&p, i)| {
            // Negative zero is zero.
            let p = p + DVec3::ZERO;
            *first
                .entry([p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
                .or_insert(i)
        })
        .collect();
    let mut sides: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for t in &mesh.triangles {
        let Some([a, b, c]) = t
            .iter()
            .map(|&i| id.get(i as usize).copied())
            .collect::<Option<Vec<u32>>>()
            .and_then(|v| <[u32; 3]>::try_from(v).ok())
        else {
            continue;
        };
        if a == b || b == c || a == c {
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *sides.entry((p.min(q), p.max(q))).or_default() += 1;
        }
    }
    sides
        .into_iter()
        .filter(|&(_, n)| n == 1)
        .map(|(s, _)| s)
        .collect()
}

/// Points along each side of a rim where its distance from the file's edges is
/// taken: its quarter points and its middle, for a side that crosses its curve at
/// its middle, as a chord across an S-bend does, is still seen to stray at the
/// others.
const ALONG_SIDE: [f64; 3] = [0.25, 0.5, 0.75];

/// How far, at most, `mesh`'s rim strays from the face's own edges, both ways,
/// in millimetres: each side of the rim, at its quarter points and middle,
/// from the nearest of `edges`; and each point of each edge, drawn finely
/// (`edges`, as polylines), from the nearest side of the rim.
///
/// The second way sees a face filled straight across a notch in its boundary,
/// which leaves stretches of its edges with no rim near them. A seam the face
/// runs twice, once each way (`seam`, by edge), lies inside the face once the
/// face's copies of a point are one, so no rim runs along it, and it is left
/// out of that way.
///
/// A side of the rim counts as drawing an edge only where both its ends lie
/// within `tolerance` of the edges. A mesher's points on an edge lie on it,
/// and a side that leaves them is where a mesher cut a face that closes on
/// itself open along a seam, which is no edge of the file. That is safe only
/// because a cut left open anywhere else is a hole, and the weld refuses a
/// solid whose mesh does not close (`step::weld_faces`).
///
/// Refused, with why: a face with an edge that is no seam but no rim drawing
/// any of its edges, which would otherwise measure nothing; an edge drawn as
/// no line; and a distance that is no number. A face with no edges at all, or
/// only seams, as a whole sphere or torus, has no rim to measure.
pub(crate) fn edge_deviation(
    mesh: &FaceMesh,
    edges: &[&[DVec3]],
    seam: &[bool],
    tolerance: f64,
) -> Result<f64, String> {
    let bounding: Vec<&[DVec3]> = edges
        .iter()
        .zip(seam.iter().copied().chain(std::iter::repeat(false)))
        .filter(|(_, seam)| !seam)
        .map(|(line, _)| *line)
        .collect();
    if bounding.is_empty() {
        return Ok(0.0);
    }
    let no_rim = || "its mesh has no rim along its edges".to_string();
    let rim: Vec<(DVec3, DVec3)> = rim_sides(mesh)
        .into_iter()
        .filter_map(|(a, b)| {
            Some((
                *mesh.positions.get(a as usize)?,
                *mesh.positions.get(b as usize)?,
            ))
        })
        .collect();
    if rim.is_empty() {
        return Err(no_rim());
    }
    if let Some(line) = edges.iter().find(|line| line.len() < 2) {
        return Err(format!(
            "an edge of it is drawn as {} point{}, no line",
            line.len(),
            if line.len() == 1 { "" } else { "s" }
        ));
    }
    let exact = Segments::new(
        edges
            .iter()
            .flat_map(|line| {
                line.windows(2)
                    .filter_map(|w| Some((*w.first()?, *w.get(1)?)))
            })
            .collect(),
    );
    let measured = |d: f64, p: DVec3| {
        if d.is_nan() || d.is_infinite() {
            Err(not_a_number(p))
        } else {
            Ok(d)
        }
    };
    let mut worst: f64 = 0.0;
    let mut drawing = Vec::with_capacity(rim.len());
    for &(a, b) in &rim {
        if measured(exact.distance(a), a)? > tolerance
            || measured(exact.distance(b), b)? > tolerance
        {
            continue;
        }
        drawing.push((a, b));
        for f in ALONG_SIDE {
            let p = a.lerp(b, f);
            worst = worst.max(measured(exact.distance(p), p)?);
        }
    }
    if drawing.is_empty() {
        return Err(no_rim());
    }
    let drawn = Segments::new(drawing);
    for line in bounding {
        for &p in line {
            worst = worst.max(measured(drawn.distance(p), p)?);
        }
    }
    Ok(worst)
}

/// A curve drawn finely enough to measure against: `at(t)` over `[t0, t1]`, in
/// `pieces` even steps to start with, each halved until its middle and quarter
/// points lie within `sag` of its chord. `None` where the curve does not
/// evaluate at some parameter.
pub(crate) fn drawn(
    at: impl Fn(f64) -> Option<DVec3>,
    [t0, t1]: [f64; 2],
    pieces: usize,
    sag: f64,
) -> Option<Vec<DVec3>> {
    /// How often a piece is halved at most.
    const DEEPEST: u32 = 24;
    fn split(
        at: &dyn Fn(f64) -> Option<DVec3>,
        (ta, a): (f64, DVec3),
        (tb, b): (f64, DVec3),
        depth: u32,
        sag: f64,
        out: &mut Vec<DVec3>,
    ) -> Option<()> {
        let point = |f: f64| -> Option<(f64, DVec3)> {
            let t = ta + (tb - ta) * f;
            Some((t, at(t)?))
        };
        let (q1, m, q3) = (point(0.25)?, point(0.5)?, point(0.75)?);
        let off = [q1, m, q3]
            .iter()
            .map(|&(_, p)| camcraft_geom::mesh::closest_point_on_segment(p, a, b).distance(p))
            .fold(0.0, f64::max);
        if off <= sag || depth >= DEEPEST {
            out.push(b);
            return Some(());
        }
        split(at, (ta, a), m, depth + 1, sag, out)?;
        split(at, m, (tb, b), depth + 1, sag, out)
    }
    let pieces = pieces.max(1);
    let start = at(t0)?;
    let mut out = vec![start];
    let mut previous = (t0, start);
    for i in 1..=pieces {
        #[allow(clippy::cast_precision_loss)] // a few thousand at most
        let t = t0 + (t1 - t0) * i as f64 / pieces as f64;
        let next = (t, at(t)?);
        split(&at, previous, next, 0, sag, &mut out)?;
        previous = next;
    }
    Some(out)
}

/// Most cells of [`Segments`]' grid one segment is put in; a longer one is
/// measured against every time.
const MOST_CELLS: i64 = 512;

/// Line segments in a grid of cubes, so that a point is measured only against
/// the segments near it.
struct Segments {
    segments: Vec<(DVec3, DVec3)>,
    origin: DVec3,
    cell: f64,
    /// The grid's cells, each with the segments that pass through it.
    cells: HashMap<[i64; 3], Vec<u32>>,
    /// Segments too long to put in cells, measured every time.
    long: Vec<u32>,
    /// The cells used, least and most.
    span: (I64Vec3, I64Vec3),
}

impl Segments {
    /// `segments`, put in a grid.
    fn new(segments: Vec<(DVec3, DVec3)>) -> Self {
        let (lo, hi) = segments.iter().fold(
            (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
            |(lo, hi), &(a, b)| (lo.min(a).min(b), hi.max(a).max(b)),
        );
        let (lo, hi) = if lo.is_finite() && hi.is_finite() {
            (lo, hi)
        } else {
            (DVec3::ZERO, DVec3::ZERO)
        };
        let extent = (hi - lo).max_element().max(1e-6);
        #[allow(clippy::cast_precision_loss)] // a count of segments
        let mean = segments.iter().map(|&(a, b)| a.distance(b)).sum::<f64>()
            / segments.len().max(1) as f64;
        let cell = (mean * 2.0).clamp(extent / 4096.0, extent / 4.0).max(1e-6);
        let key = |p: DVec3| ((p - lo) / cell).floor().as_i64vec3();
        let mut cells: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
        let mut long = Vec::new();
        let mut span = (I64Vec3::MAX, I64Vec3::MIN);
        for (&(a, b), i) in segments.iter().zip(0u32..) {
            let (ka, kb) = (key(a.min(b)), key(a.max(b)));
            span = (span.0.min(ka), span.1.max(kb));
            if (kb - ka + I64Vec3::ONE).element_product() > MOST_CELLS {
                long.push(i);
                continue;
            }
            for x in ka.x..=kb.x {
                for y in ka.y..=kb.y {
                    for z in ka.z..=kb.z {
                        cells.entry([x, y, z]).or_default().push(i);
                    }
                }
            }
        }
        Self {
            segments,
            origin: lo,
            cell,
            cells,
            long,
            span,
        }
    }

    /// How far `p` is from the nearest segment.
    fn distance(&self, p: DVec3) -> f64 {
        let measure = |i: &u32| {
            self.segments
                .get(*i as usize)
                .map_or(f64::INFINITY, |&(a, b)| {
                    camcraft_geom::mesh::closest_point_on_segment(p, a, b).distance(p)
                })
        };
        let mut best = self.long.iter().map(measure).fold(f64::INFINITY, f64::min);
        let c = ((p - self.origin) / self.cell).floor().as_i64vec3();
        let (lo, hi) = self.span;
        // Rings of cells round p's, out to the far side of the grid, from the
        // first that can hold a segment.
        let reach = (c - lo).abs().max((hi - c).abs()).max_element();
        let gap = (lo - c).max(c - hi).max(I64Vec3::ZERO).max_element();
        let I64Vec3 {
            x: cx,
            y: cy,
            z: cz,
        } = c;
        for k in gap..=reach {
            #[allow(clippy::cast_precision_loss)] // a count of cells
            if best <= (k - 1).max(0) as f64 * self.cell {
                break;
            }
            for x in cx - k..=cx + k {
                for y in cy - k..=cy + k {
                    let side = (x - cx).abs() == k || (y - cy).abs() == k;
                    let zs: Vec<i64> = if side {
                        (cz - k..=cz + k).collect()
                    } else {
                        vec![cz - k, cz + k]
                    };
                    for z in zs {
                        if let Some(list) = self.cells.get(&[x, y, z]) {
                            best = list.iter().map(measure).fold(best, f64::min);
                        }
                    }
                }
            }
        }
        best
    }
}

/// A kernel's point as camcraft's.
pub(crate) fn at(p: solidcore::Vec3) -> DVec3 {
    DVec3::new(p.x, p.y, p.z)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// A square of two triangles in the plane z = 0, 10 across.
    fn square() -> FaceMesh {
        FaceMesh {
            positions: vec![
                DVec3::ZERO,
                DVec3::X * 10.0,
                DVec3::new(10.0, 10.0, 0.0),
                DVec3::Y * 10.0,
            ],
            parameters: Vec::new(),
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        }
    }

    /// The rim of the square is its four sides, the diagonal inside it; a copy
    /// of a corner, as a mesher gives a pole, is that corner.
    #[test]
    fn the_rim_is_the_sides_one_triangle_has() {
        assert_eq!(rim_sides(&square()), [(0, 1), (0, 3), (1, 2), (2, 3)]);
        let mut copied = square();
        copied.positions.push(DVec3::ZERO);
        copied.triangles[1] = [4, 2, 3];
        assert_eq!(rim_sides(&copied), [(0, 1), (0, 3), (1, 2), (2, 3)]);
    }

    /// The square against its own four edges lies on them; against an edge
    /// bowed out by 2 mm along one side, the side's middle is 2 mm from it; and
    /// with a notch cut in that edge the rim no longer follows it, which the
    /// edge's points show though the rim's own points all lie on edges.
    #[test]
    fn a_rim_is_held_to_its_edges_both_ways() {
        let mesh = square();
        let side = |a: DVec3, b: DVec3| -> Vec<DVec3> {
            (0..=10).map(|i| a.lerp(b, f64::from(i) / 10.0)).collect()
        };
        let (a, b, c, d) = (
            DVec3::ZERO,
            DVec3::X * 10.0,
            DVec3::new(10.0, 10.0, 0.0),
            DVec3::Y * 10.0,
        );
        let straight = [side(a, b), side(b, c), side(c, d), side(d, a)];
        let lines: Vec<&[DVec3]> = straight.iter().map(Vec::as_slice).collect();
        assert!(edge_deviation(&mesh, &lines, &[false; 4], 0.01).unwrap() < 1e-12);

        let bowed: Vec<DVec3> = (0..=100)
            .map(|i| {
                let f = f64::from(i) / 100.0;
                a.lerp(b, f) - DVec3::Y * 8.0 * f * (1.0 - f)
            })
            .collect();
        let lines = [&bowed[..], &straight[1], &straight[2], &straight[3]];
        let off = edge_deviation(&mesh, &lines, &[false; 4], 0.01).unwrap();
        assert!((off - 2.0).abs() < 1e-9, "{off}");

        // A notch 3 mm deep from x = 4 to 6: its ends lie on the rim, the rest
        // of it nowhere near it.
        let notched = [
            a,
            DVec3::X * 4.0,
            DVec3::new(4.0, 3.0, 0.0),
            DVec3::new(6.0, 3.0, 0.0),
            DVec3::X * 6.0,
            b,
        ];
        let lines = [&notched[..], &straight[1], &straight[2], &straight[3]];
        let off = edge_deviation(&mesh, &lines, &[false; 4], 0.01).unwrap();
        assert!((off - 3.0).abs() < 1e-9, "{off}");
        // A seam is left out of that way: the rim's side along it is still
        // measured against it, its middle 1 mm from the notch's walls.
        let off = edge_deviation(&mesh, &lines, &[true, false, false, false], 0.01).unwrap();
        assert!((off - 1.0).abs() < 1e-9, "{off}");
    }

    /// What would measure nothing is refused, not passed: a face whose rim lies
    /// nowhere along its edges, a face with edges but no rim, an edge drawn as
    /// one point, and a point that is no number. A face with only a seam has
    /// no rim to hold to it, and one with no edges none either.
    #[test]
    fn a_rim_that_cannot_be_measured_is_refused() {
        let mesh = square();
        let far: Vec<DVec3> = (0..=10)
            .map(|i| DVec3::new(f64::from(i), 50.0, 0.0))
            .collect();
        let err = edge_deviation(&mesh, &[&far[..]], &[false], 0.01).unwrap_err();
        assert!(err.contains("no rim along its edges"), "{err}");

        let closed = FaceMesh {
            triangles: vec![[0, 1, 2], [0, 2, 1]],
            ..square()
        };
        assert!(rim_sides(&closed).is_empty());
        let side: Vec<DVec3> = (0..=10).map(|i| DVec3::X * f64::from(i)).collect();
        let err = edge_deviation(&closed, &[&side[..]], &[false], 0.01).unwrap_err();
        assert!(err.contains("no rim along its edges"), "{err}");
        assert_eq!(
            edge_deviation(&closed, &[&side[..]], &[true], 0.01),
            Ok(0.0)
        );
        assert_eq!(edge_deviation(&closed, &[], &[], 0.01), Ok(0.0));

        let point = [DVec3::ZERO];
        let err = edge_deviation(&mesh, &[&side[..], &point[..]], &[false; 2], 0.01).unwrap_err();
        assert!(err.contains("no line"), "{err}");

        let mut lost = square();
        lost.positions[2] = DVec3::new(f64::NAN, 10.0, 0.0);
        let err = edge_deviation(&lost, &[&side[..]], &[false], 0.01).unwrap_err();
        assert!(err.contains("no number"), "{err}");
    }

    /// A point of a face that is no number is refused by the measure against
    /// its surface, not passed over: a maximum skips NaN.
    #[test]
    fn a_point_that_is_no_number_is_refused() {
        use solidcore_record::brep::{Frame, Surface};
        let surface = OnSurface::new(&Surface::Cylinder {
            frame: Frame {
                origin: [0.0; 3],
                x_axis: [1.0, 0.0, 0.0],
                y_axis: [0.0, 1.0, 0.0],
            },
            radius: 5.0,
        })
        .unwrap();
        let round = |z: f64| -> FaceMesh {
            FaceMesh {
                positions: vec![
                    DVec3::new(5.0, 0.0, 0.0),
                    DVec3::new(0.0, 5.0, 0.0),
                    DVec3::new(5.0, 0.0, z),
                ],
                parameters: Vec::new(),
                triangles: vec![[0, 1, 2]],
            }
        };
        let off = stand_off(&surface, &round(1.0), 2.0, Measure::Triangles).unwrap();
        assert!(off.is_finite() && off > 0.0, "{off}");
        for measure in [Measure::Triangles, Measure::Rim] {
            let err = stand_off(&surface, &round(f64::NAN), 2.0, measure).unwrap_err();
            assert!(err.contains("no number"), "{err}");
        }
    }

    /// A quarter circle drawn to a sag: its points lie on it, and no chord
    /// strays further than the sag from it.
    #[test]
    fn a_curve_is_drawn_to_its_sag() {
        let circle = |t: f64| Some(DVec3::new(10.0 * t.cos(), 10.0 * t.sin(), 0.0));
        let sag = 1e-4;
        let line = drawn(circle, [0.0, std::f64::consts::FRAC_PI_2], 1, sag).unwrap();
        assert!(line.len() > 10, "{}", line.len());
        for w in line.windows(2) {
            assert!((w[0].length() - 10.0).abs() < 1e-12);
            let middle = (w[0] + w[1]) / 2.0;
            assert!(10.0 - middle.length() <= sag * 1.0001);
        }
    }

    /// Means of parameters on a period are taken on one turn.
    #[test]
    fn a_mean_keeps_to_one_turn() {
        let tau = std::f64::consts::TAU;
        let m = mean(
            &[Some([0.1, 1.0]), Some([tau - 0.1, 3.0])],
            [Some(tau), None],
        )
        .unwrap();
        assert!(m[0].abs() < 1e-12, "{m:?}");
        assert!((m[1] - 2.0).abs() < 1e-12);
        assert_eq!(mean(&[Some([0.0, 0.0]), None], [None, None]), None);
    }
}
