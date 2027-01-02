//! What the app shows is what the machine runs.
//!
//! These drive the real binary. The app runs a setup through
//! `camcraft_session::run_setup` and draws what comes back; the G-code must come
//! from that same path. So the check is direct: parse every program back into
//! positions and compare them with the paths `run_setup` produces, move for move. A
//! second, approximate path for the picture is exactly the defect this guards
//! against -- a bug could live in only the one nobody looks at.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use std::path::{Path, PathBuf};

use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_session::{load_models, models_of, read_job, run_setup};
use camcraft_toolpath::path::toolpath::{Arc, MoveKind, MoveRole, Toolpath};
use common::scratch;

const JOB: &str = r#"
version = 1
tolerance = 0.1

[tools.rough]
kind = "flat"
diameter = 4.0
rpm = 16000

[tools.finish]
kind = "ball"
diameter = 3.0

[[model]]
name = "dome"
path = "dome.stl"
units = "mm"

[[stock]]
name = "block"
kind = "around-models"
margin = [1.0, 1.0, 2.0]

[[setup]]
name = "top"
models = ["dome"]
# Held from below (decision 0123): the roughing cuts the dome free of the block, so CC121
# notes the hold rather than fails.
held_from_below = true
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough"
passes = { stepdown = 2.0, stepover = 2.0, feed = 1800.0, stock_to_leave = { radial = 0.4, axial = 0.4 } }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "finish"
passes = { stepover = 1.2, feed = 2000.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }
"#;

/// Write a mesh as binary STL: an 80-byte header, a count, then 50 bytes a facet.
fn write_stl(mesh: &TriMesh, path: &Path) {
    let mut bytes = vec![0u8; 80];
    bytes.extend(u32::try_from(mesh.len()).unwrap().to_le_bytes());
    for i in 0..mesh.len() {
        let t = mesh.triangle(i).unwrap();
        bytes.extend([0u8; 12]); // normal; readers recompute it
        for v in t {
            for c in [v.x, v.y, v.z] {
                #[allow(clippy::cast_possible_truncation)]
                bytes.extend((c as f32).to_le_bytes());
            }
        }
        bytes.extend([0u8; 2]);
    }
    std::fs::write(path, bytes).unwrap();
}

/// Two jobs in one folder whose programs are named alike, as two new jobs'
/// are: the second to post is refused, naming the file, and the first job's
/// program is left as it wrote it; `--replace` writes over it, and the first
/// job then says its program is not the one it wrote, on the log and in its
/// report.
#[test]
fn post_refuses_to_write_over_another_jobs_program() {
    let dir = scratch("post_refuses_to_write_over_another_jobs_program");
    dome(&dir);
    let one_program = |feed: &str| {
        JOB.replace("version = 1\n", "version = 2\n")
            .replace("feed = 2000.0", feed)
            + r#"
[[output]]
name = "masso"
files = "per-setup"

[[output.setup]]
name = "top"
"#
    };
    let (first, second) = (dir.join("first.camcraft"), dir.join("second.camcraft"));
    std::fs::write(&first, one_program("feed = 2000.0")).unwrap();
    std::fs::write(&second, one_program("feed = 1500.0")).unwrap();
    let (first, second) = (first.to_str().unwrap(), second.to_str().unwrap());
    let program = dir.join("top.nc");

    camcraft(&["job", first, "--post"]);
    let firsts = std::fs::read_to_string(&program).unwrap();

    // The second job wants the same file: refused, and nothing is touched.
    let refused = common::camcraft(&["job", second, "--post"]);
    assert_eq!(refused.status.code(), Some(1));
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(
        said.contains("top.nc")
            && said.contains("no record of writing")
            && said.contains("--replace"),
        "{said}"
    );
    assert_eq!(std::fs::read_to_string(&program).unwrap(), firsts);
    assert!(
        read_job(Path::new(second)).unwrap().machines[0].programs[0]
            .posted
            .is_none(),
        "nothing recorded where nothing was written"
    );
    // The first job is still current, and says nothing of its file.
    let report = |job: &str| -> serde_json::Value {
        let out = camcraft(&["job", job, "--json"]);
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let was = report(first);
    assert_eq!(was["programs"][0]["standing"], "current");
    assert_eq!(was["programs"][0]["not_as_posted"], serde_json::json!([]));

    // On the person's word, it is replaced: the second job's, recorded.
    camcraft(&["job", second, "--post", "--replace"]);
    let seconds = std::fs::read_to_string(&program).unwrap();
    assert_ne!(seconds, firsts, "the second job's program, at its own feed");
    assert_eq!(report(second)["programs"][0]["standing"], "current");

    // The first job, unchanged, no longer says its program is current.
    let out = camcraft(&["job", first, "--json"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("top.nc") && said.contains("masso"), "{said}");
    let now: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(now["programs"][0]["standing"], "not-as-posted");
    assert_eq!(
        now["programs"][0]["not_as_posted"],
        serde_json::json!([{ "path": "top.nc", "state": "changed" }])
    );
    // Posting it again is asked about too: the file is no longer its own.
    let refused = common::camcraft(&["job", first, "--post"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("has changed since this job wrote it")
    );
    assert_eq!(std::fs::read_to_string(&program).unwrap(), seconds);
}

fn dome(dir: &Path) -> PathBuf {
    let path = dir.join("dome.stl");
    write_stl(&synthetic::uv_sphere(6.0, 40, 56), &path);
    path
}

fn camcraft(args: &[&str]) -> std::process::Output {
    let out = common::camcraft(args);
    // 0 is clean and 2 is warnings worth reading; either way output was written.
    // 1 is a refusal, which these jobs must not provoke.
    assert!(
        matches!(out.status.code(), Some(0 | 2)),
        "camcraft {args:?} exited {:?}:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

/// Position as the post writes it: three decimals, and -0 is 0.
fn at(p: glam::DVec3) -> [f64; 3] {
    [p.x, p.y, p.z].map(|x| format!("{x:.3}").parse::<f64>().unwrap() + 0.0)
}

/// Every motion in a Masso program: `(rapid, position)` per block that moves.
///
/// The machine's own moves, up and home (`G28`, `G53`), are not the path's; nor
/// is a block that leaves the position partly unknown, as the first move goes
/// across before it goes down, so the path's first move is where both have gone.
fn motions(program: &str) -> Vec<(bool, [f64; 3])> {
    let mut rapid = true;
    let mut pos = [f64::NAN; 3];
    let mut out = Vec::new();
    for line in program.lines() {
        let line = line.trim();
        if line.starts_with('(') || line.contains("G28") || line.contains("G53") {
            continue;
        }
        let mut moved = false;
        for word in line.split_whitespace() {
            let (letter, value) = word.split_at(1);
            match letter {
                "G" if value == "0" => rapid = true,
                "G" if matches!(value, "1" | "2" | "3") => rapid = false,
                "X" | "Y" | "Z" => {
                    let axis = usize::from(letter.as_bytes()[0] - b'X');
                    pos[axis] = value.parse::<f64>().unwrap() + 0.0;
                    moved = true;
                }
                _ => {}
            }
        }
        if moved && pos.iter().all(|v| v.is_finite()) {
            out.push((rapid, pos));
        }
    }
    out
}

/// The path as the post will have written it: rounded, and without the moves that
/// round to where the tool already is, which the renderer rightly drops. An arc
/// is written a half turn at a time, and a piece shorter than 0.25 mm across as
/// straight moves along it, as the renderer writes them.
fn expected(path: &Toolpath) -> Vec<(bool, [f64; 3])> {
    let mut out: Vec<(bool, [f64; 3])> = Vec::new();
    let mut push = |rapid: bool, p: glam::DVec3| {
        let p = at(p);
        if !out.last().is_some_and(|(_, q)| *q == p) {
            out.push((rapid, p));
        }
    };
    let mut from = None;
    for m in path.moves() {
        match (m.kind, from) {
            (MoveKind::Arc(a), Some(start)) => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let n = (a.sweep.abs() / std::f64::consts::PI - 1e-9)
                    .ceil()
                    .max(1.0) as u32;
                let mut at = start;
                for i in 1..=n {
                    let end = if i == n {
                        m.to
                    } else {
                        a.point_at(start, m.to, f64::from(i) / f64::from(n))
                    };
                    let piece = Arc {
                        sweep: a.sweep / f64::from(n),
                        ..a
                    };
                    let across = (end - at) - a.axis * (end - at).dot(a.axis);
                    if across.length() < 0.25 {
                        for p in piece.chords(at, end, 0.002) {
                            push(false, p);
                        }
                    } else {
                        push(false, end);
                    }
                    at = end;
                }
            }
            _ => push(m.role == MoveRole::Rapid, m.to),
        }
        from = Some(m.to);
    }
    out
}

/// Setup 0 of the job at `path`, run in-process exactly as the app runs it.
fn run_in_process(path: &Path) -> Vec<(String, Toolpath)> {
    let job = read_job(path).unwrap();
    let loaded = load_models(&job, path.parent().unwrap(), &[0]).unwrap();
    run_setup(&job, 0, &models_of(&loaded))
        .unwrap()
        .result
        .operations
        .into_iter()
        .map(|o| (o.name, (*o.path).clone()))
        .collect()
}

fn assert_same(name: &str, program: &Path, want: &[(bool, [f64; 3])]) {
    let got = motions(&std::fs::read_to_string(program).unwrap());
    assert!(want.len() > 50, "{name}: suspiciously short path");
    assert_eq!(
        got.len(),
        want.len(),
        "{name}: program has {} motions, the run has {}",
        got.len(),
        want.len()
    );
    for (k, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g, w, "{name}: motion {k} differs");
    }
}

#[test]
fn every_program_is_the_path_the_app_shows() {
    let dir = scratch("every_program_is_the_path_the_app_shows");
    dome(&dir);
    let job = dir.join("job.camcraft");
    std::fs::write(&job, JOB).unwrap();
    let programs = dir.join("out");

    camcraft(&[
        "job",
        job.to_str().unwrap(),
        "--profile",
        "masso",
        "--out",
        programs.to_str().unwrap(),
    ]);

    let ops = run_in_process(&job);
    let names: Vec<&str> = ops.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["rough", "finish"], "every operation, in order");
    for (i, (name, path)) in ops.iter().enumerate() {
        let file = programs.join(format!("top-{:02}-{name}.nc", i + 1));
        assert_same(name, &file, &expected(path));
    }
}

/// `post` with `flags` writes the same path as a job file with the same
/// operation, whose tool and strategy lines are `tool` and `strategy`.
fn post_matches_job(test: &str, flags: &[&str], tool: &str, strategy: &str) {
    let dir = scratch(test);
    let model = dome(&dir);
    let written = dir.join("flags.nc");
    let mut args = vec![
        "post",
        model.to_str().unwrap(),
        "--units",
        "mm",
        "--diameter",
        "3",
        "--stepover",
        "1.2",
        "--tolerance",
        "0.1",
        "--clearance",
        "5",
        "--feed",
        "2000",
        "--tool-number",
        "1",
        "--out",
        written.to_str().unwrap(),
    ];
    args.extend_from_slice(flags);
    camcraft(&args);

    // The same operation, written out as a job file.
    let job = dir.join("job.camcraft");
    std::fs::write(
        &job,
        format!(
            r#"
version = 1
tolerance = 0.1
[tools.cutter]
{tool}
diameter = 3.0
[[model]]
name = "dome"
path = "dome.stl"
units = "mm"
[[stock]]
name = "block"
kind = "around-models"
[[setup]]
name = "finish"
models = ["dome"]
stocks = ["block"]
[[setup.operation]]
name = "finish"
{strategy}
tool = "cutter"
heights = {{ clearance = {{ ref = "model-top", offset = 5.0 }} }}
linking = {{ retract_feed = 2000.0, plunge_feed = 500.0 }}
"#
        ),
    )
    .unwrap();
    let out = dir.join("out");
    camcraft(&["job", job.to_str().unwrap(), "--out", out.to_str().unwrap()]);

    let from_job = motions(&std::fs::read_to_string(out.join("finish-01-finish.nc")).unwrap());
    assert!(from_job.len() > 50);
    assert_same("post", &written, &from_job);
}

/// `post` is a one-operation job, not a separate engine path.
#[test]
fn post_is_the_same_path_as_the_equivalent_job() {
    post_matches_job(
        "post_is_the_same_path_as_the_equivalent_job",
        &["--tool", "ball"],
        r#"kind = "ball""#,
        "strategy = \"parallel\"\npasses = { stepover = 1.2, feed = 2000.0 }",
    );
}

/// `post` finishes with any finishing strategy, named as a job names it, with a
/// bullnose, and in levels a stepdown apart where the strategy has them.
#[test]
fn post_takes_any_finishing_strategy() {
    post_matches_job(
        "post_takes_any_finishing_strategy",
        &[
            "--strategy",
            "contour",
            "--tool",
            "bullnose",
            "--corner",
            "0.5",
            "--stepdown",
            "2",
        ],
        "kind = \"bullnose\"\ncorner = 0.5",
        "strategy = \"contour\"\npasses = { stepover = 1.2, stepdown = 2.0, feed = 2000.0 }",
    );
}

/// Without `--out`, a job is run and checked, and nothing is written.
#[test]
fn a_job_without_out_writes_nothing() {
    let dir = scratch("a_job_without_out_writes_nothing");
    dome(&dir);
    let job = dir.join("job.camcraft");
    std::fs::write(&job, JOB).unwrap();
    let out = camcraft(&["job", job.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("checks passed"), "{err}");
    let written: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n != "job.camcraft" && n != "dome.stl")
        })
        .collect();
    assert!(written.is_empty(), "wrote: {written:?}");
}

/// A job's models are found beside it, and an STL among them must say its units.
#[test]
fn a_job_names_its_own_models() {
    let dir = scratch("a_job_names_its_own_models");
    dome(&dir);
    let job = dir.join("job.camcraft");
    std::fs::write(&job, JOB.replace("units = \"mm\"\n", "")).unwrap();
    // Refused, so not through `camcraft`, which insists on success.
    let out = common::camcraft(&["job", job.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("model 'dome'") && err.contains("units"),
        "{err}"
    );

    std::fs::write(&job, JOB.replace("dome.stl", "elsewhere/dome.stl")).unwrap();
    let out = common::camcraft(&["job", job.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("elsewhere/dome.stl"), "{err}");
}

/// [`JOB`] in format 2, with two NC programs: `near`, posted for Masso into
/// `nc`, a program for each operation; and `far`, posted for GRBL into
/// `far`, one program of the finish alone, at G55.
fn two_outputs() -> String {
    JOB.replace("version = 1\n", "version = 2\n")
        + r#"
[[output]]
name = "near"
folder = "nc"

[[output.setup]]
name = "top"

[[output]]
name = "far"
post = "grbl"
folder = "far"
files = "per-setup"

[[output.setup]]
name = "top"
wcs = 55
operations = ["finish"]
"#
}

/// The names of the files in `dir`, sorted.
fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// `--post` writes each NC program into its own folder, as it says, and
/// records in the job file what it wrote; `--machine` keeps to one; `--out`
/// writes them all into one folder and records nothing; and the two are not
/// given together.
#[test]
fn post_writes_each_nc_program_into_its_folder_and_records_it() {
    let dir = scratch("post_writes_each_nc_program_into_its_folder_and_records_it");
    dome(&dir);
    let job = dir.join("job.camcraft");
    std::fs::write(&job, two_outputs()).unwrap();
    let path = job.to_str().unwrap();

    camcraft(&["job", path, "--post", "--machine", "grbl"]);
    assert!(!dir.join("nc").exists(), "--machine keeps to one");
    let grbl = camcraft_session::load_profile("grbl", None)
        .unwrap()
        .extension;
    assert_eq!(files_in(&dir.join("far")), [format!("top.{grbl}")]);
    let far = std::fs::read_to_string(dir.join("far").join(format!("top.{grbl}"))).unwrap();
    assert!(far.contains("G55") && far.contains("(finish - ") && !far.contains("(rough - "));
    let read = read_job(&job).unwrap();
    assert!(read.machine("grbl").unwrap().programs[0].posted.is_some());
    assert!(read.machine("masso").unwrap().programs[0].posted.is_none());

    camcraft(&["job", path, "--post"]);
    assert_eq!(
        files_in(&dir.join("nc")),
        ["top-01-rough.nc", "top-02-finish.nc"]
    );
    let ops = run_in_process(&job);
    for (i, (name, path)) in ops.iter().enumerate() {
        assert_same(
            name,
            &dir.join("nc").join(format!("top-{:02}-{name}.nc", i + 1)),
            &expected(path),
        );
    }
    // What is recorded is each setup's fingerprint as the job has it now.
    let read = read_job(&job).unwrap();
    for of in read.programs() {
        assert_eq!(
            of.program.posted.as_deref(),
            Some(
                camcraft_session::posting::fingerprint::fingerprint(&read, of, &dir)
                    .unwrap()
                    .as_str()
            ),
            "{}",
            of.machine.name
        );
    }

    // Into one folder instead: the same files, and nothing recorded.
    let before = std::fs::read_to_string(&job).unwrap();
    let out = dir.join("out");
    camcraft(&["job", path, "--out", out.to_str().unwrap()]);
    assert_eq!(
        files_in(&out),
        [
            "top-01-rough.nc".to_string(),
            "top-02-finish.nc".to_string(),
            format!("top.{grbl}")
        ]
    );
    assert_eq!(std::fs::read_to_string(&job).unwrap(), before);

    let both = common::camcraft(&["job", path, "--post", "--out", out.to_str().unwrap()]);
    assert_eq!(both.status.code(), Some(2), "clap refuses the two together");
    let none = common::camcraft(&["job", path, "--post", "--machine", "nowhere"]);
    assert_eq!(none.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&none.stderr).contains("no machine called 'nowhere'"));
}

/// A setup chosen that no machine cuts has no program of its own, and where it
/// fails its checks no program of the others is written: the command says a
/// check failed and ends 1, as it does for one a machine cuts. Left out of
/// the setups chosen, or with `--force`, they are written.
#[test]
fn a_failing_setup_no_machine_cuts_stops_the_posting() {
    let dir = scratch("a_failing_setup_no_machine_cuts_stops_the_posting");
    dome(&dir);
    let job = dir.join("job.camcraft");
    // Not held from below: its roughing cuts the dome loose, which fails.
    let loose = r#"
[[setup]]
name = "loose"
models = ["dome"]
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough"
passes = { stepdown = 2.0, stepover = 2.0, feed = 1800.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }
"#;
    std::fs::write(&job, two_outputs() + loose).unwrap();
    let path = job.to_str().unwrap();

    let refused = common::camcraft(&["job", path, "--post"]);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(said.contains("CC121"), "{said}");
    assert!(!dir.join("nc").exists() && !dir.join("far").exists());

    camcraft(&["job", path, "--post", "--setup", "top"]);
    assert_eq!(files_in(&dir.join("nc")).len(), 2);
    let out = dir.join("out");
    let forced = common::camcraft(&["job", path, "--force", "--out", out.to_str().unwrap()]);
    assert_eq!(forced.status.code(), Some(2));
    assert_eq!(files_in(&out).len(), 3);
}
