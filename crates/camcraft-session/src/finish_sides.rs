//! Which side of the tool the material is on as a finish over the part cuts
//! it, hollow and boss apart, and what cutting every pass one way costs
//! ([decision 0096]): a measurement, run by hand, printed as tables.
//!
//! Two held jobs, each roughed as it is held and finished by its finish
//! changed: `fixtures/jobs/dish.camcraft`, a dish (`fixtures/stl/README.md`)
//! whose floor and inside wall are a hollow and whose slope outside and
//! skirt are a boss, with a flat rim between; and `fixtures/jobs/ops-3d.camcraft`,
//! the 3D test part, a pocket (a hollow) with a dome on its floor (a boss
//! within it), the block's top round it and its outside walls (a boss). Each
//! is finished by a 3D spiral as a new one is, and by a scallop cutting both
//! ways and climbing, at the held finish's stepover and feed.
//!
//! The sides are the checks' own measure (`load/sense.rs`, CC244): the time
//! in material with the material on the tool's right (climb, the spindle
//! turning clockwise), on its left (conventional), or on both or ahead,
//! each move's time shared by its samples, at the feeds asked. A move is
//! put in a region by where it ends, seen from above. Its costs are the
//! report's (`camcraft job --json`): lifts, links, fed and rapid lengths,
//! the time in air, and the time at the feeds asked and on a machine that
//! moves as the router of `docs/jobs.md` (*How a machine moves*) does.
//!
//! `cargo test -p camcraft-session --lib finish_sides::measure -- --ignored --nocapture`
//!
//! [decision 0096]: ../../../docs/decisions/0096-scallop-climbs-unless-asked.md

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::fmt::Write as _;

use camcraft_core::job::{CutDirection, Job, PassOrder, StrategySpec};
use camcraft_core::load::sense::seconds_of;
use glam::DVec2;

use crate::test_support::{repo, run_reading_chips};

/// The router's motion of `docs/jobs.md`, as its example gives it.
const MOTION: &str = "top_speed = [15240.0, 15240.0, 7620.0]
acceleration = [700.0, 700.0, 700.0]
junction_deviation = 0.006";

/// The dish's floor edge at angle `t` from +X, from its middle, and the top
/// of its inside wall further out: `fixtures/stl/README.md`.
fn dish_rim(t: f64) -> f64 {
    12.0 + 3.0 * t.cos() + 1.5 * (2.0 * t).sin() + 0.6 + 2.7 * (1.0 + t.sin())
}

/// Where on the dish a point is, seen from above: in the hollow (its floor
/// and inside wall), on the flat rim, or outside it (the slope and the
/// skirt, a boss).
fn on_the_dish(p: DVec2) -> &'static str {
    let rim = dish_rim(p.y.atan2(p.x));
    let r = p.length();
    if r < rim {
        "hollow"
    } else if r <= rim + 3.0 {
        "rim"
    } else {
        "boss"
    }
}

/// Where on the 3D test part a point is, seen from above: over the dome on
/// the pocket's floor (a boss in a hollow), in the pocket (a hollow), or
/// outside it (the block's top and outside walls, a boss).
fn on_the_part(p: DVec2) -> &'static str {
    if p.distance(DVec2::new(-8.0, 0.0)) < 7.0 + 3.0 {
        "dome"
    } else if (-26.0..=12.0).contains(&p.x) && (-13.0..=13.0).contains(&p.y) {
        "pocket"
    } else {
        "outside"
    }
}

/// The job file `path`, its operations `keep` alone, its finish (the last)
/// changed to `finish`, and its machine moving as [`MOTION`] says.
fn job(path: &str, keep: &[&str], finish: StrategySpec) -> Job {
    let mut job = crate::read_job(&repo(path)).unwrap();
    let setup = &mut job.setups[0];
    setup.operations.retain(|o| keep.contains(&o.name.as_str()));
    setup.operations.last_mut().unwrap().strategy = finish;
    for machine in job.machines.values_mut() {
        machine.motion = Some(toml::from_str(MOTION).unwrap());
    }
    job
}

fn scallop(direction: CutDirection) -> StrategySpec {
    StrategySpec::Scallop {
        direction,
        order: PassOrder::OutsideIn,
        slope_from: 0.0,
        slope_to: 90.0,
    }
}

#[test]
#[ignore = "a measurement, run by hand: which side the material is on, and what one way costs"]
fn measure() {
    let spiral = StrategySpec::named("3d-spiral").unwrap().fresh();
    let cases: [(&str, &str, &[&str], fn(DVec2) -> &'static str); 2] = [
        (
            "dish",
            "fixtures/jobs/dish.camcraft",
            &["rough", "spiral"],
            on_the_dish,
        ),
        (
            "3D test part",
            "fixtures/jobs/ops-3d.camcraft",
            &["rough", "scallop"],
            on_the_part,
        ),
    ];
    let finishes = [
        ("3D spiral", spiral),
        ("scallop both ways", scallop(CutDirection::BothWays)),
        ("scallop climb", scallop(CutDirection::Climb)),
    ];
    let mut sides = String::from(
        "| part | finish | region | in material s | climb | conventional | both or ahead |\n\
         |---|---|---|---|---|---|---|\n",
    );
    let mut costs = String::from(
        "| part | finish | passes | lifts | stayed down | fed mm | rapid mm | in air s | \
         at feeds s | on machine s | CC244 |\n|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (part, path, keep, region) in cases {
        for (name, finish) in &finishes {
            let job = job(path, keep, *finish);
            let file = repo(path);
            let loaded = crate::load_models(&job, &crate::fs::job_dir(&file), &[0]).unwrap();
            let models = crate::models_of(&loaded);
            let ran = run_reading_chips(&job, &models);
            if !ran.checks.passed() {
                println!("{part}, {name}: {:?}", ran.checks.failure_lines());
            }
            let k = job.setups[0].operations.len() - 1;
            let op = &ran.result.operations[k];
            let met = op.engagement.as_deref().unwrap();
            let seconds = seconds_of(&op.path, None);
            // By region: in material, and on each side.
            let mut by: Vec<(&str, [f64; 4])> = Vec::new();
            for (i, m) in op.path.moves().iter().enumerate() {
                let read = met.met(i);
                if !read.engaged() {
                    continue;
                }
                let t = seconds.get(i).copied().unwrap_or(0.0);
                let n = f64::from(read.samples().max(1));
                let at = region(m.to.truncate());
                let slot = match by.iter().position(|(r, _)| *r == at) {
                    Some(j) => &mut by[j].1,
                    None => {
                        by.push((at, [0.0; 4]));
                        &mut by.last_mut().unwrap().1
                    }
                };
                for (s, count) in read.sides.iter().enumerate() {
                    slot[s + 1] += t * f64::from(*count) / n;
                }
                slot[0] = slot[1] + slot[2] + slot[3];
            }
            let all = by.iter().fold([0.0; 4], |mut a, (_, s)| {
                for (x, y) in a.iter_mut().zip(s) {
                    *x += y;
                }
                a
            });
            by.sort_by_key(|(r, _)| *r);
            by.push(("all", all));
            for (at, s) in &by {
                let share = |x: f64| 100.0 * x / s[0].max(1e-9);
                let _ = writeln!(
                    sides,
                    "| {part} | {name} | {at} | {:.0} | {:.1}% | {:.1}% | {:.1}% |",
                    s[0],
                    share(s[1]),
                    share(s[2]),
                    share(s[3])
                );
            }
            let report = crate::report::setup_report(&job, 0, &ran, true);
            let o = serde_json::to_value(&report.operations[k]).unwrap();
            let sense = &o["load"]["sense"];
            let air: f64 = sense["air"]
                .as_object()
                .unwrap()
                .values()
                .map(|v| v["seconds"].as_f64().unwrap())
                .sum();
            let _ = writeln!(
                costs,
                "| {part} | {name} | {} | {} | {} | {:.0} | {:.0} | {air:.0} | {:.0} | {:.0} | {} against of {} |",
                o["passes"],
                o["lifts"],
                o["links"]["stayed_down"],
                o["fed_mm"].as_f64().unwrap(),
                o["rapid_mm"].as_f64().unwrap(),
                o["time"]["asked_s"].as_f64().unwrap(),
                o["time"]["machine_s"].as_f64().unwrap_or(f64::NAN),
                sense["against"],
                sense["passes"],
            );
        }
    }
    println!("{sides}\n{costs}");
}
