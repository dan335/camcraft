//! The measurement adaptive clearing's rework is judged by (decision 0066):
//! the proof parts ([`parts`]) and the held jobs that use adaptive clearing,
//! each run as a job file runs, and a table of what each adaptive operation
//! did, one row a job: every guard, cap and fallback counted, what it could
//! reach and left, the most a step took on against the target and the
//! limit, its lifts and how many could have stayed down, its time in air and
//! at the feeds, its passes, and how long the run took.
//!
//! `cargo test -p camcraft-session --lib -- --ignored --nocapture proof::baseline`
//! prints the table, and writes it as CSV, with each proof part's STL and
//! job, into the folder `CAMCRAFT_PROOF_DIR` names, or `camcraft-proof` in
//! the system's temporary folder: a job there can be run with
//! `camcraft job`. `CAMCRAFT_PROOF_ONLY`, a list of names split by commas,
//! runs only those jobs; `CAMCRAFT_PROOF_EXTRA`, `name=path` split by `;`,
//! adds jobs from outside the repository; `CAMCRAFT_PROOF_THREADS` runs them
//! on so many threads. `CAMCRAFT_PROOF_FEED_FROM_CUT`, set, runs every
//! adaptive operation fed from the cut (decision 0070), and
//! `CAMCRAFT_PROOF_MOTION`, a file holding how a machine moves as a job's
//! `[machines.<name>.motion]` says it, cuts each job on a machine that moves
//! so, and `CAMCRAFT_PROOF_FASTEST` gives that machine a fastest feed, in
//! mm/min; a second table, `feed.md`, gives what decision 0070 measures, and
//! `air.txt` every move fed as air that the reading found material on.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

pub(crate) mod parts;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use camcraft_engine::run::StrategyDetail;
use camcraft_strategy::adaptive::AdaptiveReport;
use camcraft_strategy::score::{CUTS, Scorecard, WORKS};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::load::sense::{Sense, seconds_of};
use camcraft_toolpath::path::toolpath::MoveRole;
use camcraft_toolpath::threads::Threads;

use crate::files::fs::job_dir;
use crate::{LaidOut, load_models, models_of, read_job, run_setup_watched};

/// The held jobs that use adaptive clearing, by name and file from the
/// repository's root.
const HELD: [(&str, &str); 3] = [
    ("dish", "fixtures/jobs/dish.camcraft"),
    ("ops-3d", "fixtures/jobs/ops-3d.camcraft"),
    ("slotted", "fixtures/jobs/slotted.camcraft"),
];

/// One adaptive operation's row.
struct Row {
    job: String,
    op: String,
    report: AdaptiveReport,
    /// Passes, as the run counts them.
    passes: u64,
    /// The most the simulator read the tool's side take, on a move cutting
    /// at a level, in radians.
    read_arc: f64,
    /// Lifts, and of them those that could have stayed down (CC243).
    lifts: usize,
    needless: usize,
    /// Seconds fed through air, and fed in all, at the feeds asked.
    air_s: f64,
    feed_s: f64,
    /// Seconds the whole setup took to run, on the threads it was given.
    run_s: f64,
    /// Columns of the material the setup's check found cut into the part,
    /// and the checks that fail.
    gouged: u64,
    fails: usize,
    /// The notes of decision 0066 the checks gave it, by code.
    notes: String,
    /// What it removed, as the simulator found, in cubic millimetres.
    removed: f64,
    /// Its helix and ramp entries, and of them those that took less than
    /// the tool's own body sunk as deep (CC241).
    entry_reads: usize,
    starved: usize,
    /// The threads it was run on.
    threads: usize,
    /// Its scorecard (decision 0069), and how long working it out again took,
    /// in seconds.
    card: Option<Scorecard>,
    card_s: f64,
    /// How long working it out with the finer reading took, in seconds.
    fine_s: f64,
    /// Its program as posted: how long, in bytes, and how many feed words.
    program_bytes: usize,
    feed_words: usize,
    /// Its cutting moves fed faster than the feed set.
    raised_moves: usize,
    /// The arithmetic of decision 0070: its moves whose chip is over the
    /// bite set, and what holding them to it costs; its moves through air,
    /// and what the machine's fastest feed through them saves.
    over_bite: Arithmetic,
    through_air: Arithmetic,
    /// The moves fed as air (decision 0070): how many, the time they save on
    /// the machine against their feed as set, in seconds, and what the
    /// reading found of them, on the run's raster and on one finer.
    air: AirCheck,
}

/// What the reading found of the moves an operation fed as air.
#[derive(Debug, Clone, Default)]
struct AirCheck {
    /// The moves fed as air, found in the path.
    moves: usize,
    /// The time they save on the machine, in seconds: the path with them at
    /// the feed set, less as it is.
    saved: Option<f64>,
    /// Read on the run's raster and on the finer one: the cell, the moves
    /// that removed material, and those whose tool met material without
    /// removing any, with their time at the feed asked and the first's place.
    read: Vec<AirRead>,
    /// Of the moves fed as air followed by one at a lower feed, how many the
    /// machine's plan enters faster than that feed, and the most it slows
    /// over the air move's last tenth, in mm/min, at its fastest.
    late: usize,
    /// An air move into a slower one, as the plan has it: its feed, its
    /// speed at its middle and at its end, the next's feed, in mm/min.
    example: Option<[f64; 4]>,
}

/// What one reading found of the moves fed as air.
#[derive(Debug, Clone, Default)]
struct AirRead {
    cell: f64,
    removed: usize,
    removed_s: f64,
    touched: usize,
    touched_s: f64,
    first: Option<glam::DVec3>,
    /// Each move it found material on: its kind, from and to, what it
    /// removed in cubic millimetres and how deep the material it met stood.
    found: Vec<String>,
}

/// Some of an operation's moves, and the time a change of their feed makes:
/// how many, how long they take now, and how long once changed, in seconds,
/// at the feeds asked and, where there is one, on the machine.
#[derive(Debug, Clone, Copy, Default)]
struct Arithmetic {
    moves: usize,
    /// Of them, entries: ramps, helixes and plunges.
    entries: usize,
    now: (f64, Option<f64>),
    changed: (f64, Option<f64>),
    /// The whole path's time now and changed, on the machine.
    path: (Option<f64>, Option<f64>),
}

/// How a machine moves, from the file `CAMCRAFT_PROOF_MOTION` names, if it
/// names one.
fn proof_motion() -> Option<camcraft_job::Motion> {
    let file = std::env::var_os("CAMCRAFT_PROOF_MOTION")?;
    let text = std::fs::read_to_string(&file).unwrap();
    Some(toml::from_str(&text).unwrap())
}

/// Job `spec`'s first setup as the measurement asks: every adaptive
/// operation fed from the cut where `CAMCRAFT_PROOF_FEED_FROM_CUT` is set,
/// and its machine moving as `CAMCRAFT_PROOF_MOTION` says where it names a
/// file, the machine it names given that motion, or one named `proof` where
/// it names none.
fn as_measured(spec: &mut camcraft_job::Job) {
    use camcraft_job::StrategySpec;
    let from_cut = std::env::var_os("CAMCRAFT_PROOF_FEED_FROM_CUT").is_some();
    let fastest = std::env::var("CAMCRAFT_PROOF_FASTEST")
        .ok()
        .map(|v| v.parse::<f64>().unwrap());
    let motion = proof_motion();
    let setup = &mut spec.setups[0];
    for op in &mut setup.operations {
        if let StrategySpec::Adaptive { feed_from_cut, .. }
        | StrategySpec::Adaptive2d { feed_from_cut, .. } = &mut op.strategy
        {
            *feed_from_cut = from_cut;
        }
    }
    if let Some(motion) = motion {
        let name = spec.first_machine(0).unwrap_or("proof").to_string();
        crate::test_support::cut_on(spec, &name);
        let Some(machine) = spec.spec_mut(&name) else {
            return;
        };
        machine.motion = Some(motion);
        machine.fastest_feed = fastest.or(machine.fastest_feed);
    }
}

/// `path` with each move's feed `changed` says, where it says one: its time
/// at the feeds asked and on `motion` where there is one, in seconds.
fn timed_with(
    path: &camcraft_toolpath::path::toolpath::Toolpath,
    motion: Option<&camcraft_job::Motion>,
    changed: impl Fn(usize, &camcraft_toolpath::path::toolpath::Move) -> Option<f64>,
) -> (
    camcraft_toolpath::path::toolpath::Toolpath,
    f64,
    Option<f64>,
) {
    let mut out = camcraft_toolpath::path::toolpath::Toolpath::new();
    for (i, m) in path.moves().iter().enumerate() {
        let mut m = *m;
        if let Some(f) = changed(i, &m) {
            m.feed = Some(f);
        }
        out.push(m).unwrap();
    }
    let asked: f64 = seconds_of(&out, None).iter().sum();
    let machine = motion.map(|mo| camcraft_toolpath::path::motion::plan(&out, mo).seconds());
    (out, asked, machine)
}

/// The time moves `which` take in `path`, at the feeds asked and on
/// `motion`'s plan of it where there is one, in seconds.
fn time_of(
    path: &camcraft_toolpath::path::toolpath::Toolpath,
    motion: Option<&camcraft_job::Motion>,
    which: &[usize],
) -> (f64, Option<f64>) {
    let asked = seconds_of(path, None);
    let planned = motion.map(|mo| {
        let p = camcraft_toolpath::path::motion::plan(path, mo);
        seconds_of(path, Some(&p))
    });
    let sum = |s: &[f64]| {
        which
            .iter()
            .map(|&i| s.get(i).copied().unwrap_or(0.0))
            .sum()
    };
    (sum(&asked), planned.as_deref().map(sum))
}

/// The decision 0070 arithmetic for an operation's `path`, which met what
/// `met` says, against `target`, on `motion` where the setup has one: its
/// moves whose chip, at its most along it, is over the bite set by more than
/// a tenth, fed to hold it to the bite; and its feeding moves wholly through
/// air, fed at the machine's fastest along a level, the slower of its X and
/// Y.
fn arithmetic(
    path: &camcraft_toolpath::path::toolpath::Toolpath,
    met: &camcraft_toolpath::load::Engagement,
    target: &camcraft_strategy::score::Target,
    motion: Option<&camcraft_job::Motion>,
) -> (Arithmetic, Arithmetic) {
    use camcraft_strategy::score::AS_SET;
    let bite = Scorecard::bite_of(target);
    let moves = path.moves();
    let set = |m: &camcraft_toolpath::path::toolpath::Move| {
        m.feed.map(|f| {
            if m.role == MoveRole::Cut {
                f.min(target.feed)
            } else {
                f
            }
        })
    };
    // The most chip along each feeding move over the chip load its feed set
    // asks, and whether it is all in air.
    let most = |i: usize| -> f64 { met.leads(i).flatten().fold(0.0_f64, f64::max) };
    let entry = |m: &camcraft_toolpath::path::toolpath::Move| {
        matches!(m.role, MoveRole::Ramp | MoveRole::Plunge)
    };
    let over: Vec<usize> = (1..moves.len())
        .filter(|&i| moves[i].feed.is_some() && most(i) > bite * AS_SET[2])
        .collect();
    let air: Vec<usize> = (1..moves.len())
        .filter(|&i| {
            let e = met.met(i);
            moves[i].feed.is_some() && !e.engaged() && e.removed <= 0.0
        })
        .collect();
    let path_now = motion.map(|mo| camcraft_toolpath::path::motion::plan(path, mo).seconds());
    let held = |i: usize, m: &camcraft_toolpath::path::toolpath::Move| {
        over.binary_search(&i)
            .ok()
            .and_then(|_| set(m))
            .map(|f| f * bite / most(i))
            .filter(|&f| m.feed.is_some_and(|now| f < now))
    };
    let (slowed, ..) = timed_with(path, motion, held);
    let fastest = motion.map(|mo| mo.top_speed[0].min(mo.top_speed[1]));
    let fast = |i: usize, m: &camcraft_toolpath::path::toolpath::Move| {
        air.binary_search(&i)
            .ok()
            .and(fastest)
            .filter(|&f| m.feed.is_some_and(|now| f > now))
    };
    let (sped, ..) = timed_with(path, motion, fast);
    let of = |which: &[usize], changed: &camcraft_toolpath::path::toolpath::Toolpath| Arithmetic {
        moves: which.len(),
        entries: which.iter().filter(|&&i| entry(&moves[i])).count(),
        now: time_of(path, motion, which),
        changed: time_of(changed, motion, which),
        path: (
            path_now,
            motion.map(|mo| camcraft_toolpath::path::motion::plan(changed, mo).seconds()),
        ),
    };
    (of(&over, &slowed), of(&air, &sped))
}

/// The folder the proof parts and the table are written to.
fn out_dir() -> PathBuf {
    std::env::var_os("CAMCRAFT_PROOF_DIR").map_or_else(
        || std::env::temp_dir().join("camcraft-proof"),
        PathBuf::from,
    )
}

/// Whether job `name` is to be run.
fn wanted(name: &str) -> bool {
    std::env::var("CAMCRAFT_PROOF_ONLY")
        .map_or(true, |only| only.split(',').any(|n| n.trim() == name))
}

/// Job file `file`, its first setup run on every core as a job runs, what
/// its tools met read: a row for each adaptive operation in it.
fn rows_of(name: &str, file: &Path) -> Vec<Row> {
    let mut spec = read_job(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    as_measured(&mut spec);
    let dir = job_dir(file);
    let threads = match std::env::var("CAMCRAFT_PROOF_THREADS") {
        Ok(n) => Threads::new(n.parse().unwrap()).unwrap(),
        Err(_) => Threads::all().unwrap(),
    };
    let started = Instant::now();
    let loaded = threads.install(|| load_models(&spec, &dir, &[0])).unwrap();
    let models = models_of(&loaded);
    let control = Control::new(spec.setups[0].operations.len());
    control.read_chips();
    let ran = run_setup_watched(
        &spec,
        0,
        spec.first_machine(0),
        &models,
        &[],
        LaidOut::Nothing,
        &control,
        &threads,
        &mut |_| {},
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let run_s = started.elapsed().as_secs_f64();
    // The scorecards worked out again, timed: what they add to a run.
    let setup = &spec.setups[0];
    let worked = crate::checks::chips::Worked::all(
        &ran.result.operations,
        &ran.result.keyframes,
        crate::checks::timing::motion_of(&spec, ran.machine.as_deref()).map(|(_, m)| m),
        &crate::checks::chips::Stock::of(&spec, setup, &ran.result.places, &ran.result.stocks),
    );
    let carded = Instant::now();
    let plain = threads.install(|| {
        crate::checks::scorecard::cards(&spec, 0, &ran.result, &ran.prepared.part, &worked, false)
    });
    let card_s = carded.elapsed().as_secs_f64();
    assert_eq!(
        plain.len(),
        ran.cards.len(),
        "{name}: the scorecards the run made"
    );
    // And with what each tool met read again on the raster its load asks,
    // where the run's cell is coarser: the table's.
    let carded = Instant::now();
    let again = threads.install(|| {
        crate::checks::scorecard::cards(&spec, 0, &ran.result, &ran.prepared.part, &worked, true)
    });
    let fine_s = carded.elapsed().as_secs_f64();
    let mut rows = Vec::new();
    let fixtures = camcraft_toolpath::fixtures::Fixtures::of(&ran.prepared.fixtures);
    let numbered = ran.numbered(&spec, &spec.setups[0]);
    for (i, (op, op_spec)) in ran
        .result
        .operations
        .iter()
        .zip(&spec.setups[0].operations)
        .enumerate()
    {
        let StrategyDetail::Adaptive(report) = &op.detail else {
            continue;
        };
        let report = report.clone();
        // The notes of decision 0066 the checks gave it.
        let notes: Vec<&str> = ran
            .checks
            .groups
            .iter()
            .filter(|g| g.op == Some(i))
            .flat_map(|g| &g.findings)
            .map(|f| f.code)
            .filter(|c| matches!(*c, "CC247" | "CC248"))
            .collect();
        let lines: String = ran
            .checks
            .groups
            .iter()
            .filter(|g| g.op == Some(i))
            .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
            .filter(|(_, f)| matches!(f.code, "CC247" | "CC248"))
            .map(|(g, f)| f.line(g) + "\n")
            .collect();
        let _ = std::fs::write(
            out_dir().join(format!("{name}-{}.notes.txt", op.name)),
            lines,
        );
        let path = &op.path;
        dump_path(name, &op.name, path);
        // Its program as posted, for timing on a machine's own planner.
        let (mut program_bytes, mut feed_words) = (0, 0);
        if let Ok((profile, wcs)) = crate::setup_post(&spec, 0, ran.machine.as_deref(), &dir)
            && let Ok((text, _)) = crate::program(
                &numbered[i],
                wcs,
                &crate::posting::post::work_zero(&spec, &spec.setups[0], &ran),
                &profile,
                &op.name,
            )
        {
            program_bytes = text.len();
            feed_words = feed_words_in(&text);
            let _ = std::fs::write(out_dir().join(format!("{name}-{}.nc", op.name)), text);
        }
        // Its stocks, tool and load, for a raster of the program to read the
        // engagement by: a line a block, then the tool's radius and the load.
        let mut stock = String::new();
        for b in &ran.result.stocks {
            let _ = writeln!(
                stock,
                "block {} {} {} {} {}",
                b.min.x, b.min.y, b.max.x, b.max.y, b.max.z
            );
        }
        let _ = writeln!(
            stock,
            "tool {} {}",
            report.guards.target.max(0.0),
            op_spec.passes.stepover
        );
        let _ = std::fs::write(
            out_dir().join(format!("{name}-{}.stock.txt", op.name)),
            stock,
        );
        // The part as the setup has it, its triangles as single floats.
        let part = &ran.prepared.part;
        let mut stl = vec![0_u8; 80];
        stl.extend(u32::try_from(part.len()).unwrap_or(0).to_le_bytes());
        for k in 0..part.len() {
            stl.extend([0_u8; 12]);
            for v in part.triangle(k).unwrap_or_default() {
                for c in [v.x, v.y, v.z] {
                    #[allow(clippy::cast_possible_truncation)]
                    stl.extend((c as f32).to_le_bytes());
                }
            }
            stl.extend([0_u8; 2]);
        }
        let _ = std::fs::write(out_dir().join(format!("{name}-{}.part.stl", op.name)), stl);
        let seconds = seconds_of(path, None);
        let moves = path.moves();
        let feed_s: f64 = moves
            .iter()
            .zip(&seconds)
            .filter(|(m, _)| m.feed.is_some())
            .map(|(_, s)| *s)
            .sum();
        let (mut lifts, mut needless, mut air_s, mut read_arc) = (0, 0, 0.0, 0.0);
        let (mut entry_reads, mut starved) = (0, 0);
        if let Some(met) = op.engagement.as_deref() {
            let mut sense = Sense::of(
                path,
                met,
                &seconds,
                None,
                (&crate::checks::sense::asked(op_spec, op.spindle), None),
            );
            // A lift a fixture forced is not one that could have stayed
            // down, as CC243 and the app count them.
            if let Some(held) = crate::checks::sense::held_over(&spec, op_spec, op, &fixtures) {
                sense.kept_off(path, &seconds, |a, b| !held.clear(a, b));
            }
            lifts = sense.lifts.len();
            entry_reads = sense.entries.len();
            starved = sense.starved().count();
            needless = sense.needless().count();
            air_s = sense.air.iter().map(|(s, _)| s).sum();
            read_arc = (1..moves.len())
                .filter(|&i| {
                    moves[i].role == MoveRole::Cut
                        && (moves[i - 1].to.z - moves[i].to.z).abs() < 1e-9
                })
                .map(|i| f64::from(met.met(i).arc))
                .fold(0.0, f64::max);
        }
        let card = again.iter().find(|c| c.op == i);
        let raised_moves = card.map_or(0, |c| {
            moves
                .iter()
                .filter(|m| {
                    m.role == MoveRole::Cut
                        && m.feed
                            .is_some_and(|f| f > c.score.target.feed * (1.0 + 1e-9))
                })
                .count()
        });
        let motion =
            crate::checks::timing::motion_of(&spec, ran.machine.as_deref()).map(|(_, m)| m);
        let (over_bite, through_air) = match (op.engagement.as_deref(), card) {
            (Some(met), Some(c)) => arithmetic(path, met, &c.score.target, motion),
            _ => Default::default(),
        };
        let air = match (op.engagement.as_deref(), card) {
            (Some(met), Some(c)) => air_check(
                &spec,
                &ran.result,
                i,
                (met, &report),
                &c.score.target,
                motion,
            ),
            _ => AirCheck::default(),
        };
        rows.push(Row {
            job: name.to_string(),
            op: op.name.clone(),
            program_bytes,
            feed_words,
            raised_moves,
            over_bite,
            through_air,
            air,
            report,
            passes: op.passes,
            read_arc,
            lifts,
            needless,
            air_s,
            feed_s,
            run_s,
            gouged: ran.result.verify.gouged,
            fails: ran.checks.failures().count(),
            notes: notes.join(" "),
            removed: op.sim.removed_mm3,
            entry_reads,
            starved,
            threads: threads.count(),
            card: again.iter().find(|c| c.op == i).map(|c| {
                // Every figure of it, with where each most is, beside the table.
                let _ = std::fs::write(
                    out_dir().join(format!("{name}-{}.card.txt", op.name)),
                    format!("{:#?}", c.score),
                );
                // Each bite over the limit, by its moves: what made it.
                let mut over = String::from(
                    "first,last,over_limit
",
                );
                for (a, b, r) in &c.score.over {
                    let _ = writeln!(over, "{a},{b},{r:.4}");
                }
                let _ =
                    std::fs::write(out_dir().join(format!("{name}-{}.over.csv", op.name)), over);
                c.score.clone()
            }),
            card_s,
            fine_s,
        });
    }
    rows
}

/// Operation `op` of job `job`'s path, written beside the table as CSV, a
/// point a line, `x,y,z,role`, its arcs in chords, to draw it by; and move by
/// move with its feed.
fn dump_path(job: &str, op: &str, path: &camcraft_toolpath::path::toolpath::Toolpath) {
    let mut text = String::from("x,y,z,role\n");
    for (from, m) in path.steps() {
        let points: Vec<glam::DVec3> = match from {
            Some(from) => m.chords(from, 0.05),
            None => vec![m.to],
        };
        for p in points {
            let _ = writeln!(text, "{:.4},{:.4},{:.4},{:?}", p.x, p.y, p.z, m.role);
        }
    }
    let _ = std::fs::write(out_dir().join(format!("{job}-{op}.path.csv")), text);
    // And move by move, as the scorecard counts them.
    let mut moves = String::from(
        "i,x,y,z,role,arc,feed
",
    );
    for (i, m) in path.moves().iter().enumerate() {
        let arc = matches!(m.kind, camcraft_toolpath::path::toolpath::MoveKind::Arc(_));
        let feed = m.feed.map_or_else(String::new, |f| format!("{f:.1}"));
        let _ = writeln!(
            moves,
            "{i},{:.4},{:.4},{:.4},{:?},{arc},{feed}",
            m.to.x, m.to.y, m.to.z, m.role
        );
    }
    let _ = std::fs::write(out_dir().join(format!("{job}-{op}.moves.csv")), moves);
}

/// The least a link passed from the material, in millimetres past the
/// tool's edge, or `-` where no link stayed down.
fn least(d: f64) -> String {
    if d.is_finite() {
        format!("{d:.3}")
    } else {
        "-".into()
    }
}

/// `a` over `b`, nought where `b` is.
fn share(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { 0.0 }
}

/// Row `r`'s scorecard as the table's cells, `-` where it has none or a
/// measure was not made.
fn card_cells(r: &Row) -> Vec<String> {
    const CELLS: usize = 43;
    let Some(s) = &r.card else {
        return vec!["-".into(); CELLS];
    };
    let t = &s.target;
    let time = s.time();
    let pct = |a: f64, b: f64| format!("{:.1}", 100.0 * share(a, b));
    let dash = || "-".to_string();
    let skin = |f: fn(&camcraft_toolpath::load::skin::Skin) -> f64| {
        s.skin
            .as_ref()
            .map_or_else(dash, |k| format!("{:.2}", f(k)))
    };
    let efficiency = |on: bool| {
        s.efficiency(on)
            .map_or_else(dash, |e| format!("{:.1}", 100.0 * e))
    };
    let mut cells = vec![
        if s.limit_known() {
            s.within_limit().to_string()
        } else {
            "unknown".into()
        },
        format!("{:.3}", s.section_share()),
        format!(
            "{:.3}",
            share(s.section.map_or(0.0, |m| m.value), t.limit_section())
        ),
        s.over_limit.to_string(),
        s.arc
            .map_or_else(dash, |a| format!("{:.3}", share(a.value, t.arc))),
        s.arc
            .map_or_else(dash, |a| format!("{:.3}", share(a.value, t.limit))),
        format!("{:.4}", s.raster),
        s.complete().to_string(),
        skin(|k| k.least),
        skin(|k| k.median),
        skin(|k| k.most),
        s.skin
            .as_ref()
            .map_or_else(dash, |k| format!("{:.1}", 100.0 * k.over)),
        skin(|k| k.asked),
        skin(|k| k.excess),
        skin(|k| k.as_height),
        skin(|k| k.beyond),
        s.guards.is_empty().to_string(),
        efficiency(false),
        efficiency(true),
    ];
    cells.extend(WORKS.iter().zip(&s.work).map(|(_, w)| pct(w.seconds, time)));
    cells.extend([
        pct(s.air, time),
        pct(s.air_entries, time),
        pct(s.rapid, time),
    ]);
    cells.extend(CUTS.iter().zip(&s.cuts).map(|(_, c)| pct(c.seconds, time)));
    cells.extend(s.cuts.iter().take(2).map(|c| pct(c.removed, s.removed)));
    let all: f64 = s.chip.iter().sum();
    cells.extend(s.chip.iter().map(|v| pct(*v, all)));
    cells.push(format!("{:.2}", r.card_s));
    cells.push(format!("{:.2}", r.fine_s));
    // The most removed a minute over a stretch, against the set cut's, and
    // the moves fed slower for a cut wider than the load.
    cells.push(s.hardest.map_or_else(dash, |h| format!("{:.3}", h.value)));
    cells.push(r.report.slowed.moves.to_string());
    cells.push(
        r.report
            .slowed
            .least
            .map_or_else(dash, |(l, _)| format!("{:.1}", 100.0 * l)),
    );
    debug_assert_eq!(cells.len(), CELLS);
    cells
}

/// What the reading found of the moves operation `i` of `result`, job
/// `spec`'s first setup, fed as air (`report`'s), its tool having met what
/// `met` says on the run's raster, against `target`, on `motion` where the
/// machine it is generated for says how it moves: read again on a raster three times
/// finer than the run's too.
fn air_check(
    spec: &camcraft_job::Job,
    result: &camcraft_engine::run::SetupResult,
    i: usize,
    (met, report): (&camcraft_toolpath::load::Engagement, &AdaptiveReport),
    target: &camcraft_strategy::score::Target,
    motion: Option<&camcraft_job::Motion>,
) -> AirCheck {
    let path = &result.operations[i].path;
    let moves = path.moves();
    // Fed faster than set, and from and to where the report says: a way
    // across the same two corners as one fed as air is not one unless it too
    // is faster.
    let airs: Vec<usize> = (1..moves.len())
        .filter(|&k| {
            moves[k]
                .feed
                .is_some_and(|f| f > target.feed * (1.0 + 1e-9))
        })
        .filter(|&k| {
            report
                .air_moves
                .iter()
                .any(|m| m[0].distance(moves[k - 1].to) < 1e-9 && m[1].distance(moves[k].to) < 1e-9)
        })
        .collect();
    let mut out = AirCheck {
        moves: airs.len(),
        ..AirCheck::default()
    };
    if airs.is_empty() {
        return out;
    }
    let asked = seconds_of(path, None);
    let read = |r: &camcraft_toolpath::load::Engagement, cell: f64| {
        let mut a = AirRead {
            cell,
            ..AirRead::default()
        };
        for &k in &airs {
            let e = r.met(k);
            let s = asked.get(k).copied().unwrap_or(0.0);
            if e.removed > 0.0 {
                a.removed += 1;
                a.removed_s += s;
                a.first = a.first.or(Some(moves[k].to));
            } else if e.engaged() {
                a.touched += 1;
                a.touched_s += s;
                a.first = a.first.or(Some(moves[k].to));
            } else {
                continue;
            }
            a.found.push(format!(
                "{:?} {:.3?} -> {:.3?}, removed {:.4} mm³, stock {:.3} mm deep",
                moves[k].role,
                moves[k - 1].to.to_array(),
                moves[k].to.to_array(),
                e.removed,
                e.depth
            ));
        }
        a
    };
    let pitch = result.keyframes.get(i).map_or(f64::NAN, |k| k.pitch());
    out.read.push(read(met, pitch));
    if let Ok(Some((fine, cell))) =
        camcraft_engine::run::read_finely(spec, 0, result, i, pitch / 3.0)
    {
        out.read.push(read(&fine, cell));
    }
    if let Some(mo) = motion {
        let (_, _, set) = timed_with(path, Some(mo), |k, _| {
            airs.binary_search(&k).ok().map(|_| target.feed)
        });
        let plan = camcraft_toolpath::path::motion::plan(path, mo);
        out.saved = set.map(|s| s - plan.seconds());
        for &k in &airs {
            let (Some(f), Some(next)) = (moves[k].feed, moves.get(k + 1).and_then(|m| m.feed))
            else {
                continue;
            };
            if next >= f {
                continue;
            }
            let end = plan.speed_at(k, 1.0).unwrap_or(0.0);
            if end > next * (1.0 + 1e-6) {
                out.late += 1;
            }
            if out.example.is_none() && moves[k].length(moves[k - 1].to) > 5.0 {
                out.example = Some([f, plan.speed_at(k, 0.5).unwrap_or(0.0), end, next]);
            }
        }
    }
    out
}

/// How many feed words `program` has: an `F` and a number, outside its
/// comments.
fn feed_words_in(program: &str) -> usize {
    program
        .lines()
        .map(|line| {
            let line = line.split(';').next().unwrap_or("");
            let mut words = 0;
            let mut depth = 0;
            let mut chars = line.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    '(' => depth += 1,
                    ')' => depth = (depth - 1).max(0),
                    'F' | 'f' if depth == 0 => {
                        words += usize::from(
                            chars
                                .peek()
                                .is_some_and(|n| n.is_ascii_digit() || *n == '.'),
                        );
                    }
                    _ => {}
                }
            }
            words
        })
        .sum()
}

/// Decision 0070's table, one row a job, as Markdown, and as CSV: the
/// efficiency at the feeds asked and on the machine, the times, the program,
/// what the feed from the cut did, the chip against the chip load set and
/// against the bite, the first requirement, and the arithmetic of the moves
/// over the bite and through air.
fn feed_table(rows: &[Row]) -> (String, String) {
    let head = [
        "job",
        "efficiency_%",
        "efficiency_machine_%",
        "asked_s",
        "machine_s",
        "program_bytes",
        "feed_words",
        "raised_moves",
        "fed_raised",
        "fed_at_load",
        "fed_air",
        "fed_unread",
        "fed_capped",
        "fed_most",
        "chip_under_half_%",
        "chip_to_nine_tenths_%",
        "chip_as_asked_%",
        "chip_over_%",
        "bite_under_half_%",
        "bite_to_nine_tenths_%",
        "bite_as_set_%",
        "bite_over_%",
        "raised_%t",
        "raised_as_set_%",
        "raised_over_s",
        "within_limit",
        "cuts_over_limit",
        "section/target",
        "over_moves",
        "over_entries",
        "over_machine_s",
        "over_cost_asked_s",
        "over_cost_machine_s",
        "air_moves",
        "air_entries",
        "air_machine_s",
        "air_save_asked_s",
        "air_save_machine_s",
        "fed_air_length_mm",
        "fed_air_unvouched",
        "air_fed_found",
        "air_fed_saved_machine_s",
        "air_cell_mm",
        "air_removed",
        "air_touched",
        "air_fine_cell_mm",
        "air_fine_removed",
        "air_fine_touched",
        "air_late",
    ];
    let mut md = String::new();
    let mut csv = String::new();
    let _ = writeln!(md, "| {} |", head.join(" | "));
    let _ = writeln!(md, "|{}", "---|".repeat(head.len()));
    let _ = writeln!(csv, "{}", head.join(","));
    let opt = |v: Option<f64>| v.map_or_else(|| "-".to_string(), |v| format!("{v:.1}"));
    for r in rows {
        let Some(s) = &r.card else { continue };
        let pct = |a: f64, b: f64| format!("{:.1}", 100.0 * share(a, b));
        let bands = |b: &[f64]| {
            let all: f64 = b.iter().sum();
            b.iter().map(move |v| pct(*v, all)).collect::<Vec<_>>()
        };
        let efficiency = |on: bool| opt(s.efficiency(on).map(|e| 100.0 * e));
        let fed = r.report.fed.unwrap_or_default();
        let raised: f64 = s.raised.iter().sum();
        let bite: f64 = s.bite.iter().sum();
        let (o, a) = (&r.over_bite, &r.through_air);
        let less = |x: Option<f64>, y: Option<f64>| x.zip(y).map(|(x, y)| x - y);
        let mut cells = vec![
            r.job.clone(),
            efficiency(false),
            efficiency(true),
            format!("{:.1}", s.seconds),
            opt(s.machine),
            r.program_bytes.to_string(),
            r.feed_words.to_string(),
            r.raised_moves.to_string(),
            fed.raised.to_string(),
            fed.at_load.to_string(),
            fed.air.to_string(),
            fed.unread.to_string(),
            fed.capped.to_string(),
            format!("{:.3}", fed.most),
        ];
        cells.extend(bands(&s.chip));
        cells.extend(bands(&s.bite));
        cells.extend([
            pct(raised, bite),
            pct(s.raised[2], raised),
            format!("{:.3}", s.raised[3]),
            if s.limit_known() {
                s.within_limit().to_string()
            } else {
                "unknown".into()
            },
            s.over_limit.to_string(),
            format!("{:.3}", s.section_share()),
            o.moves.to_string(),
            o.entries.to_string(),
            opt(o.now.1),
            format!("{:.1}", o.changed.0 - o.now.0),
            opt(less(o.path.1, o.path.0)),
            a.moves.to_string(),
            a.entries.to_string(),
            opt(a.now.1),
            format!("{:.1}", a.now.0 - a.changed.0),
            opt(less(a.path.0, a.path.1)),
            format!("{:.1}", fed.air_length),
            fed.air_unvouched.to_string(),
            r.air.moves.to_string(),
            opt(r.air.saved),
        ]);
        for k in 0..2 {
            match r.air.read.get(k) {
                Some(x) => cells.extend([
                    format!("{:.4}", x.cell),
                    x.removed.to_string(),
                    x.touched.to_string(),
                ]),
                None => cells.extend(["-".to_string(), "-".into(), "-".into()]),
            }
        }
        cells.push(r.air.late.to_string());
        debug_assert_eq!(cells.len(), head.len());
        let _ = writeln!(md, "| {} |", cells.join(" | "));
        let _ = writeln!(csv, "{}", cells.join(","));
    }
    (md, csv)
}

/// The table, one row a job, as Markdown, and as CSV.
fn tables(rows: &[Row]) -> (String, String) {
    let mut md = String::new();
    let mut csv = String::new();
    let names: Vec<&str> = rows
        .first()
        .map(|r| r.report.guards.counts().map(|(g, _)| g.name()).collect())
        .unwrap_or_default();
    let head = [
        "job",
        "op",
        "passes",
        "stayed_down",
        "entries",
        "overloads",
        "no_room",
        "left_mm2",
        "left_mm3",
        "most/target",
        "most/limit",
        "read/target",
        "short_removed_mm2",
        "lifts",
        "could_stay",
        "air_s",
        "feed_s",
        "run_s",
        "gouged",
        "fails",
        "link_least",
        "link_least_between",
        "closest_levels",
        "removed_mm3",
        "entry_reads",
        "starved",
        "slot_crossing",
        "notes",
        "threads",
        // The scorecard (decision 0069).
        "within_limit",
        "section/target",
        "section/limit",
        "cuts_over_limit",
        "arc/target",
        "arc/limit",
        "raster_mm",
        "complete",
        "skin_least",
        "skin_median",
        "skin_most",
        "skin_over_%",
        "skin_asked",
        "skin_excess",
        "skin_as_height",
        "skin_beyond_mm2",
        "no_guard",
        "efficiency_%",
        "efficiency_machine_%",
        "at_target_%",
        "partial_%",
        "light_%",
        "air_%",
        "air_entries_%",
        "rapid_%",
        "full_width_%t",
        "full_depth_%t",
        "half_depth_%t",
        "quarter_depth_%t",
        "shallow_%t",
        "entries_%t",
        "links_%t",
        "full_width_%m",
        "full_depth_%m",
        "chip_under_half_%",
        "chip_to_nine_tenths_%",
        "chip_as_asked_%",
        "chip_over_%",
        "card_s",
        "fine_s",
        "hardest/target",
        "slowed_moves",
        "slowed_least_%",
    ];
    let _ = writeln!(md, "| {} |", head.join(" | "));
    let _ = writeln!(md, "|{}", "---|".repeat(head.len()));
    let _ = writeln!(csv, "{},{}", head.join(","), names.join(","));
    for r in rows {
        let g = &r.report.guards;
        let cells = [
            r.job.clone(),
            r.op.clone(),
            r.passes.to_string(),
            r.report.stayed_down.to_string(),
            r.report.entries.to_string(),
            r.report.overloads.to_string(),
            r.report.no_room.to_string(),
            format!("{:.1}", r.report.left_mm2),
            format!("{:.1}", r.report.left_mm3),
            format!("{:.3}", share(g.largest, g.target)),
            format!("{:.3}", share(g.largest, g.limit)),
            format!("{:.3}", share(r.read_arc, g.target)),
            format!("{:.1}", g.short_removed),
            r.lifts.to_string(),
            r.needless.to_string(),
            format!("{:.1}", r.air_s),
            format!("{:.1}", r.feed_s),
            format!("{:.1}", r.run_s),
            r.gouged.to_string(),
            r.fails.to_string(),
            least(g.link_least),
            least(g.link_least_between),
            least(r.report.closest_levels.unwrap_or(f64::INFINITY)),
            format!("{:.0}", r.removed),
            r.entry_reads.to_string(),
            r.starved.to_string(),
            format!("{:.1}", g.slot_crossing),
            r.notes.clone(),
            r.threads.to_string(),
        ]
        .into_iter()
        .chain(card_cells(r))
        .collect::<Vec<_>>();
        let _ = writeln!(md, "| {} |", cells.join(" | "));
        let counts: Vec<String> = g.counts().map(|(_, n)| n.to_string()).collect();
        let _ = writeln!(csv, "{},{}", cells.join(","), counts.join(","));
    }
    // The counters, one row a job.
    let _ = writeln!(md);
    let _ = writeln!(md, "| job | {} |", names.join(" | "));
    let _ = writeln!(md, "|{}", "---|".repeat(names.len() + 1));
    for r in rows {
        let counts: Vec<String> = r
            .report
            .guards
            .counts()
            .map(|(_, n)| n.to_string())
            .collect();
        let _ = writeln!(md, "| {} | {} |", r.job, counts.join(" | "));
    }
    (md, csv)
}

/// The baseline: every proof part and every held job that uses adaptive
/// clearing run, and the table printed and written. Slow, and a figure
/// rather than a test: it holds only that each ran and verified.
#[test]
#[ignore = "slow: the measurement of decision 0066, run by hand"]
fn baseline() {
    let out = out_dir();
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for proof in parts::all() {
        std::fs::write(out.join(format!("{}.stl", proof.name)), proof.mesh.stl()).unwrap();
        let file = out.join(format!("{}.camcraft", proof.name));
        std::fs::write(&file, &proof.job).unwrap();
        if wanted(proof.name) {
            eprintln!("{}: {}", proof.name, proof.provokes);
            rows.extend(rows_of(proof.name, &file));
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (name, file) in HELD {
        if wanted(name) {
            eprintln!("{name}: the held job {file}");
            rows.extend(rows_of(name, &root.join(file)));
        }
    }
    // Jobs from outside the repository, `name=path` split by `;`: run and
    // tabled, and nothing of them kept here.
    for extra in std::env::var("CAMCRAFT_PROOF_EXTRA")
        .unwrap_or_default()
        .split(';')
        .filter(|e| !e.trim().is_empty())
    {
        let (name, file) = extra.split_once('=').unwrap();
        eprintln!("{name}: a job from outside the repository");
        rows.extend(rows_of(name.trim(), Path::new(file.trim())));
    }
    let (md, csv) = tables(&rows);
    std::fs::write(out.join("baseline.md"), &md).unwrap();
    std::fs::write(out.join("baseline.csv"), &csv).unwrap();
    let (feed_md, feed_csv) = feed_table(&rows);
    std::fs::write(out.join("feed.md"), &feed_md).unwrap();
    std::fs::write(out.join("feed.csv"), &feed_csv).unwrap();
    // Every reading of the moves fed as air, and what it found on them.
    let mut air = String::new();
    for r in &rows {
        let _ = writeln!(
            air,
            "{}: {} move(s) fed as air, saving {:?} s; entering a slower move faster than its feed: {}; \
             one into a slower move (feed, at its middle, at its end, the next's feed): {:?}",
            r.job, r.air.moves, r.air.saved, r.air.late, r.air.example
        );
        for x in &r.air.read {
            let _ = writeln!(
                air,
                "  on {:.4} mm: removed stock {} ({:.3} s), met stock and removed none {} \
                 ({:.3} s), the first at {:?}",
                x.cell, x.removed, x.removed_s, x.touched, x.touched_s, x.first
            );
            for line in &x.found {
                let _ = writeln!(air, "    {line}");
            }
        }
    }
    std::fs::write(out.join("air.txt"), &air).unwrap();
    println!("{md}");
    println!("written to {}", out.display());
    assert!(!rows.is_empty(), "no adaptive operation ran");
}
