//! A job, and paths, the tests share.

use camcraft_geom::contour::{Contour, Region};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use glam::{DVec3, dvec2, dvec3};

use crate::cutter::allowance::{Allowance, EffectiveTool};
use crate::cutter::tool::{Ball, Flat};
use crate::job::StrategySpec;
use crate::path::toolpath::{Facts, Hand, Lay, MoveRole, PassRef, Toolpath};

/// Drilling pecking by `peck`, the rest as a job file that gives none has
/// it.
pub(crate) const fn drilling(peck: Option<f64>) -> StrategySpec {
    StrategySpec::Drill {
        peck,
        dwell: None,
        peck_by_depth: false,
        break_through: None,
        spot: None,
    }
}

/// `path` with each pass told what `facts` says of it by its place, from
/// zero: for a test of what a transform keeps of each.
#[allow(clippy::unwrap_used)]
pub(crate) fn told_each(path: &Toolpath, facts: impl Fn(usize) -> Facts) -> Toolpath {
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
pub(crate) fn all_told(i: usize) -> Facts {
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
pub(crate) fn facts_of(path: &Toolpath) -> Vec<Facts> {
    path.pass_list().map(|p| p.facts).collect()
}

/// Passes as a strategy writes them: for each of `passes`, a link to its
/// first point, then cuts at `feed` through the rest.
#[allow(clippy::unwrap_used)]
pub(crate) fn linked_through(passes: &[&[DVec3]], feed: f64) -> Toolpath {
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
pub(crate) fn cut_through(points: &[DVec3], feed: f64) -> Toolpath {
    let mut p = Toolpath::new();
    p.rapid_to(points[0]).unwrap();
    for &q in &points[1..] {
        p.feed_to(q, MoveRole::Cut, feed).unwrap();
    }
    p
}

/// A disc of radius `r` about the origin, a corner every degree.
#[allow(clippy::unwrap_used)]
pub(crate) fn disc(r: f64) -> Region {
    let points = (0..360)
        .map(|i| {
            let a = f64::from(i).to_radians();
            dvec2(a.cos(), a.sin()) * r
        })
        .collect();
    Region::new(vec![Contour::new(points).unwrap()])
}

/// A sphere of radius 10 about the origin, 60 by 90 facets.
pub(crate) fn dome() -> TriMesh {
    synthetic::uv_sphere(10.0, 60, 90)
}

/// A dome, roughed in Z levels leaving stock with a flat mill, then finished with
/// a ball in parallel passes; traverses 6 mm over the stock. Its model is called
/// `dome`, for the tests to supply.
pub(crate) const JOB: &str = r#"
version = 6
tolerance = 0.05

[tools.rough]
kind = "flat"
diameter = 6.0
number = 1

[tools.finish]
kind = "ball"
diameter = 4.0
number = 2

[[model]]
name = "dome"
path = "dome.stl"
units = "mm"

[[layout]]
name = "block"

[[layout.part]]
model = "dome"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [1.0, 1.0, 2.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough"
passes = { stepdown = 2.5, stepover = 3.0, feed = 1800.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "finish"
passes = { stepover = 0.8, feed = 2000.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

/// The job `text` says, read as a job file is: one of an older format taken
/// through the migration's steps ([`crate::job::migrate`]), so a test whose
/// subject is not the format keeps the text it was written in. What is
/// wrong, as text.
pub(crate) fn try_read(text: &str) -> Result<crate::job::Job, String> {
    let mut file: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    crate::job::migrate::migrate(&mut file, &mut Vec::new()).map_err(|e| e.to_string())?;
    let text = toml::to_string(&file).map_err(|e| e.to_string())?;
    toml::from_str(&text).map_err(|e| e.to_string())
}

/// [`try_read`], of a job that reads.
#[allow(clippy::unwrap_used)]
pub(crate) fn read(text: &str) -> crate::job::Job {
    try_read(text).unwrap()
}

/// A ball of radius `r`, leaving nothing.
#[allow(clippy::unwrap_used)]
pub(crate) fn ball(r: f64) -> EffectiveTool {
    EffectiveTool::new(&Ball::new(r).unwrap(), Allowance::none()).unwrap()
}

/// A flat of radius `r`, leaving nothing.
#[allow(clippy::unwrap_used)]
pub(crate) fn flat(r: f64) -> EffectiveTool {
    EffectiveTool::new(&Flat::new(r).unwrap(), Allowance::none()).unwrap()
}

/// A block `hx` by `hy` either way of the origin and 25 high, with a hollow
/// 20 deep in its top, an oval `a` by `b` across at the top: a half
/// spheroid, upright at its rim, with a flat floor `floor` of the way out
/// (none at nought). Rings round the origin joined ring to ring, every ring
/// sampled at the same 720 angles and the block's corners, each place in
/// single precision as an STL file holds it.
#[allow(clippy::unwrap_used)]
pub(crate) fn hollow(a: f64, b: f64, hx: f64, hy: f64, floor: f64) -> TriMesh {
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
