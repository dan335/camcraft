//! Whole programs held byte for byte.
//!
//! Twenty-one jobs, the two examples, `fixtures/jobs/ops-3d.camcraft`,
//! `fixtures/jobs/picked-curves.camcraft`,
//! `fixtures/jobs/passes.camcraft`, `fixtures/jobs/dish.camcraft`,
//! `fixtures/jobs/grain.camcraft`, `fixtures/jobs/grain-eased.camcraft`,
//! `fixtures/jobs/grain-walls.camcraft`, `fixtures/jobs/grain-both.camcraft`,
//! `fixtures/jobs/slotted.camcraft`, `fixtures/jobs/feeds.camcraft`,
//! `fixtures/jobs/two-sides.camcraft`, `fixtures/jobs/clamped.camcraft`,
//! `fixtures/jobs/v-bit-avoid.camcraft`,
//! `fixtures/jobs/two-machines.camcraft`,
//! `fixtures/jobs/two-layouts.camcraft`,
//! `fixtures/jobs/four-places.camcraft`,
//! `fixtures/jobs/notch-and-holes.camcraft`,
//! `fixtures/jobs/repeated.camcraft` and
//! `fixtures/jobs/model-origin-corner.camcraft`, are each loaded, run, checked and
//! posted as `camcraft job --out` posts them, each setup after those it
//! starts from ([`run_setups`]), on eight threads ([`Threads`]). Each program
//! must be the one recorded: its
//! SHA-256 is in `golden/<platform>/<job>.sha256` beside this crate's
//! manifest, a line a program, as `sha256sum` writes them, so a folder
//! `camcraft job --out` wrote is checked against it with `sha256sum -c` from
//! inside it. What the job's tools met, read as each was cut, is held the same
//! way, by one hash in `<job>.met` beside it.
//!
//! The hashes are recorded from a run on one thread, and only where a run on
//! eight posts the same programs, byte for byte, and its tools met the same:
//! so a run on eight that is as recorded is the run on one thread too, and
//! the job need not be run on both each time.
//!
//! The hashes are kept for each platform: Windows's maths library and Linux's
//! round sines, cosines and the like differently in their last bit, and a
//! part's tessellation, an arc's points or a pass that a hair decides can move
//! with them (decision 0043). On Windows and Linux a hash missing or moved
//! fails the test. On another platform with no folder of hashes (macOS today)
//! it runs both and holds one thread to agreeing with eight, says once that none are
//! recorded there and how to record them, and passes.
//!
//! The twenty-one are `#[ignore]`d for the time they take: the full run
//! (`scripts/check.sh --all`, `scripts/check.ps1`) runs them with every other
//! ignored test, and its determinism gate holds that each ran and passed, by
//! the names in `scripts/determinism.txt`; `scripts/golden.sh` runs them alone.
//!
//! Each program is hashed with the header's line naming the build put as it
//! reads for a build named `BUILD` ([`unbuilt`]), so the hashes stay the same
//! from one commit to the next; every other byte is held. A test beside them
//! holds that the real line is in each program, where its profile puts it,
//! naming this build.
//!
//! Each setup of each job is posted as one program too
//! ([decision 0074](../../../docs/decisions/0074-one-program-for-a-setup.md)),
//! and read back: each operation's motion in it must be its own program's, and
//! what comes between two operations exactly the frame the decision gives.
//! Its hash is not kept; the programs it is held to are.
//!
//! A change meant to move a program records the hashes anew,
//! `bash scripts/golden.sh --record`, and Linux's with
//! `.\scripts\golden-linux.ps1 -Record` on Windows, and says in its commit why
//! they moved.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Once;

use camcraft_job::Job;
use camcraft_post::profile::Profile;
use camcraft_post::render::build_line;
use camcraft_post::work_zero::WorkZero;
use camcraft_toolpath::threads::Threads;
use sha2::{Digest, Sha256};

use crate::files::fs::job_dir;
use crate::posting::post::frames::one_program_is_its_operations;

use crate::{
    BUILD_NAME, SetupRun, gate, load_models, models_of, output_profile, plan_posting, read_job,
    run_setups,
};

/// What setting it to `record` does: write the hashes rather than hold the
/// programs to them.
const RECORD: &str = "CAMCRAFT_GOLDEN";

/// The platforms whose hashes are kept: on these a missing hash fails.
const KEPT: [&str; 2] = ["windows", "linux"];

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Where job `name`'s hashes are kept, for the platform this runs on.
fn hashes_of(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("golden")
        .join(std::env::consts::OS)
        .join(format!("{name}.sha256"))
}

/// Where the hash of what job `name`'s tools met is kept, beside
/// [`hashes_of`] its programs.
fn met_of(name: &str) -> PathBuf {
    hashes_of(name).with_extension("met")
}

/// What a program's build line is put as before it is hashed.
const TOKEN: &str = "BUILD";

/// `text`, program `program` posted for `profile` by this build, with the
/// header's line naming the build put as it reads for [`TOKEN`]: what is
/// hashed. An error where the line is not where the profile puts it, naming
/// this build. A profile whose header does not name the build leaves the
/// text as it is.
fn unbuilt(text: &str, profile: &Profile, program: &str) -> Result<String, String> {
    unbuilt_by(text, profile, program, BUILD_NAME)
}

/// [`unbuilt`], for a program posted by `build`.
fn unbuilt_by(text: &str, profile: &Profile, program: &str, build: &str) -> Result<String, String> {
    let (Some((at, real)), Some((_, token))) = (
        build_line(profile, program, build),
        build_line(profile, program, TOKEN),
    ) else {
        return Ok(text.to_string());
    };
    let mut lines = text.split_inclusive('\n');
    let mut out: String = lines.by_ref().take(at).collect();
    match lines.next() {
        Some(line) if line.trim_end_matches(['\r', '\n']) == real => {
            out.push_str(&token);
            out.push_str(&line[real.len()..]);
        }
        line => {
            return Err(format!(
                "{program}: line {} is {line:?}, not {real:?}",
                at + 1
            ));
        }
    }
    out.extend(lines);
    Ok(out)
}

/// The built-in profile named `name`, as a posted program's `profile` names
/// it.
fn builtin_named(name: &str) -> Profile {
    Profile::builtin_names()
        .map(|n| Profile::builtin(n).unwrap().unwrap())
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("the golden jobs post with built-in profiles, not {name}"))
}

/// A program as posted, and as hashed ([`unbuilt`]).
#[derive(Debug, PartialEq)]
struct Posted {
    text: String,
    held: String,
}

/// Every program `job`'s NC programs post, by file name, its every setup run
/// on `threads` for each machine its NC programs cut it on, its models loaded
/// and its sheets arranged on them too; and what each operation's tool met,
/// read as each was cut, so the programs held are those of a run that reads
/// it ([decision 0054]).
///
/// [decision 0054]: ../../../docs/decisions/0054-the-chip-a-tooth-takes.md
fn posted(job: &Path, threads: &Threads) -> Run {
    posted_job(&read_job(job).unwrap(), &job_dir(job), threads)
}

/// The same for job `spec`, its files found from `dir`.
fn posted_job(spec: &Job, dir: &Path, threads: &Threads) -> Run {
    let (spec, dir) = (spec.clone(), dir.to_path_buf());
    let all: Vec<usize> = (0..spec.setups.len()).collect();
    let loaded = threads.install(|| load_models(&spec, &dir, &all)).unwrap();
    let models = models_of(&loaded);
    // As the command line does: each setup after those it starts from, each
    // machine after a setup's first taking from the first's run every
    // operation the machine cannot change.
    let machines = |i: usize| -> Vec<Option<String>> {
        spec.machines_of(i)
            .into_iter()
            .map(|m| m.map(str::to_string))
            .collect()
    };
    let runs: Vec<SetupRun> = run_setups(
        &spec,
        &all,
        &machines,
        &models,
        (threads, &camcraft_toolpath::control::Control::read_chips),
        &mut crate::Store::default(),
        &mut |_| {},
    )
    .unwrap();
    let met: Vec<Met> = runs
        .iter()
        .flat_map(|(_, r)| r.result.operations.iter().map(|o| o.engagement.clone()))
        .collect();
    for (_, ran) in &runs {
        assert_eq!(
            ran.result.threads,
            threads.count(),
            "worked on the wrong threads"
        );
        gate(ran, false).unwrap();
    }
    let run_of = |i: usize, m: Option<&str>| {
        runs.iter()
            .find(|((j, n), _)| *j == i && n.as_deref() == m)
            .map(|(_, ran)| ran)
    };
    // Each setup as one program is its operations' own programs, between
    // them the frame (decision 0074).
    for output in &spec.outputs {
        let profile = output_profile(&spec, output, &dir, None).unwrap();
        for entry in &output.setups {
            let i = spec
                .setups
                .iter()
                .position(|s| s.name == entry.name)
                .unwrap();
            let ran = run_of(i, Some(&output.machine)).unwrap();
            one_program_is_its_operations(
                &entry.file_name(),
                entry.wcs,
                &crate::posting::post::work_zero(&spec, &spec.setups[i], ran),
                &ran.numbered(&spec, &spec.setups[i]),
                &profile,
            );
        }
    }
    let outputs: Vec<_> = spec.outputs.iter().collect();
    let posting = plan_posting(
        &spec,
        &outputs,
        &run_of,
        &dir,
        Some(Path::new("programs")),
        None,
    )
    .unwrap();
    let programs = posting
        .programs
        .into_iter()
        .map(|p| {
            let name = p.path.file_name().unwrap().to_string_lossy().into_owned();
            let stem = p.path.file_stem().unwrap().to_string_lossy().into_owned();
            let held = unbuilt(&p.text, &builtin_named(&p.profile), &stem)
                .unwrap_or_else(|e| panic!("{} names no build: {e}", dir.display()));
            (name, Posted { text: p.text, held })
        })
        .collect();
    (programs, met)
}

/// What an operation's tool met, where it was cut.
type Met = Option<std::sync::Arc<camcraft_toolpath::load::Engagement>>;

/// `text`'s SHA-256, in hex.
fn sha256(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// `bytes` in hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(64), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// The SHA-256 of what each operation's tool met, in hex: of its debug text,
/// which gives every number to its last bit, hashed as it is written, being
/// long.
fn met_hash(met: &[Met]) -> String {
    struct Hashing(Sha256);
    impl std::fmt::Write for Hashing {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.update(s.as_bytes());
            Ok(())
        }
    }
    let mut w = Hashing(Sha256::new());
    write!(w, "{met:?}").unwrap();
    hex(&w.0.finalize())
}

/// The first line `a` and `b` differ at, numbered from one, with each.
fn first_difference(a: &str, b: &str) -> String {
    let (mut a, mut b) = (a.lines(), b.lines());
    for n in 1.. {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => {}
            (None, None) => break,
            (x, y) => {
                return format!(
                    "line {n}: {} / {}",
                    x.unwrap_or("(ends)"),
                    y.unwrap_or("(ends)")
                );
            }
        }
    }
    "the same lines, differing in their line ends".to_string()
}

/// Hashes as `sha256sum` writes them: a program a line, by name.
fn written(hashes: &BTreeMap<String, String>) -> String {
    hashes
        .iter()
        .map(|(name, hash)| format!("{hash}  {name}\n"))
        .collect()
}

/// Hashes as [`written`] wrote them.
fn read(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| l.split_once("  "))
        .map(|(hash, name)| (name.to_string(), hash.to_string()))
        .collect()
}

/// Job `name`, in `file` from the repository's root, posting on eight threads
/// the programs recorded, its tools meeting what is recorded.
fn holds(name: &str, file: &str) {
    holds_on(name, file, &[8]);
}

/// The same on each of `threads`. Where the hashes are being recorded, or none
/// are kept for this platform, each is held to a run on one thread too.
fn holds_on(name: &str, file: &str, threads: &[usize]) {
    let job = root().join(file);
    let kept = hashes_of(name);
    let os = std::env::consts::OS;
    let recording = std::env::var(RECORD).is_ok_and(|v| v == "record");
    let unkept = !KEPT.contains(&os) && !kept.parent().is_some_and(Path::is_dir);
    let on = |n: usize| posted(&job, &Threads::new(n).unwrap());
    if !recording && !unkept {
        for &n in threads {
            as_recorded(name, file, n, &on(n));
        }
        return;
    }
    let one = on(1);
    assert!(!one.0.is_empty(), "{file} posts nothing");
    for &n in threads {
        agree(file, &one, (n, &on(n)));
    }
    if recording {
        std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
        std::fs::write(&kept, written(&hashes(&one.0))).unwrap();
        std::fs::write(met_of(name), met_hash(&one.1) + "\n").unwrap();
        return;
    }
    // Said once, to the terminal past the test's own capture, where a
    // passing test's words would never be seen.
    static SAID: Once = Once::new();
    SAID.call_once(|| {
        let _ = writeln!(
            std::io::stderr(),
            "golden: no hashes are recorded for {os}; the programs were held to one \
             thread agreeing with eight only. Record them with \
             `bash scripts/golden.sh --record`."
        );
    });
}

/// What a job posts and what its tools met, as [`posted`] gives them.
type Run = (BTreeMap<String, Posted>, Vec<Met>);

/// Each program's hash, by its name.
fn hashes(programs: &BTreeMap<String, Posted>) -> BTreeMap<String, String> {
    programs
        .iter()
        .map(|(program, p)| (program.clone(), sha256(&p.held)))
        .collect()
}

/// `many`, the run of `file` on `n` threads, is `one`, its run on one: the
/// same programs, byte for byte, and what its tools met.
fn agree(file: &str, (one, met_one): &Run, (n, (many, met_many)): (usize, &Run)) {
    assert!(
        met_one == met_many,
        "{file}: what the tools met differs on one thread and on {n}"
    );
    assert_eq!(
        one.keys().collect::<Vec<_>>(),
        many.keys().collect::<Vec<_>>(),
        "{file}: other programs on one thread than on {n}"
    );
    let apart: Vec<String> = one
        .iter()
        .filter(|(program, p)| many[*program] != **p)
        .map(|(program, p)| {
            format!(
                "  {program}: {}",
                first_difference(&p.text, &many[program].text)
            )
        })
        .collect();
    assert!(
        apart.is_empty(),
        "{file} posts other programs on one thread than on {n} (one / {n}):\n{}",
        apart.join("\n")
    );
}

/// What `file`, job `name`, posted on `n` threads, and what its tools met,
/// are as recorded for this platform.
fn as_recorded(name: &str, file: &str, n: usize, (programs, met): &Run) {
    assert!(!programs.is_empty(), "{file} posts nothing");
    let now = hashes(programs);
    let kept = hashes_of(name);
    let os = std::env::consts::OS;
    let Ok(recorded) = std::fs::read_to_string(&kept).map(|t| read(&t)) else {
        panic!(
            "{file}: no hashes are recorded for {os}, in {kept}. Record them with \
             `bash scripts/golden.sh --record`.",
            kept = kept.display(),
        );
    };
    if recorded == now {
        let kept = met_of(name);
        let recorded = std::fs::read_to_string(&kept).unwrap_or_default();
        assert!(
            recorded.trim() == met_hash(met),
            "{file}, on {n} threads: its programs are as recorded, but what its tools met is \
             not what {kept} holds. If that is meant, record it anew with \
             `bash scripts/golden.sh --record` (and Linux's from Windows with \
             `.\\scripts\\golden-linux.ps1 -Record`), and say in the commit why it moved.",
            kept = kept.display(),
        );
        return;
    }
    // Moved: the programs as posted now, kept to look at.
    let out = std::env::temp_dir().join("camcraft-golden").join(name);
    std::fs::create_dir_all(&out).unwrap();
    for (program, p) in programs {
        std::fs::write(out.join(program), &p.text).unwrap();
    }
    let mut moved = String::new();
    for program in recorded
        .keys()
        .chain(now.keys().filter(|p| !recorded.contains_key(*p)))
    {
        match (recorded.get(program), now.get(program)) {
            (Some(was), Some(is)) if was != is => {
                let _ = writeln!(moved, "  {program}: was {was}, now {is}");
            }
            (Some(_), None) => {
                let _ = writeln!(moved, "  {program}: no longer posted");
            }
            (None, Some(is)) => {
                let _ = writeln!(moved, "  {program}: new, {is}");
            }
            _ => {}
        }
    }
    panic!(
        "{file}, on {n} threads: programs moved from the hashes in {kept}:\n{moved}\
         The programs as posted now are in {out}. To see how they moved, post the job \
         from the commit that recorded the hashes (`git log -1 -- {kept}`) with \
         `cargo run --release -p camcraft-cli -- job {file} --out before`, and compare \
         the folders (`diff -r before {out}`). If the move is meant, record the hashes \
         anew with `bash scripts/golden.sh --record` (and Linux's from Windows with \
         `.\\scripts\\golden-linux.ps1 -Record`), and say in the commit why the \
         programs moved.",
        kept = kept.display(),
        out = out.display(),
    );
}

// Together they take three minutes or more, so a plain `cargo test` and
// the everyday `scripts/check.sh` leave them out: the full run runs them,
// as does scripts/golden.sh.

/// The example job: a sled base roughed and finished.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn rail_jig_programs() {
    holds("rail-jig", "examples/rail-jig.camcraft");
}

/// The example sheet: five copies of two parts laid out on a board and cut.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn sheet_programs() {
    holds("sheet", "examples/sheet.camcraft");
}

/// The 3D test part, roughed with an Adaptive and finished with a Scallop, a
/// Parallel and a Contour.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn ops_3d_programs() {
    holds("ops-3d", "fixtures/jobs/ops-3d.camcraft");
}

/// The 3D test part roughed the same way, then cut along edges picked on it:
/// a Morph between two closed curves, and a Project along those and an open
/// one, raised.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn picked_curves_programs() {
    holds("picked-curves", "fixtures/jobs/picked-curves.camcraft");
}

/// The settings that read a pass for what it is, on three of the parts made
/// for camcraft's operations: a profile round areas whose floors are at two
/// heights, its tabs moved to the layout by format 6; a facing, the finishes and two contours cut one way and both
/// ways; smoothing and feed optimisation; a shank the passes are pulled away
/// from and trimmed for, after smoothing; a Top and a Bottom; a face avoided;
/// a trace twice round a closed edge; and a drilling whose holder skips a hole.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn passes_programs() {
    holds("passes", "fixtures/jobs/passes.camcraft");
}

/// A made-up dish roughed with an Adaptive and finished with a 3D spiral, one
/// spiral over its floor, its walls and the flat rim between its two sharp
/// edges.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn dish_programs() {
    holds("dish", "fixtures/jobs/dish.camcraft");
}

/// A model turned as its job reads its file is placed as one turned by its
/// layout: the dish turned 30° about Z on its layout, and the same turn on
/// its model instead, post the same programs, byte for byte, and not those
/// of the dish unturned (decision 0099).
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_model_turned_on_itself_posts_as_turned_in_its_layout() {
    let path = root().join("fixtures/jobs/dish.camcraft");
    let plain = read_job(&path).unwrap();
    let mut by_layout = plain.clone();
    by_layout.layouts[0].parts[0].transform.rotation = [0.0, 0.0, 30.0];
    let mut by_model = plain.clone();
    by_model.models[0].rotation = [0.0, 0.0, 30.0];
    let dir = job_dir(&path);
    let threads = Threads::new(8).unwrap();
    let texts = |job: &Job| -> BTreeMap<String, String> {
        posted_job(job, &dir, &threads)
            .0
            .into_iter()
            .map(|(name, p)| (name, p.text))
            .collect()
    };
    let (layout, model) = (texts(&by_layout), texts(&by_model));
    assert!(!layout.is_empty());
    for (name, text) in &layout {
        let same = &model[name];
        assert!(text == same, "{name}: {}", first_difference(text, same));
    }
    assert_eq!(layout.len(), model.len());
    let unturned = texts(&plain);
    assert!(
        layout.iter().any(|(name, text)| unturned[name] != *text),
        "the turn moved nothing"
    );
}

/// The same dish roughed the same way and finished with a grain finish:
/// lines along the stock's grain over its floor and rim, then a 3D spiral
/// round each of its two steep rings.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn grain_programs() {
    holds("grain", "fixtures/jobs/grain.camcraft");
}

/// The same dish roughed the same way and finished by contour with *Use
/// grain direction* on: its walls fed slower through the quarters cut
/// against the stock's grain, never so slow the chip rubs, each ring started
/// where its wall runs most along the grain.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn grain_eased_programs() {
    holds("grain-eased", "fixtures/jobs/grain-eased.camcraft");
}

/// The basic operations' block roughed, its walls finished by contour and
/// cut out by a profile, all leaving the layout's tabs, the last two with *Use grain direction* on: each
/// closed pass started on long grain, and at the corners where the edge
/// would leave end grain for long grain, the end cut first from past the
/// corner.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn grain_walls_programs() {
    holds("grain-walls", "fixtures/jobs/grain-walls.camcraft");
}

/// The same dish roughed the same way and finished by scallop and by
/// parallel lines, each cutting both ways with *Use grain direction* on:
/// each ring turned the way that climbs more of it against the grain, and
/// each stretch still conventional against it cut on its own from its other
/// end.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn grain_both_programs() {
    holds("grain-both", "fixtures/jobs/grain-both.camcraft");
}

/// A made-up boss with a long pocket in its top, roughed with an Adaptive
/// kept to a band round it, with slot clearing: the channel round it and the
/// pocket each gone into along a slot down its middle.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn slotted_programs() {
    holds("slotted", "fixtures/jobs/slotted.camcraft");
}

/// Every way a feed is worked out move by move: Adaptive, 3D and 2D, fed
/// from the cut on a machine that says how it moves and gone into along
/// slots, with smoothing off and on; and a contour slowed at its corners and
/// eased against the grain. On twelve threads too, beside what every job is
/// held to.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn feeds_programs() {
    holds_on("feeds", "fixtures/jobs/feeds.camcraft", &[8, 12]);
}

/// The lego brick cut from both sides of one block: its top, then the block
/// turned over and its underside and the rest of its outside cut, starting
/// from what the top left (decision 0079).
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn two_sides_programs() {
    holds("two-sides", "fixtures/jobs/two-sides.camcraft");
}

/// The basic operations' block held by a strap clamp, a screw and a vise's
/// jaws: faced, roughed, profiled and finished round them, the hole under
/// the clamp left undrilled (decision 0080).
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn clamped_programs() {
    holds("clamped", "fixtures/jobs/clamped.camcraft");
}

/// The basic operations' block faced and drilled, posted for two machines
/// that number the same cutters differently: the router under the job's own
/// numbers, one program with the tool changed inside it; the mill under its
/// own, a program for each tool, named for the mill's number.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn two_machines_programs() {
    holds("two-machines", "fixtures/jobs/two-machines.camcraft");
}

/// The 3D test part roughed, then finished with a Parallel and a 90° V-bit
/// keeping clear of the dome avoided, grown by its clearance as the three
/// pieces it then is (decision 0087).
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn v_bit_avoid_programs() {
    holds("v-bit-avoid", "fixtures/jobs/v-bit-avoid.camcraft");
}

/// Five models in two layouts, a setup each: the hinge jig, the boss and
/// the engraving plate in one block, the plate again turned a quarter
/// round with the dish and the cone in another; each faced, roughed and
/// its walls cut (decision 0091).
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn two_layouts_programs() {
    holds("two-layouts", "fixtures/jobs/two-layouts.camcraft");
}

/// One layout, the hinge jig in its block, at four places, the second a
/// quarter turn round: cut from above, then all four turned over and cut
/// from below, each place starting from what was cut at it; the facing
/// faces each block apart (decision 0091).
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn four_places_programs() {
    holds("four-places", "fixtures/jobs/four-places.camcraft");
}

/// A block with a notch exactly the tool's width, roughed and its walls cut
/// under stock standing round it, their clearance height under the stock's
/// top: each comes and goes over the stock, and the rings at the notch's
/// mouth keep out of the part. Then the basic operations' block's two holes
/// drilled in pecks under stock over their rims, from the stock's top.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn notch_and_holes_programs() {
    holds("notch-and-holes", "fixtures/jobs/notch-and-holes.camcraft");
}

/// One model repeated in a row, three copies across (decision 0114):
/// roughed with one tool, then its walls cut with another, each operation
/// over every copy before the next starts.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn repeated_programs() {
    holds("repeated", "fixtures/jobs/repeated.camcraft");
}

/// A model whose origin is a corner of its box, turned a quarter (decision
/// 0117): the layout puts that corner where its position says, so the
/// walls are cut there.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) and scripts/golden.sh run it"]
fn model_origin_corner_programs() {
    holds(
        "model-origin-corner",
        "fixtures/jobs/model-origin-corner.camcraft",
    );
}

/// A program names this build on the line its profile puts it, in every
/// built-in profile; its hash is the same whatever build posted it, and every
/// other byte is held.
#[test]
fn a_program_names_its_build_and_hashes_without_it() {
    let ran = crate::test_support::run_small();
    let op = &crate::posting::post::tests::alone(ran.result.operations.first().unwrap());
    for name in Profile::builtin_names() {
        let profile = Profile::builtin(name).unwrap().unwrap();
        let text = crate::program(op, 54, &WorkZero::default(), &profile, "01-finish")
            .unwrap()
            .0;
        let at = profile
            .header
            .iter()
            .position(|l| l.contains("{build}"))
            .unwrap();
        assert_eq!(at, 1, "{name}: the build is named under the program's name");
        let want = if profile.comment_upper {
            format!("(CAMCRAFT {})", BUILD_NAME.to_uppercase().replace('+', " "))
        } else {
            format!("(camcraft {BUILD_NAME})")
        };
        assert_eq!(text.lines().nth(at), Some(want.as_str()), "{name}:\n{text}");
        let held = unbuilt(&text, &profile, "01-finish").unwrap();
        assert_eq!(
            held.lines().nth(at).map(str::to_uppercase).as_deref(),
            Some("(CAMCRAFT BUILD)"),
            "{name}"
        );
        // Posted by another build, it hashes the same; changed anywhere
        // else, it does not.
        let other = "9.9.9+fedcba9.dirty";
        let spec = crate::posting::post::program_spec(op, 54, &WorkZero::default(), &profile);
        let ops = camcraft_post::op::lower(&op.path, &spec).unwrap();
        let (again, _) = camcraft_post::render::render(&ops, &profile, "01-finish", other).unwrap();
        assert_ne!(again, text, "{name}");
        let again = unbuilt_by(&again, &profile, "01-finish", other).unwrap();
        assert_eq!(sha256(&again), sha256(&held), "{name}");
        let moved = text.replacen("G54", "G55", 1);
        assert_ne!(
            sha256(&unbuilt(&moved, &profile, "01-finish").unwrap()),
            sha256(&held),
            "{name}"
        );
        // A program whose line names another build is not this build's.
        let another = text.replacen(&want, "(camcraft 9.9.9)", 1);
        assert!(unbuilt(&another, &profile, "01-finish").is_err(), "{name}");
    }
}

#[test]
fn a_hash_is_sha256() {
    assert_eq!(
        sha256("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
