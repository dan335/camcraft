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
//! ways and climbing, from the boundary in and climbing from the middle out,
//! at the held finish's stepover and feed.
//!
//! For each region, the time fed there, of it the time in material (the
//! share of each move's samples that cut), and of that the time the checks'
//! own measure of the sides reads a side (`load/sense.rs`, CC244): the tool
//! cutting on its right (climb, the spindle turning clockwise), on its left
//! (conventional), or on both or ahead, read where its end cuts from where
//! that cut lies and where only its side cuts from the side; then the time
//! it makes a surface, and how it travels at that surface, climbing,
//! conventional or on both sides, as the checks read a finish
//! (`SurfaceTravel`, decision 0058). Times are at the feeds asked; a move is
//! put in a region by where it ends, seen from above. Its costs are the
//! report's (`camcraft job --json`): lifts, links, fed and rapid lengths,
//! the time in air, and the time at the feeds asked and on a machine that
//! moves as the router of `docs/jobs.md` (*How a machine moves*) does.
//!
//! `cargo test -p camcraft-session --lib runs::finish_sides::measure -- --ignored --nocapture`
//!
//! [decision 0096]: ../../../../docs/decisions/0096-scallop-climbs-unless-asked.md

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

/// The job file `path`, its setup `setup` alone and of it its operations
/// `keep` alone, its finish (the last) changed by `finish`, and its machine
/// moving as [`MOTION`] says.
fn job(
    path: &str,
    setup: &str,
    keep: &[&str],
    finish: impl FnOnce(&StrategySpec) -> StrategySpec,
) -> Job {
    let mut job = crate::read_job(&repo(path)).unwrap();
    job.setups.retain(|s| s.name == setup);
    let setup = &mut job.setups[0];
    setup.operations.retain(|o| keep.contains(&o.name.as_str()));
    let last = setup.operations.last_mut().unwrap();
    last.strategy = finish(&last.strategy);
    for machine in job.machines.values_mut() {
        machine.motion = Some(toml::from_str(MOTION).unwrap());
    }
    job
}

/// `job` run, its first setup, reading the chips, and its models.
fn run(path: &str, job: &Job) -> crate::Ran {
    let file = repo(path);
    let loaded = crate::load_models(job, &crate::files::fs::job_dir(&file), &[0]).unwrap();
    let models = crate::models_of(&loaded);
    let ran = run_reading_chips(job, &models);
    if !ran.checks.passed() {
        println!("{path}: {:?}", ran.checks.failure_lines());
    }
    ran
}

/// What operation `k` of `ran` costs, a row of the costs' table: passes,
/// lifts, links that stayed down, fed and rapid lengths, the time in air,
/// the time at the feeds asked and on the machine, and how many passes
/// CC244 notes as cut against the way asked.
fn costs(part: &str, name: &str, job: &Job, ran: &crate::Ran, k: usize) -> String {
    let report = crate::runs::report::setup_report(job, 0, ran, true);
    let o = serde_json::to_value(&report.operations[k]).unwrap();
    let sense = &o["load"]["sense"];
    let air: f64 = sense["air"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v["seconds"].as_f64().unwrap())
        .sum();
    format!(
        "| {part} | {name} | {} | {} | {} | {:.0} | {:.0} | {air:.0} | {:.0} | {:.0} | {} against of {} |\n",
        o["passes"],
        o["lifts"],
        o["links"]["stayed_down"],
        o["fed_mm"].as_f64().unwrap(),
        o["rapid_mm"].as_f64().unwrap(),
        o["time"]["asked_s"].as_f64().unwrap(),
        o["time"]["machine_s"].as_f64().unwrap_or(f64::NAN),
        sense["against"],
        sense["passes"],
    )
}

const COSTS: &str = "| part | finish | passes | lifts | stayed down | fed mm | rapid mm | \
                     in air s | at feeds s | on machine s | CC244 |\n\
                     |---|---|---|---|---|---|---|---|---|---|---|\n";

/// `spec`, a scallop, cutting `direction`, the rest as it is.
fn cutting(spec: &StrategySpec, direction: CutDirection) -> StrategySpec {
    let StrategySpec::Scallop {
        order,
        slope_from,
        slope_to,
        ..
    } = *spec
    else {
        panic!("not a scallop: {spec:?}");
    };
    StrategySpec::Scallop {
        direction,
        order,
        slope_from,
        slope_to,
    }
}

fn scallop(direction: CutDirection, order: PassOrder) -> StrategySpec {
    StrategySpec::Scallop {
        direction,
        order,
        slope_from: 0.0,
        slope_to: 90.0,
    }
}

/// Which region of a part a point is in, seen from above.
type Region = fn(DVec2) -> &'static str;

/// A scallop's strategy made to cut a direction.
type Change = fn(&StrategySpec, CutDirection) -> StrategySpec;

#[test]
#[ignore = "a measurement, run by hand: which side the material is on, and what one way costs"]
fn measure() {
    let spiral = StrategySpec::named("3d-spiral").unwrap().fresh();
    let cases: [(&str, &str, &[&str], Region); 2] = [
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
        (
            "scallop both ways",
            scallop(CutDirection::BothWays, PassOrder::OutsideIn),
        ),
        (
            "scallop climb",
            scallop(CutDirection::Climb, PassOrder::OutsideIn),
        ),
        (
            "scallop climb inside out",
            scallop(CutDirection::Climb, PassOrder::InsideOut),
        ),
    ];
    let mut sides = String::from(
        "| part | finish | region | fed s | cutting s | sided s | climb | \
         conventional | both or ahead | making a surface s | climbing | conventional | \
         both |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    let mut table = String::from(COSTS);
    for (part, path, keep, region) in cases {
        for (name, finish) in &finishes {
            let job = job(path, "top", keep, |_| *finish);
            let ran = run(path, &job);
            let k = job.setups[0].operations.len() - 1;
            let op = &ran.result.operations[k];
            let met = op.engagement.as_deref().unwrap();
            // Where its cutting starts and ends: in the middle, or out at
            // the boundary.
            let fed: Vec<_> = op
                .path
                .moves()
                .iter()
                .filter(|m| m.feed.is_some())
                .collect();
            if let (Some(a), Some(b)) = (fed.first(), fed.last()) {
                println!(
                    "{part}, {name}: cuts from ({:.1}, {:.1}, {:.1}) to ({:.1}, {:.1}, {:.1})",
                    a.to.x, a.to.y, a.to.z, b.to.x, b.to.y, b.to.z
                );
            }
            let seconds = seconds_of(&op.path, None);
            let stock = crate::checks::chips::Stock::of(
                &job,
                &job.setups[0],
                &ran.result.places,
                &ran.result.stocks,
            );
            let surface = crate::checks::chips::surface_of(op, k, &stock, &ran.result.keyframes);
            // By region: the time fed, of it in material (its samples
            // cutting), of that with its side in material, and on which side;
            // then on which side read at the surface it makes.
            let mut by: Vec<(&str, [f64; 9])> = Vec::new();
            for (i, (from, m)) in op.path.steps().enumerate() {
                if from.is_none() || m.feed.is_none() {
                    continue;
                }
                let t = seconds.get(i).copied().unwrap_or(0.0);
                let at = region(m.to.truncate());
                let slot = match by.iter().position(|(r, _)| *r == at) {
                    Some(j) => &mut by[j].1,
                    None => {
                        by.push((at, [0.0; 9]));
                        &mut by.last_mut().unwrap().1
                    }
                };
                slot[0] += t;
                let read = met.met(i);
                if !read.engaged() {
                    continue;
                }
                let n = f64::from(read.samples().max(1));
                let cutting = met.leads(i).filter(Option::is_some).count();
                #[allow(clippy::cast_precision_loss)]
                let inside = (cutting as f64 / n).min(1.0);
                slot[1] += t * inside;
                for (s, count) in read.sides.iter().enumerate() {
                    slot[s + 3] += t * f64::from(*count) / n;
                }
                slot[2] = slot[3] + slot[4] + slot[5];
                if let Some(surface) = &surface {
                    let [climbing, across, conventional] = surface.of_move(i);
                    for (s, count) in [climbing, conventional, across].iter().enumerate() {
                        slot[s + 6] += t * f64::from(*count) / n;
                    }
                }
            }
            let all = by.iter().fold([0.0; 9], |mut a, (_, s)| {
                for (x, y) in a.iter_mut().zip(s) {
                    *x += y;
                }
                a
            });
            by.sort_by_key(|(r, _)| *r);
            by.push(("all", all));
            for (at, s) in &by {
                let share = |x: f64| 100.0 * x / s[2].max(1e-9);
                let made = s[6] + s[7] + s[8];
                let at_surface = |x: f64| 100.0 * x / made.max(1e-9);
                let _ = writeln!(
                    sides,
                    "| {part} | {name} | {at} | {:.0} | {:.0} | {:.0} | {:.1}% | {:.1}% | {:.1}% \
                     | {made:.0} | {:.1}% | {:.1}% | {:.1}% |",
                    s[0],
                    s[1],
                    s[2],
                    share(s[3]),
                    share(s[4]),
                    share(s[5]),
                    at_surface(s[6]),
                    at_surface(s[7]),
                    at_surface(s[8])
                );
            }
            table.push_str(&costs(part, name, &job, &ran, k));
            notes(part, name, &job, &ran, k);
        }
    }
    println!("{sides}\n{table}");
}

/// Each pass of operation `k` of `job`'s run `ran` that CC244 notes as cut
/// mostly on the side not asked, printed: where it starts and the share of
/// its cutting on that side, read as the checks read it: a finish's at the
/// surface it makes.
fn notes(part: &str, name: &str, job: &Job, ran: &crate::Ran, k: usize) {
    let op = &ran.result.operations[k];
    let s = &job.setups[0];
    let spec = &s.operations[k];
    let stock = crate::checks::chips::Stock::of(job, s, &ran.result.places, &ran.result.stocks);
    let surface = crate::checks::chips::surface_of(op, k, &stock, &ran.result.keyframes);
    let Some(sense) = crate::checks::sense::sense_of(op, spec, None, (None, surface.as_ref()))
    else {
        return;
    };
    for (first, share) in &sense.against {
        let at = op
            .path
            .moves()
            .get(*first)
            .map(|m| m.to)
            .unwrap_or_default();
        println!(
            "{part}, {name}: against from move {first} at ({:.2}, {:.2}, {:.2}), {:.0}%",
            at.x,
            at.y,
            at.z,
            100.0 * share
        );
    }
}

/// What cutting climbing costs where a scallop's rings are cut open, against
/// cutting both ways: on the 3D test part's pocket, a scallop kept to the
/// dome a millimetre past it (rings cut open by the boundary, where it meets
/// the pocket's floor) and one in a band of heights (cut open where the band
/// meets the block's top and the pocket's walls), as `fixtures/jobs/passes.camcraft`
/// holds them; and the 3D test part's own scallop kept to ground gentler than
/// 30° (cut open where the ground steepens, round the pocket's walls and the
/// dome's foot).
///
/// `cargo test -p camcraft-session --lib runs::finish_sides::open_passes -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run by hand: what climbing costs where rings are cut open"]
fn open_passes() {
    let gentle = |spec: &StrategySpec, direction| {
        let StrategySpec::Scallop { order, .. } = *spec else {
            panic!("not a scallop: {spec:?}");
        };
        StrategySpec::Scallop {
            direction,
            order,
            slope_from: 0.0,
            slope_to: 30.0,
        }
    };
    let cases: [(&str, &str, &str, &[&str], Change); 3] = [
        (
            "scallop kept to the dome",
            "fixtures/jobs/passes.camcraft",
            "pocket",
            &["clear", "scallop-trimmed"],
            cutting,
        ),
        (
            "scallop in a band",
            "fixtures/jobs/passes.camcraft",
            "pocket",
            &["clear", "scallop-band"],
            cutting,
        ),
        (
            "3D test part, gentler than 30°",
            "fixtures/jobs/ops-3d.camcraft",
            "top",
            &["rough", "scallop"],
            gentle,
        ),
    ];
    let mut table = String::from(COSTS);
    for (part, path, setup, keep, change) in cases {
        for (name, direction) in [
            ("both ways", CutDirection::BothWays),
            ("climb", CutDirection::Climb),
        ] {
            let job = job(path, setup, keep, |spec| change(spec, direction));
            let ran = run(path, &job);
            let k = job.setups[0].operations.len() - 1;
            table.push_str(&costs(part, name, &job, &ran, k));
            notes(part, name, &job, &ran, k);
        }
    }
    println!("{table}");
}
