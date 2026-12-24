//! The same vertices joined again along the surface until every triangle is
//! well shaped for a field: an intrinsic Delaunay triangulation.
//!
//! # Edge lengths only
//!
//! A triangulation here is its faces, each three vertices, and the length of
//! every edge; no vertex has a place. An edge between two faces is flipped
//! to join the other two corners of the pair, its length found by laying the
//! two triangles flat side by side, so the surface they cover is the same
//! surface, exactly: no vertex moves and the area is unchanged (Bobenko and
//! Springborn, *A discrete Laplace–Beltrami operator for simplicial
//! surfaces*, 2007; Sharp, Soliman and Crane, *Navigating intrinsic
//! triangulations*, 2019). An upright face is an ordinary face: only its
//! lengths are asked.
//!
//! # Delaunay
//!
//! An edge inside is Delaunay where the two angles across it sum to no more
//! than half a turn, which is where its cotangent weight is not negative. A
//! queue of edges, first every edge inside in order, each popped edge
//! flipped where it is not Delaunay and the four sides of its pair queued
//! again, ends with every edge inside Delaunay: each flip lowers a measure
//! that cannot fall for ever, and in practice there are about as many flips
//! as edges. Edges on the border are never flipped; neither is an edge the
//! caller fixes. The queue is bounded all the same, and says when it hits
//! its bound.
//!
//! # Triangles too thin to lay flat
//!
//! Where a triangle's lengths barely or do not satisfy the triangle
//! inequality, its angles are not to be trusted. The smallest length that
//! makes every triangle's two shorter sides longer than its longest by a
//! margin is added to every edge first: mollification (Sharp and Crane,
//! *A Laplacian for nonmanifold triangle meshes*, 2020). It is not a clamp
//! on the weights, and on a mesh with no such triangle it adds nothing.
//!
//! Cotangents are found from lengths with square roots alone, no
//! trigonometric function, so the same lengths give the same bits on any
//! machine.

use std::collections::VecDeque;

use rayon::prelude::*;

use crate::halves::Halves;

/// No twin: a half-edge on the border.
const NONE: u32 = u32::MAX;

/// How far below nought the sum of the two cotangents across an edge may be
/// and the edge still count as Delaunay: a rounding, so that four corners on
/// one circle are not flipped back and forth.
const ROUNDING: f64 = 1e-12;

/// What is wrong with faces that cannot be triangulated again.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Fault {
    /// A vertex number not below the count given.
    #[error("face {face} names vertex {vertex}, not below the count")]
    Vertex {
        /// The face.
        face: u32,
        /// The vertex it names.
        vertex: u32,
    },
    /// Two faces run the same way along one edge, or three meet at it: the
    /// faces are not one surface facing one way.
    #[error("the edge from {0} to {1} is had by two faces running the same way")]
    NotManifold(u32, u32),
    /// An edge's length is not a finite number at least nought: two
    /// vertices at one place are an edge of no length, which mollifying
    /// lengthens.
    #[error("the edge from {0} to {1} has no length")]
    Length(u32, u32),
}

/// A triangulation by edge lengths, flipped to Delaunay ([`Intrinsic::new`],
/// [`Intrinsic::delaunay`]).
#[derive(Debug, Clone)]
pub struct Intrinsic {
    /// Each face's three vertices, turning the way they were given.
    faces: Vec<[u32; 3]>,
    /// Each half-edge's twin, `NONE` on the border: half-edge `3f + k` runs
    /// from corner `k` of face `f` to corner `k + 1`.
    twin: Vec<u32>,
    /// Each half-edge's length.
    length: Vec<f64>,
    /// How many vertices.
    vertices: u32,
    /// What was added to every length to lay each triangle flat.
    mollified: f64,
}

/// What [`Intrinsic::delaunay`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Flipped {
    /// How many edges were flipped.
    pub flips: u64,
    /// How many edges were taken from the queue and tested.
    pub tested: u64,
    /// Whether it stopped at its bound with edges still to test.
    pub bounded: bool,
}

impl Intrinsic {
    /// `faces` over `vertices` vertices, each face's corners turning one way
    /// round the surface, every edge `length(a, b)` long. The lengths are
    /// mollified with `margin` times their mean (a ten-thousandth is the
    /// published choice).
    pub fn new(
        vertices: u32,
        faces: &[[u32; 3]],
        length: impl Fn(u32, u32) -> f64,
        margin: f64,
    ) -> Result<Self, Fault> {
        let (lengths, fault) = lengths_of(vertices, faces, length);
        let halves = Halves::of(vertices as usize, faces);
        // What is wrong first, going through the half-edges in order: that one
        // runs as another before it does is found before its length is asked.
        let doubled = halves.doubled();
        match (doubled, fault) {
            (Some(h), fault) if fault.as_ref().is_none_or(|&(at, _)| h <= at) => {
                let c = faces.get(h as usize / 3).copied().unwrap_or_default();
                return Err(Fault::NotManifold(corner(&c, h % 3), corner(&c, h % 3 + 1)));
            }
            (_, Some((_, fault))) => return Err(fault),
            _ => {}
        }
        let twin: Vec<u32> = faces
            .par_iter()
            .flat_map_iter(|&[a, b, c]| [(b, a), (c, b), (a, c)])
            .map(|(b, a)| halves.between(b, a).unwrap_or(NONE))
            .collect();
        drop(halves);
        let mut lengths = lengths;
        // A twin's length is its own, whichever way it was asked.
        for h in 0..u32::try_from(twin.len()).unwrap_or(0) {
            let t = get(&twin, h).unwrap_or(NONE);
            if t != NONE && t > h {
                let l = get(&lengths, h).unwrap_or(0.0);
                set(&mut lengths, t, l);
            }
        }
        let mut me = Self {
            faces: faces.to_vec(),
            twin,
            length: lengths,
            vertices,
            mollified: 0.0,
        };
        me.mollify(margin);
        Ok(me)
    }

    /// Adds to every length the least that makes each triangle's two shorter
    /// sides longer than its longest by `margin` times the mean length.
    fn mollify(&mut self, margin: f64) {
        let count = self.length.len();
        if count == 0 {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = self.length.iter().sum::<f64>() / count as f64;
        let m = margin * mean;
        let mut need: f64 = 0.0;
        for f in 0..self.face_count() {
            let [a, b, c] = self.sides(f);
            let (lo, mid, hi) = sorted(a, b, c);
            need = need.max(m + hi - lo - mid);
        }
        if need > 0.0 {
            for l in &mut self.length {
                *l += need;
            }
            self.mollified = need;
        }
    }

    /// How many faces.
    fn face_count(&self) -> u32 {
        u32::try_from(self.faces.len()).unwrap_or(0)
    }

    /// What was added to every length to lay each triangle flat.
    #[cfg(test)]
    fn mollified(&self) -> f64 {
        self.mollified
    }

    /// Face `f`'s corners.
    fn face(&self, f: u32) -> Option<[u32; 3]> {
        self.faces.get(usize::try_from(f).ok()?).copied()
    }

    /// Face `f`'s sides' lengths, side `k` from corner `k` to corner `k + 1`.
    fn sides(&self, f: u32) -> [f64; 3] {
        [0, 1, 2].map(|k| get(&self.length, 3 * f + k).unwrap_or(0.0))
    }

    /// Face `f`'s area, from its lengths.
    fn area(&self, f: u32) -> f64 {
        let [a, b, c] = self.sides(f);
        area(a, b, c)
    }

    /// Flips every edge inside that is not Delaunay, as the module's
    /// documentation says, testing at most `bound` edges.
    pub fn delaunay(&mut self, bound: u64) -> Flipped {
        let mut done = Flipped::default();
        let mut queue: VecDeque<u32> = (0..u32::try_from(self.twin.len()).unwrap_or(0))
            .filter(|&h| {
                let t = get(&self.twin, h).unwrap_or(NONE);
                t != NONE && h < t
            })
            .collect();
        while let Some(h) = queue.pop_front() {
            if done.tested >= bound {
                done.bounded = true;
                break;
            }
            done.tested += 1;
            if self.is_delaunay(h) {
                continue;
            }
            if let Some(outer) = self.flip(h) {
                done.flips += 1;
                queue.extend(outer);
            }
        }
        done
    }

    /// Whether the edge of half-edge `h` is on the border or Delaunay: the
    /// two angles across it sum to no more than half a turn.
    fn is_delaunay(&self, h: u32) -> bool {
        let t = get(&self.twin, h).unwrap_or(NONE);
        if t == NONE {
            return true;
        }
        self.cot_across(h) + self.cot_across(t) >= -ROUNDING
    }

    /// The cotangent of the angle across from half-edge `h` in its face.
    fn cot_across(&self, h: u32) -> f64 {
        let (f, k) = (h / 3, h % 3);
        let [l0, l1, l2] = self.sides(f);
        let side = |i: u32| match (k + i) % 3 {
            0 => l0,
            1 => l1,
            _ => l2,
        };
        cot(side(0), side(1), side(2))
    }

    /// Flips the edge of half-edge `h`, as the module's documentation says;
    /// the four sides of the pair after, by half-edge, to test again. `None`
    /// where it cannot be flipped: on the border.
    fn flip(&mut self, h: u32) -> Option<[u32; 4]> {
        let t = get(&self.twin, h).filter(|&t| t != NONE)?;
        let (fa, ka, fb, kb) = (h / 3, h % 3, t / 3, t % 3);
        let fac = self.face(fa)?;
        let fbc = self.face(fb)?;
        // Face A runs a, b, c with `h` from a to b; face B runs b, a, d.
        let (a, b, c) = (corner(&fac, ka), corner(&fac, ka + 1), corner(&fac, ka + 2));
        let d = corner(&fbc, kb + 2);
        // The two corners across are one vertex: the new edge would be a
        // loop.
        if c == d {
            return None;
        }
        let h_bc = 3 * fa + (ka + 1) % 3;
        let h_ca = 3 * fa + (ka + 2) % 3;
        let h_ad = 3 * fb + (kb + 1) % 3;
        let h_db = 3 * fb + (kb + 2) % 3;
        let l = |e: u32| get(&self.length, e).unwrap_or(0.0);
        let (ab, bc, ca, ad, db) = (l(h), l(h_bc), l(h_ca), l(h_ad), l(h_db));
        // Laid flat: a at the origin, b along x, c above, d below.
        let place = |to_a: f64, to_b: f64, up: f64| {
            let x = (ab * ab + to_a * to_a - to_b * to_b) / (2.0 * ab);
            let y = (to_a * to_a - x * x).max(0.0).sqrt();
            (x, up * y)
        };
        let (cx, cy) = place(ca, bc, 1.0);
        let (dx, dy) = place(ad, db, -1.0);
        let cd = (cx - dx).hypot(cy - dy);
        if !(cd.is_finite() && cd > 0.0) {
            return None;
        }
        // Each outer side: its twin and length, kept.
        let keep = |e: u32| (get(&self.twin, e).unwrap_or(NONE), l(e));
        let (s_ca, s_ad, s_db, s_bc) = (keep(h_ca), keep(h_ad), keep(h_db), keep(h_bc));
        // A becomes c, a, d and B becomes d, b, c; the new edge from d to c
        // in A and from c to d in B.
        *self.faces.get_mut(fa as usize)? = [c, a, d];
        *self.faces.get_mut(fb as usize)? = [d, b, c];
        let sides = [
            (3 * fa, s_ca),
            (3 * fa + 1, s_ad),
            (3 * fb, s_db),
            (3 * fb + 1, s_bc),
        ];
        for (e, (tw, len)) in sides {
            set(&mut self.twin, e, tw);
            set(&mut self.length, e, len);
            if tw != NONE {
                set(&mut self.twin, tw, e);
            }
        }
        let (na, nb) = (3 * fa + 2, 3 * fb + 2);
        set(&mut self.twin, na, nb);
        set(&mut self.twin, nb, na);
        set(&mut self.length, na, cd);
        set(&mut self.length, nb, cd);
        Some([3 * fa, 3 * fa + 1, 3 * fb, 3 * fb + 1])
    }

    /// Whether every edge inside is Delaunay.
    #[cfg(test)]
    fn all_delaunay(&self) -> bool {
        (0..u32::try_from(self.twin.len()).unwrap_or(0)).all(|h| self.is_delaunay(h))
    }

    /// The cotangent weights: each pair of vertices joined by an edge, the
    /// lower first, with half the sum of the cotangents of the angles across
    /// it, summed over every edge between the two; in order of the pair.
    pub fn weights(&self) -> Vec<(u32, u32, f64)> {
        let mut w: Vec<(u32, u32, f64)> = self
            .faces
            .par_iter()
            .zip(0..self.face_count())
            .flat_map_iter(|(c, f)| {
                (0..3).filter_map(move |k| {
                    let (a, b) = (corner(c, k), corner(c, k + 1));
                    (a != b).then(|| (a.min(b), a.max(b), 0.5 * self.cot_across(3 * f + k)))
                })
            })
            .collect();
        // One pair's stay in their faces' order, so they add up the same.
        w.par_sort_by_key(|x| (x.0, x.1));
        let mut out: Vec<(u32, u32, f64)> = Vec::with_capacity(w.len() / 2 + 1);
        for (a, b, x) in w {
            match out.last_mut() {
                Some(last) if last.0 == a && last.1 == b => last.2 += x,
                _ => out.push((a, b, x)),
            }
        }
        out
    }

    /// Each vertex's share of the area: a third of each face's round it.
    pub fn vertex_areas(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.vertices as usize];
        for f in 0..self.face_count() {
            let Some(c) = self.face(f) else { continue };
            let third = self.area(f) / 3.0;
            for n in c {
                if let Some(s) = out.get_mut(n as usize) {
                    *s += third;
                }
            }
        }
        out
    }
}

/// Each half-edge's `length(a, b)`, by its number, over `faces` of vertices
/// below `vertices`, up to the first that names another vertex or has no
/// length: which that is, and what is wrong with it.
fn lengths_of(
    vertices: u32,
    faces: &[[u32; 3]],
    length: impl Fn(u32, u32) -> f64,
) -> (Vec<f64>, Option<(u32, Fault)>) {
    let mut lengths = Vec::with_capacity(faces.len() * 3);
    for (f, c) in (0u32..).zip(faces) {
        for k in 0..3 {
            let (a, b) = (corner(c, k), corner(c, k + 1));
            if a >= vertices || b >= vertices {
                let vertex = a.max(b);
                let fault = Fault::Vertex { face: f, vertex };
                return (lengths, Some((3 * f + k, fault)));
            }
            let l = length(a, b);
            if !(l.is_finite() && l >= 0.0) {
                return (lengths, Some((3 * f + k, Fault::Length(a, b))));
            }
            lengths.push(l);
        }
    }
    (lengths, None)
}

/// Corner `k` of `c`, round from 0.
fn corner(c: &[u32; 3], k: u32) -> u32 {
    match k % 3 {
        0 => c[0],
        1 => c[1],
        _ => c[2],
    }
}

fn get<T: Copy>(v: &[T], i: u32) -> Option<T> {
    v.get(usize::try_from(i).ok()?).copied()
}

fn set<T>(v: &mut [T], i: u32, x: T) {
    if let Some(s) = usize::try_from(i).ok().and_then(|i| v.get_mut(i)) {
        *s = x;
    }
}

/// `a`, `b` and `c` from least to most.
fn sorted(a: f64, b: f64, c: f64) -> (f64, f64, f64) {
    let lo = a.min(b).min(c);
    let hi = a.max(b).max(c);
    (lo, a + b + c - lo - hi, hi)
}

/// The area of a triangle with sides `a`, `b` and `c`, by Heron's formula
/// in the form that keeps its digits on a thin triangle; nought where the
/// sides do not close.
pub fn area(a: f64, b: f64, c: f64) -> f64 {
    let (c, b, a) = sorted(a, b, c);
    // a ≥ b ≥ c.
    let q = (a + (b + c)) * (c - (a - b)) * (c + (a - b)) * (a + (b - c));
    0.25 * q.max(0.0).sqrt()
}

/// The cotangent of the angle across from side `opposite` in a triangle whose
/// other sides are `s` and `t`: `(s² + t² − opposite²) / 4A`; nought on a
/// triangle with no area.
pub fn cot(opposite: f64, s: f64, t: f64) -> f64 {
    let a = area(opposite, s, t);
    if a > 0.0 {
        (s * s + t * t - opposite * opposite) / (4.0 * a)
    } else {
        0.0
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests {
    use super::*;
    use glam::DVec3;

    /// Points on an ellipse joined as a fan from the first: slivers.
    fn fan(n: u32, a: f64, b: f64) -> (Vec<DVec3>, Vec<[u32; 3]>) {
        let points: Vec<DVec3> = (0..n)
            .map(|i| {
                let t = std::f64::consts::TAU * f64::from(i) / f64::from(n);
                DVec3::new(a * t.cos(), b * t.sin(), 0.0)
            })
            .collect();
        let faces = (1..n - 1).map(|i| [0, i, i + 1]).collect();
        (points, faces)
    }

    fn build(points: &[DVec3], faces: &[[u32; 3]]) -> Intrinsic {
        Intrinsic::new(
            u32::try_from(points.len()).unwrap(),
            faces,
            |a, b| points[a as usize].distance(points[b as usize]),
            1e-4,
        )
        .unwrap()
    }

    fn total_area(t: &Intrinsic) -> f64 {
        (0..t.face_count()).map(|f| t.area(f)).sum()
    }

    #[test]
    fn a_fan_of_slivers_ends_delaunay() {
        let (points, faces) = fan(40, 50.0, 20.0);
        let mut t = build(&points, &faces);
        assert!(!t.all_delaunay());
        let done = t.delaunay(1_000_000);
        assert!(!done.bounded);
        assert!(done.flips > 0);
        assert!(t.all_delaunay());
        // Every weight not negative inside: the maximum principle holds.
        // (Border edges may keep a negative weight; none here is obtuse.)
        for f in 0..t.face_count() {
            for k in 0..3 {
                let h = 3 * f + k;
                if t.twin[h as usize] != NONE {
                    let tw = t.twin[h as usize];
                    assert!(t.cot_across(h) + t.cot_across(tw) >= -1e-9);
                }
            }
        }
    }

    #[test]
    fn on_a_flat_mesh_flips_keep_the_area_and_true_lengths() {
        let (points, faces) = fan(30, 40.0, 10.0);
        let mut t = build(&points, &faces);
        assert_eq!(t.mollified(), 0.0);
        let before = total_area(&t);
        t.delaunay(1_000_000);
        let after = total_area(&t);
        assert!((before - after).abs() < 1e-9 * before, "{before} {after}");
        // On a flat convex patch a flipped edge is the straight line between
        // its ends.
        for f in 0..t.face_count() {
            let c = t.face(f).unwrap();
            let s = t.sides(f);
            for k in 0..3 {
                let (a, b) = (corner(&c, k), corner(&c, k + 1));
                let true_length = points[a as usize].distance(points[b as usize]);
                assert!((s[k as usize] - true_length).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn a_folded_mesh_ends_delaunay_with_its_area() {
        // A strip of slivers folded over a right angle: lengths only.
        let mut points = Vec::new();
        for i in 0..20 {
            let x = f64::from(i) * 0.5;
            points.push(DVec3::new(x, 0.0, 0.0));
            points.push(DVec3::new(x, 0.0, 3.0));
            points.push(DVec3::new(x, 3.0, 3.0));
        }
        let mut faces = Vec::new();
        for i in 0..19u32 {
            let (a, b) = (3 * i, 3 * (i + 1));
            // Long diagonals: from one end of the strip to the far side.
            faces.push([a, b, b + 1]);
            faces.push([a, b + 1, a + 1]);
            faces.push([a + 1, b + 1, b + 2]);
            faces.push([a + 1, b + 2, a + 2]);
        }
        let mut t = build(&points, &faces);
        let before = total_area(&t);
        t.delaunay(1_000_000);
        assert!(t.all_delaunay());
        assert!((before - total_area(&t)).abs() < 1e-9 * before);
    }

    #[test]
    fn the_same_input_gives_the_same_output() {
        let (points, faces) = fan(50, 30.0, 7.0);
        let mut one = build(&points, &faces);
        let mut two = build(&points, &faces);
        let (a, b) = (one.delaunay(1_000_000), two.delaunay(1_000_000));
        assert_eq!(a, b);
        assert_eq!(one.faces, two.faces);
        let bits = |t: &Intrinsic| t.length.iter().map(|l| l.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&one), bits(&two));
        assert_eq!(one.weights().len(), two.weights().len());
    }

    #[test]
    fn two_vertices_at_one_place_are_mollified_apart() {
        // A strip whose two middle vertices on one side coincide.
        let points = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(2.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(2.0, 1.0, 0.0),
        ];
        let faces = [[0, 1, 4], [1, 2, 4], [2, 5, 4], [2, 3, 5]];
        let mut t = build(&points, &faces);
        assert!(t.mollified() > 0.0);
        assert!((0..t.face_count()).all(|f| t.area(f) > 0.0));
        let done = t.delaunay(10_000);
        assert!(!done.bounded);
        assert!(t.all_delaunay());
        assert!(t.weights().iter().all(|w| w.2.is_finite()));
    }

    #[test]
    fn a_triangle_that_does_not_close_is_mollified() {
        // Three corners in a line, and a fourth off it.
        let points = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(2.0, 0.0, 0.0),
            DVec3::new(1.0, 1.0, 0.0),
        ];
        let faces = [[0, 1, 2], [0, 2, 3]];
        let t = build(&points, &faces);
        assert!(t.mollified() > 0.0);
        assert!(t.area(0) > 0.0);
    }

    /// Of several things wrong, the one said is the first come to: edge by
    /// edge, a vertex past the count, then an edge had twice, then its length.
    #[test]
    fn the_first_thing_wrong_is_said() {
        // The edge from 1 to 2 is had again by face 1; `no` has no length.
        let new = |faces: &[[u32; 3]], no: (u32, u32)| {
            let length = |a: u32, b: u32| if (a, b) == no { f64::NAN } else { 1.0 };
            Intrinsic::new(5, faces, length, 0.0).unwrap_err()
        };
        let past = Fault::Vertex { face: 1, vertex: 9 };
        let twice = Fault::NotManifold(1, 2);
        let faces = [[0, 1, 2], [1, 2, 3]];
        assert_eq!(new(&faces, (0, 1)), Fault::Length(0, 1));
        assert_eq!(new(&faces, (1, 2)), Fault::Length(1, 2));
        assert_eq!(new(&faces, (2, 3)), twice);
        assert_eq!(new(&[[0, 1, 2], [9, 1, 2]], (4, 4)), past);
        assert_eq!(new(&[[0, 1, 2], [1, 2, 9]], (4, 4)), twice);
        assert_eq!(new(&[[0, 1, 2], [3, 1, 2]], (3, 1)), Fault::Length(3, 1));
    }

    #[test]
    fn faces_that_are_not_one_surface_are_refused() {
        let points = [DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::ONE];
        let faces = [[0, 1, 2], [0, 1, 3]];
        let r = Intrinsic::new(
            4,
            &faces,
            |a, b| points[a as usize].distance(points[b as usize]),
            1e-4,
        );
        assert_eq!(r.err(), Some(Fault::NotManifold(0, 1)));
    }
}
