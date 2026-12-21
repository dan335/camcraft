//! A multigrid preconditioner for the blend's system, by smoothed
//! aggregation.
//!
//! The blend's matrix is a graph Laplacian with Dirichlet rows taken out:
//! symmetric, positive definite, nothing off its diagonal positive. Conjugate
//! gradients preconditioned by an incomplete factor take a number of steps
//! that grows with the mesh's width in triangles, thousands on a large part;
//! preconditioned by one multigrid cycle, a number that hardly grows at all.
//!
//! The levels are made from the matrix alone, with no geometry. At each, the
//! unknowns are gathered into aggregates, an unknown and those it is strongly
//! joined to, in the order of their numbers; the coarse unknowns are the
//! aggregates; a coarse value is carried to the fine ones by the aggregate's
//! indicator smoothed with one damped Jacobi step, `P = (I − ω D⁻¹A) T`; and
//! the coarse matrix is `PᵀAP`. One cycle is a forward Gauss–Seidel sweep,
//! the coarse correction, and a backward sweep, which keeps the
//! preconditioner symmetric as conjugate gradients need; the coarsest level
//! is solved by a dense Cholesky factor.
//!
//! Every step is the same on any number of threads: the aggregates and the
//! sweeps are made on one, in order, and what is shared among threads is row
//! by row, each row's sum taken in its own fixed order.
use std::sync::Mutex;

use rayon::prelude::*;

/// How many rows a thread works at once: fixed, so the work is cut the same
/// on any number.
const ROWS: usize = 4096;

/// How strongly two unknowns are joined for one to gather the other, as a
/// share of the root of their diagonals' product, at the finest level;
/// halved at each level up, as the standard is.
const STRENGTH: f64 = 0.08;

/// The most unknowns the coarsest level has for its dense factor.
const COARSEST: usize = 400;

/// The most levels.
const LEVELS: usize = 24;

/// A level is only made where it has at most this share of the unknowns of
/// the one below it.
const SHRINKS: f64 = 0.7;

/// Entry `i` of `v`; nought where it has none, which the matrices' builders
/// leave no way to.
#[inline]
fn at(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(0.0)
}

/// A sparse matrix by rows, every entry, its columns increasing in a row.
pub(super) struct Csr {
    pub columns: usize,
    pub start: Vec<usize>,
    pub cols: Vec<u32>,
    pub vals: Vec<f64>,
}

impl Csr {
    fn rows(&self) -> usize {
        self.start.len().saturating_sub(1)
    }

    fn row(&self, i: usize) -> (&[u32], &[f64]) {
        let a = self.start.get(i).copied().unwrap_or(0);
        let b = self.start.get(i + 1).copied().unwrap_or(a);
        (
            self.cols.get(a..b).unwrap_or(&[]),
            self.vals.get(a..b).unwrap_or(&[]),
        )
    }

    /// From each row's entries, in order of row.
    fn of_rows(columns: usize, rows: Vec<Vec<(u32, f64)>>) -> Self {
        let count = rows.iter().map(Vec::len).sum();
        let mut start = Vec::with_capacity(rows.len() + 1);
        let (mut cols, mut vals) = (Vec::with_capacity(count), Vec::with_capacity(count));
        start.push(0);
        for row in rows {
            for (j, v) in row {
                cols.push(j);
                vals.push(v);
            }
            start.push(cols.len());
        }
        Self {
            columns,
            start,
            cols,
            vals,
        }
    }

    /// `out = A v`.
    fn times(&self, v: &[f64], out: &mut [f64]) {
        out.par_chunks_mut(ROWS).enumerate().for_each(|(c, chunk)| {
            for (k, o) in chunk.iter_mut().enumerate() {
                let (cols, vals) = self.row(c * ROWS + k);
                let mut s = 0.0;
                for (&j, &a) in cols.iter().zip(vals) {
                    s += a * at(v, j as usize);
                }
                *o = s;
            }
        });
    }

    /// `out += A v`.
    fn add_times(&self, v: &[f64], out: &mut [f64]) {
        out.par_chunks_mut(ROWS).enumerate().for_each(|(c, chunk)| {
            for (k, o) in chunk.iter_mut().enumerate() {
                let (cols, vals) = self.row(c * ROWS + k);
                let mut s = 0.0;
                for (&j, &a) in cols.iter().zip(vals) {
                    s += a * at(v, j as usize);
                }
                *o += s;
            }
        });
    }

    /// `out = b − A x`.
    fn residual(&self, b: &[f64], x: &[f64], out: &mut [f64]) {
        out.par_chunks_mut(ROWS).enumerate().for_each(|(c, chunk)| {
            for (k, o) in chunk.iter_mut().enumerate() {
                let i = c * ROWS + k;
                let (cols, vals) = self.row(i);
                let mut s = at(b, i);
                for (&j, &a) in cols.iter().zip(vals) {
                    s -= a * at(x, j as usize);
                }
                *o = s;
            }
        });
    }

    /// Its transpose.
    fn transposed(&self) -> Self {
        let mut start = vec![0usize; self.columns + 1];
        // How many entries each column has, one place on; then where each
        // column's begin.
        for &j in &self.cols {
            if let Some(count) = start.get_mut(j as usize + 1) {
                *count += 1;
            }
        }
        let mut before = 0;
        for s in &mut start {
            before += *s;
            *s = before;
        }
        let mut next = start.clone();
        let mut cols = vec![0u32; self.cols.len()];
        let mut vals = vec![0.0; self.vals.len()];
        for i in 0..self.rows() {
            let (c, v) = self.row(i);
            for (&j, &a) in c.iter().zip(v) {
                let Some(place) = next.get_mut(j as usize) else {
                    continue;
                };
                if let (Some(col), Some(val)) = (cols.get_mut(*place), vals.get_mut(*place)) {
                    *col = u32::try_from(i).unwrap_or(u32::MAX);
                    *val = a;
                }
                *place += 1;
            }
        }
        Self {
            columns: self.rows(),
            start,
            cols,
            vals,
        }
    }

    /// `self · other`, row by row among threads: each row's products
    /// gathered in the order of its entries and summed by column in that
    /// order.
    fn product(&self, other: &Self) -> Self {
        let rows: Vec<Vec<(u32, f64)>> = (0..self.rows())
            .into_par_iter()
            .with_min_len(ROWS)
            .map(|i| {
                let (cols, vals) = self.row(i);
                let mut found: Vec<(u32, f64)> = Vec::new();
                for (&k, &a) in cols.iter().zip(vals) {
                    let (c, v) = other.row(k as usize);
                    found.extend(c.iter().zip(v).map(|(&j, &b)| (j, a * b)));
                }
                // A stable sort: equal columns stay in the order found.
                found.sort_by_key(|&(j, _)| j);
                let mut row: Vec<(u32, f64)> = Vec::with_capacity(found.len());
                for (j, v) in found {
                    match row.last_mut() {
                        Some((last, sum)) if *last == j => *sum += v,
                        _ => row.push((j, v)),
                    }
                }
                row
            })
            .collect();
        Self::of_rows(other.columns, rows)
    }

    /// Its diagonal; `None` where an entry of it is missing, or not
    /// positive and finite.
    fn diagonal(&self) -> Option<Vec<f64>> {
        (0..self.rows())
            .map(|i| {
                let (cols, vals) = self.row(i);
                let at = cols.binary_search(&u32::try_from(i).ok()?).ok()?;
                let d = *vals.get(at)?;
                (d > 0.0 && d.is_finite()).then_some(d)
            })
            .collect()
    }
}

/// A level of the hierarchy: its matrix and diagonal, and how the next
/// coarser level's values are carried to it and its residual back.
struct Level {
    a: Csr,
    diagonal: Vec<f64>,
    up: Csr,
    down: Csr,
}

/// What a cycle works in at a level: the right-hand side, the answer and
/// the residual.
#[derive(Default)]
struct Work {
    b: Vec<f64>,
    x: Vec<f64>,
    r: Vec<f64>,
}

/// The levels of a matrix, finest first, and the coarsest solved directly.
pub(super) struct Hierarchy {
    levels: Vec<Level>,
    coarsest: Csr,
    coarsest_diagonal: Vec<f64>,
    /// The coarsest matrix's Cholesky factor, row by row, its lower part;
    /// none where it could not be made, and sweeps stand in for it.
    factor: Option<Vec<f64>>,
    work: Mutex<Vec<Work>>,
}

impl Hierarchy {
    /// The hierarchy of `a`; `None` where its diagonal is not positive, or
    /// no level could be made of it.
    pub(super) fn of(a: Csr) -> Option<Self> {
        let mut levels: Vec<Level> = Vec::new();
        let mut a = a;
        let mut diagonal = a.diagonal()?;
        let mut strength = STRENGTH;
        while a.rows() > COARSEST && levels.len() < LEVELS {
            let Some(up) = carried(&a, &diagonal, strength) else {
                break;
            };
            let down = up.transposed();
            let coarse = down.product(&a.product(&up));
            let Some(coarse_diagonal) = coarse.diagonal() else {
                break;
            };
            levels.push(Level {
                a,
                diagonal,
                up,
                down,
            });
            a = coarse;
            diagonal = coarse_diagonal;
            strength *= 0.5;
        }
        if levels.is_empty() {
            return None;
        }
        let factor = (a.rows() <= 2 * COARSEST).then(|| cholesky(&a)).flatten();
        let mut work: Vec<Work> = levels
            .iter()
            .map(|l| l.a.rows())
            .chain([a.rows()])
            .map(|n| Work {
                b: vec![0.0; n],
                x: vec![0.0; n],
                r: vec![0.0; n],
            })
            .collect();
        work.shrink_to_fit();
        Some(Self {
            levels,
            coarsest: a,
            coarsest_diagonal: diagonal,
            factor,
            work: Mutex::new(work),
        })
    }

    /// `z = M⁻¹ r`: one cycle from nought.
    pub(super) fn apply(&self, r: &[f64], z: &mut [f64]) {
        let Ok(mut work) = self.work.lock() else {
            z.copy_from_slice(r);
            return;
        };
        let depth = self.levels.len();
        if let Some(w) = work.first_mut() {
            w.b.copy_from_slice(r);
        }
        for (l, level) in self.levels.iter().enumerate() {
            let (here, coarser) = work.split_at_mut(l + 1);
            let (Some(w), Some(next)) = (here.last_mut(), coarser.first_mut()) else {
                continue;
            };
            forward(&level.a, &level.diagonal, &w.b, &mut w.x);
            level.a.residual(&w.b, &w.x, &mut w.r);
            level.down.times(&w.r, &mut next.b);
        }
        if let Some(w) = work.get_mut(depth) {
            match &self.factor {
                Some(factor) => solved(factor, &w.b, &mut w.x),
                None => {
                    forward(&self.coarsest, &self.coarsest_diagonal, &w.b, &mut w.x);
                    for _ in 0..4 {
                        backward(&self.coarsest, &self.coarsest_diagonal, &w.b, &mut w.x);
                        again(&self.coarsest, &self.coarsest_diagonal, &w.b, &mut w.x);
                    }
                    backward(&self.coarsest, &self.coarsest_diagonal, &w.b, &mut w.x);
                }
            }
        }
        for (l, level) in self.levels.iter().enumerate().rev() {
            let (here, coarser) = work.split_at_mut(l + 1);
            let (Some(w), Some(next)) = (here.last_mut(), coarser.first()) else {
                continue;
            };
            level.up.add_times(&next.x, &mut w.x);
            backward(&level.a, &level.diagonal, &w.b, &mut w.x);
        }
        if let Some(w) = work.first() {
            z.copy_from_slice(&w.x);
        }
    }
}

/// A forward Gauss–Seidel sweep of `a x = b` from nought: `x` need not be
/// nought on entry.
fn forward(a: &Csr, diagonal: &[f64], b: &[f64], x: &mut [f64]) {
    for (i, (&bi, &di)) in b.iter().zip(diagonal).enumerate() {
        let (cols, vals) = a.row(i);
        let mut s = bi;
        for (&j, &v) in cols.iter().zip(vals) {
            let j = j as usize;
            if j >= i {
                break;
            }
            s -= v * at(x, j);
        }
        if let Some(xi) = x.get_mut(i) {
            *xi = s / di;
        }
    }
}

/// Row `i` of `a x = b` solved for its own unknown, the others as `x` has
/// them.
#[inline]
fn relaxed(a: &Csr, (i, bi, di): (usize, f64, f64), x: &mut [f64]) {
    let (cols, vals) = a.row(i);
    let mut s = bi;
    for (&j, &v) in cols.iter().zip(vals) {
        let j = j as usize;
        if j != i {
            s -= v * at(x, j);
        }
    }
    if let Some(xi) = x.get_mut(i) {
        *xi = s / di;
    }
}

/// A forward Gauss–Seidel sweep of `a x = b` from `x`.
fn again(a: &Csr, diagonal: &[f64], b: &[f64], x: &mut [f64]) {
    for (i, (&bi, &di)) in b.iter().zip(diagonal).enumerate() {
        relaxed(a, (i, bi, di), x);
    }
}

/// A backward Gauss–Seidel sweep of `a x = b` from `x`.
fn backward(a: &Csr, diagonal: &[f64], b: &[f64], x: &mut [f64]) {
    for (i, (&bi, &di)) in b.iter().zip(diagonal).enumerate().rev() {
        relaxed(a, (i, bi, di), x);
    }
}

/// Which aggregate each unknown of `a` is in, and how many there are: an
/// unknown none of whose strong neighbours is in one yet starts one with
/// them, in order of number; then each one left joins the aggregate of the
/// neighbour it is most strongly joined to, the least numbered where two
/// are as strong; then those still left start one each with their like
/// neighbours.
fn aggregates(a: &Csr, diagonal: &[f64], strength: f64) -> (Vec<u32>, usize) {
    const NONE: u32 = u32::MAX;
    let n = a.rows();
    let strong = |i: usize, j: usize, v: f64| {
        j != i && v * v >= strength * strength * at(diagonal, i) * at(diagonal, j)
    };
    let which = |of: &[u32], i: usize| of.get(i).copied().unwrap_or(NONE);
    let put = |of: &mut [u32], i: usize, to: u32| {
        if let Some(slot) = of.get_mut(i) {
            *slot = to;
        }
    };
    let mut of = vec![NONE; n];
    let mut count = 0u32;
    for i in 0..n {
        if which(&of, i) != NONE {
            continue;
        }
        let (cols, vals) = a.row(i);
        let mut any = false;
        let free = cols.iter().zip(vals).all(|(&j, &v)| {
            let j = j as usize;
            if !strong(i, j, v) {
                return true;
            }
            any = true;
            which(&of, j) == NONE
        });
        if !free || !any {
            continue;
        }
        put(&mut of, i, count);
        for (&j, &v) in cols.iter().zip(vals) {
            if strong(i, j as usize, v) {
                put(&mut of, j as usize, count);
            }
        }
        count += 1;
    }
    let first = of.clone();
    for i in 0..n {
        if which(&of, i) != NONE {
            continue;
        }
        let (cols, vals) = a.row(i);
        let mut best: Option<(f64, u32)> = None;
        for (&j, &v) in cols.iter().zip(vals) {
            let to = which(&first, j as usize);
            if to != NONE && strong(i, j as usize, v) && best.is_none_or(|(w, _)| v.abs() > w) {
                best = Some((v.abs(), to));
            }
        }
        if let Some((_, to)) = best {
            put(&mut of, i, to);
        }
    }
    for i in 0..n {
        if which(&of, i) != NONE {
            continue;
        }
        put(&mut of, i, count);
        let (cols, vals) = a.row(i);
        for (&j, &v) in cols.iter().zip(vals) {
            if which(&of, j as usize) == NONE && strong(i, j as usize, v) {
                put(&mut of, j as usize, count);
            }
        }
        count += 1;
    }
    (of, count as usize)
}

/// How the values of the level above `a` are carried to it: each
/// aggregate's indicator smoothed by one damped Jacobi step of `a`, the
/// damping four thirds over the bound Gershgorin's circles give its largest
/// eigenvalue. `None` where the aggregates are too many to be worth a level.
fn carried(a: &Csr, diagonal: &[f64], strength: f64) -> Option<Csr> {
    let n = a.rows();
    let (of, count) = aggregates(a, diagonal, strength);
    #[allow(clippy::cast_precision_loss)]
    if count == 0 || count as f64 > SHRINKS * n as f64 {
        return None;
    }
    let bound = diagonal
        .iter()
        .enumerate()
        .map(|(i, d)| a.row(i).1.iter().map(|v| v.abs()).sum::<f64>() / d)
        .fold(0.0, f64::max);
    let omega = 4.0 / (3.0 * bound.max(1.0));
    let which = |i: usize| of.get(i).copied().unwrap_or(u32::MAX);
    let rows: Vec<Vec<(u32, f64)>> = (0..n)
        .into_par_iter()
        .with_min_len(ROWS)
        .map(|i| {
            let (cols, vals) = a.row(i);
            let mut row: Vec<(u32, f64)> = vec![(which(i), 1.0)];
            for (&j, &v) in cols.iter().zip(vals) {
                let to = which(j as usize);
                let add = -omega * v / at(diagonal, i);
                match row.iter_mut().find(|(t, _)| *t == to) {
                    Some((_, s)) => *s += add,
                    None => row.push((to, add)),
                }
            }
            row.sort_by_key(|&(t, _)| t);
            row
        })
        .collect();
    Some(Csr::of_rows(count, rows))
}

/// The Cholesky factor of `a`, dense, row by row, its lower part; `None`
/// where a pivot is not positive.
fn cholesky(a: &Csr) -> Option<Vec<f64>> {
    let n = a.rows();
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        let (cols, vals) = a.row(i);
        for (&j, &v) in cols.iter().zip(vals) {
            if (j as usize) <= i {
                *l.get_mut(i * n + j as usize)? = v;
            }
        }
    }
    for i in 0..n {
        for j in 0..=i {
            // Rows `i` and `j` up to column `j`.
            let mut s = *l.get(i * n + j)?;
            for (p, q) in l
                .get(i * n..i * n + j)?
                .iter()
                .zip(l.get(j * n..j * n + j)?)
            {
                s -= p * q;
            }
            if i == j {
                if !(s > 0.0 && s.is_finite()) {
                    return None;
                }
                *l.get_mut(i * n + i)? = s.sqrt();
            } else {
                let pivot = *l.get(j * n + j)?;
                *l.get_mut(i * n + j)? = s / pivot;
            }
        }
    }
    Some(l)
}

/// `x` where `L Lᵀ x = b`, `l` the factor [`cholesky`] made.
fn solved(l: &[f64], b: &[f64], x: &mut [f64]) {
    let n = b.len();
    for (i, &bi) in b.iter().enumerate() {
        let mut s = bi;
        for (p, q) in l.get(i * n..i * n + i).unwrap_or(&[]).iter().zip(x.iter()) {
            s -= p * q;
        }
        if let Some(xi) = x.get_mut(i) {
            *xi = s / at(l, i * n + i);
        }
    }
    for i in (0..n).rev() {
        let mut s = at(x, i);
        for k in i + 1..n {
            s -= at(l, k * n + i) * at(x, k);
        }
        if let Some(xi) = x.get_mut(i) {
            *xi = s / at(l, i * n + i);
        }
    }
}
