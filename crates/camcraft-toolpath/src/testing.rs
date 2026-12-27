//! Tools and paths the tests share, here and in the crates above, and how
//! an answer is held the same on any number of threads. Built always, so that
//! this crate is built one way whatever asks for it; for tests alone.

use camcraft_geom::contour::{Contour, Region};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use glam::{DVec3, dvec2, dvec3};

use crate::cutter::allowance::{Allowance, EffectiveTool};
use crate::load::Recorder;
use crate::path::toolpath::{Facts, Hand, Lay, MoveRole, PassRef, Toolpath};
use crate::threads::Threads;
use camcraft_job::tool_shape::{Ball, Cutter, Flat};
use camcraft_sim::stock::Stock;

/// `path` with each pass told what `facts` says of it by its place, from
/// zero: for a test of what a transform keeps of each.
#[allow(clippy::unwrap_used)]
pub fn told_each(path: &Toolpath, facts: impl Fn(usize) -> Facts) -> Toolpath {
    let mut out = Toolpath::new();
    for (i, pass) in path.pass_list().enumerate() {
        out.append_pass(PassRef {
            facts: facts(i),
            ..pass
        })
        .unwrap();
    }
    out
}

/// Every fact told, and each pass told apart by its place: closed, at level
/// `-i`, the material on its left, in target `i`, starting on its cut.
pub fn all_told(i: usize) -> Facts {
    let i = u32::try_from(i).unwrap_or(u32::MAX);
    Facts {
        closed: Some(true),
        lay: Some(Lay::AtLevel(-f64::from(i))),
        hand: Some(Hand::Left),
        target: Some(i),
        starts_clear: Some(false),
        held_to_way: None,
        hop_onto: None,
    }
}

/// What `path` says of each pass, in order.
pub fn facts_of(path: &Toolpath) -> Vec<Facts> {
    path.pass_list().map(|p| p.facts).collect()
}

/// Passes as a strategy writes them: for each of `passes`, a link to its
/// first point, then cuts at `feed` through the rest.
#[allow(clippy::unwrap_used)]
pub fn linked_through(passes: &[&[DVec3]], feed: f64) -> Toolpath {
    let mut p = Toolpath::new();
    for pass in passes {
        for (k, &q) in pass.iter().enumerate() {
            let role = if k == 0 {
                MoveRole::Link
            } else {
                MoveRole::Cut
            };
            p.feed_to(q, role, feed).unwrap();
        }
    }
    p
}

/// A rapid to the first of `points`, then cuts at `feed` through the rest.
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
pub fn cut_through(points: &[DVec3], feed: f64) -> Toolpath {
    let mut p = Toolpath::new();
    p.rapid_to(points[0]).unwrap();
    for &q in &points[1..] {
        p.feed_to(q, MoveRole::Cut, feed).unwrap();
    }
    p
}

/// A disc of radius `r` about the origin, a corner every degree.
#[allow(clippy::unwrap_used)]
pub fn disc(r: f64) -> Region {
    let points = (0..360)
        .map(|i| {
            let a = f64::from(i).to_radians();
            dvec2(a.cos(), a.sin()) * r
        })
        .collect();
    Region::new(vec![Contour::new(points).unwrap()])
}

/// A sphere of radius 10 about the origin, 60 by 90 facets.
pub fn dome() -> TriMesh {
    synthetic::uv_sphere(10.0, 60, 90)
}

/// A ball of radius `r`, leaving nothing.
#[allow(clippy::unwrap_used)]
pub fn ball(r: f64) -> EffectiveTool {
    EffectiveTool::new(&Ball::new(r).unwrap(), Allowance::none()).unwrap()
}

/// A flat of radius `r`, leaving nothing.
#[allow(clippy::unwrap_used)]
pub fn flat(r: f64) -> EffectiveTool {
    EffectiveTool::new(&Flat::new(r).unwrap(), Allowance::none()).unwrap()
}

/// A block `hx` by `hy` either way of the origin and 25 high, with a hollow
/// 20 deep in its top, an oval `a` by `b` across at the top: a half
/// spheroid, upright at its rim, with a flat floor `floor` of the way out
/// (none at nought). Rings round the origin joined ring to ring, every ring
/// sampled at the same 720 angles and the block's corners, each place in
/// single precision as an STL file holds it.
#[allow(clippy::unwrap_used)]
pub fn hollow(a: f64, b: f64, hx: f64, hy: f64, floor: f64) -> TriMesh {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let (top, depth) = (25.0, 20.0);
    let corner = hy.atan2(hx);
    let mut angles: Vec<f64> = (0..720).map(|k| TAU * f64::from(k) / 720.0).collect();
    angles.extend([corner, TAU / 2.0 - corner, TAU / 2.0 + corner, TAU - corner]);
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    let single = |p: DVec3| p.as_vec3().as_dvec3();
    let oval = |t: f64| 1.0 / ((t.cos() / a).powi(2) + (t.sin() / b).powi(2)).sqrt();
    let square = |t: f64| {
        let (c, s) = (t.cos(), t.sin());
        let r = (hx / c.abs()).min(hy / s.abs());
        (r * c, r * s)
    };
    let height = |s: f64| top - depth * (1.0 - s * s).max(0.0).sqrt();
    let mut rings: Vec<Vec<DVec3>> = Vec::new();
    let steps = 90;
    for k in 0..=steps {
        let s = floor + (1.0 - floor) * (FRAC_PI_2 * f64::from(k) / f64::from(steps)).sin();
        if s <= 0.0 {
            continue;
        }
        let z = height(s);
        rings.push(
            angles
                .iter()
                .map(|&t| single(dvec3(s * oval(t) * t.cos(), s * oval(t) * t.sin(), z)))
                .collect(),
        );
    }
    for z in [top, 0.0] {
        rings.push(
            angles
                .iter()
                .map(|&t| {
                    let (x, y) = square(t);
                    single(dvec3(x, y, z))
                })
                .collect(),
        );
    }
    let n = u32::try_from(angles.len()).unwrap();
    let mut v = vec![dvec3(0.0, 0.0, height(floor))];
    v.extend(rings.iter().flatten());
    let under = u32::try_from(v.len()).unwrap();
    v.push(DVec3::ZERO);
    let at = |k: u32, i: u32| 1 + k * n + i % n;
    let mut t = Vec::new();
    for i in 0..n {
        t.push([0, at(0, i), at(0, i + 1)]);
    }
    let last = u32::try_from(rings.len()).unwrap() - 1;
    for k in 0..last {
        for i in 0..n {
            t.push([at(k, i), at(k + 1, i), at(k + 1, i + 1)]);
            t.push([at(k, i), at(k + 1, i + 1), at(k, i + 1)]);
        }
    }
    for i in 0..n {
        t.push([under, at(last, i + 1), at(last, i)]);
    }
    TriMesh::new(v, t).unwrap()
}

/// The arc the side of `tool`, a cutter of two flutes, meets with its tip at
/// `tip`, travelling along `dir`, a unit vector, in `stock`: `None` where no
/// element cuts. Every cell the side reads in material is taken as cut.
pub fn arc_met(tool: &Cutter, stock: &Stock, tip: DVec3, dir: DVec3) -> Option<f64> {
    let recorder = Recorder::new(tool, Some(2), stock)?;
    recorder.sample(stock, tip, dir).map(|met| met.arc)
}

/// `work`'s answer on one thread, which must be its answer on eight: each
/// asked for inside its pool and held to have been worked out on as many as
/// were asked for. For the tests that hold camcraft's output the same on any
/// number of threads.
#[allow(clippy::unwrap_used)]
pub fn same_on_one_and_eight<R: PartialEq + std::fmt::Debug + Send>(
    work: impl Fn() -> R + Sync,
) -> R {
    let on = |count: usize| {
        Threads::new(count).unwrap().install(|| {
            assert_eq!(
                rayon::current_num_threads(),
                count,
                "worked on the wrong pool"
            );
            work()
        })
    };
    let one = on(1);
    assert_eq!(one, on(8), "one thread and eight disagree");
    one
}
