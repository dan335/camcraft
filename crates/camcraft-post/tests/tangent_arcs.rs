//! Arcs fitted to join tangentially, posted by every built-in profile in both
//! units: each reads back to its path, and the radius a controller finds from
//! each arc's start to its centre agrees with the one to its end, rounded as
//! the program writes them, within the tightest check controllers make: 0.1%
//! of the radius, or 0.00127 mm where that is more.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::f64::consts::TAU;

use camcraft_post::op::{ProgramSpec, lower};
use camcraft_post::profile::{Profile, ProgramUnits};
use camcraft_post::readback::check;
use camcraft_post::render::render;
use camcraft_toolpath::path::tangent::fit_tangent_arcs;
use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
use common::{BUILD, spec};
use glam::{DVec2, DVec3, dvec3};

/// A spiral out from a radius of 6.5 mm to 60 over three turns, wobbling
/// round as it goes and sinking into a bowl: points 0.3 mm apart, cut through
/// and fitted at `tolerance`.
fn spiral(tolerance: f64) -> Toolpath {
    let at = |u: f64| {
        let r = 6.5 + 53.5 * u / (3.0 * TAU);
        let r = r * (1.0 + 0.08 * (2.0 * u).cos() * (r - 6.5) / 53.5);
        let p = DVec2::from_angle(u) * r;
        p.extend(-0.004 * r * r)
    };
    let mut points = vec![at(0.0)];
    let fine = 200_000;
    for k in 1..=fine {
        let p = at(3.0 * TAU * f64::from(k) / f64::from(fine));
        if p.distance(*points.last().unwrap()) >= 0.3 || k == fine {
            points.push(p);
        }
    }
    let mut t = Toolpath::new();
    t.rapid_to(points[0] + DVec3::Z * 30.0).unwrap();
    t.feed_to(points[0], MoveRole::Plunge, 300.0).unwrap();
    for &p in &points[1..] {
        t.feed_to(p, MoveRole::Cut, 1000.0).unwrap();
    }
    t.feed_to(
        points[points.len() - 1] + DVec3::Z * 30.0,
        MoveRole::Retract,
        900.0,
    )
    .unwrap();
    fit_tangent_arcs(&t, tolerance).unwrap().0
}

/// For each arc of `text` written with a centre, the radius to its start and
/// to its end, in millimetres, as a controller reads them.
fn radii(text: &str) -> Vec<(f64, f64)> {
    let mut at: [Option<f64>; 3] = [None; 3];
    let mut arc = false;
    let mut scale = 1.0;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split(['(', ';']).next().unwrap_or("");
        let mut words: Vec<(char, f64)> = Vec::new();
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if !c.is_ascii_alphabetic() {
                continue;
            }
            let mut number = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' || d == '-' || d == '+' {
                    number.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            if let Ok(v) = number.parse::<f64>() {
                words.push((c.to_ascii_uppercase(), v));
            }
        }
        let gs: Vec<f64> = words.iter().filter(|w| w.0 == 'G').map(|w| w.1).collect();
        if gs.contains(&20.0) {
            scale = 25.4;
        }
        if gs.contains(&21.0) {
            scale = 1.0;
        }
        if gs.contains(&28.0) || gs.contains(&53.0) {
            at = [None; 3];
            continue;
        }
        for &g in &gs {
            if [0.0, 1.0, 2.0, 3.0].contains(&g) {
                arc = g >= 2.0;
            }
        }
        let from = at;
        for &(c, v) in &words {
            if let Some(i) = "XYZ".find(c) {
                at[i] = Some(v * scale);
            }
        }
        let word = |c: char| words.iter().find(|w| w.0 == c).map(|w| w.1 * scale);
        if arc && let (Some(i), Some(j)) = (word('I'), word('J')) {
            let (Some(x0), Some(y0), Some(x1), Some(y1)) = (from[0], from[1], at[0], at[1]) else {
                panic!("an arc from or to where is not known: {line}");
            };
            let centre = dvec3(x0 + i, y0 + j, 0.0);
            let r0 = dvec3(x0, y0, 0.0).distance(centre);
            let r1 = dvec3(x1, y1, 0.0).distance(centre);
            out.push((r0, r1));
        }
    }
    out
}

/// Every built-in profile, in both units, reads back each fitted spiral, and
/// every arc's two radii agree well inside the tightest check in millimetres,
/// and within it in inches, whose last place is two and a half times coarser.
#[test]
fn tangent_arcs_post_with_radii_that_agree() {
    for tolerance in [0.01, 0.05] {
        let path = spiral(tolerance);
        for name in Profile::builtin_names() {
            let profile = Profile::builtin(name).unwrap().unwrap();
            for units in [ProgramUnits::Mm, ProgramUnits::Inch] {
                let spec = ProgramSpec { units, ..spec() };
                let text = render(&lower(&path, &spec).unwrap(), &profile, "tangent", BUILD)
                    .unwrap()
                    .0;
                if let Err(p) = check(&text, &path, &spec, &profile) {
                    panic!("{name} in {units:?} does not read back: {p}");
                }
                let arcs = radii(&text);
                if arcs.is_empty() {
                    // A profile that writes arcs by their radius.
                    continue;
                }
                assert!(arcs.len() > 20, "{name}: {} arcs", arcs.len());
                let most = arcs
                    .iter()
                    .map(|&(r0, r1)| (r1 - r0).abs() / (0.001 * r0.max(r1)).max(0.001_27))
                    .fold(0.0, f64::max);
                let allowed = if units == ProgramUnits::Mm { 0.5 } else { 1.0 };
                assert!(
                    most <= allowed,
                    "{name} in {units:?}: radii differ by {most} of what is allowed"
                );
            }
        }
    }
}
