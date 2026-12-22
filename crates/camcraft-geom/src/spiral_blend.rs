//! A blend between the edges of a band of a surface: the field whose lines
//! follow each edge where they are near it and change shape gradually
//! between.
//!
//! # Bands
//!
//! A band is a piece of a surface, some of its triangles, bounded by closed
//! borders ([`SpiralBand::of`]). A ring-shaped band has two borders and no hole
//! else: its Euler number `V − E + F` is nought. A disc has one border, its
//! Euler number one. [`bands_of`] takes a [`SurfaceMesh`]'s bands as they
//! are, each a piece of its triangles.
//!
//! # The blend
//!
//! On a ring, the field that is nought on one border and one on the other
//! and harmonic between, the solution of Laplace's equation; on a disc, the
//! field nought on its border with a uniform source, `−Δu = 1`, whose level
//! lines near its one peak are ovals ([`blend`]). Both are solved with
//! cotangent weights on the band's vertices joined again by
//! [`crate::intrinsic`] until every edge inside is Delaunay, where the
//! weights are not negative and so a vertex's value is a weighted mean of
//! its neighbours': no false peak on the triangulation solved. The values
//! are then read on the band's own triangles, the ones its lines are drawn
//! on, and counted there ([`critical`]).
//!
//! The system is solved by conjugate gradients, preconditioned by one
//! multigrid cycle where it is large and by its incomplete Cholesky factor
//! on its own pattern where it is small (`multigrid`, `solve`); the
//! levels, the factor and the sweeps are made and applied on one thread in
//! the order of the unknowns, the products and updates shared among threads
//! row by row and every sum over the unknowns taken on one in their order,
//! so the same band gives the same values on any number of threads and any
//! machine with the same floating point; bounded, and it says when it stops
//! at its bound.
//!
//! Round a disc's peak the turns are nearer each other than the triangles a
//! coarse surface has there are wide: there the band's triangles are cut
//! finer, with no more asked of the surface, and the blend solved again
//! over them alone ([`finer_round_peak`]).
//!
//! # Turns
//!
//! [`slope_turns`] finds the count of turns as a function of the field:
//! rising by one where the field's lines are a stepover apart at their
//! widest, which is where its slope is least along them, worked out in one
//! sweep over the band's triangles with no line drawn to find it; a whole
//! number of turns to a band, so the stepover is a maximum.
//!
//! Between two turns the spiral follows the field's line at a level between
//! theirs, and where the step from one turn to the next changes quickly
//! that line can be farther from the spiral a revolution before than either
//! pair of turns is apart. So the spiral is measured too, every point
//! against the line a revolution before it ([`behind`]), and the count
//! fitted to what that finds ([`fitted`], [`retimed`]): made gentler first
//! where every point across a step is nearer than the stepover, then
//! steeper wherever one is farther.
//!
//! # One spiral
//!
//! The levels relabelled count turns, joined across a chain of bands at the
//! borders they share; less the fraction of a revolution round a centre, the
//! count's whole-number lines are one spiral ([`spiral`]), smoothed within a
//! bound before it is laid ([`smoothed`]).

use std::collections::HashMap;

use glam::DVec3;
use rayon::prelude::*;

use crate::halves::Halves;
use crate::intrinsic::{self, Flipped, Intrinsic};
use crate::isoline::{self, IsoLine, Lies, Mark};
use crate::surface::SurfaceMesh;
use crate::timer::Timer;
use crate::trigrid::TriSurface;

mod critical;
mod finer;
mod multigrid;
mod near;
mod slope;
mod solve;
mod spiral;
mod turns;

pub use critical::{Critical, critical, highest};
pub use finer::{Fineness, Finer, Over, finer_round_peak};
pub use near::{Near, Wound, behind, behind_held, gap, gap_within};
pub use slope::{KNOTS_A_TURN, fitted, least_slopes, retimed, slope_turns};
pub use spiral::{
    Count, Point, Smoothed, Spiral, chain, chain_of_knots, counted, fraction, rise, smoothed,
    spiral,
};
pub use turns::{End, MAX_TURNS, Turns, WITHIN};

/// What is wrong with a band that cannot be blended.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Fault {
    /// A triangle named is not one of the surface's, or a corner has no place.
    #[error("triangle {0} is not on the surface")]
    Triangle(u32),
    /// Two of its borders meet at this vertex, the surface's: the band is
    /// pinched there.
    #[error("the band's borders meet at vertex {0}")]
    Pinched(u32),
    /// The faces could not be triangulated again.
    #[error(transparent)]
    Faces(#[from] intrinsic::Fault),
    /// The band is not of the shape its blend asks for.
    #[error("the band has {borders} border(s) and Euler number {euler}")]
    Shape {
        /// How many borders it has.
        borders: usize,
        /// Its Euler number.
        euler: i64,
    },
}

/// A band of a surface: its triangles, its vertices and its borders.
#[derive(Debug, Clone, PartialEq)]
pub struct SpiralBand {
    /// The surface's triangles it is made of, in the order given.
    pub triangles: Vec<u32>,
    /// Its vertices, the surface's numbers, in order: a vertex's local
    /// number is its place here.
    pub nodes: Vec<u32>,
    /// Each triangle's corners by local number.
    pub faces: Vec<[u32; 3]>,
    /// Its places, by local number.
    pub places: Vec<DVec3>,
    /// Its borders, each a closed loop of local numbers with the band on its
    /// left as its triangles turn, from its least vertex; in order of that.
    pub borders: Vec<Vec<u32>>,
    /// Its Euler number, `V − E + F`.
    pub euler: i64,
}

/// What shape a band is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Ring-shaped: two borders, Euler number nought.
    Ring,
    /// A disc: one border, Euler number one.
    Disc,
    /// Anything else.
    Other,
}

impl SpiralBand {
    /// The band of `surface` made of `triangles`.
    pub fn of(surface: &impl TriSurface, triangles: Vec<u32>) -> Result<Self, Fault> {
        let mut corners = Vec::with_capacity(triangles.len());
        for &t in &triangles {
            let c = surface.triangle(t).ok_or(Fault::Triangle(t))?;
            corners.push(c);
        }
        let mut nodes: Vec<u32> = corners.iter().flatten().copied().collect();
        nodes.par_sort_unstable();
        nodes.dedup();
        let local = |n: u32| u32::try_from(nodes.binary_search(&n).unwrap_or(0)).unwrap_or(0);
        let faces: Vec<[u32; 3]> = corners.par_iter().map(|c| c.map(local)).collect();
        let mut places = Vec::with_capacity(nodes.len());
        for &n in &nodes {
            places.push(surface.point(n).ok_or(Fault::Triangle(n))?);
        }
        // The edges, and the half-edges on the border: those with no twin,
        // each by the vertex it runs from.
        let halves = Halves::of(nodes.len(), &faces);
        let mut edges = 0i64;
        let mut next: Vec<Option<u32>> = Vec::with_capacity(nodes.len());
        for (a, &n) in (0u32..).zip(&nodes) {
            let mut on = None;
            let mut last = None;
            for &(b, _) in halves.from(a) {
                if last.replace(b) == Some(b) {
                    continue;
                }
                if halves.between(b, a).is_some() {
                    edges += i64::from(a < b);
                } else {
                    edges += 1;
                    if on.replace(b).is_some() {
                        return Err(Fault::Pinched(n));
                    }
                }
            }
            next.push(on);
        }
        drop(halves);
        let after = |a: u32| next.get(a as usize).copied().flatten();
        let mut seen = vec![false; nodes.len()];
        // Marks a vertex seen: whether it was already.
        let mut see = |n: u32| {
            seen.get_mut(n as usize)
                .is_some_and(|s| std::mem::replace(s, true))
        };
        let mut borders = Vec::new();
        for s in (0u32..).take(nodes.len()).filter(|&s| after(s).is_some()) {
            if see(s) {
                continue;
            }
            let mut ring = vec![s];
            let mut at = s;
            while let Some(n) = after(at) {
                if n == s {
                    break;
                }
                if see(n) {
                    return Err(Fault::Pinched(nodes.get(n as usize).copied().unwrap_or(n)));
                }
                ring.push(n);
                at = n;
            }
            borders.push(ring);
        }
        let v = i64::try_from(nodes.len()).unwrap_or(0);
        let f = i64::try_from(faces.len()).unwrap_or(0);
        Ok(Self {
            triangles,
            nodes,
            faces,
            places,
            borders,
            euler: v - edges + f,
        })
    }

    /// Its shape, by its borders and Euler number.
    pub fn shape(&self) -> Shape {
        match (self.borders.len(), self.euler) {
            (2, 0) => Shape::Ring,
            (1, 1) => Shape::Disc,
            _ => Shape::Other,
        }
    }

    /// Its area.
    #[cfg(test)]
    fn area(&self) -> f64 {
        self.faces
            .iter()
            .map(|c| {
                let [a, b, c] = c.map(|n| self.place(n));
                0.5 * (b - a).cross(c - a).length()
            })
            .sum()
    }

    /// Local vertex `n`'s place.
    pub fn place(&self, n: u32) -> DVec3 {
        self.places.get(n as usize).copied().unwrap_or(DVec3::NAN)
    }

    /// The local number of the surface's vertex `n`, where it is the band's.
    pub fn local(&self, n: u32) -> Option<u32> {
        u32::try_from(self.nodes.binary_search(&n).ok()?).ok()
    }

    /// Whether each local vertex is on a border.
    pub fn on_border(&self) -> Vec<bool> {
        let mut out = vec![false; self.nodes.len()];
        for n in self.borders.iter().flatten() {
            if let Some(s) = out.get_mut(*n as usize) {
                *s = true;
            }
        }
        out
    }

    /// Border `i` as a closed line on the surface, each point its vertex,
    /// the triangle it runs along from each; the band on its left.
    pub fn border_line(&self, i: usize) -> Option<IsoLine> {
        let ring = self.borders.get(i)?;
        let mut on = vec![false; self.nodes.len()];
        for &n in ring {
            if let Some(s) = on.get_mut(n as usize) {
                *s = true;
            }
        }
        let is_on = |n: u32| on.get(n as usize).copied().unwrap_or(false);
        // The sides between two of its vertices, few of the band's.
        let mut along: HashMap<(u32, u32), u32> = HashMap::new();
        for (c, &t) in self.faces.iter().zip(&self.triangles) {
            for (a, b) in sides(c) {
                if is_on(a) && is_on(b) {
                    along.insert((a, b), t);
                }
            }
        }
        let points = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(&a, &b)| Mark {
                at: self.place(a),
                lies: Lies::Node(self.nodes.get(a as usize).copied().unwrap_or(a)),
                onward: along.get(&(a, b)).copied().unwrap_or(u32::MAX),
            })
            .collect();
        Some(IsoLine {
            points,
            closed: true,
            high: self.nodes.first().copied().unwrap_or(0),
        })
    }

    /// The field `values`, one a local vertex, as a field over `surface`'s
    /// vertices: NaN off the band.
    pub fn spread(&self, surface: &impl TriSurface, values: &[f64]) -> Vec<f64> {
        let mut out = vec![f64::NAN; surface.nodes() as usize];
        for (&n, &v) in self.nodes.iter().zip(values) {
            if let Some(s) = out.get_mut(n as usize) {
                *s = v;
            }
        }
        out
    }
}

/// A count as a float: exact for any count under 2³², as every count of
/// the blend's is, and the most a `u32` holds past that.
fn count_f64(n: usize) -> f64 {
    u32::try_from(n).map_or(f64::from(u32::MAX), f64::from)
}

/// The whole part of `x` as a count, where `x` lies from nought to `most`:
/// `None` where it is not a number, is below nought or is over `most`. The
/// one cast of a float to a count in the blend, std having no checked one:
/// it is made only of a number checked to lie in `0..=most` here, `most`
/// taken at no more than `u32::MAX` (as [`count_f64`] gives it), which a
/// `usize` holds on every target; so it never saturates.
fn whole_count(x: f64, most: usize) -> Option<usize> {
    if !(x >= 0.0 && x <= count_f64(most)) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = x as usize;
    Some(whole)
}

/// The three sides of `c`, each from a corner to the next.
fn sides(c: &[u32; 3]) -> [(u32, u32); 3] {
    [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])]
}

/// The bands of `mesh` as it holds them, each its triangles in id order; in
/// order of band.
pub fn bands_of(mesh: &SurfaceMesh) -> Vec<Result<SpiralBand, Fault>> {
    let mut by_band: Vec<Vec<u32>> = vec![Vec::new(); mesh.bands() as usize];
    for (t, c) in mesh.triangles() {
        let b = mesh.band(c[0]);
        if let Some(list) = by_band.get_mut(b as usize) {
            list.push(t);
        }
    }
    by_band
        .into_iter()
        .filter(|t| !t.is_empty())
        .map(|t| SpiralBand::of(mesh, t))
        .collect()
}

/// Which blend to solve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// On a ring: nought on border `zero`, one on border `one`, harmonic
    /// between.
    Between {
        /// The border held at nought.
        zero: usize,
        /// The border held at one.
        one: usize,
    },
    /// On a disc: nought on border `zero`, with a uniform source, `−Δu = 1`.
    Source {
        /// The border held at nought.
        zero: usize,
    },
}

/// A blend solved over a band ([`blend`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Blend {
    /// Its value at each local vertex.
    pub values: Vec<f64>,
    /// What the flips to Delaunay did.
    pub flipped: Flipped,
    /// How many steps the solver took.
    pub iterations: u32,
    /// Whether it came within [`TOLERANCE`] before its bound.
    pub converged: bool,
}

/// How small the residual is to be, over the right-hand side, for the solve
/// to have converged: small enough that the lines drawn on the blend move
/// by no more than a program shows, a thousandth of a millimetre, from
/// where a residual a hundred times smaller puts them.
pub const TOLERANCE: f64 = 1e-8;

/// What every edge of a band is lengthened by before the blend's weights are
/// found, as a share of their mean length, so that a triangle too thin to lay
/// flat has angles to trust: a ten-thousandth, the published choice
/// ([`Intrinsic::new`]).
const MOLLIFIED: f64 = 1e-4;

/// How many edges the flips to Delaunay test at most, for each half-edge of a
/// band, and the more for the smallest bands ([`TESTS_MORE`]): the flips are
/// about as many as the edges in practice, each testing four edges again, so
/// this is some forty times what is needed; none has been seen to reach it,
/// and CC235 says where one does.
const TESTS_A_HALF_EDGE: u64 = 100;

/// The tests to Delaunay allowed over [`TESTS_A_HALF_EDGE`]'s, for a band of
/// a few triangles.
const TESTS_MORE: u64 = 1000;

/// The blend `kind` over `band`, its system solved in at most
/// `max_iterations` steps. Its triangles' joining again and its system's
/// solving are metered on `timer` as `delaunay` and `system`.
pub fn blend(
    band: &SpiralBand,
    kind: Kind,
    max_iterations: u32,
    timer: &Timer,
) -> Result<Blend, Fault> {
    let shape_fault = || Fault::Shape {
        borders: band.borders.len(),
        euler: band.euler,
    };
    let (zero, one) = match kind {
        Kind::Between { zero, one } if band.shape() == Shape::Ring && zero != one => {
            (zero, Some(one))
        }
        Kind::Source { zero } if band.shape() == Shape::Disc => (zero, None),
        _ => return Err(shape_fault()),
    };
    let count = band.nodes.len();
    let mut pinned: Vec<Option<f64>> = vec![None; count];
    for (i, ring) in band.borders.iter().enumerate() {
        let value = if i == zero {
            0.0
        } else if Some(i) == one {
            1.0
        } else {
            return Err(shape_fault());
        };
        for &n in ring {
            if let Some(s) = pinned.get_mut(n as usize) {
                *s = Some(value);
            }
        }
    }
    let (solved, flipped) = solved_on(
        &band.faces,
        |a, b| band.place(a).distance(band.place(b)),
        &pinned,
        matches!(kind, Kind::Source { .. }),
        max_iterations,
        timer,
    )?;
    Ok(Blend {
        values: solved.values,
        flipped,
        iterations: solved.iterations,
        converged: solved.converged,
    })
}

/// The field over `faces`, each side `length(a, b)` long, held at each
/// vertex `pinned` to what it gives and, at the rest, harmonic, or with a
/// uniform source, `−Δu = 1`, where `source`: solved with cotangent weights
/// on the faces joined again until every edge inside is Delaunay, in at
/// most `max_iterations` steps; and what the flips did. The joining again
/// and the solving are metered on `timer` as `delaunay` and `system`.
fn solved_on(
    faces: &[[u32; 3]],
    length: impl Fn(u32, u32) -> f64,
    pinned: &[Option<f64>],
    source: bool,
    max_iterations: u32,
    timer: &Timer,
) -> Result<(solve::Solved, Flipped), Fault> {
    let (tri, flipped) = timer.meter("delaunay").time(|| {
        let mut tri = Intrinsic::new(
            u32::try_from(pinned.len()).unwrap_or(0),
            faces,
            length,
            MOLLIFIED,
        )?;
        let flipped = tri.delaunay(TESTS_A_HALF_EDGE * 3 * faces.len() as u64 + TESTS_MORE);
        Ok::<_, Fault>((tri, flipped))
    })?;
    let solved = timer.meter("system").time(|| {
        let weights = tri.weights();
        let source = source.then(|| tri.vertex_areas());
        solve::solve(
            &weights,
            pinned,
            source.as_deref(),
            (TOLERANCE, max_iterations),
        )
    });
    Ok((solved, flipped))
}

/// The field `values`, one a vertex of a triangle with corners at `p`, its
/// gradient's size; `None` where the triangle has no area.
pub fn gradient(p: [DVec3; 3], values: [f64; 3]) -> Option<f64> {
    let [p0, p1, p2] = p;
    let [u0, u1, u2] = values;
    let normal = (p1 - p0).cross(p2 - p0);
    let twice = normal.length();
    if !(twice.is_finite() && twice > 0.0) {
        return None;
    }
    let unit = normal / twice;
    // ∇u = Σ u_i (N × e_i) / 2A, e_i the side across from corner i.
    let g = unit.cross(p2 - p1) * u0 + unit.cross(p0 - p2) * u1 + unit.cross(p1 - p0) * u2;
    Some(g.length() / twice)
}

/// The smallest angle of a triangle with corners at `p`, in radians.
pub fn smallest_angle(p: [DVec3; 3]) -> f64 {
    let [p0, p1, p2] = p;
    let [a, b, c] = [p1.distance(p2), p2.distance(p0), p0.distance(p1)];
    let (lo, s, t) = if a <= b && a <= c {
        (a, b, c)
    } else if b <= c {
        (b, a, c)
    } else {
        (c, a, b)
    };
    let cos = ((s * s + t * t - lo * lo) / (2.0 * s * t)).clamp(-1.0, 1.0);
    let ar = intrinsic::area(a, b, c);
    // The angle from its sine and cosine, both from lengths.
    (2.0 * ar / (s * t)).atan2(cos)
}

/// The lines where `d` is `level` across `band`'s triangles of `surface`.
pub fn lines_at(
    surface: &impl TriSurface,
    d: &[f64],
    band: &SpiralBand,
    level: f64,
) -> Vec<IsoLine> {
    let crossed = band.triangles.iter().copied().filter(|&t| {
        surface.triangle(t).is_some_and(|c| {
            let v = c.map(|n| d.get(n as usize).copied().unwrap_or(f64::NAN));
            let lo = v[0].min(v[1]).min(v[2]);
            let hi = v[0].max(v[1]).max(v[2]);
            lo < level && level <= hi
        })
    });
    isoline::lines(surface, d, level, crossed)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]
mod tests;
