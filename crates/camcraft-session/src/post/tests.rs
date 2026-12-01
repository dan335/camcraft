use std::sync::LazyLock;

use super::*;
use crate::test_support::run_small;
use crate::{load_models, parse_job, run_setup};
use camcraft_core::job::{Coolant, FeedOptimization, SpindleDirection};

#[test]
fn program_names_are_numbered_and_file_safe() {
    assert_eq!(program_name("top", 0, "rough"), "top-01-rough");
    assert_eq!(
        program_name("side 2", 11, "finish / walls"),
        "side-2-12-finish---walls"
    );
}

/// The example job on the small fixture, run: once, by whichever test asks
/// first, and each given its own copy. The run is the same whoever asks, and
/// what each test does with it, posting or tampering, it does to its copy.
fn example() -> (camcraft_core::job::Job, PathBuf, Ran) {
    static EXAMPLE: LazyLock<(camcraft_core::job::Job, PathBuf, Ran)> = LazyLock::new(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
        // The small fixture, so the test runs quickly.
        let text = text.replace("sled_base.step", "hinge_jig.step");
        let job = parse_job(&text, "rail-jig").unwrap();
        let loaded = load_models(&job, &dir, &[0]).unwrap();
        let ran = run_setup(&job, 0, &crate::models_of(&loaded)).unwrap();
        (job, dir, ran)
    });
    EXAMPLE.clone()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-posting-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The same names and programs as the command line writes, into the folder.
#[test]
fn a_posting_writes_a_program_per_operation() {
    let (job, job_dir, ran) = example();
    let dir = scratch("writes");
    let p = plan_posting(&[(&job.setups[0], &ran)], &job_dir, &dir, None).unwrap();
    assert!(!p.needs_confirming(), "{:?}", p.refused);
    let names: Vec<String> = p
        .programs
        .iter()
        .map(|g| g.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["top-01-rough.nc", "top-02-finish.nc"]);
    assert_eq!(write_posting(&p).unwrap(), 2);
    let text = std::fs::read_to_string(&p.programs[0].path).unwrap();
    assert!(text.contains("G54"));

    // Posting again would replace them, and says so first.
    let again = plan_posting(&[(&job.setups[0], &ran)], &job_dir, &dir, None).unwrap();
    assert_eq!(again.overwrites.len(), 2);
    assert!(again.needs_confirming());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A setup that asks for one program gets one, named for it, holding every
/// operation in order: one header and one end, a tool change for each tool.
#[test]
fn a_posting_writes_one_program_for_a_setup_that_asks() {
    let (mut job, job_dir, ran) = example();
    job.setups[0].programs = Programs::PerSetup;
    let dir = scratch("one");
    let p = plan_posting(&[(&job.setups[0], &ran)], &job_dir, &dir, None).unwrap();
    assert!(!p.needs_confirming(), "{:?}", p.refused);
    let names: Vec<String> = p
        .programs
        .iter()
        .map(|g| g.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["top.nc"]);
    assert_eq!(p.programs[0].op, "rough, finish");
    let text = &p.programs[0].text;
    assert!(text.starts_with("(top)\n"), "{text}");
    assert_eq!(text.matches("M30").count(), 1, "{text}");
    assert_eq!(text.matches("G21").count(), 1, "{text}");
    let ops = &ran.result.operations;
    let rough = text.find("(rough - ").unwrap();
    let finish = text.find("(finish - ").unwrap();
    assert!(rough < finish, "{text}");
    let changes = if ops[0].tool_number == ops[1].tool_number {
        1
    } else {
        2
    };
    assert_eq!(text.matches(" M6").count(), changes, "{text}");
    assert_eq!(write_posting(&p).unwrap(), 1);
    assert_eq!(std::fs::read_to_string(&p.programs[0].path).unwrap(), *text);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The example job's operations as one program, for every built-in post:
/// as run, with another tool each; with one tool for both, at one speed and
/// at two; read back, each operation's motion is its own program's, and
/// what is written between them is the frame, line for line.
#[test]
fn one_program_is_its_operations_for_every_post() {
    let (job, _, ran) = example();
    let setup = &job.setups[0];
    let mut other_tools = ran.clone();
    other_tools.result.operations[1].tool_number = ran.result.operations[0].tool_number + 1;
    let mut one_tool = ran.clone();
    one_tool.result.operations[1].tool_number = ran.result.operations[0].tool_number;
    one_tool.result.operations[1].rpm = ran.result.operations[0].rpm;
    let mut two_speeds = one_tool.clone();
    two_speeds.result.operations[1].rpm = ran.result.operations[0].rpm + 1000;
    for name in builtin_posts() {
        let profile = load_profile(name, None).unwrap();
        for (what, ran) in [
            ("other tools", &other_tools),
            ("one tool", &one_tool),
            ("one tool at two speeds", &two_speeds),
        ] {
            let moves = frames::one_program_is_its_operations(setup, ran, &profile);
            assert!(moves > 1000, "{what} for {name}: {moves} moves compared");
        }
    }
}

/// A profile with nothing to take the tool clear between two operations
/// cannot post a setup as one program, and says so.
#[test]
fn one_program_needs_a_safe_retract() {
    let (job, _, ran) = example();
    let mut profile = load_profile("masso", None).unwrap();
    profile.safe_retract.clear();
    let ops: Vec<&OperationResult> = ran.result.operations.iter().collect();
    let err = setup_program(&ops, job.setups[0].wcs, &profile, "top").unwrap_err();
    assert!(err.to_string().contains("no safe retract"), "{err}");
}

/// Two setups whose names come to the same file name, as "flip 1" and
/// "Flip_1" do, are refused before either is written, rather than the second
/// silently replacing the first.
#[test]
fn two_programs_for_one_file_are_refused() {
    let (job, job_dir, ran) = example();
    let mut other = job.setups[0].clone();
    other.name = "TOP".into();
    let dir = scratch("same");
    let err = plan_posting(
        &[(&job.setups[0], &ran), (&other, &ran)],
        &job_dir,
        &dir,
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("setup 'top'") && err.contains("setup 'TOP'"),
        "{err}"
    );
}

/// A setup that did not pass is named, with what failed, before anything is
/// written.
#[test]
fn a_refused_setup_is_named_with_its_failures() {
    let (job, job_dir, mut ran) = example();
    ran.result.operations[0].sim.rapid_contacts = 1;
    ran.checks.groups[1].findings[0].level = crate::checks::Level::Fail;
    let dir = scratch("refused");
    let p = plan_posting(&[(&job.setups[0], &ran)], &job_dir, &dir, None).unwrap();
    assert_eq!(p.refused.len(), 1);
    assert_eq!(p.refused[0].0, "top");
    assert!(!p.refused[0].1.is_empty());
    assert!(!dir.exists(), "planning writes nothing");
}

/// A profile that cannot be loaded stops the posting before anything is
/// rendered or written, and says which setup.
#[test]
fn a_bad_profile_writes_nothing() {
    let (job, job_dir, ran) = example();
    let dir = scratch("bad-profile");
    let err = plan_posting(&[(&job.setups[0], &ran)], &job_dir, &dir, Some("no-such")).unwrap_err();
    assert!(err.to_string().contains("setup 'top'"), "{err}");
    assert!(!dir.exists());
}

#[test]
fn a_program_renders_from_a_run() {
    let ran = run_small();
    let profile = load_profile("masso", None).unwrap();
    let op = ran.result.operations.first().unwrap();
    let (text, report) = program(op, 54, &profile, "01-finish").unwrap();
    assert!(text.contains("G54"));
    assert!(report.motion_blocks > 10);
    let word = |w: &str| text.split_whitespace().any(|x| x == w);
    assert!(word("M3") && !word("M8"), "{text}");
}

/// `ops_2d`'s through hole, 16 across at (-55, 35) and 20 deep, and its blind
/// hole, 14 across at (-30, 35) and 10 deep, drilled with a 6 mm drill held
/// 18 mm out of `holder`, the operation's own settings `drilling` and its
/// `passes` added, and run.
fn drilled_holes(holder: &str, drilling: &str, passes: &str) -> Ran {
    let text = format!(
        r#"
version = 1
tolerance = 0.05

[tools.drill]
kind = "drill"
diameter = 6.0
angle = 118.0
number = 5
rpm = 3000
flute_length = 12.0
shank_diameter = 6.0
stickout = 18.0
{holder}

[[model]]
name = "plate"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "top"
models = ["plate"]
stocks = ["block"]

[[setup.operation]]
name = "drill"
strategy = "drill"
tool = "drill"
{drilling}
selection = {{ edges = [
  {{ model = "plate", index = 0, at = [-47.0, 35.0, 20.0] }},
  {{ model = "plate", index = 0, at = [-23.0, 35.0, 20.0] }},
] }}
passes = {{ feed = 300.0{passes} }}
linking = {{ plunge_feed = 300.0 }}
"#,
        crate::test_support::fixture("ops_2d.step")
            .display()
            .to_string()
            .replace('\\', "/")
    );
    let job = parse_job(&text, "drilled").unwrap();
    let loaded = load_models(&job, Path::new("."), &[0]).unwrap();
    run_setup(&job, 0, &crate::models_of(&loaded)).unwrap()
}

/// A drilling operation is posted as canned cycles only for a profile that
/// takes them, otherwise as its moves; pecked, a cycle a hole of the path,
/// in the order drilled, each to its own bottom from its own R plane.
#[test]
fn holes_are_cycles_only_where_the_profile_takes_them() {
    let ran = drilled_holes("", "", "");
    let plain = &ran.result.operations[0];
    let mut profile = load_profile("masso", None).unwrap();
    let (moves, _) = program(plain, 54, &profile, "01-holes").unwrap();
    assert!(!moves.contains("G81"), "{moves}");
    profile.drill_cycles = true;
    let (cycles, _) = program(plain, 54, &profile, "01-holes").unwrap();
    assert!(cycles.contains("G81 X-55. Y35. Z0. R22."), "{cycles}");
    // The second from where the path stops coming down at rapid: its R
    // plane, as the first's, a pass that starts clear of the part being come
    // down onto at rapid (decision 0046).
    assert!(cycles.contains("G81 X-30. Y35. Z10. R22."), "{cycles}");
    assert_eq!(cycles.matches(" R22.").count(), 2, "{cycles}");
    assert!(cycles.contains("G80"), "{cycles}");

    let pecked = drilled_holes("", "peck = 4.0", "");
    let (cycles, _) = program(&pecked.result.operations[0], 54, &profile, "01-holes").unwrap();
    assert!(cycles.contains("G83 X-55. Y35. Z0. R22. Q4."), "{cycles}");

    // A report saying it pecks where its path does not: what is posted is
    // the path, as its moves.
    let mut said = plain.clone();
    if let StrategyDetail::Drill(r) = &mut said.detail {
        r.peck = Some(4.0);
    }
    let (text, _) = program(&said, 54, &profile, "01-holes").unwrap();
    assert!(!text.contains("G8"), "{text}");
}

/// A tool's spindle direction and coolant reach the program.
#[test]
fn a_tools_direction_and_coolant_are_posted() {
    let ran = run_small();
    let profile = load_profile("masso", None).unwrap();
    let mut op = ran.result.operations.first().unwrap().clone();
    op.spindle = SpindleDirection::CounterClockwise;
    op.coolant = Coolant::Mist;
    let (text, _) = program(&op, 54, &profile, "01-finish").unwrap();
    let word = |w: &str| text.split_whitespace().any(|x| x == w);
    assert!(word("M4") && !word("M3"), "{text}");
    assert!(word("M7") && word("M9"), "{text}");
}

/// Every operation of setup `index` of `job`, as run, posted for every
/// built-in machine and read back as a controller would, cuts the path it was
/// posted from. Says how many moves were read back, so a run with nothing in
/// it does not pass for one that checked something.
fn reads_back_for_every_post(job: &camcraft_core::job::Job, index: usize, ran: &Ran) -> usize {
    let setup = &job.setups[index];
    let mut moves = 0;
    for name in builtin_posts() {
        let profile = load_profile(name, None).unwrap();
        for (i, op) in ran.result.operations.iter().enumerate() {
            let (text, _) = program(
                op,
                setup.wcs,
                &profile,
                &program_name(&setup.name, i, &op.name),
            )
            .unwrap();
            let spec = program_spec(op, setup.wcs, &profile);
            if let Err(p) = camcraft_post::readback::check(&text, &op.path, &spec, &profile) {
                panic!("{} posted for {name} does not read back: {p}", op.name);
            }
            moves += op.path.len();
        }
    }
    moves
}

/// The example job's pocket clearing and parallel finish.
#[test]
fn every_program_reads_back_to_its_path() {
    let (job, _, ran) = example();
    assert!(reads_back_for_every_post(&job, 0, &ran) > 1000);
}

/// The example job with every operation smoothed and slowed at every corner:
/// its arcs, level and upright, and its moves cut where the feed changes,
/// read back for every post, each a cut of the path, and the job is fewer
/// moves than without, all of it still verified.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn smoothed_and_slowed_programs_read_back_to_their_paths() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    let text = text.replace("sled_base.step", "hinge_jig.step");
    let mut job = parse_job(&text, "rail-jig").unwrap();
    for op in &mut job.setups[0].operations {
        op.passes.smoothing = true;
        op.passes.feed_optimization = Some(FeedOptimization {
            only_inner_corners: false,
            ..FeedOptimization::default()
        });
    }
    let loaded = load_models(&job, &dir, &[0]).unwrap();
    let ran = run_setup(&job, 0, &crate::models_of(&loaded)).unwrap();
    assert_eq!(ran.result.verify.gouged, 0);
    let fitted: Vec<_> = ran
        .result
        .operations
        .iter()
        .filter_map(|op| op.smoothing)
        .collect();
    assert!(!fitted.is_empty());
    assert!(fitted.iter().any(|f| f.arcs > 0), "{fitted:?}");
    assert!(fitted.iter().all(|f| f.after <= f.before), "{fitted:?}");
    let slowed: u64 = ran
        .result
        .operations
        .iter()
        .filter_map(|op| op.corners)
        .map(|c| c.corners + c.arcs)
        .sum();
    assert!(slowed > 0);
    assert!(reads_back_for_every_post(&job, 0, &ran) > 100);
}

/// The lego brick's contour, as the command line's contour shape test runs it:
/// ramped down round the ring at three depths, with a profile's leads, upright
/// arcs among them.
#[test]
fn the_lego_contour_reads_back_for_every_post() {
    let text = format!(
        r#"
version = 1
tolerance = 0.05

[tools.quarter]
kind = "flat"
diameter = 6.35
number = 2
rpm = 16000

[[model]]
name = "lego"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"
margin = [50.8, 12.7, 5.08]

[[setup]]
name = "top"
models = ["lego"]
stocks = ["block"]

[setup.origin]
kind = "box-point"
of = "stock"
x = "min"
y = "min"
z = "min"

[[setup.operation]]
name = "contour"
strategy = "profile"
tool = "quarter"
heights = {{ bottom = {{ ref = "model-bottom", offset = 1.0 }} }}
passes = {{ feed = 3810.0, stepdown = 15.0 }}
linking = {{ entry = "ramp" }}
"#,
        crate::test_support::fixture("lego_4x2_01.step")
            .display()
            .to_string()
            .replace('\\', "/")
    );
    let job = parse_job(&text, "lego").unwrap();
    let loaded = load_models(&job, Path::new("."), &[0]).unwrap();
    let ran = run_setup(&job, 0, &crate::models_of(&loaded)).unwrap();
    assert!(reads_back_for_every_post(&job, 0, &ran) > 50);
}

/// Under stock standing 5 mm over the holes' rims, a cycle's R plane is
/// where the path stops coming down at rapid, a safe distance over the
/// stock, and not the drilling's own, 2 mm over the rim and so 3 mm into the
/// stock, where a cycle from it would rapid.
#[test]
fn a_cycle_rapids_no_lower_than_the_path_over_stock_above_the_rim() {
    let text = format!(
        r#"
version = 1
tolerance = 0.05

[tools.drill]
kind = "drill"
diameter = 6.0
angle = 118.0
number = 5
rpm = 3000
flute_length = 30.0
shank_diameter = 6.0
stickout = 40.0

[[model]]
name = "block"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 5.0]

[[setup]]
name = "top"
models = ["block"]
stocks = ["block"]

[[setup.operation]]
name = "drill"
strategy = "drill"
tool = "drill"
selection = {{ edges = [
  {{ model = "block", index = 0, at = [18.0, -22.0, 20.0] }},
  {{ model = "block", index = 0, at = [38.0, -22.0, 20.0] }},
] }}
passes = {{ feed = 300.0 }}
linking = {{ plunge_feed = 300.0 }}
"#,
        crate::test_support::fixture("ops_block.step")
            .display()
            .to_string()
            .replace('\\', "/")
    );
    let job = parse_job(&text, "over-the-rim").unwrap();
    let loaded = load_models(&job, Path::new("."), &[0]).unwrap();
    let ran = run_setup(&job, 0, &crate::models_of(&loaded)).unwrap();
    let op = &ran.result.operations[0];
    let StrategyDetail::Drill(report) = &op.detail else {
        unreachable!("a drilling: {:?}", op.detail);
    };
    // The drilling's own R plane, 2 mm over the rims, is in the stock.
    let stock_top = 25.0;
    assert!(report.holes.iter().all(|h| h.retract() < stock_top - 1.0));
    let mut profile = load_profile("masso", None).unwrap();
    profile.drill_cycles = true;
    let (text, _) = program(op, 54, &profile, "01-drill").unwrap();
    assert_eq!(text.matches(" R27.").count(), 2, "{text}");
    assert!(!text.contains(" R22."), "{text}");
}

/// A hole the holder check leaves undrilled is not drilled by the canned
/// cycles either: posted with a profile that takes cycles, the program read
/// back goes down the blind hole of `ops_2d`, 10 mm, and not the through hole,
/// 20 mm, which the drill's holder, 18 mm up, cannot go down. The simulator
/// cut the path, which skips it; a cycle there would be a cut nobody checked.
/// The report still has both holes, and says which was not drilled.
#[test]
fn a_hole_the_holder_skips_gets_no_cycle() {
    let ran = drilled_holes(
        "[tools.drill.holder]\nsegments = [{ length = 20.0, diameter = 22.0 }]",
        "",
        ", holder = { mode = \"trim\" }",
    );
    let op = &ran.result.operations[0];
    assert!(
        op.warnings
            .iter()
            .any(|w| w.contains("1 hole(s) not drilled")),
        "{:?}",
        op.warnings
    );
    let StrategyDetail::Drill(report) = &op.detail else {
        unreachable!("a drilling: {:?}", op.detail);
    };
    assert_eq!((report.holes.len(), &report.undrilled[..]), (2, &[0][..]));
    // The path goes down the blind hole alone, to its floor.
    let lowest = op
        .path
        .moves()
        .iter()
        .map(|m| m.to.z)
        .fold(f64::INFINITY, f64::min);
    assert!(
        (lowest - 10.0).abs() < 1e-6,
        "the path goes down to {lowest}"
    );

    let mut profile = load_profile("masso", None).unwrap();
    profile.drill_cycles = true;
    let (text, _) = program(op, 54, &profile, "01-drill").unwrap();
    // Down into a hole: a move to below the top, over its centre.
    let down_at = |x: f64, y: f64| {
        readback::read(&text)
            .unwrap()
            .iter()
            .any(|s| match &s.action {
                readback::Action::Move(m) => match m.to {
                    [Some(mx), Some(my), Some(mz)] => {
                        (mx - x).abs() < 1e-3 && (my - y).abs() < 1e-3 && mz < 20.0 - 1e-3
                    }
                    _ => false,
                },
                _ => false,
            })
    };
    assert!(
        down_at(-30.0, 35.0),
        "the blind hole is not drilled:\n{text}"
    );
    assert!(
        !down_at(-55.0, 35.0),
        "the hole the holder cannot reach is drilled by a cycle:\n{text}"
    );
    // Its one hole is a cycle: the path's pass, to its bottom from its R.
    assert_eq!(text.matches("G81").count(), 1, "{text}");
    assert!(text.contains("G81 X-30. Y35. Z10. R22."), "{text}");
}

/// A job of your own, each setup run and read back for every built-in post:
/// `CAMCRAFT_READBACK_JOB=path/to/job.camcraft cargo test -p camcraft-session
/// readback_job`. Nothing is checked when it is not set.
#[test]
fn readback_job_from_the_environment() {
    let Ok(path) = std::env::var("CAMCRAFT_READBACK_JOB") else {
        return;
    };
    let path = PathBuf::from(path);
    let job = crate::read_job(&path).unwrap();
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut moves = 0;
    for index in 0..job.setups.len() {
        let loaded = load_models(&job, dir, &[index]).unwrap();
        let ran = run_setup(&job, index, &crate::models_of(&loaded)).unwrap();
        moves += reads_back_for_every_post(&job, index, &ran);
    }
    println!("{moves} moves read back from {}", path.display());
    assert!(moves > 0, "nothing in {} to read back", path.display());
}
