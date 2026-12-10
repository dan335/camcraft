//! A job, and paths, the tests share.

use camcraft_geom::contour::{Contour, Region};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use glam::{DVec3, dvec2};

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
version = 4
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
