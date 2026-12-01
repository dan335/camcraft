//! Highest and lowest points and saddles of a field on triangles, counted as
//! a piecewise linear field's are: by its ring of neighbours.
//!
//! A vertex away from the border is regular where its neighbours above it
//! make one piece of its ring and those below another; a lowest point where
//! none is below, a highest where none is above, and a saddle where they
//! make more than two pieces, of multiplicity one less than half their
//! count. A tie is broken by vertex number, the higher number above, so that
//! no two vertices are level (Tierny and Pascucci, *Generalized topological
//! simplification of scalar fields on surfaces*, 2012).

use std::cmp::Ordering;
use std::collections::HashMap;

/// What [`critical`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Critical {
    /// The highest points, by vertex.
    pub maxima: Vec<u32>,
    /// The lowest points.
    pub minima: Vec<u32>,
    /// The saddles, each with its multiplicity.
    pub saddles: Vec<(u32, u32)>,
    /// Vertices off the border whose triangles do not close round them in
    /// one ring: not counted.
    pub irregular: Vec<u32>,
}

impl Critical {
    /// Whether nothing is critical and every vertex was counted.
    pub fn is_none(&self) -> bool {
        self.maxima.is_empty()
            && self.minima.is_empty()
            && self.saddles.is_empty()
            && self.irregular.is_empty()
    }
}

/// Whether vertex `u` is above vertex `v` in `values`, one a vertex: the
/// higher value, and of two level the higher number. One order for every
/// comparison of the blend's vertices, the count's and the peak's
/// ([`highest`]), so that no two are level and the peak is a highest point
/// the count found.
fn above(values: &[f64], u: u32, v: u32) -> bool {
    let value = |n: u32| values.get(n as usize).copied().unwrap_or(f64::NAN);
    match value(u).total_cmp(&value(v)) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => u > v,
    }
}

/// The vertex of `values`, one a vertex, above every other in the count's
/// order ([`critical`]), among those of finite value; none where there is
/// none.
pub fn highest(values: &[f64]) -> Option<u32> {
    (0..u32::try_from(values.len()).unwrap_or(u32::MAX))
        .filter(|&n| values.get(n as usize).is_some_and(|v| v.is_finite()))
        .reduce(|top, n| if above(values, n, top) { n } else { top })
}

/// The critical vertices of `values`, one a vertex, on `faces`, each
/// turning one way, away from the vertices `on_border` says.
pub fn critical(faces: &[[u32; 3]], values: &[f64], on_border: &[bool]) -> Critical {
    let count = values.len();
    let mut round: Vec<Vec<u32>> = vec![Vec::new(); count];
    for (f, c) in (0u32..).zip(faces) {
        for &n in c {
            if let Some(r) = round.get_mut(n as usize) {
                r.push(f);
            }
        }
    }
    let above = |u: u32, v: u32| above(values, u, v);
    let mut out = Critical::default();
    for v in 0..u32::try_from(count).unwrap_or(0) {
        if on_border.get(v as usize).copied().unwrap_or(true) {
            continue;
        }
        // Its ring: each face's side across from it, in the face's turn.
        let mut next: HashMap<u32, u32> = HashMap::new();
        let mut ok = true;
        for &f in round.get(v as usize).map_or(&[][..], Vec::as_slice) {
            let Some(c) = faces.get(f as usize) else {
                continue;
            };
            let (u, w) = match c.iter().position(|&n| n == v) {
                Some(0) => (c[1], c[2]),
                Some(1) => (c[2], c[0]),
                _ => (c[0], c[1]),
            };
            if next.insert(u, w).is_some() {
                ok = false;
            }
        }
        let Some(&first) = next.keys().min() else {
            out.irregular.push(v);
            continue;
        };
        let mut ring = vec![first];
        let mut at = first;
        while let Some(&n) = next.get(&at) {
            if n == first || ring.len() > next.len() {
                break;
            }
            ring.push(n);
            at = n;
        }
        if !ok || ring.len() != next.len() || next.get(&at) != Some(&first) {
            out.irregular.push(v);
            continue;
        }
        let changes = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .filter(|&(&a, &b)| above(a, v) != above(b, v))
            .count();
        match changes {
            0 if above(first, v) => out.minima.push(v),
            0 => out.maxima.push(v),
            2 => {}
            c => out
                .saddles
                .push((v, u32::try_from(c / 2 - 1).unwrap_or(u32::MAX))),
        }
    }
    out
}
