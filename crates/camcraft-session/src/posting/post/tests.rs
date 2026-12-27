use std::sync::LazyLock;

use super::*;
use crate::test_support::run_small;
use crate::{load_models, parse_job, run_setup};
use camcraft_job::{Coolant, FeedOptimization, JobError, SpindleDirection};
use camcraft_post::work_zero::WorkZero;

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
/// what each test does with it, posting or tampering, it does to its copy. On
/// a coarse grid: they ask what is written of a path, not how well it cut.
pub(crate) fn example() -> (Job, PathBuf, Ran) {
    static EXAMPLE: LazyLock<(Job, PathBuf, Ran)> = LazyLock::new(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
        // The small fixture, so the test runs quickly.
        let text = text.replace("sled_base.step", "hinge_jig.step");
        let job = parse_job(&text, "rail-jig").unwrap();
        let loaded = load_models(&job, &dir, &[0]).unwrap();
        let ran =
            crate::runs::run::run_setup_coarsely(&job, 0, &crate::models_of(&loaded), &[]).unwrap();
        (job, dir, ran)
    });
    EXAMPLE.clone()
}

/// `op` as a program writes it with its tool T1, for a test that has no job
/// at hand.
pub(crate) fn alone(op: &OperationResult) -> Numbered<'_> {
    Numbered {
        op,
        tool: 1,
        called: op.tool_comment.clone(),
    }
}

/// `job` with number `n` typed for tool `tool` on its first NC program's
/// machine, as the app types it: the other tools keep the numbers they had.
pub(super) fn type_number(job: &mut Job, tool: &str, n: u32) {
    job.keep_tool_numbers();
    let machine = job.outputs[0].machine.clone();
    let machine = job.machines.get_mut(&machine).unwrap();
    machine.tool_numbers.insert(tool.into(), n);
}

pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-posting-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The example job with its one NC program writing into `dir`.
pub(super) fn into(mut job: Job, dir: &Path) -> Job {
    job.outputs[0].folder = Some(dir.display().to_string());
    job
}

/// What posting every NC program of `job` would write, each setup from `ran`
/// wherever it is asked for on the machine it ran for, files found from
/// `job_dir`.
pub(super) fn plan(job: &Job, ran: &Ran, job_dir: &Path) -> Result<Posting, SessionError> {
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let machine = ran.machine.as_deref();
    plan_posting(
        job,
        &outputs,
        &|i, m| (i == 0 && m == machine).then_some(ran),
        job_dir,
        None,
        None,
    )
}

/// A job saved by camcraft 0.16.1 in format 2 and posted with it, `camcraft
/// job --post`, which recorded what it posted: three NC programs, one on no
/// machine posting for Masso, one on a router posting for GRBL, and one on
/// the same router posting with a profile file of the job's own, a copy of
/// GRBL's.
const FORMAT_TWO_POSTED: &str = r#"version = 2
written_by = "camcraft 0.16.1+928ad16"
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
rpm = 18000

[machines.router]
spindle = "ER20"
fastest_feed = 6000.0

[[model]]
name = "board"
box = [40.0, 30.0, 10.0]

[[stock]]
name = "block"
kind = "around-models"
margin = [0.0, 0.0, 1.0]

[[setup]]
name = "top"
models = ["board"]
stocks = ["block"]

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"

[setup.operation.passes]
stepover = 1.0
feed = 1500.0
max_cut_step = 0.5

[[output]]
name = "masso"

[[output.setup]]
name = "top"
posted = "e410c4ebee8838d6d49edd3ecd0ec6175a4bee68b4beae2d20bde52464dcbd48"

[[output]]
name = "router"
post = "grbl"
machine = "router"
folder = "router"

[[output.setup]]
name = "top"
posted = "e4740d4192bec236e2273a3ff6ecce23c2b3a407cf779432d7c928d685aebd4c"

[[output]]
name = "mine"
post = "mine.toml"
machine = "router"
folder = "mine"

[[output.setup]]
name = "top"
posted = "fd722ecc3426137200dcdc849925c46663d056d856efc9dd05f1163bf5d0e978"
"#;

/// The SHA-256 of each program camcraft 0.16.1 posted of
/// [`FORMAT_TWO_POSTED`], by where it wrote it, its line naming the build
/// left out, and the lines saying its work zero that a program has had since
/// (decision 0101) left out of this build's.
const FORMAT_TWO_PROGRAMS: [(&str, &str); 3] = [
    (
        "top-01-face.nc",
        "c50117fe7a779d866ce5fe74a771126f865e2cde88531d9b0878227e8abdda55",
    ),
    (
        "router/top-01-face.nc",
        "191c231b451b51e1460be1acd7f8688f44472d99549f92bba1099754128f2c7c",
    ),
    (
        "mine/top-01-face.nc",
        "191c231b451b51e1460be1acd7f8688f44472d99549f92bba1099754128f2c7c",
    ),
];

/// A format-2 job read as this build's (decisions 0081 and 0091) posts the
/// very programs it posted: the NC program that named no machine on a
/// machine that says nothing but its post, the one on the router with the
/// router given its post, and the one on the router with another post, on a
/// copy of the router, which is another machine by name. Each reads as
/// needing posting again, as every program posted before format 4 does,
/// though it posts the same bytes. Saved in this build's format and read
/// again, it is the same job, and posts the same.
#[test]
fn a_format_two_job_posts_as_it_did() {
    use sha2::{Digest, Sha256};
    let dir = scratch("format-two");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../camcraft-post/profiles/grbl.toml"),
        dir.join("mine.toml"),
    )
    .unwrap();
    let path = dir.join("board.camcraft");
    std::fs::write(&path, FORMAT_TWO_POSTED).unwrap();
    let job = crate::read_job(&path).unwrap();
    let on: Vec<&str> = job.outputs.iter().map(|o| o.machine.as_str()).collect();
    assert_eq!(on, ["masso", "router", "router (mine)"]);
    let stands: Vec<crate::posting::fingerprint::Standing> = job
        .outputs
        .iter()
        .map(|o| crate::posting::fingerprint::standing(&job, o, &dir))
        .collect();
    use crate::posting::fingerprint::Standing::OutOfDate;
    // Format 4 (decision 0091) takes the fingerprint of a setup's new
    // shape, so what any build before it posted reads as changed, once.
    let out_of_date = || OutOfDate(vec!["top".into()]);
    assert_eq!(
        stands,
        [out_of_date(), out_of_date(), out_of_date()],
        "a job posted before format 4 reads as needing posting again"
    );

    let posted = |job: &Job| -> Vec<(String, String)> {
        let machines = |i: usize| -> Vec<Option<String>> {
            job.machines_of(i)
                .into_iter()
                .map(|m| m.map(str::to_string))
                .collect()
        };
        let loaded = load_models(job, &dir, &[0]).unwrap();
        let threads = camcraft_toolpath::threads::Threads::new(2).unwrap();
        let runs = crate::run_setups(
            job,
            &[0],
            &machines,
            &crate::models_of(&loaded),
            (
                &threads,
                &camcraft_toolpath::control::Control::simulate_coarsely,
            ),
            &mut crate::Store::default(),
            &mut |_| {},
        )
        .unwrap();
        let run_of = |i: usize, m: Option<&str>| {
            runs.iter()
                .find(|((j, n), _)| *j == i && n.as_deref() == m)
                .map(|(_, ran)| ran)
        };
        let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
        let p = plan_posting(job, &outputs, &run_of, &dir, None, None).unwrap();
        p.programs
            .iter()
            .map(|g| {
                let at = g.path.strip_prefix(&dir).unwrap();
                let at = at.to_string_lossy().replace('\\', "/");
                // The list of its tools, which it did not have, is its head
                // and a line for its one tool.
                let list = g.text.find("(Tools)\n(T1").unwrap();
                let end = list + g.text[list..].match_indices('\n').nth(1).unwrap().0 + 1;
                let text = format!("{}{}", &g.text[..list], &g.text[end..]);
                let held: String = text
                    .split_inclusive('\n')
                    .filter(|l| !l.contains(crate::BUILD_NAME))
                    .filter(|l| !l.starts_with("(Work zero G") && !l.starts_with("(Z0 is "))
                    // Nor did a change to a tool with no description name it.
                    .filter(|l| *l != "(flat-6)\n")
                    .map(|l| l.replace("fit tool 1: flat-6", "fit tool 1"))
                    .collect();
                let hash = Sha256::digest(held.as_bytes())
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                (at, hash)
            })
            .collect()
    };
    let held: Vec<(String, String)> = FORMAT_TWO_PROGRAMS
        .iter()
        .map(|(at, hash)| ((*at).to_string(), (*hash).to_string()))
        .collect();
    assert_eq!(posted(&job), held, "read from format 2");

    let saved = dir.join("saved.camcraft");
    crate::write_job(&saved, &job).unwrap();
    let text = std::fs::read_to_string(&saved).unwrap();
    assert!(text.contains(&format!("version = {}", camcraft_job::JOB_VERSION)));
    let again = crate::read_job(&saved).unwrap();
    assert_eq!(again, job, "{text}");
    assert_eq!(posted(&again), held, "saved in format 3");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job of each shape it makes, side by side, finished from above with a
/// ball: run, it fails no check and gouges nothing; posted twice, it posts
/// the same program byte for byte; saved and read again, it is the same job.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_job_of_each_shape_posts_the_same_each_time() {
    const SHAPES: &str = r#"version = 2
tolerance = 0.05

[tools.ball-6]
kind = "ball"
diameter = 6.0
rpm = 18000
flute_length = 30.0
shank_diameter = 6.0
stickout = 60.0

[[model]]
name = "cylinder"
shape = { kind = "cylinder", diameter = 30.0, height = 20.0 }
transform = { position = [20.0, 20.0, 0.0] }

[[model]]
name = "tube"
shape = { kind = "tube", outer = 30.0, inner = 16.0, height = 20.0 }
transform = { position = [60.0, 20.0, 0.0] }

[[model]]
name = "cone"
shape = { kind = "cone", bottom = 30.0, top = 0.0, height = 20.0 }
transform = { position = [100.0, 20.0, 0.0] }

[[model]]
name = "sphere"
shape = { kind = "sphere", diameter = 20.0 }
transform = { position = [20.0, 60.0, 0.0] }

[[model]]
name = "dome"
shape = { kind = "dome", diameter = 30.0 }
transform = { position = [60.0, 60.0, 0.0] }

[[model]]
name = "wedge"
shape = { kind = "wedge", length = 30.0, width = 30.0, height = 20.0 }
transform = { position = [85.0, 45.0, 0.0] }

[[stock]]
name = "block"
kind = "around-models"
margin = [4.0, 4.0, 1.0]

[[setup]]
name = "top"
models = ["cylinder", "tube", "cone", "sphere", "dome", "wedge"]
# Held from below (decision 0123): the roughing cuts the shapes free of the block, so CC121
# notes the hold rather than fails.
held_from_below = true
stocks = ["block"]

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "ball-6"

[setup.operation.passes]
stepover = 2.0
feed = 2000.0

[[output]]
name = "masso"

[[output.setup]]
name = "top"
"#;
    let dir = scratch("shapes");
    std::fs::create_dir_all(&dir).unwrap();
    let job = parse_job(SHAPES, "shapes").unwrap();
    let post = |job: &Job| -> Vec<String> {
        let loaded = load_models(job, &dir, &[0]).unwrap();
        let ran = run_setup(job, 0, &crate::models_of(&loaded)).unwrap();
        assert_eq!(ran.checks.failures().count(), 0, "{:?}", ran.checks);
        assert_eq!(ran.result.verify.gouged, 0);
        let p = plan(job, &ran, &dir).unwrap();
        p.programs.iter().map(|g| g.text.clone()).collect()
    };
    let first = post(&job);
    assert_eq!(first.len(), 1);
    assert!(
        first[0].lines().count() > 1000,
        "{} lines",
        first[0].lines().count()
    );
    assert_eq!(post(&job), first, "posted again");
    let saved = dir.join("shapes.camcraft");
    crate::write_job(&saved, &job).unwrap();
    let again = crate::read_job(&saved).unwrap();
    assert_eq!(again, job);
    assert_eq!(post(&again), first, "saved and read again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file names of what `p` would write.
pub(super) fn names(p: &Posting) -> Vec<String> {
    p.programs
        .iter()
        .map(|g| g.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

/// The same names and programs as the command line writes, into the NC
/// program's folder, one for each operation, each at its work offset; what
/// was posted is recorded; and posted again, its own files are replaced
/// without asking.
#[test]
fn a_posting_writes_a_program_per_operation() {
    let (job, job_dir, ran) = example();
    let dir = scratch("writes");
    let mut job = into(job, &dir);
    job.outputs[0].setups[0].wcs = 55;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(!p.needs_confirming(), "{:?}", p.refused);
    assert_eq!(names(&p), ["top-01-rough.nc", "top-02-finish.nc"]);
    assert!(
        p.programs
            .iter()
            .all(|g| g.path.parent() == Some(dir.as_path()))
    );
    assert_eq!(write_posting(&p, false).unwrap().programs, 2);
    let text = std::fs::read_to_string(&p.programs[0].path).unwrap();
    assert!(text.contains("G55") && !text.contains("G54"), "{text}");

    assert_eq!(p.posted.len(), 1);
    assert_eq!(
        (p.posted[0].output.as_str(), p.posted[0].setup.as_str()),
        ("masso", "top")
    );
    let mut recorded = job.clone();
    assert!(p.record(&mut recorded));
    assert_eq!(
        recorded.outputs[0].setups[0].posted.as_deref(),
        Some(p.posted[0].fingerprint.as_str())
    );
    assert!(!p.record(&mut recorded), "recorded once");

    assert_eq!(
        recorded.outputs[0].setups[0].posted_files.as_deref(),
        Some(p.posted[0].files.as_slice())
    );
    let files: Vec<&str> = p.posted[0].files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(files, ["top-01-rough.nc", "top-02-finish.nc"]);
    assert_eq!(
        p.posted[0].files[0].content,
        crate::posting::fingerprint::file_content(&p.programs[0].path).unwrap(),
        "the content recorded is the file's"
    );

    let again = plan(&recorded, &ran, &job_dir).unwrap();
    assert!(!again.needs_confirming());
    assert_eq!(write_posting(&again, false).unwrap().programs, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tool is posted under the number its NC program's machine gives it: its
/// tool change and length offset, the list at the program's top, and the file
/// named for it; a tool nothing numbers, one above. The run is the same.
#[test]
fn a_tool_is_posted_under_its_machines_number() {
    let (job, job_dir, ran) = example();
    let dir = scratch("machine-numbers");
    let mut job = into(job, &dir);
    job.outputs[0].files = Files::PerTool;
    let machine = job.outputs[0].machine.clone();
    let machine = job.machines.get_mut(&machine).unwrap();
    machine.tool_numbers.insert("rough-6-flat".into(), 7);
    job.validate().unwrap();
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(names(&p), ["top-01-T7.nc", "top-02-T8.nc"]);
    // Every tool word, in the tool change and the comment naming the
    // operation's tool, and every length offset (Masso's post writes none).
    let words = |text: &str| -> Vec<String> {
        text.lines()
            .flat_map(|l| l.split(|c: char| c.is_whitespace() || c == '(' || c == ')'))
            .filter(|w| w.starts_with('T') || w.starts_with('H'))
            .filter(|w| w.len() > 1 && w[1..].chars().all(|c| c.is_ascii_digit()))
            .map(str::to_string)
            .collect()
    };
    let (rough, finish) = (&p.programs[0].text, &p.programs[1].text);
    assert_eq!(words(rough), ["T7", "T7", "T7"], "{rough}");
    assert!(rough.contains("T7 M6"), "{rough}");
    assert_eq!(words(finish), ["T8", "T8", "T8"], "{finish}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What is recorded as posted is of what the programs were made from: each
/// model as it was loaded, as it is given, not its file read again; and the
/// machine profile file as it was read to render with, which the posting
/// names. With every file as it was, that is what reading them now gives, so
/// the command line and the app record the same.
#[test]
fn what_is_recorded_is_what_the_programs_were_made_from() {
    let (job, job_dir, ran) = example();
    let dir = scratch("made-from");
    std::fs::create_dir_all(&dir).unwrap();
    let mine = dir.join("mine.toml");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../camcraft-post/profiles/masso.toml"),
        &mine,
    )
    .unwrap();
    let mut job = into(job, &dir);
    let m = job.outputs[0].machine.clone();
    job.machines.get_mut(&m).unwrap().post = mine.display().to_string();
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let machine = ran.machine.as_deref();
    let runs = |i: usize, m: Option<&str>| (i == 0 && m == machine).then_some(&ran);
    let with = |models: &std::collections::HashMap<PathBuf, String>| {
        plan_posting_with(
            &job,
            &outputs,
            &runs,
            &job_dir,
            (None, None),
            &mut crate::posting::fingerprint::known(models),
        )
    };

    let loaded = load_models(&job, &job_dir, &[0]).unwrap();
    let as_loaded = with(&loaded.contents(&job, &job_dir)).unwrap();
    let read_now = plan_posting(&job, &outputs, &runs, &job_dir, None, None).unwrap();
    assert_eq!(as_loaded.posted.len(), 1);
    assert_eq!(as_loaded.posted, read_now.posted);
    assert_eq!(
        as_loaded.profiles,
        [(mine.clone(), file_content(&mine).unwrap())]
    );

    // The model as if its file had changed since it was loaded: recorded as
    // it was loaded, not as the file is.
    let changed = loaded
        .contents(&job, &job_dir)
        .into_keys()
        .map(|p| (p, "loaded before the file changed".to_string()))
        .collect();
    assert_ne!(with(&changed).unwrap().posted, read_now.posted);
    // A model not loaded: not posted, and said why.
    let err = with(&Default::default()).unwrap_err().to_string();
    assert!(err.contains("has not been read"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An NC program that writes one file for each setup writes one, named for
/// it, holding every operation in order: one header and one end, a tool
/// change for each tool; named as the NC program names the setup's files.
#[test]
fn a_posting_writes_one_program_for_a_setup_that_asks() {
    let (job, job_dir, ran) = example();
    let dir = scratch("one");
    let mut job = into(job, &dir);
    job.outputs[0].files = Files::PerSetup;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(!p.needs_confirming(), "{:?}", p.refused);
    assert_eq!(names(&p), ["top.nc"]);
    assert_eq!(p.programs[0].ops, ["rough", "finish"]);
    let text = &p.programs[0].text;
    assert!(text.starts_with("(top)\n"), "{text}");
    assert_eq!(text.matches("M30").count(), 1, "{text}");
    assert_eq!(text.matches("G21").count(), 1, "{text}");
    let rough = text.find("(rough - ").unwrap();
    let finish = text.find("(finish - ").unwrap();
    assert!(rough < finish, "{text}");
    assert_eq!(text.matches(" M6").count(), 2, "{text}");
    assert_eq!(write_posting(&p, false).unwrap().programs, 1);
    assert_eq!(std::fs::read_to_string(&p.programs[0].path).unwrap(), *text);

    job.outputs[0].setups[0].file = Some("sled_top".into());
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(names(&p), ["sled_top.nc"]);
    assert!(p.programs[0].text.starts_with("(sled_top)\n"));
    job.outputs[0].files = Files::PerOperation;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(names(&p), ["sled_top-01-rough.nc", "sled_top-02-finish.nc"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One program's operations are kept as they are named, a comma in a name
/// and all: an operation named "rough, top" is one operation of its file.
#[test]
fn an_operation_named_with_a_comma_is_one_operation() {
    let (job, job_dir, mut ran) = example();
    ran.result.operations[0].name = "rough, top".into();
    let dir = scratch("comma");
    let mut job = into(job, &dir);
    job.outputs[0].files = Files::PerSetup;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(p.programs[0].ops, ["rough, top", "finish"]);
    let file = crate::runs::report::file_report(&p.programs[0], &dir);
    assert_eq!(file.operations, ["rough, top", "finish"]);
}

/// An NC program that takes some of a setup's operations writes those
/// only: each numbered by its place in the setup, or, in one file, those
/// alone in it.
#[test]
fn a_posting_writes_only_the_operations_chosen() {
    let (mut job, job_dir, ran) = example();
    job.outputs[0].setups[0].operations = Some(vec!["finish".into()]);
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(names(&p), ["top-02-finish.nc"]);
    job.outputs[0].files = Files::PerSetup;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(names(&p), ["top.nc"]);
    assert_eq!(p.programs[0].ops, ["finish"]);
    assert!(!p.programs[0].text.contains("(rough - "));
    // None of them: nothing written of it, and it is still posted.
    job.outputs[0].setups[0].operations = Some(Vec::new());
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(p.programs.is_empty());
    assert_eq!(p.posted.len(), 1);
    // One the setup does not have is refused.
    job.outputs[0].setups[0].operations = Some(vec!["polish".into()]);
    assert!(matches!(
        plan(&job, &ran, &job_dir),
        Err(SessionError::Job(JobError::UnknownOutputOperation { .. }))
    ));
}

/// Two NC programs on machines of two posts write into one folder, each its
/// own files in its own post's words; the same setup in both, named apart,
/// one file for Masso and one for each of its two tools for GRBL, which
/// cannot change tools inside a program (decision 0111).
/// The machines say nothing but their posts, so the setup's run for one is
/// its run for the other.
#[test]
fn two_nc_programs_of_two_posts_write_into_one_folder() {
    let (job, job_dir, ran) = example();
    let dir = scratch("two-posts");
    let mut job = into(job, &dir);
    job.outputs[0].files = Files::PerSetup;
    job.machines
        .insert("grbl router".into(), camcraft_job::Machine::posting("grbl"));
    let mut grbl = job.outputs[0].clone();
    grbl.name = "grbl".into();
    grbl.machine = "grbl router".into();
    grbl.setups[0].file = Some("top-grbl".into());
    grbl.files = Files::PerTool;
    job.outputs.push(grbl);
    let mut on_grbl = ran.clone();
    on_grbl.machine = Some("grbl router".into());
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let runs = |i: usize, m: Option<&str>| {
        [&ran, &on_grbl]
            .into_iter()
            .find(|r| i == 0 && r.machine.as_deref() == m)
    };
    let p = plan_posting(&job, &outputs, &runs, &job_dir, None, None).unwrap();
    let grbl_ext = load_profile("grbl", None).unwrap().extension;
    assert_eq!(
        names(&p),
        [
            "top.nc".to_string(),
            format!("top-grbl-01-T1.{grbl_ext}"),
            format!("top-grbl-02-T2.{grbl_ext}")
        ]
    );
    assert_eq!(
        p.programs
            .iter()
            .map(|g| g.output.as_str())
            .collect::<Vec<_>>(),
        ["masso", "grbl", "grbl"]
    );
    assert_ne!(p.programs[0].profile, p.programs[1].profile);
    assert_eq!(write_posting(&p, false).unwrap().programs, 3);
    assert!(
        p.programs
            .iter()
            .all(|g| g.path.parent() == Some(dir.as_path()))
    );
    assert_eq!(p.posted.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two files of one name are refused before anything is written, rather
/// than the second silently replacing the first: two NC programs naming one
/// setup's files alike in one folder, and, written together into one folder,
/// two whose names come to one file there, as "top" and "TOP" do.
#[test]
fn two_programs_for_one_file_are_refused() {
    let (job, job_dir, ran) = example();
    let dir = scratch("same");
    let mut job = into(job, &dir);
    let mut other = job.outputs[0].clone();
    other.name = "again".into();
    job.outputs.push(other);
    let err = plan(&job, &ran, &job_dir).unwrap_err();
    assert!(
        matches!(err, SessionError::Job(JobError::SameFileName { .. })),
        "{err}"
    );

    // In folders of their own, but all written into one.
    job.outputs[1].folder = Some(dir.join("again").display().to_string());
    job.outputs[1].setups[0].file = Some("TOP".into());
    plan(&job, &ran, &job_dir).unwrap();
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let err = plan_posting(
        &job,
        &outputs,
        &|_, _| Some(&ran),
        &job_dir,
        Some(&dir),
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("NC program 'masso' setup 'top'") && err.contains("NC program 'again'"),
        "{err}"
    );
    assert!(!dir.exists(), "planning writes nothing");
}

/// A setup that did not pass is named, with what failed, before anything is
/// written.
#[test]
fn a_refused_setup_is_named_with_its_failures() {
    let (job, job_dir, mut ran) = example();
    ran.result.operations[0].sim.rapid_contacts = 1;
    ran.checks.groups[1].findings[0].level = crate::checks::Level::Fail;
    let dir = scratch("refused");
    let job = into(job, &dir);
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(p.needs_confirming());
    assert_eq!(p.refused.len(), 1);
    assert_eq!(p.refused[0].0, "top");
    assert!(!p.refused[0].1.is_empty());
    assert!(!dir.exists(), "planning writes nothing");
}

/// A setup is posted only from a run for its NC program's machine: one for
/// another, or none, is refused, naming both.
#[test]
fn a_run_for_another_machine_is_not_posted() {
    let (mut job, job_dir, ran) = example();
    job.machines.insert("other".into(), Default::default());
    job.outputs[0].machine = "other".into();
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let err = plan_posting(&job, &outputs, &|_, _| Some(&ran), &job_dir, None, None)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("setup 'top'") && err.contains("for machine 'other'"),
        "{err}"
    );
    let err = plan_posting(&job, &outputs, &|_, _| None, &job_dir, None, None).unwrap_err();
    assert!(matches!(err, SessionError::NotGenerated { .. }), "{err}");
}

/// A profile that cannot be loaded stops the posting before anything is
/// rendered or written, and says which NC program.
#[test]
fn a_bad_profile_writes_nothing() {
    let (job, job_dir, ran) = example();
    let dir = scratch("bad-profile");
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let err = plan_posting(
        &job,
        &outputs,
        &|_, _| Some(&ran),
        &job_dir,
        Some(&dir),
        Some("no-such"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("NC program 'masso'"), "{err}");
    assert!(!dir.exists());
}

/// The example job's operations as one program, for every built-in post:
/// as run, with another tool each; with one tool for both, at one speed and
/// at two; read back, each operation's motion is its own program's, and
/// what is written between them is the frame, line for line.
#[test]
fn one_program_is_its_operations_for_every_post() {
    let (job, _, ran) = example();
    let other_tools = ran.numbered(&job, &job.setups[0]);
    let at_speed = |rpm: u32| {
        let mut ran = ran.clone();
        ran.result.operations[1].rpm = rpm;
        ran
    };
    let rpm = ran.result.operations[0].rpm;
    let (one_speed, two_speeds) = (at_speed(rpm), at_speed(rpm + 1000));
    let one_tool = |ran| {
        let mut ops = Ran::numbered(ran, &job, &job.setups[0]);
        let first = (ops[0].tool, ops[0].called.clone());
        (ops[1].tool, ops[1].called) = first;
        ops
    };
    let (one_tool, two_speeds) = (one_tool(&one_speed), one_tool(&two_speeds));
    for name in builtin_posts() {
        let profile = load_profile(name, None).unwrap();
        for (what, operations) in [
            ("other tools", &other_tools),
            ("one tool", &one_tool),
            ("one tool at two speeds", &two_speeds),
        ] {
            // A post that cannot change tools inside a program cannot hold
            // two tools in one: refused, as the next two tests say.
            if what == "other tools" && !profile.changes_tools_in_program() {
                continue;
            }
            let moves = frames::one_program_is_its_operations(
                "top",
                54,
                &WorkZero::default(),
                operations,
                &profile,
            );
            assert!(moves > 1000, "{what} for {name}: {moves} moves compared");
        }
    }
}

/// The example job's two operations with a tool each, posted for the small
/// gantry mill's control, which has no tool change: as one program of the
/// setup, refused before anything is written, saying what to do instead; as
/// one file for each tool or for each operation, written, two files, each
/// read back to its own path with its own tool fitted before it starts.
#[test]
fn a_control_with_no_tool_change_gets_a_file_for_each_tool() {
    let (job, job_dir, ran) = example();
    let dir = scratch("no-tool-change");
    let mut job = into(job, &dir);
    let m = job.outputs[0].machine.clone();
    job.machines.get_mut(&m).unwrap().post = "cutcontrol".into();
    job.outputs[0].files = Files::PerSetup;
    let err = plan(&job, &ran, &job_dir).unwrap_err();
    assert!(matches!(err, SessionError::InOutput { .. }), "{err}");
    let said = err.to_string();
    assert!(
        said.contains("T1, T2") && said.contains("one file for each tool"),
        "{said}"
    );
    assert!(!dir.exists(), "planning writes nothing");

    let profile = load_profile("cutcontrol", None).unwrap();
    for (files, want) in [
        (Files::PerTool, ["top-01-T1.nc", "top-02-T2.nc"]),
        (Files::PerOperation, ["top-01-rough.nc", "top-02-finish.nc"]),
    ] {
        job.outputs[0].files = files;
        let p = plan(&job, &ran, &job_dir).unwrap();
        assert_eq!(names(&p), want, "{files:?}");
        for (g, op) in p.programs.iter().zip(&ran.numbered(&job, &job.setups[0])) {
            let spec = program_spec(op, 54, &work_zero(&job, &job.setups[0], &ran), &profile);
            readback::check(&g.text, &op.path, &spec, &profile)
                .unwrap_or_else(|e| panic!("{} does not read back: {e}", g.path.display()));
            assert!(
                !g.text.contains("M30") && !g.text.contains("M6"),
                "{}",
                g.text
            );
        }
    }
}

/// The example job's two operations with a tool each, posted for GRBL, whose
/// control stops for the operator to fit a tool but takes no jog and no new
/// zero while stopped (decision 0111): as one program of the setup, refused
/// before anything is written, saying to write one file for each tool; as one
/// file for each tool, two files, each read back to its own path, the stop
/// for its tool at its start and none after.
#[test]
fn a_control_that_cannot_zero_a_tool_mid_program_gets_a_file_for_each_tool() {
    let (job, job_dir, ran) = example();
    let dir = scratch("grbl-tools");
    let mut job = into(job, &dir);
    let m = job.outputs[0].machine.clone();
    job.machines.get_mut(&m).unwrap().post = "grbl".into();
    job.outputs[0].files = Files::PerSetup;
    let err = plan(&job, &ran, &job_dir).unwrap_err();
    let said = err.to_string();
    assert!(
        said.contains("T1, T2") && said.contains("one file for each tool"),
        "{said}"
    );
    assert!(!dir.exists(), "planning writes nothing");

    let profile = load_profile("grbl", None).unwrap();
    job.outputs[0].files = Files::PerTool;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(names(&p), ["top-01-T1.nc", "top-02-T2.nc"]);
    for (g, op) in p.programs.iter().zip(&ran.numbered(&job, &job.setups[0])) {
        let spec = program_spec(op, 54, &work_zero(&job, &job.setups[0], &ran), &profile);
        readback::check(&g.text, &op.path, &spec, &profile)
            .unwrap_or_else(|e| panic!("{} does not read back: {e}", g.path.display()));
        assert_eq!(
            g.text.lines().filter(|l| *l == "M0").count(),
            1,
            "{}",
            g.text
        );
    }
}

/// A setup posted by a build before files were recorded (0.24.0 or earlier:
/// a fingerprint, no files) is taken to have written the programs camcraft
/// wrote that are named as it names its own, as every posting was before
/// ([decision 0112]'s rule for jobs saved before it).
/// Its posting removes the programs an earlier one of its setup wrote that it
/// does not: one file for each tool, and the second operation's tool
/// renumbered from T2 to T3, leaves `top-02-T3.nc` and not `top-02-T2.nc`
/// beside it, nor `top.nc`, a program of the setup as one file wrote. What
/// it did not write is left: a file named as its programs are that does
/// not begin as camcraft's, which it says it left; one of another setup's
/// files, `bottom-01-T1.nc`; one another NC program in the folder names its
/// own, `top-05-side.nc`, though it is named as this setup's might be; one
/// of another extension. Posted again as it is, nothing is removed.
#[test]
fn a_posting_removes_its_own_programs_it_no_longer_writes() {
    let (job, job_dir, ran) = example();
    let first = 1;
    let dir = scratch("stale");
    let mut job = into(job, &dir);
    job.outputs[0].files = Files::PerTool;
    job.outputs[0].setups[0].posted = Some("as 0.24.0 recorded it".into());
    let mut other = job.outputs[0].clone();
    other.name = "other".into();
    other.files = Files::PerSetup;
    other.setups[0].file = Some("top-05-side".into());
    job.outputs.push(other);
    let post = |job: &Job, ran: &Ran| {
        let machine = ran.machine.as_deref();
        plan_posting(
            job,
            &[&job.outputs[0]],
            &|i, m| (i == 0 && m == machine).then_some(ran),
            &job_dir,
            None,
            None,
        )
        .unwrap()
    };
    let p = post(&job, &ran);
    let t = |n: u32| format!("top-02-T{n}.nc");
    assert_eq!(names(&p), [format!("top-01-T{first}.nc"), t(first + 1)]);
    let w = write_posting(&p, false).unwrap();
    assert_eq!((w.programs, w.removed.len()), (2, 0), "{w:?}");
    assert!(w.warnings.is_empty(), "{:?}", w.warnings);

    let file = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    file(
        "top.nc",
        "(top)\n(camcraft 0.18.0+0123abc)\nN10 G90 G94 G17\n",
    );
    file("top-03-T9.nc", "(by hand)\nG0 X0 Y0\n");
    file("bottom-01-T1.nc", "(bottom-01-T1)\n(camcraft 0.19.1)\n");
    file("top-05-side.nc", "(top-05-side)\n(camcraft 0.19.1)\n");
    let old = dir.join(t(first + 1)).with_extension("tap");
    std::fs::copy(dir.join(t(first + 1)), &old).unwrap();

    type_number(&mut job, "finish-6-ball", first + 2);
    let p = post(&job, &ran);
    assert_eq!(names(&p), [format!("top-01-T{first}.nc"), t(first + 2)]);
    let w = write_posting(&p, false).unwrap();
    assert_eq!(w.programs, 2);
    let removed: Vec<(&str, String)> = w
        .removed
        .iter()
        .map(|(o, p)| {
            (
                o.as_str(),
                p.file_name().unwrap().to_string_lossy().into_owned(),
            )
        })
        .collect();
    assert_eq!(
        removed,
        [("masso", t(first + 1)), ("masso", "top.nc".to_string())]
    );
    assert_eq!(w.warnings.len(), 1, "{:?}", w.warnings);
    assert!(
        w.warnings[0].contains("top-03-T9.nc is not this posting's and was left"),
        "{}",
        w.warnings[0]
    );
    let mut left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    let mut want = vec![
        "bottom-01-T1.nc".to_string(),
        format!("top-01-T{first}.nc"),
        t(first + 2),
        old.file_name().unwrap().to_string_lossy().into_owned(),
        "top-03-T9.nc".into(),
        "top-05-side.nc".into(),
    ];
    want.sort();
    assert_eq!(left, want);

    let w = write_posting(&post(&job, &ran), false).unwrap();
    assert!(w.removed.is_empty(), "{w:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `n` operations made of the example job's two, each a copy of the rough
/// (`r`) or the finish (`f`) with a tool number of its own, in order: the job
/// with them as its setup's operations, and its run with their results.
fn copies(of: &[(char, u32)]) -> (Job, PathBuf, Ran) {
    let (mut job, job_dir, mut ran) = example();
    let ops = job.setups[0].operations.clone();
    let results = ran.result.operations.clone();
    job.setups[0].operations.clear();
    ran.result.operations.clear();
    for (k, &(which, tool)) in of.iter().enumerate() {
        let i = usize::from(which == 'f');
        let mut op = ops[i].clone();
        op.name = format!("{}-{}", ops[i].name, k + 1);
        let mut result = results[i].clone();
        result.name = op.name.clone();
        // A tool of its own for each number asked for.
        let name = format!("t{tool}");
        let spec = job.tools[op.tool.as_deref().unwrap()].clone();
        job.tools.entry(name.clone()).or_insert(spec);
        type_number(&mut job, &name, tool);
        op.tool = Some(name);
        job.setups[0].operations.push(op);
        ran.result.operations.push(result);
    }
    (job, job_dir, ran)
}

/// A setup of five operations on three tools, one of them used again after
/// the others, written one file for each tool: four files, in the order they
/// are cut, each named for its place and its tool and holding its tool's run
/// of operations in the setup's order, never gathered; each whole by itself,
/// from the spindle starting and the first approach from the top to the
/// spindle and coolant off and the tool raised, and each read back, each
/// operation against its own path. Its helices are straight moves, its arcs
/// level.
#[test]
fn a_file_for_each_tool_keeps_the_setups_order() {
    let (job, job_dir, ran) = copies(&[('r', 1), ('r', 1), ('f', 2), ('r', 3), ('f', 1)]);
    let dir = scratch("per-tool");
    let mut job = into(job, &dir);
    let m = job.outputs[0].machine.clone();
    job.machines.get_mut(&m).unwrap().post = "cutcontrol".into();
    job.outputs[0].files = Files::PerTool;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(
        names(&p),
        [
            "top-01-T1.nc",
            "top-02-T2.nc",
            "top-03-T3.nc",
            "top-04-T1.nc"
        ]
    );
    let held: Vec<&[String]> = p.programs.iter().map(|g| g.ops.as_slice()).collect();
    assert_eq!(
        held,
        [
            &["rough-1", "rough-2"][..],
            &["finish-3"],
            &["rough-4"],
            &["finish-5"]
        ]
    );
    let profile = load_profile("cutcontrol", None).unwrap();
    let numbered = ran.numbered(&job, &job.setups[0]);
    let by_name = |n: &str| numbered.iter().find(|op| op.name == n).unwrap();
    for g in &p.programs {
        let ops: Vec<&Numbered<'_>> = g.ops.iter().map(|n| by_name(n)).collect();
        let specs: Vec<ProgramSpec> = ops
            .iter()
            .map(|op| program_spec(op, 54, &work_zero(&job, &job.setups[0], &ran), &profile))
            .collect();
        let parts: Vec<_> = ops.iter().map(|op| &*op.path).zip(&specs).collect();
        readback::check_all(&g.text, &parts, &profile)
            .unwrap_or_else(|e| panic!("{} does not read back: {e}", g.path.display()));
        // Whole by itself: its own name, its one tool said, the spindle
        // started before the first move, which goes across at the top; and
        // at its end the spindle stopped, the tool raised, the coolant off.
        let stem = g.path.file_stem().unwrap().to_string_lossy();
        let lines: Vec<&str> = g.text.lines().collect();
        assert_eq!(lines[0], format!("({stem})"), "{}", g.text);
        let tool = ops[0].tool;
        assert_eq!(
            g.text
                .matches(&format!("(fit tool {tool} and zero it"))
                .count(),
            1,
            "{}",
            g.text
        );
        let moves = |l: &&str| {
            ["G0 ", "G1 ", "G2 ", "G3 ", "X", "Y", "Z"]
                .iter()
                .any(|w| l.starts_with(w))
        };
        let spindle = lines.iter().position(|l| l.ends_with(" M3")).unwrap();
        let first_move = lines.iter().position(moves).unwrap();
        assert!(spindle < first_move, "{}", g.text);
        assert!(lines[first_move].starts_with("G0 X"), "{}", g.text);
        assert_eq!(
            lines[lines.len() - 3..],
            ["M5", "G53 G0 Z0", "M9"],
            "{}",
            g.text
        );
        assert!(
            !g.text.contains("M30") && !g.text.contains("M6"),
            "{}",
            g.text
        );
        // A helix only as straight moves: every arc read back is level.
        for s in readback::read(&g.text).unwrap() {
            if let readback::Action::Move(m) = &s.action
                && let Some(turn) = m.arc
            {
                let along = |p: &readback::Position| {
                    p.iter()
                        .zip(turn.normal.to_array())
                        .map(|(v, n)| v.unwrap_or(0.0) * n)
                        .sum::<f64>()
                };
                assert!(
                    (along(&m.to) - along(&m.from)).abs() < 1e-9,
                    "line {}: a helix in {}",
                    s.line,
                    g.path.display()
                );
            }
        }
    }
    assert_eq!(write_posting(&p, false).unwrap().programs, 4);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A setup's listing is what posting writes for the first NC program that
/// writes it on its run's machine, file by file, the same names and the same
/// text; each line that moves along a path says which move of which of the
/// setup's operations it does, numbered as the run numbers them, every
/// operation's every line in its own file, in the order they are cut. Run
/// for no machine, it is one program for the default post.
#[test]
fn a_listing_is_what_posting_writes_with_each_lines_move() {
    let (job, job_dir, ran) = copies(&[('r', 1), ('r', 1), ('f', 2), ('r', 3), ('f', 1)]);
    let dir = scratch("listing");
    let mut job = into(job, &dir);
    let m = job.outputs[0].machine.clone();
    job.machines.get_mut(&m).unwrap().post = "cutcontrol".into();
    job.outputs[0].files = Files::PerTool;
    let p = plan(&job, &ran, &job_dir).unwrap();
    let listed = listing(&job, &job.setups[0], &ran, &job_dir).unwrap();
    assert_eq!(listed.output.as_deref(), Some(job.outputs[0].name.as_str()));
    assert_eq!(
        listed.profile,
        load_profile("cutcontrol", None).unwrap().name
    );
    let files: Vec<&str> = listed.programs.iter().map(|g| g.file.as_str()).collect();
    assert_eq!(files, names(&p));
    let held: [&[u32]; 4] = [&[0, 1], &[2], &[3], &[4]];
    for ((g, posted), ops) in listed.programs.iter().zip(&p.programs).zip(held) {
        assert_eq!(g.text, posted.text, "{}", g.file);
        assert_eq!(g.lines.len(), g.text.lines().count());
        let mut said: Vec<u32> = g.lines.iter().flatten().map(|s| s.op).collect();
        said.dedup();
        assert_eq!(said, ops, "{}", g.file);
        // Each operation's moves, in order, up to its last.
        for &op in ops {
            let moves: Vec<u32> = g
                .lines
                .iter()
                .flatten()
                .filter(|s| s.op == op)
                .map(|s| s.first)
                .collect();
            assert!(moves.windows(2).all(|w| w[0] <= w[1]), "{}", g.file);
            let len = ran.result.operations[op as usize].path.len();
            assert_eq!(moves.last().map(|&k| k as usize), Some(len - 1));
        }
    }

    let mut alone = ran.clone();
    alone.machine = None;
    let listed = listing(&job, &job.setups[0], &alone, &job_dir).unwrap();
    assert_eq!(listed.output, None);
    assert_eq!(
        listed.profile,
        load_profile(DEFAULT_POST, None).unwrap().name
    );
    let [one] = listed.programs.as_slice() else {
        panic!("{} programs", listed.programs.len());
    };
    let mut said: Vec<u32> = one.lines.iter().flatten().map(|s| s.op).collect();
    said.dedup();
    assert_eq!(said, [0, 1, 2, 3, 4]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A program's work zero is measured against the stock as it stands in the
/// setup, the zero at nought: zeroed 1.5 mm under the stock's top at its
/// front left corner, the stock's corner is at nought across and 1.5 mm
/// above, and the program says where Z0 is from both its bottom and its top.
#[test]
fn the_work_zero_is_measured_against_the_stock_as_it_stands() {
    use camcraft_job::{Along, BoxOf, Origin};
    let (mut job, dir, _) = example();
    job.setups[0].origin = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Min,
        y: Along::Min,
        z: Along::Max,
        offset: [0.0, 0.0, -1.5],
    };
    let loaded = load_models(&job, &dir, &[0]).unwrap();
    let ran = run_setup(&job, 0, &crate::models_of(&loaded)).unwrap();
    let zero = work_zero(&job, &job.setups[0], &ran);
    let s = zero.stock.unwrap();
    assert!(s.min.x.abs() < 1e-9 && s.min.y.abs() < 1e-9, "{s:?}");
    assert!((s.max.z - 1.5).abs() < 1e-9, "{s:?}");
    let height = s.max.z - s.min.z;
    let profile = load_profile("masso", None).unwrap();
    let (text, _) = program(
        &alone(&ran.result.operations[0]),
        54,
        &zero,
        &profile,
        "01-rough",
    )
    .unwrap();
    let want = format!(
        "(Z0 is {} mm above the bed and 1.5 mm below the top of the stock.)",
        format!("{:.3}", height - 1.5)
            .trim_end_matches('0')
            .trim_end_matches('.')
    );
    assert!(text.lines().any(|l| l == want), "{want}\n{text}");
}

/// A profile with nothing to take the tool clear between two operations
/// cannot post a setup as one program, and says so.
#[test]
fn one_program_needs_a_safe_retract() {
    let (job, _, ran) = example();
    let mut profile = load_profile("masso", None).unwrap();
    profile.safe_retract.clear();
    let numbered = ran.numbered(&job, &job.setups[0]);
    let ops: Vec<&Numbered<'_>> = numbered.iter().collect();
    let err = setup_program(&ops, 54, &WorkZero::default(), &profile, "top").unwrap_err();
    assert!(err.to_string().contains("no safe retract"), "{err}");
}

/// `ops_3d`'s pocket finished in parallel passes with a ball held close,
/// trimmed where what holds it would meet the part, and NC programs `outputs`
/// of it: each name, machine, and the name its setup's files are named
/// after. Its machines: `nose`, a spindle whose nose is a broad cylinder low
/// over the tool, and `bare`, with nothing said of it.
fn on_machines(outputs: &[(&str, &str, &str)]) -> (Job, PathBuf) {
    let text = format!(
        r#"
version = 3
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 6.0
flute_length = 3.0
stickout = 4.0

[machines.nose]
nose = [{{ length = 30.0, diameter = 30.0 }}]

[machines.bare]
description = "nothing said of it"

[[model]]
name = "part"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"

[[setup]]
name = "top"
models = ["part"]
stocks = ["block"]

# Its shank, as wide as its cut: only what holds it can meet the part.
[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "ball"
passes = {{ stepover = 2.0, feed = 2000.0, holder = {{ mode = "trim", shank_clearance = 0.0 }} }}
"#,
        crate::test_support::fixture("ops_3d.step")
            .display()
            .to_string()
            .replace('\\', "/")
    );
    let mut job = parse_job(&text, "machines").unwrap();
    job.outputs = outputs
        .iter()
        .map(|&(name, machine, file)| {
            let mut o = NcProgram::new(name, machine);
            let mut entry = OutputSetup::new("top");
            entry.file = Some(file.into());
            o.setups.push(entry);
            o
        })
        .collect();
    job.validate().unwrap();
    (job, PathBuf::from("."))
}

/// Each run `job` asks for of its one setup: one for each machine among
/// its NC programs, each by the machine's name.
fn runs_of(job: &Job, job_dir: &Path) -> Vec<(Option<String>, Ran)> {
    let loaded = load_models(job, job_dir, &[0]).unwrap();
    let models = crate::models_of(&loaded);
    job.machines_of(0)
        .into_iter()
        .map(|m| {
            let control = camcraft_toolpath::control::Control::new(job.setups[0].operations.len());
            control.simulate_coarsely();
            let ran = crate::run_setup_watched(
                job,
                0,
                m,
                &models,
                &[],
                crate::LaidOut::Nothing,
                &control,
                &camcraft_toolpath::threads::Threads::all().unwrap(),
                &mut |_| {},
            )
            .unwrap();
            (m.map(str::to_string), ran)
        })
        .collect()
}

/// A setup two NC programs cut on two machines is generated once for each,
/// and the machine changes the moves where the holder is kept off the part:
/// each program is its own run's, read back to its own path and not to the
/// other's. Two NC programs on one machine share one run.
#[test]
fn a_setup_is_generated_for_each_machine_it_is_cut_on() {
    let (job, job_dir) = on_machines(&[("A", "nose", "top-a"), ("B", "bare", "top-b")]);
    assert_eq!(job.machines_of(0), [Some("nose"), Some("bare")]);
    let runs = runs_of(&job, &job_dir);
    assert_eq!(runs.len(), 2);
    let path = |m: &str| {
        let (_, ran) = runs.iter().find(|(n, _)| n.as_deref() == Some(m)).unwrap();
        assert_eq!(ran.machine.as_deref(), Some(m));
        &ran.result.operations[0].path
    };
    let (nose, bare) = (path("nose"), path("bare"));
    assert!(
        nose != bare,
        "the nose trims the finish: {} moves on it, {} without",
        nose.len(),
        bare.len(),
    );
    let outputs: Vec<&NcProgram> = job.outputs.iter().collect();
    let p = plan_posting(
        &job,
        &outputs,
        &|i, m| {
            runs.iter()
                .find(|(n, _)| i == 0 && n.as_deref() == m)
                .map(|(_, r)| r)
        },
        &job_dir,
        Some(&scratch("machines")),
        None,
    )
    .unwrap();
    let profile = load_profile("masso", None).unwrap();
    for (file, own, other) in [
        ("top-a-01-finish.nc", "nose", "bare"),
        ("top-b-01-finish.nc", "bare", "nose"),
    ] {
        let g = p.programs.iter().find(|g| g.path.ends_with(file)).unwrap();
        let (_, ran) = runs
            .iter()
            .find(|(n, _)| n.as_deref() == Some(own))
            .unwrap();
        let spec = program_spec(
            &ran.numbered(&job, &job.setups[0])[0],
            54,
            &work_zero(&job, &job.setups[0], ran),
            &profile,
        );
        camcraft_post::readback::check(&g.text, path(own), &spec, &profile).unwrap();
        assert!(
            camcraft_post::readback::check(&g.text, path(other), &spec, &profile).is_err(),
            "{file} reads back to the other machine's path"
        );
    }

    let (job, _) = on_machines(&[("A", "bare", "top-a"), ("B", "bare", "top-b")]);
    assert_eq!(job.machines_of(0), [Some("bare")]);
}

#[test]
fn a_program_renders_from_a_run() {
    let ran = run_small();
    let profile = load_profile("masso", None).unwrap();
    let op = &alone(&ran.result.operations[0]);
    let (text, report) = program(op, 54, &WorkZero::default(), &profile, "01-finish").unwrap();
    assert!(text.contains("G54"));
    assert!(report.motion_blocks > 10);
    let word = |w: &str| text.split_whitespace().any(|x| x == w);
    assert!(word("M3") && !word("M8"), "{text}");
}

/// `ops_2d`'s through hole, 16 across at (-55, 35) and 20 deep, and its blind
/// hole, 14 across at (-30, 35) and 10 deep, drilled with a 6 mm drill held
/// 18 mm out of `holder`, the operation's own settings `drilling` and its
/// `passes` added, and run.
pub(crate) fn drilled_holes(holder: &str, drilling: &str, passes: &str) -> Ran {
    let text = format!(
        r#"
version = 1
tolerance = 0.05

[tools.drill]
kind = "drill"
diameter = 6.0
angle = 118.0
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
    let plain = &alone(&ran.result.operations[0]);
    let mut profile = load_profile("masso", None).unwrap();
    let (moves, _) = program(plain, 54, &WorkZero::default(), &profile, "01-holes").unwrap();
    assert!(!moves.contains("G81"), "{moves}");
    profile.drill_cycles = true;
    let (cycles, _) = program(plain, 54, &WorkZero::default(), &profile, "01-holes").unwrap();
    assert!(cycles.contains("G81 X-55. Y35. Z0. R22."), "{cycles}");
    // The second from where the path stops coming down at rapid: its R
    // plane, as the first's, a pass that starts clear of the part being come
    // down onto at rapid (decision 0046).
    assert!(cycles.contains("G81 X-30. Y35. Z10. R22."), "{cycles}");
    assert_eq!(cycles.matches(" R22.").count(), 2, "{cycles}");
    assert!(cycles.contains("G80"), "{cycles}");

    let pecked = drilled_holes("", "peck = 4.0", "");
    let (cycles, _) = program(
        &alone(&pecked.result.operations[0]),
        54,
        &WorkZero::default(),
        &profile,
        "01-holes",
    )
    .unwrap();
    assert!(cycles.contains("G83 X-55. Y35. Z0. R22. Q4."), "{cycles}");

    // A report saying it pecks where its path does not: what is posted is
    // the path, as its moves.
    let mut said = plain.op.clone();
    if let StrategyDetail::Drill(r) = &mut said.detail {
        r.peck = Some(4.0);
    }
    let (text, _) = program(
        &alone(&said),
        54,
        &WorkZero::default(),
        &profile,
        "01-holes",
    )
    .unwrap();
    assert!(!text.contains("G8"), "{text}");
}

/// A dwell of nothing is no dwell: with cycles on, a drilling that says
/// `dwell = 0` posts what one that says none posts, a `G81` and not a `G82
/// … P0`, and pecking, still a `G83`.
#[test]
fn a_dwell_of_nothing_posts_as_none() {
    let mut profile = load_profile("masso", None).unwrap();
    profile.drill_cycles = true;
    for peck in ["", "peck = 4.0\n"] {
        let posted = |dwell: &str| {
            let ran = drilled_holes("", &format!("{peck}{dwell}"), "");
            program(
                &alone(&ran.result.operations[0]),
                54,
                &WorkZero::default(),
                &profile,
                "01-holes",
            )
            .unwrap()
            .0
        };
        let none = posted("");
        assert!(none.contains("G81") || none.contains("G83"), "{none}");
        assert_eq!(posted("dwell = 0.0"), none);
    }
}

/// A drilling's pause at each hole's bottom is in its time on a machine,
/// at the machine's pace and at the feeds asked alike: half a second at each
/// of its two holes is a second more than its moves take. Without a pause,
/// its time is its moves'.
#[test]
fn a_drillings_pauses_are_in_its_time() {
    use camcraft_job::Motion;
    use camcraft_toolpath::path::motion::plan;
    let motion = Motion {
        top_speed: [5000.0; 3],
        acceleration: [500.0; 3],
        junction_deviation: 0.01,
    };
    let paused = drilled_holes("", "dwell = 0.5", "");
    let op = &paused.result.operations[0];
    let moves = plan(&op.path, &motion);
    let worked = crate::checks::chips::Worked::of(
        op,
        0,
        Some(&motion),
        &crate::checks::chips::Stock::default(),
    );
    let planned = worked.planned.unwrap();
    assert!((planned.seconds() - moves.seconds() - 1.0).abs() < 1e-9);
    assert!((planned.asked_seconds() - moves.asked_seconds() - 1.0).abs() < 1e-9);

    let plain = drilled_holes("", "", "");
    let op = &plain.result.operations[0];
    let worked = crate::checks::chips::Worked::of(
        op,
        0,
        Some(&motion),
        &crate::checks::chips::Stock::default(),
    );
    let planned = worked.planned.unwrap();
    assert!((planned.seconds() - plan(&op.path, &motion).seconds()).abs() < 1e-12);
}

/// A tool's spindle direction and coolant reach the program.
#[test]
fn a_tools_direction_and_coolant_are_posted() {
    let ran = run_small();
    let profile = load_profile("masso", None).unwrap();
    let mut op = ran.result.operations.first().unwrap().clone();
    op.spindle = SpindleDirection::CounterClockwise;
    op.coolant = Coolant::Mist;
    let (text, _) = program(&alone(&op), 54, &WorkZero::default(), &profile, "01-finish").unwrap();
    let word = |w: &str| text.split_whitespace().any(|x| x == w);
    assert!(word("M4") && !word("M3"), "{text}");
    assert!(word("M7") && word("M9"), "{text}");
}

/// Every operation of setup `index` of `job`, as run, posted for every
/// built-in machine and read back as a controller would, cuts the path it was
/// posted from. Says how many moves were read back, so a run with nothing in
/// it does not pass for one that checked something.
fn reads_back_for_every_post(job: &Job, index: usize, ran: &Ran) -> usize {
    let setup = &job.setups[index];
    let mut moves = 0;
    for name in builtin_posts() {
        let profile = load_profile(name, None).unwrap();
        for (i, op) in ran.numbered(job, setup).iter().enumerate() {
            let (text, _) = program(
                op,
                DEFAULT_WCS,
                &work_zero(job, setup, ran),
                &profile,
                &program_name(&setup.name, i, &op.name),
            )
            .unwrap();
            let spec = program_spec(op, DEFAULT_WCS, &work_zero(job, setup, ran), &profile);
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

/// Under stock standing 5 mm over the holes' rims, each hole is drilled
/// from the stock's top, its R plane 2 mm over that and not over the rim,
/// 3 mm into the stock; a cycle's R plane is where the path stops coming
/// down at rapid, the same, and nothing posted rapids into the stock.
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
    // The drilling's own R plane, 2 mm over the stock, not over the rims.
    let stock_top = 25.0;
    assert!(
        report
            .holes
            .iter()
            .all(|h| (h.start - stock_top).abs() < 1e-3 && (h.top - 20.0).abs() < 1e-6),
        "{:?}",
        report.holes
    );
    let mut profile = load_profile("masso", None).unwrap();
    profile.drill_cycles = true;
    let (text, _) = program(&alone(op), 54, &WorkZero::default(), &profile, "01-drill").unwrap();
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
            .any(|w| w.contains("1 hole is not drilled")),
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
    let (text, _) = program(&alone(op), 54, &WorkZero::default(), &profile, "01-drill").unwrap();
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
/// --lib readback_job -- --ignored`. It fails when no job is named.
#[test]
#[ignore = "a tool, run by hand: reads back the job named in CAMCRAFT_READBACK_JOB"]
fn readback_job_from_the_environment() {
    let path = std::env::var("CAMCRAFT_READBACK_JOB")
        .unwrap_or_else(|_| panic!("name the job to read back in CAMCRAFT_READBACK_JOB"));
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
