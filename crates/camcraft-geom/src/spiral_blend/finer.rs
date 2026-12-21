//! A disc's mesh made finer round its blend's peak.
//!
//! Round the peak of a disc's blend the field's lines are small ovals, and a
//! line drawn straight across a triangle is a chord of one: across a
//! triangle whose sides are `l` long, a distance `r` from the peak, it is
//! `l² / 8r` from the round line at most. Where the surface was sampled only
//! as finely as it needs, a level floor is a few large triangles, and the
//! turns nearest the peak would be drawn with corners, farther apart than
//! the stepover between them.
//!
//! That is a need of the field's, not of the surface's: the surface is
//! known across those triangles as well as it is known anywhere. So nothing
//! is asked of the part again. The triangles round the peak are cut where
//! they lie, each side at its middle, and the blend is solved again over
//! the triangles cut and a few rings of those round them, held on their rim
//! to what it was ([`finer_round_peak`]).
//!
//! # The rule
//!
//! A side of a triangle is cut while it is longer than the least length
//! asked, the lattice's own spacing, and
//!
//! `l² > 8 · error · (r − unsure)`
//!
//! `l` its triangle's longest side that may be cut, `r` how far the
//! triangle is from the peak, `error` how far a turn may be drawn from
//! where it runs, and `unsure` how well the peak is known: the longest side
//! of the triangles round the vertex the blend is highest at. Within
//! `unsure` of the peak the triangles are as small as the least length,
//! what the lattice sampled at every node has everywhere.
//!
//! A triangle is cut across its longest side, and where that is not the
//! longest of the triangle across it, that one is cut first, so no cut
//! leaves a triangle thinner than half the angle it had. The sides round
//! the triangles looked at, and the band's border, are never cut: what is
//! outside them stays as it was, and a border stays, point for point, the
//! border of the band joined at it.
//!
//! The peak found on the finer triangles can be another vertex. Where it is
//! farther from the one before than that was known to, the triangles round
//! it are cut by the same rule, [`ROUNDS`] times at most.
//!
//! All of it is done on one thread but the measuring of each triangle, kept
//! in the triangles' order: the same on any number.
//!
//! # The surface as cut
//!
//! The surface the band is of is left as it is. [`Finer`] holds what
//! changed: the new nodes, the triangles cut, which keep their numbers for
//! the piece of them that stays, and the new triangles, each lying in the
//! triangle it was cut from ([`Finer::within`]). [`Over`] is the surface
//! with them in place, for the band's lines to be drawn on.

use std::collections::HashMap;

use glam::DVec3;
use rayon::prelude::*;

use super::{Fault, SpiralBand, highest, solved_on};
use crate::mesh::closest_point_on_segment;
use crate::timer::Timer;
use crate::trigrid::TriSurface;

/// How many times the triangles round a peak are cut, the peak found again
/// between: the first puts the peak within a triangle of the mesh as it
/// was, and one more is needed only where the blend is so level round its
/// peak that the finer triangles move it further than that.
pub const ROUNDS: usize = 4;

/// How many rings of triangles round those the rule cuts are looked at with
/// them: the triangles a cut can reach into, as each is cut after the one
/// across its longest side, and the blend is solved again over them all,
/// held where they end.
const RINGS: usize = 3;

/// How many nodes cutting may add to a band at most: far past what the rule
/// asks for round one peak, some thousands, and a bound on a band the rule
/// was not thought out for.
const MOST_NODES: usize = 1 << 20;

/// How fine a band is to be round its peak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fineness {
    /// How far a turn drawn straight across a triangle may be from where
    /// the turn runs, in millimetres.
    pub error: f64,
    /// The length no side is cut at or below, in millimetres.
    pub least: f64,
}

/// What cutting a band finer changed of the surface it is of.
#[derive(Debug, Clone, PartialEq)]
pub struct Finer {
    /// How many nodes the surface has: the new nodes are numbered from it.
    nodes: u32,
    /// One more than the surface's highest triangle: the new triangles are
    /// numbered from it.
    triangles: u32,
    /// The new nodes' places.
    places: Vec<DVec3>,
    /// The surface's triangles cut, in order, each with the corners of the
    /// piece that keeps its number.
    cut: Vec<(u32, [u32; 3])>,
    /// Whether each of the surface's triangles is among `cut`.
    is_cut: Vec<bool>,
    /// The new triangles' corners, and the surface's triangle each lies in.
    added: Vec<([u32; 3], u32)>,
    /// Each node a cut or new triangle has a corner at, with the triangle;
    /// in order.
    round: Vec<(u32, u32)>,
    /// Whether each of the surface's nodes is among `round`'s.
    touched: Vec<bool>,
    /// Whether every solve of the blend over the triangles cut came within
    /// its tolerance.
    pub settled: bool,
}

impl Finer {
    /// The triangle of the surface as it was that triangle `t` of the
    /// surface as cut lies in: itself, or the one it was cut from.
    pub fn within(&self, t: u32) -> u32 {
        t.checked_sub(self.triangles)
            .and_then(|i| self.added.get(i as usize))
            .map_or(t, |&(_, parent)| parent)
    }

    /// How many nodes were added.
    pub fn nodes_added(&self) -> usize {
        self.places.len()
    }

    /// The corners of triangle `t`, where it is one cut or added.
    fn changed(&self, t: u32) -> Option<[u32; 3]> {
        if let Some(i) = t.checked_sub(self.triangles) {
            return self.added.get(i as usize).map(|&(c, _)| c);
        }
        if !self.is_cut.get(t as usize).copied().unwrap_or(false) {
            return None;
        }
        let i = self.cut.binary_search_by_key(&t, |&(id, _)| id).ok()?;
        self.cut.get(i).map(|&(_, c)| c)
    }

    /// The cut and new triangles with a corner at node `n`.
    fn round(&self, n: u32) -> &[(u32, u32)] {
        let from = self.round.partition_point(|&(node, _)| node < n);
        let to = self.round.partition_point(|&(node, _)| node <= n);
        self.round.get(from..to).unwrap_or(&[])
    }
}

/// A surface with a band of it cut finer ([`Finer`]) in place.
#[derive(Debug, Clone, Copy)]
pub struct Over<'a, S> {
    /// The surface as it was.
    pub base: &'a S,
    /// What was cut.
    pub finer: &'a Finer,
}

impl<S: TriSurface> TriSurface for Over<'_, S> {
    fn nodes(&self) -> u32 {
        self.finer
            .nodes
            .saturating_add(u32::try_from(self.finer.places.len()).unwrap_or(u32::MAX))
    }

    fn point(&self, n: u32) -> Option<DVec3> {
        match n.checked_sub(self.finer.nodes) {
            Some(i) => self.finer.places.get(i as usize).copied(),
            None => self.base.point(n),
        }
    }

    fn triangle(&self, t: u32) -> Option<[u32; 3]> {
        if t < self.finer.triangles && !self.finer.is_cut.get(t as usize).copied().unwrap_or(false)
        {
            return self.base.triangle(t);
        }
        self.finer.changed(t)
    }

    fn triangles(&self) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        let added = (self.finer.triangles..).zip(self.finer.added.iter().map(|&(c, _)| c));
        self.base
            .triangles()
            .map(|(t, c)| (t, self.finer.changed(t).unwrap_or(c)))
            .chain(added)
    }

    fn triangles_at(&self, n: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        let touched =
            n >= self.finer.nodes || self.finer.touched.get(n as usize).copied().unwrap_or(false);
        let cut =
            move |t: u32| touched && self.finer.is_cut.get(t as usize).copied().unwrap_or(false);
        let own = (n < self.finer.nodes).then(|| self.base.triangles_at(n));
        let changed: &[(u32, u32)] = if touched { self.finer.round(n) } else { &[] };
        own.into_iter()
            .flatten()
            .filter(move |&(t, _)| !cut(t))
            .chain(
                changed
                    .iter()
                    .filter_map(|&(_, t)| self.finer.changed(t).map(|c| (t, c))),
            )
    }
}

/// `band` of `surface`, a disc, cut finer round the peak of its blend
/// `values` as `fineness` asks, by the module's rule, and the blend solved
/// again over what was cut, in at most `max_iterations` steps: the band and
/// its values as they then are, on the surface as [`Over`] has it with what
/// is given back. `None` where nothing needed cutting, and the band is as it
/// was. Each round's solving again is metered on `timer` as the blend's is.
pub fn finer_round_peak(
    surface: &impl TriSurface,
    band: &mut SpiralBand,
    values: &mut Vec<f64>,
    (fineness, max_iterations): (Fineness, u32),
    timer: &Timer,
) -> Result<Option<Finer>, Fault> {
    if !(fineness.error > 0.0 && fineness.least > 0.0) {
        return Ok(None);
    }
    let (nodes0, faces0) = (band.places.len(), band.faces.len());
    let base_nodes = surface.nodes();
    let base_triangles = surface.triangles().map(|(t, _)| t + 1).max().unwrap_or(0);
    // The surface's triangle each new face lies in, and the old faces cut.
    let mut parents: Vec<u32> = Vec::new();
    let mut cut_faces: Vec<bool> = vec![false; faces0];
    let mut settled = true;
    let mut last: Option<(DVec3, f64)> = None;
    for _ in 0..ROUNDS {
        let Some(top) = highest(values) else { break };
        let peak = band.place(top);
        if last.is_some_and(|(at, unsure)| at.distance(peak) <= unsure) {
            break;
        }
        let unsure = longest_at(band, top);
        last = Some((peak, unsure));
        let Some(mut patch) = Patch::round(band, values, (peak, unsure), fineness) else {
            continue;
        };
        let room = MOST_NODES.saturating_sub(band.places.len() - nodes0);
        if !patch.cut_as_ruled((peak, unsure), fineness, room) {
            continue;
        }
        settled &= patch.solved_again(max_iterations, timer)?;
        patch.written_back(
            band,
            values,
            (base_nodes, base_triangles, faces0),
            (&mut parents, &mut cut_faces),
        );
    }
    if band.places.len() == nodes0 {
        return Ok(None);
    }
    // The surface's numbers of what changed.
    let node = |v: u32| band.nodes.get(v as usize).copied().unwrap_or(u32::MAX);
    let corners = |f: usize| band.faces.get(f).map(|c| c.map(node));
    let mut cut: Vec<(u32, [u32; 3])> = cut_faces
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c)
        .filter_map(|(f, _)| Some((*band.triangles.get(f)?, corners(f)?)))
        .collect();
    cut.sort_unstable_by_key(|&(t, _)| t);
    let added: Vec<([u32; 3], u32)> = (faces0..band.faces.len())
        .zip(&parents)
        .filter_map(|(f, &parent)| Some((corners(f)?, parent)))
        .collect();
    let mut is_cut = vec![false; base_triangles as usize];
    for &(t, _) in &cut {
        if let Some(s) = is_cut.get_mut(t as usize) {
            *s = true;
        }
    }
    let mut round: Vec<(u32, u32)> = cut
        .iter()
        .map(|&(t, c)| (t, c))
        .chain((base_triangles..).zip(added.iter().map(|&(c, _)| c)))
        .flat_map(|(t, c)| c.map(|n| (n, t)))
        .collect();
    round.sort_unstable();
    let mut touched = vec![false; base_nodes as usize];
    for &(n, _) in &round {
        if let Some(s) = touched.get_mut(n as usize) {
            *s = true;
        }
    }
    Ok(Some(Finer {
        nodes: base_nodes,
        triangles: base_triangles,
        places: band.places.get(nodes0..).unwrap_or(&[]).to_vec(),
        cut,
        is_cut,
        added,
        round,
        touched,
        settled,
    }))
}

/// The longest side of `band`'s triangles with a corner at its vertex `v`.
fn longest_at(band: &SpiralBand, v: u32) -> f64 {
    band.faces
        .par_iter()
        .filter(|c| c.contains(&v))
        .map(|c| {
            let [a, b, c] = c.map(|n| band.place(n));
            a.distance(b).max(b.distance(c)).max(c.distance(a))
        })
        .reduce(|| 0.0, f64::max)
}

/// How far `p` is from the triangle with corners `[a, b, c]`: from its
/// plane where the nearest point of the plane is in it, else from the
/// nearest of its sides.
fn away(p: DVec3, [a, b, c]: [DVec3; 3]) -> f64 {
    let (e1, e2, ap) = (b - a, c - a, p - a);
    let (d11, d12, d22) = (e1.dot(e1), e1.dot(e2), e2.dot(e2));
    let det = d11 * d22 - d12 * d12;
    if det > f64::MIN_POSITIVE {
        let (d1, d2) = (ap.dot(e1), ap.dot(e2));
        let v = (d22 * d1 - d12 * d2) / det;
        let w = (d11 * d2 - d12 * d1) / det;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return (a + e1 * v + e2 * w).distance(p);
        }
    }
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .map(|(s, t)| closest_point_on_segment(p, s, t).distance(p))
        .fold(f64::INFINITY, f64::min)
}

/// Whether a triangle `away` from the peak, its longest side `side`, is to
/// be cut, by the module's rule.
fn too_large(side: f64, away: f64, unsure: f64, fineness: Fineness) -> bool {
    side > fineness.least && side * side > 8.0 * fineness.error * (away - unsure).max(0.0)
}

/// A side by its length and its ends, the lower first: the order sides are
/// compared in, so that two triangles agree which of a side they share and
/// another is the longer, whatever their lengths' last bits.
type Side = (f64, u32, u32);

/// Whether side `a` is before side `b` in that order.
fn shorter(a: &Side, b: &Side) -> bool {
    a.0.total_cmp(&b.0)
        .then(a.1.cmp(&b.1))
        .then(a.2.cmp(&b.2))
        .is_lt()
}

/// The triangles of a band round its peak, as they are cut.
struct Patch {
    /// The band's number of each of its vertices that was the band's.
    of_band: Vec<u32>,
    places: Vec<DVec3>,
    values: Vec<f64>,
    /// Its faces' corners, by its own numbers.
    faces: Vec<[u32; 3]>,
    /// The band's face each of its faces that was the band's is, and the
    /// face each new one was cut from.
    from: Vec<usize>,
    /// How many of its faces were the band's.
    faces_before: usize,
    /// The face on the left of each side that has one, by the side's ends in
    /// the order the face turns.
    left: HashMap<(u32, u32), u32>,
}

impl Patch {
    /// The triangles of `band` round `peak`, known to `unsure`: those the
    /// rule cuts as they stand, and [`RINGS`] rings of triangles round
    /// them; `None` where none is to be cut.
    fn round(
        band: &SpiralBand,
        values: &[f64],
        (peak, unsure): (DVec3, f64),
        fineness: Fineness,
    ) -> Option<Self> {
        let mut within: Vec<bool> = band
            .faces
            .par_iter()
            .map(|c| {
                let p = c.map(|n| band.place(n));
                let [a, b, c] = p;
                let side = a.distance(b).max(b.distance(c)).max(c.distance(a));
                too_large(side, away(peak, p), unsure, fineness)
            })
            .collect();
        if !within.iter().any(|&w| w) {
            return None;
        }
        // Ring by ring: every triangle with a corner on one within.
        let mut beside = vec![false; band.places.len()];
        for _ in 0..RINGS {
            for (c, _) in band.faces.iter().zip(&within).filter(|&(_, &w)| w) {
                for &v in c {
                    if let Some(b) = beside.get_mut(v as usize) {
                        *b = true;
                    }
                }
            }
            let touches = |v: &u32| beside.get(*v as usize).copied().unwrap_or(false);
            within = band
                .faces
                .par_iter()
                .zip(&within)
                .map(|(c, &w)| w || c.iter().any(touches))
                .collect();
        }
        let mut out = Self {
            of_band: Vec::new(),
            places: Vec::new(),
            values: Vec::new(),
            faces: Vec::new(),
            from: Vec::new(),
            faces_before: 0,
            left: HashMap::new(),
        };
        let mut own: HashMap<u32, u32> = HashMap::new();
        for (f, (c, _)) in band
            .faces
            .iter()
            .zip(&within)
            .enumerate()
            .filter(|&(_, (_, &w))| w)
        {
            let mut corners = [0u32; 3];
            for (slot, &v) in corners.iter_mut().zip(c) {
                *slot = *own.entry(v).or_insert_with(|| {
                    out.of_band.push(v);
                    out.places.push(band.place(v));
                    out.values
                        .push(values.get(v as usize).copied().unwrap_or(f64::NAN));
                    u32::try_from(out.of_band.len() - 1).unwrap_or(u32::MAX)
                });
            }
            let face = u32::try_from(out.faces.len()).unwrap_or(u32::MAX);
            for (a, b) in super::sides(&corners) {
                out.left.insert((a, b), face);
            }
            out.faces.push(corners);
            out.from.push(f);
        }
        out.faces_before = out.faces.len();
        Some(out)
    }

    fn place(&self, v: u32) -> DVec3 {
        self.places.get(v as usize).copied().unwrap_or(DVec3::NAN)
    }

    /// Side `(a, b)` in the order sides are compared in.
    fn side(&self, a: u32, b: u32) -> Side {
        let (lo, hi) = (a.min(b), a.max(b));
        (self.place(lo).distance(self.place(hi)), lo, hi)
    }

    /// The longest side of face `f` that may be cut, one with a face of the
    /// patch on either side of it: its ends as `f` turns.
    fn longest(&self, f: u32) -> Option<(u32, u32)> {
        let c = self.faces.get(f as usize)?;
        super::sides(c)
            .into_iter()
            .filter(|&(a, b)| self.left.contains_key(&(b, a)))
            .reduce(|best, s| {
                if shorter(&self.side(best.0, best.1), &self.side(s.0, s.1)) {
                    s
                } else {
                    best
                }
            })
    }

    /// Whether face `f` is to be cut, by the rule.
    fn asks(&self, f: u32, (peak, unsure): (DVec3, f64), fineness: Fineness) -> bool {
        let (Some(c), Some((a, b))) = (self.faces.get(f as usize), self.longest(f)) else {
            return false;
        };
        let r = away(peak, c.map(|n| self.place(n)));
        too_large(self.side(a, b).0, r, unsure, fineness)
    }

    /// Every face cut until none asks for it, adding no more than `room`
    /// nodes: whether any was cut.
    fn cut_as_ruled(&mut self, peak: (DVec3, f64), fineness: Fineness, room: usize) -> bool {
        let before = self.places.len();
        let count = u32::try_from(self.faces.len()).unwrap_or(u32::MAX);
        // Lowest first, and what a cut makes after what is waiting.
        let mut waiting: Vec<u32> = (0..count).rev().collect();
        while let Some(f) = waiting.pop() {
            while self.places.len() - before < room && self.asks(f, peak, fineness) {
                if !self.cut_longest(f, &mut waiting) {
                    break;
                }
            }
        }
        self.places.len() > before
    }

    /// Face `f` cut across its longest side that may be cut, after the face
    /// across it wherever that side is not that face's longest, and so on:
    /// each side is longer than the last, so it ends. What is made is added
    /// to `made`. Whether `f` was cut.
    fn cut_longest(&mut self, f: u32, made: &mut Vec<u32>) -> bool {
        let mut stack = vec![f];
        while let Some(&t) = stack.last() {
            let Some((a, b)) = self.longest(t) else {
                // Only `f` itself can have no side to cut: the others were
                // come to across one.
                return false;
            };
            let Some(&g) = self.left.get(&(b, a)) else {
                return false;
            };
            if self.longest(g) == Some((b, a)) {
                self.halved((a, b), (t, g), made);
                stack.pop();
            } else {
                stack.push(g);
            }
        }
        true
    }

    /// The side from `a` to `b`, with face `t` on its left and `g` on its
    /// right, cut at its middle: each face keeps the half at the side's
    /// start as it turns, and a new face is the other.
    fn halved(&mut self, (a, b): (u32, u32), (t, g): (u32, u32), made: &mut Vec<u32>) {
        let m = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        self.places.push(0.5 * (self.place(a) + self.place(b)));
        let value = |v: u32| self.values.get(v as usize).copied().unwrap_or(f64::NAN);
        self.values.push(0.5 * (value(a) + value(b)));
        self.left.remove(&(a, b));
        self.left.remove(&(b, a));
        for (face, (from, to)) in [(t, (a, b)), (g, (b, a))] {
            let Some(corners) = self.faces.get(face as usize).copied() else {
                continue;
            };
            // The corner across the side.
            let Some(&far) = corners.iter().find(|&&v| v != from && v != to) else {
                continue;
            };
            let new = u32::try_from(self.faces.len()).unwrap_or(u32::MAX);
            let origin = self.from.get(face as usize).copied().unwrap_or(usize::MAX);
            if let Some(c) = self.faces.get_mut(face as usize) {
                *c = [from, m, far];
            }
            self.faces.push([m, to, far]);
            self.from.push(origin);
            self.left.insert((from, m), face);
            self.left.insert((m, far), face);
            self.left.insert((m, to), new);
            self.left.insert((to, far), new);
            self.left.insert((far, m), new);
            made.push(new);
            made.push(face);
        }
    }

    /// The blend solved again over the patch, held on its rim, the ends of
    /// every side with a face on one side only, to what it was: whether it
    /// came within its tolerance.
    fn solved_again(&mut self, max_iterations: u32, timer: &Timer) -> Result<bool, Fault> {
        let mut pinned: Vec<Option<f64>> = vec![None; self.places.len()];
        for c in &self.faces {
            for (a, b) in super::sides(c) {
                if self.left.contains_key(&(b, a)) {
                    continue;
                }
                for v in [a, b] {
                    if let Some(p) = pinned.get_mut(v as usize) {
                        *p = self.values.get(v as usize).copied();
                    }
                }
            }
        }
        let (solved, _) = solved_on(
            &self.faces,
            |a, b| self.place(a).distance(self.place(b)),
            &pinned,
            true,
            max_iterations,
            timer,
        )?;
        self.values = solved.values;
        Ok(solved.converged)
    }

    /// The patch put back into `band` and `values`: its new vertices after
    /// the band's, numbered on the surface from `nodes`; each face that was
    /// the band's in its place; its new faces after the band's, numbered on
    /// the surface from `triangles`, with the surface's triangle each lies
    /// in added to `parents`, one for each of the band's faces after its
    /// first `faces0`; and the band's faces it cut marked in `cut`.
    fn written_back(
        self,
        band: &mut SpiralBand,
        values: &mut Vec<f64>,
        (nodes, triangles, faces0): (u32, u32, usize),
        (parents, cut): (&mut Vec<u32>, &mut [bool]),
    ) {
        let before = self.of_band.len();
        let first = u32::try_from(band.places.len()).unwrap_or(u32::MAX);
        let local = |v: u32| match (v as usize).checked_sub(before) {
            Some(i) => first.saturating_add(u32::try_from(i).unwrap_or(u32::MAX)),
            None => self.of_band.get(v as usize).copied().unwrap_or(u32::MAX),
        };
        // The values of the vertices that were the band's, solved again.
        for (&v, &x) in self.of_band.iter().zip(&self.values) {
            if let Some(s) = values.get_mut(v as usize) {
                *s = x;
            }
        }
        values.extend(self.values.iter().skip(before).copied());
        // New nodes follow those added before, on the band and the surface.
        let added_before = band.nodes.iter().filter(|&&n| n >= nodes).count();
        for (i, &p) in self.places.iter().skip(before).enumerate() {
            band.places.push(p);
            band.nodes
                .push(nodes.saturating_add(u32::try_from(added_before + i).unwrap_or(u32::MAX)));
        }
        // The surface's triangle a band's face lies in.
        let within = |band: &SpiralBand, parents: &[u32], f: usize| match f.checked_sub(faces0) {
            Some(i) => parents.get(i).copied().unwrap_or(u32::MAX),
            None => band.triangles.get(f).copied().unwrap_or(u32::MAX),
        };
        for (i, (c, &origin)) in self.faces.iter().zip(&self.from).enumerate() {
            let corners = c.map(local);
            if i < self.faces_before {
                if band.faces.get(origin) != Some(&corners) {
                    if let Some(s) = cut.get_mut(origin) {
                        *s = true;
                    }
                    if let Some(f) = band.faces.get_mut(origin) {
                        *f = corners;
                    }
                }
                continue;
            }
            let parent = within(band, parents, origin);
            let number = band.faces.len() - faces0;
            band.faces.push(corners);
            band.triangles
                .push(triangles.saturating_add(u32::try_from(number).unwrap_or(u32::MAX)));
            parents.push(parent);
        }
    }
}
