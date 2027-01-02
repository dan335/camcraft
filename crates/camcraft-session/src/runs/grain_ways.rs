//! *Use grain direction* on a finish that cuts both ways ([decision 0107]):
//! the made-up dish roughed and finished by each strategy that lays its
//! passes either way, read against the stock's grain as the report reads it
//! on the program as linked. With the switch on, none of it is cut
//! conventional against the grain where cutting it the other way climbs;
//! off, nothing of it is turned.
//!
//! [decision 0107]: ../../../../docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use camcraft_job::{Job, StrategySpec};
use camcraft_toolpath::load::{Band, GrainFigures, Travel};
use camcraft_toolpath::path::grain::ways::Ways;
use camcraft_toolpath::path::toolpath::Toolpath;

use crate::checks::chips::{Stock, Worked, findings, grain_of};
use crate::test_support::{cut_on, repo, run_reading_chips, run_reading_chips_less_finely};

/// The router's motion of `docs/jobs.md`, as its example gives it.
const MOTION: &str = "top_speed = [15240.0, 15240.0, 7620.0]
acceleration = [700.0, 700.0, 700.0]
junction_deviation = 0.006";

/// The finishes that lay their passes either way, by name, as a job file
/// gives them: every one [`turns_by_grain`] takes but a project and a
/// morph, which run along curves picked on the part.
///
/// [`turns_by_grain`]: camcraft_engine::run
const BOTH_WAYS: [(&str, &str); 8] = [
    (
        "scallop",
        "strategy = \"scallop\"\ndirection = \"both-ways\"",
    ),
    ("parallel", "strategy = \"parallel\"\nangle = 0.0"),
    ("radial", "strategy = \"radial\"\ndirection = \"both-ways\""),
    ("spiral", "strategy = \"spiral\"\ndirection = \"both-ways\""),
    (
        "morphed spiral",
        "strategy = \"morphed-spiral\"\ndirection = \"both-ways\"",
    ),
    ("pencil", "strategy = \"pencil\"\ndirection = \"both-ways\""),
    (
        "contour",
        "strategy = \"contour\"\ndirection = \"both-ways\"",
    ),
    ("ramp", "strategy = \"ramp\"\ndirection = \"both-ways\""),
];

/// How a job is run: on its own grid, or on one three times as coarse, on
/// which a run costs a fraction and the grain is read the same way.
type Run = fn(&Job, &crate::Models<'_>) -> crate::Ran;

/// What one run of a finish came to.
struct Finished {
    /// The finish's path as linked.
    path: Toolpath,
    /// How it meets the grain, read on it as linked.
    figures: GrainFigures,
    /// What turning it did, where it was turned.
    ways: Option<Ways>,
    /// Whether the checks note walls cut conventional against the grain.
    noted: bool,
    /// The finish's time on the router, in seconds.
    seconds: f64,
    /// How the cut analysis reads its links: entries down a helix or ramp
    /// into material (CC241), lifts, and lifts that could have stayed down
    /// (CC243).
    links: (u64, u64, u64),
    /// How far it cuts conventional against the grain, in millimetres, by
    /// the kind of move: what is left, and where.
    kinds: BTreeMap<String, f64>,
}

/// `file`'s first setup run with its last operation finishing as `finish`
/// says, *Use grain direction* `on` and the feed against the grain at
/// `feed` percent of the cutting feed, on a router moving as [`MOTION`]: as
/// `run` runs it.
fn finished(file: &Path, finish: &str, on: bool, feed: f64, run: Run) -> Finished {
    let job = job(file, finish, on, feed);
    let loaded = crate::load_models(&job, &crate::files::fs::job_dir(file), &[0]).unwrap();
    let models = crate::models_of(&loaded);
    let ran = run(&job, &models);
    let k = job.setups[0].operations.len() - 1;
    let op = &ran.result.operations[k];
    let setup = &job.setups[0];
    let stock = Stock::of(&job, setup, &ran.result.places, &ran.result.stocks);
    let reading = grain_of(op, k, &stock, &ran.result.keyframes).unwrap();
    let worked = Worked::all(&ran.result.operations, &ran.result.keyframes, None, &stock);
    let noted = findings(op, &worked[k], None, false, camcraft_job::say::Lengths::MM)
        .iter()
        .any(|f| f.code == "CC240");
    let mut kinds: BTreeMap<String, f64> = BTreeMap::new();
    for (j, (from, m)) in op.path.steps().enumerate() {
        let samples = reading.samples(j);
        let Some(from) = from.filter(|_| !samples.is_empty()) else {
            continue;
        };
        let n = samples
            .iter()
            .filter(|s| {
                s.is_some_and(|s| s.band == Band::Against && s.travel == Travel::Conventional)
            })
            .count();
        #[allow(clippy::cast_precision_loss)]
        let mm = m.length(from) * n as f64 / samples.len() as f64;
        if mm > 0.0 {
            *kinds.entry(format!("{:?}", m.role)).or_default() += mm;
        }
    }
    let report = crate::runs::report::setup_report(&job, 0, &ran, true);
    let o = serde_json::to_value(&report.operations[k]).unwrap();
    Finished {
        path: (*op.path).clone(),
        figures: reading.figures,
        ways: op.grain_ways,
        noted,
        seconds: o["time"]["machine_s"].as_f64().unwrap_or(f64::NAN),
        links: (
            o["load"]["sense"]["entries"].as_u64().unwrap_or_default(),
            o["load"]["sense"]["lifts"].as_u64().unwrap_or_default(),
            o["load"]["sense"]["needless_lifts"]
                .as_u64()
                .unwrap_or_default(),
        ),
        kinds,
    }
}

/// The job in `file`, its first setup alone, its last operation finishing
/// as `finish` says, its switch as `on` and `feed` say, its machines moving
/// as [`MOTION`] says, cut on the first of them, or on one made where it
/// has none.
fn job(file: &Path, finish: &str, on: bool, feed: f64) -> Job {
    let mut job = crate::read_job(file).unwrap();
    job.setups.truncate(1);
    let last = job.setups[0].operations.last_mut().unwrap();
    last.strategy = toml::from_str::<StrategySpec>(finish).unwrap();
    last.passes.use_grain = on;
    // A contour and a ramp go down a level at a time.
    if matches!(
        last.strategy,
        StrategySpec::Contour { .. } | StrategySpec::Ramp { .. }
    ) {
        last.passes.stepdown = last.passes.stepdown.or(Some(1.0));
    }
    last.passes.against_grain_feed = feed;
    // A job made for no machine is cut on one, so that it is timed.
    if job.machines.is_empty() {
        job.put_machine("router", Default::default());
    }
    let name = job.machine_names().next().cloned().unwrap();
    cut_on(&mut job, &name);
    for machine in job.specs_mut() {
        machine.motion = Some(toml::from_str(MOTION).unwrap());
    }
    job
}

/// The dish roughed and finished with *Use grain direction* on, its grain
/// along X: `fixtures/jobs/grain-eased.camcraft`.
fn dish() -> std::path::PathBuf {
    repo("fixtures/jobs/grain-eased.camcraft")
}

/// With the switch on, each finish that cuts both ways cuts none of the
/// surface it makes conventional against the grain on its cutting moves, as
/// the report reads the program, but what turning it says it left and a
/// millimetre: a ring beside the parallel passes has a hook 0.4 mm long in
/// it, out and back, one way of which is conventional however it is cut, and a
/// pass reads a little of it where its ends meet the walls; and on
/// its leads and links little more than it did with the switch off, no
/// more than a tenth of all it cut so then, and a millimetre. The checks do
/// not note its walls (CC240).
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_finish_cut_both_ways_climbs_against_the_grain() {
    let file = dish();
    let mut failed = String::new();
    for (name, finish) in BOTH_WAYS {
        let off = finished(&file, finish, false, 100.0, run_reading_chips_less_finely);
        let on = finished(&file, finish, true, 100.0, run_reading_chips_less_finely);
        let ways = on.ways.unwrap();
        let cut = |f: &Finished| f.kinds.get("Cut").copied().unwrap_or_default();
        let links = |f: &Finished| f.figures.conventional - cut(f);
        if cut(&on) > ways.left + 1.0
            || links(&on) > links(&off) + 0.1 * off.figures.conventional + 1.0
            || on.noted
        {
            let _ = writeln!(
                failed,
                "{name}: {:.1} mm conventional against the grain off ({:?}), {:.1} on ({:?}), \
                 noted {}; {ways:?}",
                off.figures.conventional, off.kinds, on.figures.conventional, on.kinds, on.noted
            );
        }
    }
    assert!(failed.is_empty(), "{failed}");
}

/// With the switch off nothing is turned, and the path is the one the switch
/// on makes where the stock gives no grain to turn it by.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn with_the_switch_off_nothing_is_turned() {
    let file = dish();
    for (name, finish) in BOTH_WAYS.into_iter().take(2) {
        let off = finished(&file, finish, false, 100.0, run_reading_chips_less_finely);
        assert!(off.ways.is_none(), "{name}");
        let mut job = job(&file, finish, true, 100.0);
        job.layouts[0].stocks[0].material.as_mut().unwrap().grain = None;
        let loaded = crate::load_models(&job, &crate::files::fs::job_dir(&file), &[0]).unwrap();
        let models = crate::models_of(&loaded);
        let ran = run_reading_chips_less_finely(&job, &models);
        let op = ran.result.operations.last().unwrap();
        assert!(op.grain_ways.is_none(), "{name}");
        assert_eq!(op.path.moves(), off.path.moves(), "{name}");
    }
}

/// A measurement, run by hand: for each job named in `CAMCRAFT_GRAIN_JOBS`
/// (paths split by `;`), its first setup's finish as each strategy that cuts
/// both ways, or those named in `CAMCRAFT_GRAIN_FINISHES` (split by `,`), with the switch off and on, its feed against the grain left
/// at the cutting feed so that only turning moves the time: how far it cuts
/// conventional against the grain, read on the program, what turning it did,
/// and its time on the router of `docs/jobs.md`. Printed as a table, a row
/// as each is measured.
///
/// `CAMCRAFT_GRAIN_JOBS=<a.camcraft;b.camcraft> cargo test --release -p camcraft-session --lib runs::grain_ways::measure -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run by hand: what turning a finish cut both ways by the grain costs"]
fn measure() {
    let jobs = std::env::var("CAMCRAFT_GRAIN_JOBS")
        .unwrap_or_else(|_| dish().to_string_lossy().into_owned());
    let only = std::env::var("CAMCRAFT_GRAIN_FINISHES").ok();
    println!(
        "| job | finish | conventional off mm | on mm | rings turned | passes turned | stretches | mm \
         | links | air mm | left mm (estimate) | off s | on s | longer s | % \
         | entries off, on | lifts off, on | needless lifts off, on | on by kind mm |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for file in jobs.split(';').filter(|f| !f.is_empty()) {
        let file = Path::new(file);
        let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
        for (name, finish) in BOTH_WAYS.into_iter().filter(|(name, _)| {
            only.as_ref()
                .is_none_or(|o| o.split(',').any(|n| n == *name))
        }) {
            let off = finished(file, finish, false, 100.0, run_reading_chips);
            let on = finished(file, finish, true, 100.0, run_reading_chips);
            let w = on.ways.unwrap_or_default();
            let longer = on.seconds - off.seconds;
            println!(
                "| {stem} | {name} | {:.0} | {:.1} | {} | {} | {} | {:.0} | {} | {:.0} | {:.1} | {:.1} | {:.1} | {longer:.1} | {:.1} | {}, {} | {}, {} | {}, {} | {} |",
                off.figures.conventional,
                on.figures.conventional,
                w.rings,
                w.passes,
                w.stretches,
                w.length,
                w.links,
                w.air,
                w.left,
                off.seconds,
                on.seconds,
                100.0 * longer / off.seconds,
                off.links.0,
                on.links.0,
                off.links.1,
                on.links.1,
                off.links.2,
                on.links.2,
                on.kinds
                    .iter()
                    .map(|(k, v)| format!("{k} {v:.1}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
    }
}
