//! A search for edits after which the app keeps a result that no longer
//! matches the job: what the app would post after an edit, after undoing it
//! and after doing it again, against what the job opened afresh posts. Run by
//! hand, in a release build (`scripts/by-hand.txt`): it generates a small job
//! some hundred and fifty times.
//!
//! It found, in 0.24.0, that a run cut back by an edit read as whole once
//! the edit was undone (`SetupState::trim_run`). A new edit to try is one
//! line in [`EDITS`].

use std::path::{Path, PathBuf};

use super::*;
use camcraft_core::job::NcProgram;

use crate::worker::{Reply, execute};

/// Setup `name` of `doc` generated for `machine` as the app generates it,
/// whatever comes of it.
fn generate(doc: &mut Document, name: &str, machine: Option<&str>) {
    doc.refresh_ready(name);
    let Some((seq, request)) = doc.start_run(name, machine) else {
        panic!("{name} cannot start");
    };
    let Reply::Ran(ran) = execute(request, &mut |_| {}) else {
        panic!("no run");
    };
    doc.finished(seq, *ran);
}

/// A wedge roughed and finished, the finish's stepover a formula.
const JOB: &str = r#"
version = 5
tolerance = 0.05

[variables]
so = 1.0

[tools.ball-6]
kind = "ball"
diameter = 6.0
number = 2
rpm = 18000
flute_length = 35.0
shank_diameter = 6.0
stickout = 45.0

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1
rpm = 18000
flute_length = 35.0
shank_diameter = 6.0
stickout = 45.0

[machines.router]

[[model]]
name = "wedge"
path = "part.stl"
units = "mm"

[[layout]]
name = "l"

[[layout.part]]
model = "wedge"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "l"

[setup.origin]
kind = "box-point"
of = "stock"
x = "min"
y = "min"
z = "min"

[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat-6"

[setup.operation.passes]
stepover = 2.0
stepdown = 6.0
feed = 1500.0
max_cut_step = 0.5

[setup.operation.passes.stock_to_leave]
radial = 0.5
axial = 0.5

[[setup.operation]]
name = "finish"
strategy = "parallel"
angle = 0.0
tool = "ball-6"

[setup.operation.passes]
stepover = 1.0
feed = 1700.0
max_cut_step = 0.5

[setup.operation.expressions]
"passes.stepover" = "so"

[[output]]
name = "masso"
machine = "router"
files = "per-setup"

[[output.setup]]
name = "top"
"#;

/// A folder of the test's own holding the wedge as `part.stl`.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-hunt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl");
    std::fs::copy(fixtures.join("wedge.stl"), dir.join("part.stl")).unwrap();
    dir
}

/// What each frame does before anything is generated, until nothing more
/// is wanted loaded.
fn frame(doc: &mut Document) {
    doc.work_out_expressions();
    doc.invalidate_changed_operations();
    doc.stop_changed_runs();
    crate::document::load_all(doc);
    for path in doc.wanted_profile_reads() {
        let read = camcraft_session::fingerprint::file_content(&path);
        doc.profile_read(&path, read);
    }
    doc.work_out_expressions();
    doc.invalidate_changed_operations();
    doc.checkpoint();
}

fn open(job: &Job, dir: &Path) -> Document {
    let mut doc = Document::opened(1, Some(dir.join("job.camcraft")), job.clone());
    frame(&mut doc);
    doc
}

/// Every setup generated that wants it, as the app would by itself.
fn generate_wanted(doc: &mut Document) {
    for _ in 0..4 {
        let wanted = doc.wanting_runs();
        if wanted.is_empty() {
            break;
        }
        for (name, machine) in wanted {
            generate(doc, &name, machine.as_deref());
        }
    }
}

/// The programs the app would write now for its first NC program: each
/// file's name and text; or why it would not post.
fn programs(doc: &Document) -> Result<Vec<(String, String)>, String> {
    let name = doc.job.outputs[0].name.clone();
    if let Some(why) = doc.output_blocker(&name) {
        return Err(why);
    }
    let runs = doc.runs_for_output(&name);
    let outputs: Vec<&NcProgram> = doc.job.outputs.iter().collect();
    let models = doc.model_contents();
    let plan = camcraft_session::plan_posting_with(
        &doc.job,
        &outputs,
        &|i, m| {
            runs.iter()
                .find(|(j, n, _)| *j == i && n.as_deref() == m)
                .map(|(.., r)| r)
        },
        &doc.dir(),
        (None, None),
        &mut camcraft_session::fingerprint::known(&models),
    )
    .map_err(|e| e.to_string())?;
    Ok(plan
        .programs
        .iter()
        .map(|p| {
            (
                p.path.file_name().unwrap().to_string_lossy().into_owned(),
                p.text.clone(),
            )
        })
        .collect())
}

/// Where two sets of programs first differ, in words; none where they are
/// the same.
fn differ(a: &[(String, String)], b: &[(String, String)]) -> Option<String> {
    if a.len() != b.len() {
        return Some(format!("{} file(s) against {}", a.len(), b.len()));
    }
    for ((an, at), (bn, bt)) in a.iter().zip(b) {
        if an != bn {
            return Some(format!("file {an} against {bn}"));
        }
        if at != bt {
            let line = at
                .lines()
                .zip(bt.lines())
                .position(|(x, y)| x != y)
                .unwrap_or(0);
            return Some(format!(
                "{an}: {} line(s) against {}, first differing at line {}: {:?} against {:?}",
                at.lines().count(),
                bt.lines().count(),
                line + 1,
                at.lines().nth(line),
                bt.lines().nth(line)
            ));
        }
    }
    None
}

/// `job` with `from` in its file's text made `to`.
fn edited(job: &Job, from: &str, to: &str) -> Job {
    let text = toml::to_string(job).unwrap();
    assert!(text.contains(from), "no {from:?} in:\n{text}");
    toml::from_str(&text.replacen(from, to, 1)).unwrap()
}

/// Each edit: what it is called, and the text of the job file it changes.
const EDITS: &[(&str, &str, &str)] = &[
    (
        "rough feed",
        "stepdown = 6.0\nfeed = 1500.0",
        "stepdown = 6.0\nfeed = 1200.0",
    ),
    ("finish feed", "feed = 1700.0", "feed = 2500.0"),
    ("rough stepdown", "stepdown = 6.0", "stepdown = 9.0"),
    ("variable the stepover reads", "so = 1.0", "so = 2.0"),
    (
        "stock margin",
        "margin = [5.0, 5.0, 0.0]",
        "margin = [9.0, 5.0, 0.0]",
    ),
    ("work zero on the top", "z = \"min\"", "z = \"max\""),
    (
        "part turned in its layout",
        "[[layout.part]]\nmodel = \"wedge\"\n",
        "[[layout.part]]\nmodel = \"wedge\"\ntransform = { rotation = [0.0, 0.0, 90.0] }\n",
    ),
    (
        "part scaled in its layout",
        "[[layout.part]]\nmodel = \"wedge\"\n",
        "[[layout.part]]\nmodel = \"wedge\"\ntransform = { scale = [1.2, 1.0, 1.0] }\n",
    ),
    (
        "model turned",
        "units = \"mm\"\n",
        "units = \"mm\"\nrotation = [0.0, 0.0, 90.0]\n",
    ),
    (
        "model scaled",
        "units = \"mm\"\n",
        "units = \"mm\"\nscale = 1.25\n",
    ),
    // Scaled down as well, to about its size in millimetres: read as inches
    // alone it is 25.4 times the size, and a run of it takes gigabytes.
    (
        "model in inches",
        "units = \"mm\"\n",
        "units = \"inch\"\nscale = 0.04\n",
    ),
    ("tolerance", "tolerance = 0.05", "tolerance = 0.08"),
    (
        "ball's number",
        "kind = \"ball\"\ndiameter = 6.0\nnumber = 2",
        "kind = \"ball\"\ndiameter = 6.0\nnumber = 7",
    ),
    (
        "flat's diameter",
        "kind = \"flat\"\ndiameter = 6.0",
        "kind = \"flat\"\ndiameter = 5.0",
    ),
    (
        "ball's speed",
        "number = 2\nrpm = 18000",
        "number = 2\nrpm = 12000",
    ),
    (
        "the machine numbers a tool",
        "[machines.router]\n",
        "[machines.router]\n\n[machines.router.tool_numbers]\nball-6 = 9\n",
    ),
    (
        "the machine's post",
        "[machines.router]\n",
        "[machines.router]\npost = \"centroid-avid\"\n",
    ),
    (
        "work offset",
        "[[output.setup]]\nname = \"top\"\n",
        "[[output.setup]]\nname = \"top\"\nwcs = 55\n",
    ),
    (
        "a file for each operation",
        "files = \"per-setup\"",
        "files = \"per-operation\"",
    ),
    (
        "rough turned off",
        "name = \"rough\"\n",
        "name = \"rough\"\nenabled = false\n",
    ),
    (
        "finish renamed",
        "name = \"finish\"\n",
        "name = \"smooth\"\n",
    ),
    (
        "stock of oak with grain",
        "name = \"block\"\n",
        "name = \"block\"\nmaterial = { kind = \"hardwood\", grain = \"x\" }\n",
    ),
    (
        "finish uses the grain",
        "stepover = 1.0\nfeed = 1700.0",
        "stepover = 1.0\nfeed = 1700.0\nuse_grain = true",
    ),
    (
        "job in inches",
        "tolerance = 0.05\n",
        "tolerance = 0.05\nunit = \"inch\"\n",
    ),
];

/// The edits that change no program, as they should: a stock's grain alone,
/// which only an operation that uses the grain reads.
const NO_PROGRAM_CHANGES: &[&str] = &["stock of oak with grain"];

/// The edits after which the job is not generated, as it should not be,
/// opened afresh or edited: in inches its variable is an inch, and the
/// finish's stepover wider than its tool.
const NOT_GENERATED: &[&str] = &["job in inches"];

/// After each edit, what the app posts, keeping what it kept of the run
/// before, is what the job as edited posts opened afresh; and after undoing
/// it, what the job posted before it. `HUNT_ONLY` keeps to the edits whose
/// name holds it, `HUNT_SKIP` leaves out the first so many; each edit says
/// how long it took and what it found as it goes.
#[test]
#[ignore = "by hand: a search over many edits, about 12 minutes in a release build"]
fn what_is_posted_after_an_edit_is_what_the_job_posts_afresh() {
    let dir = folder("edits");
    let base: Job = toml::from_str(JOB).unwrap();
    let mut first = open(&base, &dir);
    generate_wanted(&mut first);
    let before = programs(&first).expect("the job posts");
    let only = std::env::var("HUNT_ONLY").ok();
    let skip: usize = std::env::var("HUNT_SKIP")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let mut faults = Vec::new();
    for (what, from, to) in EDITS.iter().skip(skip) {
        if only.as_deref().is_some_and(|o| !what.contains(o)) {
            continue;
        }
        let (began, found) = (std::time::Instant::now(), faults.len());
        let mut doc = open(&base, &dir);
        generate_wanted(&mut doc);
        assert_eq!(differ(&programs(&doc).unwrap(), &before), None, "{what}");
        doc.job = edited(&doc.job, from, to);
        // A grain turned on wants a stock that says its grain.
        if *what == "finish uses the grain" {
            doc.job = edited(
                &doc.job,
                "name = \"block\"\n",
                "name = \"block\"\nmaterial = { kind = \"hardwood\", grain = \"x\" }\n",
            );
        }
        frame(&mut doc);
        let job = doc.job.clone();

        // The job as edited, opened afresh.
        let mut fresh = open(&job, &dir);
        generate_wanted(&mut fresh);
        let afresh = programs(&fresh);

        // What the app would post without generating again, where it would.
        let unasked = programs(&doc);
        if let (Ok(a), Ok(f)) = (&unasked, &afresh)
            && let Some(d) = differ(a, f)
        {
            faults.push(format!(
                "{what}: POSTED WITHOUT GENERATING AGAIN, differs from afresh: {d}"
            ));
        }
        generate_wanted(&mut doc);
        let made = programs(&doc);
        match (&made, &afresh) {
            (Ok(a), Ok(f)) => {
                if let Some(d) = differ(a, f) {
                    faults.push(format!("{what}: after generating again, differs: {d}"));
                }
                let same = differ(a, &before).is_none();
                if same != NO_PROGRAM_CHANGES.contains(what) {
                    faults.push(format!(
                        "{what}: the edit changed {} program",
                        if same { "no" } else { "a" }
                    ));
                }
            }
            // One posts and the other does not, or neither does where the
            // job should be generated. Why each does not is in its own
            // words: the app has an older run to call out of date, the job
            // opened afresh has none.
            (a, f) => {
                let said = |r: &Result<_, String>| r.as_ref().err().cloned();
                if a.is_ok() != f.is_ok() || !NOT_GENERATED.contains(what) {
                    faults.push(format!(
                        "{what}: the app says {:?}, afresh says {:?}",
                        said(a),
                        said(f)
                    ));
                }
            }
        }

        // Undone: the job as it was.
        doc.undo();
        frame(&mut doc);
        if doc.job != base {
            faults.push(format!("{what}: undo did not restore the job"));
        }
        let unasked = programs(&doc);
        if let Ok(a) = &unasked
            && let Some(d) = differ(a, &before)
        {
            faults.push(format!(
                "{what}: UNDONE, POSTED WITHOUT GENERATING AGAIN, differs from before: {d}"
            ));
        }
        generate_wanted(&mut doc);
        match programs(&doc) {
            Ok(a) => {
                if let Some(d) = differ(&a, &before) {
                    faults.push(format!("{what}: undone and generated again, differs: {d}"));
                }
            }
            Err(e) => faults.push(format!("{what}: undone, it does not post: {e}")),
        }
        // And redone.
        doc.redo();
        frame(&mut doc);
        generate_wanted(&mut doc);
        if let (Ok(a), Ok(f)) = (programs(&doc), &afresh)
            && let Some(d) = differ(&a, f)
        {
            faults.push(format!("{what}: redone, differs from afresh: {d}"));
        }
        // Said as it goes: a run stopped part-way still says what it found.
        eprintln!("HUNT {what}: {} s", began.elapsed().as_secs());
        for f in &faults[found..] {
            eprintln!("HUNT   {f}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}
