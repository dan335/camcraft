//! Which side each ring of a flat finish cuts on, ring by ring, and what the
//! finish costs ([decision 0106]): a measurement, run by hand, printed as
//! tables.
//!
//! Four cases. The held `fixtures/jobs/passes.camcraft`, its pocket setup
//! run whole, whose flat finish clears a small flat piece beside the
//! pocket's wall and dome. The held `fixtures/jobs/four-places.camcraft`,
//! its bottom setup run whole, whose flat finish clears the hinge jig's
//! recess floor at four places, a wide floor inside a pocket that takes
//! several rings. And two made here on the part `fixtures/step/ops_2d.step`,
//! each roughed by a 2D pocket leaving half a millimetre on the walls and
//! floor: its pocket with an island, whose floor rings the island, the outer
//! wall on one side and the island's on the other; and its straight slot
//! with a tool that leaves room for one ring between its two walls. The
//! island is cut again with the spindle turning counter-clockwise.
//!
//! For each ring (a run of cutting moves): where it starts, its length, which
//! way it goes round seen from above, and, in millimetres of its length, the
//! side the checks' own measure reads (`load/sense.rs`, CC244). By the chip:
//! the material the tool takes on the climbing side (the right with the
//! spindle turning clockwise), on the conventional side, or on both or
//! ahead. At the surface, as the checks read a finish: making its surface
//! climbing, conventional, or on both sides or across (a flat end's floor).
//! A move's length is shared by its samples. For each finish, the report's
//! figures (`camcraft job --json`): lifts, links that stayed down, fed and
//! rapid lengths, entries and those starved, the length fed through air by
//! kind, the lifts that could have stayed down, the time at the feeds asked
//! and on a machine that moves as the router of `docs/jobs.md` (*How a
//! machine moves*) does, and CC244's count.
//!
//! `cargo test -p camcraft-session --lib flat_rings::measure -- --ignored --nocapture`
//!
//! [decision 0106]: ../../../docs/decisions/0106-flat-rings-climb.md

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::fmt::Write as _;

use camcraft_core::job::{Job, SpindleDirection};
use camcraft_core::path::toolpath::MoveRole;
use glam::DVec2;

use crate::test_support::{repo, run_reading_chips};

/// The router's motion of `docs/jobs.md`, as its example gives it.
const MOTION: &str = "top_speed = [15240.0, 15240.0, 7620.0]
acceleration = [700.0, 700.0, 700.0]
junction_deviation = 0.006";

/// `fixtures/step/ops_2d.step` in a block no larger, roughed by an adaptive
/// leaving half a millimetre on its walls and floors and its flats finished,
/// by a 6 mm flat end mill turning `spindle`.
fn on_ops_2d(spindle: &str) -> String {
    format!(
        r#"version = 5
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1
rpm = 18000
flutes = 2
flute_length = 25.0
spindle = "{spindle}"

[[model]]
name = "plate"
path = "../step/ops_2d.step"

[[layout]]
name = "plate"

[[layout.part]]
model = "plate"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [0.0, 0.0, 0.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "plate"

[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat-6"
passes = {{ stepover = 1.5, stepdown = 6.0, feed = 1500.0, stock_to_leave = {{ radial = 0.5, axial = 0.5 }} }}

[[setup.operation]]
name = "flat"
strategy = "flat"
tool = "flat-6"
passes = {{ stepover = 2.4, feed = 1500.0 }}

[machines.router]
post = "masso"

[[output]]
name = "masso"
machine = "router"

[[output.setup]]
name = "top"
"#
    )
}

/// Where on `ops_2d` a point is, seen from above: in its round pocket 30
/// across, a wide floor; in its pocket with a round island; in its straight
/// slot 8 wide, room for one ring between its walls; or elsewhere.
fn on_ops_2d_at(p: DVec2) -> &'static str {
    if p.distance(DVec2::new(0.0, 32.0)) < 15.0 {
        "round pocket"
    } else if (-63.0..=-11.0).contains(&p.x) && (-41.0..=-3.0).contains(&p.y) {
        "island pocket"
    } else if (20.0..=60.0).contains(&p.x) && (30.0..=40.0).contains(&p.y) {
        "straight slot"
    } else {
        "elsewhere"
    }
}

/// A case: its name, the job's file (its models are found from there), the
/// job itself where it is not the file's, its setup, and its flat finish.
struct Case {
    name: &'static str,
    file: &'static str,
    text: Option<String>,
    setup: &'static str,
    flat: &'static str,
    /// Where a ring is, by where it starts, seen from above.
    at: fn(DVec2) -> &'static str,
}

/// The job of `case`, its setup alone, the operations after its flat finish
/// left out, and its machine moving as [`MOTION`] says.
fn job(case: &Case) -> Job {
    let mut job = match &case.text {
        Some(text) => crate::parse_job(text, case.file).unwrap(),
        None => crate::read_job(&repo(case.file)).unwrap(),
    };
    job.setups.retain(|s| s.name == case.setup);
    let setup = &mut job.setups[0];
    let k = setup
        .operations
        .iter()
        .position(|o| o.name == case.flat)
        .unwrap();
    setup.operations.truncate(k + 1);
    if job.machines.is_empty() {
        job.machines.insert(
            "router".into(),
            toml::from_str("post = \"masso\"").unwrap(),
        );
    }
    for machine in job.machines.values_mut() {
        machine.motion = Some(toml::from_str(MOTION).unwrap());
    }
    job
}

/// Twice the area a closed ring of `points` bounds, seen from above:
/// positive where it goes round anticlockwise.
fn twice_area(points: &[DVec2]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.perp_dot(*b))
        .sum()
}

/// One ring's figures: where it starts, its length, which way round, by the
/// chip climbing, conventional and both, and at the surface climbing,
/// conventional and both or across, each in millimetres.
struct Ring {
    at: glam::DVec3,
    length: f64,
    points: Vec<DVec2>,
    chip: [f64; 3],
    surface: [f64; 3],
}

impl Ring {
    fn way(&self) -> &'static str {
        let (Some(a), Some(b)) = (self.points.first(), self.points.last()) else {
            return "-";
        };
        if a.distance(*b) > 0.01 {
            return "open";
        }
        if twice_area(&self.points) > 0.0 {
            "anticlockwise"
        } else {
            "clockwise"
        }
    }
}

#[test]
#[ignore = "a measurement, run by hand: which side each ring of a flat finish cuts on"]
fn measure() {
    let cases = [
        Case {
            name: "passes",
            file: "fixtures/jobs/passes.camcraft",
            text: None,
            setup: "pocket",
            flat: "flat",
            at: |_| "beside the wall and the dome",
        },
        Case {
            name: "ops_2d",
            file: "fixtures/jobs/flat-ops-2d.camcraft",
            text: Some(on_ops_2d("clockwise")),
            setup: "top",
            flat: "flat",
            at: on_ops_2d_at,
        },
        Case {
            name: "ops_2d, counter-clockwise spindle",
            file: "fixtures/jobs/flat-ops-2d.camcraft",
            text: Some(on_ops_2d("counter-clockwise")),
            setup: "top",
            flat: "flat",
            at: on_ops_2d_at,
        },
    ];
    let mut costs = String::from(
        "| case | rings | lifts | stayed down | fed mm | rapid mm | entries (starved) | \
         air mm cut/link/ramp/helix/plunge | needless lifts | at feeds s | on machine s | \
         CC244 |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for case in &cases {
        let job = job(case);
        let dir = crate::fs::job_dir(&repo(case.file));
        let loaded = crate::load_models(&job, &dir, &[0]).unwrap();
        let models = crate::models_of(&loaded);
        let ran = run_reading_chips(&job, &models);
        if !ran.checks.passed() {
            println!("{}: {:?}", case.name, ran.checks.failure_lines());
        }
        let k = job.setups[0].operations.len() - 1;
        let op = &ran.result.operations[k];
        let met = op.engagement.as_deref().unwrap();
        let stock = crate::chips::Stock::of(
            &job,
            &job.setups[0],
            &ran.result.places,
            &ran.result.stocks,
        );
        let surface = crate::chips::surface_of(op, k, &stock, &ran.result.keyframes);
        let turned_over = op.spindle == SpindleDirection::CounterClockwise;
        let mut rings: Vec<Ring> = Vec::new();
        let mut open = false;
        for (i, (from, m)) in op.path.steps().enumerate() {
            let Some(from) = from else { continue };
            if m.role != MoveRole::Cut {
                open = false;
                continue;
            }
            if !open {
                rings.push(Ring {
                    at: from,
                    length: 0.0,
                    points: vec![from.truncate()],
                    chip: [0.0; 3],
                    surface: [0.0; 3],
                });
                open = true;
            }
            let ring = rings.last_mut().unwrap();
            let length = m.length(from);
            ring.length += length;
            ring.points.push(m.to.truncate());
            let read = met.met(i);
            let n = f64::from(read.samples().max(1));
            let [right, left, both] = read.sides;
            let [climb, conventional] = if turned_over {
                [left, right]
            } else {
                [right, left]
            };
            for (slot, count) in ring.chip.iter_mut().zip([climb, conventional, both]) {
                *slot += length * f64::from(count) / n;
            }
            if let Some(s) = &surface {
                let [climbing, across, conventional] = s.of_move(i);
                for (slot, count) in ring
                    .surface
                    .iter_mut()
                    .zip([climbing, conventional, across])
                {
                    *slot += length * f64::from(count) / n;
                }
            }
        }
        println!(
            "\n{}: {} rings, those that cut\n\n| where | ring | from | length mm | way | \
             chip climb | chip conv | chip both | surface climb | surface conv | \
             surface both |\n|---|---|---|---|---|---|---|---|---|---|---|",
            case.name,
            rings.len()
        );
        let mut by: Vec<(&str, [f64; 7])> = Vec::new();
        for (n, r) in rings.iter().enumerate() {
            if r.chip.iter().chain(&r.surface).sum::<f64>() <= 0.0 {
                continue;
            }
            let at = (case.at)(r.at.truncate());
            println!(
                "| {at} | {} | ({:.2}, {:.2}, {:.2}) | {:.1} | {} | {:.1} | {:.1} | {:.1} | \
                 {:.1} | {:.1} | {:.1} |",
                n + 1,
                r.at.x,
                r.at.y,
                r.at.z,
                r.length,
                r.way(),
                r.chip[0],
                r.chip[1],
                r.chip[2],
                r.surface[0],
                r.surface[1],
                r.surface[2]
            );
            let slot = match by.iter().position(|(w, _)| *w == at) {
                Some(j) => &mut by[j].1,
                None => {
                    by.push((at, [0.0; 7]));
                    &mut by.last_mut().unwrap().1
                }
            };
            slot[0] += r.length;
            for (k, x) in r.chip.iter().chain(&r.surface).enumerate() {
                slot[k + 1] += x;
            }
        }
        for (at, s) in &by {
            println!(
                "| {at}, all | | | {:.1} | | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} |",
                s[0], s[1], s[2], s[3], s[4], s[5], s[6]
            );
        }
        let report = crate::report::setup_report(&job, 0, &ran, true);
        let o = serde_json::to_value(&report.operations[k]).unwrap();
        let sense = &o["load"]["sense"];
        let air = ["cut", "link", "ramp", "helix", "plunge"]
            .map(|kind| format!("{:.1}", sense["air"][kind]["mm"].as_f64().unwrap_or(0.0)))
            .join("/");
        let _ = writeln!(
            costs,
            "| {} | {} | {} | {} | {:.0} | {:.0} | {} ({}) | {air} | {} | {:.1} | {:.1} | {} against of {} held |",
            case.name,
            o["passes"],
            o["lifts"],
            o["links"]["stayed_down"],
            o["fed_mm"].as_f64().unwrap(),
            o["rapid_mm"].as_f64().unwrap(),
            sense["entries"],
            sense["starved"],
            sense["needless_lifts"],
            o["time"]["asked_s"].as_f64().unwrap(),
            o["time"]["machine_s"].as_f64().unwrap_or(f64::NAN),
            sense["against"],
            sense["held"],
        );
    }
    println!("\n{costs}");
}
