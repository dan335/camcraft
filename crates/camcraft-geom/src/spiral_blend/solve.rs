//! The blend's linear system and its solve by preconditioned conjugate
//! gradients.

use rayon::prelude::*;

use super::multigrid::{Csr, Hierarchy};

/// The fewest unknowns a system has for its preconditioner to be a
/// multigrid cycle: below it the incomplete factor is as quick, and small
/// systems are solved as they were.
const MULTIGRID_FROM: usize = 4096;

/// How many rows a thread multiplies at once: fixed, so the work is cut the
/// same on any number, though each row's sum is its own either way.
const ROWS: usize = 4096;

/// A solve's outcome.
pub(super) struct Solved {
    pub values: Vec<f64>,
    pub iterations: u32,
    pub converged: bool,
}

/// A symmetric matrix by rows: each row's diagonal, and its entries off it,
/// by column, increasing.
struct Rows {
    diagonal: Vec<f64>,
    start: Vec<usize>,
    cols: Vec<u32>,
    vals: Vec<f64>,
}

impl Rows {
    /// Row `i`'s entries off the diagonal: their columns and values.
    fn row(&self, i: usize) -> (&[u32], &[f64]) {
        let (a, b) = (
            self.start.get(i).copied().unwrap_or(0),
            self.start.get(i + 1).copied().unwrap_or(0),
        );
        (
            self.cols.get(a..b).unwrap_or(&[]),
            self.vals.get(a..b).unwrap_or(&[]),
        )
    }

    /// The whole matrix by rows, its diagonal among each row's entries.
    fn whole(&self) -> Csr {
        let n = self.diagonal.len();
        let mut start = Vec::with_capacity(n + 1);
        let (mut cols, mut vals) = (
            Vec::with_capacity(self.cols.len() + n),
            Vec::with_capacity(self.cols.len() + n),
        );
        start.push(0);
        for (i, &d) in self.diagonal.iter().enumerate() {
            let own = u32::try_from(i).unwrap_or(u32::MAX);
            let (c, v) = self.row(i);
            let below = c.partition_point(|&j| j < own);
            for (k, (&j, &x)) in c.iter().zip(v).enumerate() {
                if k == below {
                    cols.push(own);
                    vals.push(d);
                }
                cols.push(j);
                vals.push(x);
            }
            if below == c.len() {
                cols.push(own);
                vals.push(d);
            }
            start.push(cols.len());
        }
        Csr {
            columns: n,
            start,
            cols,
            vals,
        }
    }

    /// `out = A v`, its rows shared among threads, each summed in its own
    /// order.
    fn times(&self, v: &[f64], out: &mut [f64]) {
        out.par_chunks_mut(ROWS).enumerate().for_each(|(c, chunk)| {
            for (k, o) in chunk.iter_mut().enumerate() {
                let i = c * ROWS + k;
                let (cols, vals) = self.row(i);
                let mut s =
                    self.diagonal.get(i).copied().unwrap_or(0.0) * v.get(i).copied().unwrap_or(0.0);
                for (&j, &w) in cols.iter().zip(vals) {
                    s += w * v.get(j as usize).copied().unwrap_or(0.0);
                }
                *o = s;
            }
        });
    }
}

/// The values at every vertex where `Σ w (u_i − u_j) = s_i` at each vertex
/// not `pinned`, the pinned held: `weights` each edge's, `source` each
/// vertex's, none where `None`; the residual taken to `tolerance` of the
/// right-hand side's size, in at most `max_iterations` steps.
pub(super) fn solve(
    weights: &[(u32, u32, f64)],
    pinned: &[Option<f64>],
    source: Option<&[f64]>,
    (tolerance, max_iterations): (f64, u32),
) -> Solved {
    let count = pinned.len();
    let mut unknown = vec![u32::MAX; count];
    let mut free = 0u32;
    for (u, p) in unknown.iter_mut().zip(pinned) {
        if p.is_none() {
            *u = free;
            free += 1;
        }
    }
    let un = |v: u32| unknown.get(v as usize).copied().unwrap_or(u32::MAX);
    let pin = |v: u32| pinned.get(v as usize).copied().flatten();
    let (a, rhs) = system(weights, pinned, source);
    let mut x = vec![0.0; rhs.len()];
    let pre = Pre::of(&a);
    let (iterations, _, converged) = pcg(&a, &pre, &rhs, &mut x, (tolerance, max_iterations));
    let values = (0..count)
        .map(|v| {
            let v = u32::try_from(v).unwrap_or(u32::MAX);
            pin(v).unwrap_or_else(|| x.get(un(v) as usize).copied().unwrap_or(f64::NAN))
        })
        .collect();
    Solved {
        values,
        iterations,
        converged,
    }
}

/// The system [`solve`] solves: its matrix over the vertices not `pinned`,
/// in their order, and its right-hand side.
fn system(
    weights: &[(u32, u32, f64)],
    pinned: &[Option<f64>],
    source: Option<&[f64]>,
) -> (Rows, Vec<f64>) {
    let count = pinned.len();
    // Each free vertex's unknown.
    let mut unknown = vec![u32::MAX; count];
    let mut free = 0u32;
    for (u, p) in unknown.iter_mut().zip(pinned) {
        if p.is_none() {
            *u = free;
            free += 1;
        }
    }
    let n = free as usize;
    let un = |v: u32| unknown.get(v as usize).copied().unwrap_or(u32::MAX);
    let pin = |v: u32| pinned.get(v as usize).copied().flatten();
    let mut diagonal = vec![0.0; n];
    let mut rhs = vec![0.0; n];
    if let Some(s) = source {
        for (v, &x) in s.iter().enumerate() {
            let u = un(u32::try_from(v).unwrap_or(u32::MAX));
            if let Some(r) = rhs.get_mut(u as usize) {
                *r += x;
            }
        }
    }
    // Rows by unknown: (column, entry), off the diagonal; each row's in
    // order of column, as the weights come in order of their pair.
    let mut off: Vec<Vec<(u32, f64)>> = vec![Vec::new(); n];
    for &(a, b, w) in weights {
        for (i, j) in [(a, b), (b, a)] {
            let ui = un(i);
            if ui == u32::MAX {
                continue;
            }
            if let Some(d) = diagonal.get_mut(ui as usize) {
                *d += w;
            }
            let uj = un(j);
            if uj == u32::MAX {
                if let (Some(r), Some(p)) = (rhs.get_mut(ui as usize), pin(j)) {
                    *r += w * p;
                }
            } else if let Some(row) = off.get_mut(ui as usize) {
                row.push((uj, -w));
            }
        }
    }
    let mut start = Vec::with_capacity(n + 1);
    start.push(0);
    let (mut cols, mut vals) = (Vec::new(), Vec::new());
    for row in off {
        for (j, a) in row {
            cols.push(j);
            vals.push(a);
        }
        start.push(cols.len());
    }
    let a = Rows {
        diagonal,
        start,
        cols,
        vals,
    };
    (a, rhs)
}

/// The preconditioner.
enum Pre {
    /// The diagonal's inverse.
    Diagonal(Vec<f64>),
    /// An incomplete Cholesky factor.
    Factor(Factor),
    /// A multigrid cycle.
    Multigrid(Hierarchy),
}

impl Pre {
    /// `a`'s incomplete Cholesky factor, or its diagonal where the factor
    /// breaks down, which on a matrix whose entries off the diagonal are none
    /// of them positive, as the Delaunay weights make it, it does not.
    fn of(a: &Rows) -> Self {
        if a.diagonal.len() >= MULTIGRID_FROM
            && let Some(h) = Hierarchy::of(a.whole())
        {
            return Self::Multigrid(h);
        }
        if let Some(f) = Factor::of(a) {
            return Self::Factor(f);
        }
        Self::Diagonal(
            a.diagonal
                .iter()
                .map(|&d| if d > 0.0 { 1.0 / d } else { 1.0 })
                .collect(),
        )
    }

    /// `z = M⁻¹ r`.
    fn apply(&self, r: &[f64], z: &mut [f64]) {
        match self {
            Self::Diagonal(inverse) => {
                z.par_chunks_mut(ROWS)
                    .zip(r.par_chunks(ROWS))
                    .zip(inverse.par_chunks(ROWS))
                    .for_each(|((z, r), m)| {
                        for ((zi, ri), mi) in z.iter_mut().zip(r).zip(m) {
                            *zi = ri * mi;
                        }
                    });
            }
            Self::Factor(f) => f.apply(r, z),
            Self::Multigrid(h) => h.apply(r, z),
        }
    }
}

/// An incomplete Cholesky factor `L` of a matrix, `L Lᵀ` near it, on the
/// pattern of its lower part, in the order of its rows: column `k` below
/// the diagonal on the pattern of row `k` right of it, and what would fall
/// outside the pattern dropped. Made and applied on one thread, in order.
struct Factor {
    pivot: Vec<f64>,
    start: Vec<usize>,
    rows: Vec<u32>,
    vals: Vec<f64>,
}

impl Factor {
    fn of(a: &Rows) -> Option<Self> {
        let n = a.diagonal.len();
        let mut start = Vec::with_capacity(n + 1);
        start.push(0);
        let (mut rows, mut vals) = (Vec::new(), Vec::new());
        for i in 0..n {
            let (cols, v) = a.row(i);
            for (&j, &x) in cols.iter().zip(v) {
                if j as usize > i {
                    rows.push(j);
                    vals.push(x);
                }
            }
            start.push(rows.len());
        }
        let mut pivot = a.diagonal.clone();
        for k in 0..n {
            let p = pivot.get(k).copied()?;
            if !(p > 0.0 && p.is_finite()) {
                return None;
            }
            let lkk = p.sqrt();
            *pivot.get_mut(k)? = lkk;
            let (s, e) = (*start.get(k)?, *start.get(k + 1)?);
            for x in vals.get_mut(s..e)? {
                *x /= lkk;
            }
            for e1 in s..e {
                let (i, li) = (*rows.get(e1)? as usize, *vals.get(e1)?);
                *pivot.get_mut(i)? -= li * li;
                for e2 in s..e1 {
                    let (j, lj) = (*rows.get(e2)? as usize, *vals.get(e2)?);
                    // Entry (i, j), i below j: row j's right of it.
                    let (js, je) = (*start.get(j)?, *start.get(j + 1)?);
                    let at = rows
                        .get(js..je)?
                        .binary_search(&u32::try_from(i).ok()?)
                        .ok();
                    if let Some(p) = at {
                        *vals.get_mut(js + p)? -= li * lj;
                    }
                }
            }
        }
        Some(Self {
            pivot,
            start,
            rows,
            vals,
        })
    }

    /// `z = (L Lᵀ)⁻¹ r`, forward then back, in order.
    fn apply(&self, r: &[f64], z: &mut [f64]) {
        z.copy_from_slice(r);
        let n = self.pivot.len();
        for k in 0..n {
            let (s, e) = (
                self.start.get(k).copied().unwrap_or(0),
                self.start.get(k + 1).copied().unwrap_or(0),
            );
            let Some(zk) = z.get_mut(k) else { continue };
            *zk /= self.pivot.get(k).copied().unwrap_or(1.0);
            let y = *zk;
            for (&i, &l) in self
                .rows
                .get(s..e)
                .unwrap_or(&[])
                .iter()
                .zip(self.vals.get(s..e).unwrap_or(&[]))
            {
                if let Some(zi) = z.get_mut(i as usize) {
                    *zi -= l * y;
                }
            }
        }
        for k in (0..n).rev() {
            let (s, e) = (
                self.start.get(k).copied().unwrap_or(0),
                self.start.get(k + 1).copied().unwrap_or(0),
            );
            let mut t = z.get(k).copied().unwrap_or(0.0);
            for (&i, &l) in self
                .rows
                .get(s..e)
                .unwrap_or(&[])
                .iter()
                .zip(self.vals.get(s..e).unwrap_or(&[]))
            {
                t -= l * z.get(i as usize).copied().unwrap_or(0.0);
            }
            if let Some(zk) = z.get_mut(k) {
                *zk = t / self.pivot.get(k).copied().unwrap_or(1.0);
            }
        }
    }
}

/// `A x = b` by conjugate gradients preconditioned by `pre`, from `x` as
/// given: the steps taken, the residual's size over `b`'s, and whether it
/// came within `tolerance` of it. Every sum over the unknowns is taken in
/// their order, on one thread, so the same on any number.
fn pcg(
    a: &Rows,
    pre: &Pre,
    b: &[f64],
    x: &mut [f64],
    (tolerance, max_iterations): (f64, u32),
) -> (u32, f64, bool) {
    let n = b.len();
    let dot = |a: &[f64], c: &[f64]| a.iter().zip(c).map(|(p, q)| p * q).sum::<f64>();
    let norm_b = dot(b, b).sqrt();
    if n == 0 || norm_b == 0.0 {
        x.iter_mut().for_each(|v| *v = 0.0);
        return (0, 0.0, true);
    }
    let mut ax = vec![0.0; n];
    a.times(x, &mut ax);
    let mut r: Vec<f64> = b.iter().zip(&ax).map(|(p, q)| p - q).collect();
    let mut z = vec![0.0; n];
    pre.apply(&r, &mut z);
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    let mut ap = vec![0.0; n];
    let mut residual = dot(&r, &r).sqrt() / norm_b;
    let mut k = 0;
    while k < max_iterations && residual > tolerance {
        a.times(&p, &mut ap);
        let pap = dot(&p, &ap);
        if !(pap.is_finite() && pap > 0.0) {
            break;
        }
        let alpha = rz / pap;
        x.par_chunks_mut(ROWS)
            .zip(r.par_chunks_mut(ROWS))
            .zip(p.par_chunks(ROWS).zip(ap.par_chunks(ROWS)))
            .for_each(|((x, r), (p, ap))| {
                for ((xi, ri), (pi, api)) in x.iter_mut().zip(r.iter_mut()).zip(p.iter().zip(ap)) {
                    *xi += alpha * pi;
                    *ri -= alpha * api;
                }
            });
        pre.apply(&r, &mut z);
        let rz_next = dot(&r, &z);
        let beta = rz_next / rz;
        rz = rz_next;
        p.par_chunks_mut(ROWS)
            .zip(z.par_chunks(ROWS))
            .for_each(|(p, z)| {
                for (pi, zi) in p.iter_mut().zip(z) {
                    *pi = zi + beta * *pi;
                }
            });
        residual = dot(&r, &r).sqrt() / norm_b;
        k += 1;
    }
    (k, residual, residual <= tolerance)
}

#[cfg(test)]
#[allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;

    /// A path of five free vertices between two pinned ones, the pinned at
    /// nought and six: its matrix is tridiagonal, its incomplete factor
    /// the whole factor, so the first step solves it, and the values rise
    /// by one a vertex.
    #[test]
    fn on_a_path_the_incomplete_factor_is_exact() {
        let weights: Vec<(u32, u32, f64)> = (0..6).map(|i| (i, i + 1, 1.0)).collect();
        let mut pinned = vec![None; 7];
        pinned[0] = Some(0.0);
        pinned[6] = Some(6.0);
        let s = solve(&weights, &pinned, None, (1e-12, 100));
        assert!(s.converged && s.iterations <= 1, "{} steps", s.iterations);
        for (i, v) in s.values.iter().enumerate() {
            assert!((v - i as f64).abs() < 1e-12, "{v} at {i}");
        }
    }

    /// A square lattice `n` vertices a side, each joined to its four
    /// neighbours with weight one and, across each cell, by a diagonal of
    /// weight `across`: the weights, in order of their pair.
    fn lattice(n: u32, across: f64) -> Vec<(u32, u32, f64)> {
        let at = |x: u32, y: u32| y * n + x;
        let mut weights = Vec::new();
        for y in 0..n {
            for x in 0..n {
                if x + 1 < n {
                    weights.push((at(x, y), at(x + 1, y), 1.0));
                }
                if y + 1 < n {
                    weights.push((at(x, y), at(x, y + 1), 1.0));
                }
                if x + 1 < n && y + 1 < n && across > 0.0 {
                    weights.push((at(x, y), at(x + 1, y + 1), across));
                }
            }
        }
        weights.sort_by_key(|&(a, b, _)| (a, b));
        weights
    }

    /// On a lattice of forty thousand vertices, its left side held at nought
    /// and its right at one, the answer rises evenly from side to side; a
    /// multigrid cycle brings conjugate gradients there in a few dozen
    /// steps, and to the values the incomplete factor does in hundreds.
    #[test]
    fn a_large_system_is_solved_in_few_steps_by_multigrid() {
        let n = 200u32;
        let weights = lattice(n, 0.0);
        let pinned: Vec<Option<f64>> = (0..n * n)
            .map(|v| match v % n {
                0 => Some(0.0),
                x if x == n - 1 => Some(1.0),
                _ => None,
            })
            .collect();
        let s = solve(&weights, &pinned, None, (1e-10, 10_000));
        assert!(s.converged, "not solved in {} steps", s.iterations);
        assert!(s.iterations <= 40, "{} steps", s.iterations);
        for (v, u) in s.values.iter().enumerate() {
            let want = f64::from(u32::try_from(v).unwrap() % n) / f64::from(n - 1);
            assert!((u - want).abs() < 1e-8, "{u} at {v}, not {want}");
        }
    }

    /// With a source at every vertex and the lattice's whole rim held at
    /// nought, its cells crossed by diagonals too, multigrid's answer is the
    /// incomplete factor's, to what both are solved to.
    #[test]
    fn multigrid_and_the_incomplete_factor_agree() {
        let n = 90u32;
        let weights = lattice(n, 0.25);
        let rim = |v: u32| v.is_multiple_of(n) || v % n == n - 1 || v / n == 0 || v / n == n - 1;
        let pinned: Vec<Option<f64>> = (0..n * n).map(|v| rim(v).then_some(0.0)).collect();
        let source = vec![1.0; (n * n) as usize];
        let s = solve(&weights, &pinned, Some(&source), (1e-11, 10_000));
        assert!(s.converged && s.iterations <= 40, "{} steps", s.iterations);
        // The same system with the incomplete factor alone.
        let (a, rhs) = system(&weights, &pinned, Some(&source));
        let factor = Pre::Factor(Factor::of(&a).unwrap());
        let mut x = vec![0.0; rhs.len()];
        let (steps, _, converged) = pcg(&a, &factor, &rhs, &mut x, (1e-11, 10_000));
        assert!(converged && steps > s.iterations, "{steps} steps");
        let free: Vec<f64> = s
            .values
            .iter()
            .zip(&pinned)
            .filter(|(_, p)| p.is_none())
            .map(|(v, _)| *v)
            .collect();
        let top = x.iter().copied().fold(0.0, f64::max);
        for (u, v) in free.iter().zip(&x) {
            assert!((u - v).abs() < 1e-8 * top, "{u} and {v}");
        }
    }

    /// On small systems, under the size multigrid is used from, and with
    /// weights a thousand to one apart from edge to edge, as slivers beside
    /// good triangles make them, a multigrid cycle and the incomplete factor
    /// bring conjugate gradients to the same answer.
    #[test]
    fn on_small_uneven_systems_multigrid_and_the_factor_agree() {
        for n in [24u32, 37, 60] {
            let mut weights = lattice(n, 0.5);
            for (k, w) in weights.iter_mut().enumerate() {
                let uneven = [1.0, 30.0, 0.001, 4.0, 1000.0, 0.2, 7.0];
                w.2 *= uneven[(k * 5 + 3) % uneven.len()];
            }
            // One corner region held at nought, one vertex at one.
            let pinned: Vec<Option<f64>> = (0..n * n)
                .map(|v| match (v % n, v / n) {
                    (x, y) if x + y < 3 => Some(0.0),
                    (x, y) if x == n - 2 && y == n - 3 => Some(1.0),
                    _ => None,
                })
                .collect();
            let (a, rhs) = system(&weights, &pinned, None);
            assert!(a.diagonal.len() < MULTIGRID_FROM);
            let solved_by = |pre: &Pre| {
                let mut x = vec![0.0; rhs.len()];
                let (steps, _, converged) = pcg(&a, pre, &rhs, &mut x, (1e-12, 20_000));
                assert!(converged, "{n}: not solved in {steps} steps");
                x
            };
            let by_factor = solved_by(&Pre::Factor(Factor::of(&a).unwrap()));
            let by_multigrid = solved_by(&Pre::Multigrid(Hierarchy::of(a.whole()).unwrap()));
            for (u, v) in by_factor.iter().zip(&by_multigrid) {
                assert!((u - v).abs() < 1e-7, "{n}: {u} and {v}");
                assert!((-1e-9..=1.0 + 1e-9).contains(v), "{n}: {v}");
            }
        }
    }
}
