//! The files a job wrote, as the app keeps them ([decision 0112]): two jobs
//! in one folder, a job posted from changes that were not saved, a job saved
//! as another file, an NC program that posts by itself with a file in the
//! way, and a job closed while it generates.
//!
//! Each job here is a small wedge roughed and finished, generated, posted and
//! looked at as the app does those: the worker's own code renders, writes and
//! looks at the files.
//!
//! [decision 0112]: ../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md

use std::path::{Path, PathBuf};

use super::*;
use camcraft_session::{NotOurs, Posting};

use crate::worker::{Reply, Request, execute};

/// A wedge roughed and finished, one NC program writing one file for its
/// setup beside the job, as a new job's does; `SETUP` stands for the setup's
/// name.
const JOB: &str = r#"
version = 9
tolerance = 0.05

[tools.ball-6]
kind = "ball"
diameter = 6.0
rpm = 18000
flute_length = 35.0
shank_diameter = 6.0
stickout = 45.0

[tools.flat-6]
kind = "flat"
diameter = 6.0
rpm = 18000
flute_length = 35.0
shank_diameter = 6.0
stickout = 45.0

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
name = "SETUP"
# Held from below (decision 0123): the roughing cuts the wedge free of the block, so CC121
# notes the hold rather than fails.
held_from_below = true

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

[[machine]]
name = "router"
files = "per-setup"

[[machine.program]]
setup = "SETUP"
"#;

/// The job, its setup named `setup`, its finish fed at `feed`.
fn job(setup: &str, feed: u32) -> Job {
    let text = JOB
        .replace("SETUP", setup)
        .replace("feed = 1700.0", &format!("feed = {feed}.0"));
    toml::from_str(&text).unwrap()
}

/// A folder of the test's own holding the wedge as `part.stl`.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "camcraft-posted-files-{name}-{}",
        std::process::id()
    ));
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
    doc.work_out_expressions();
    doc.invalidate_changed_operations();
    doc.checkpoint();
}

/// `job` opened as the file at `path`, its models loaded.
fn opened(id: u64, path: &Path, job: Job) -> Document {
    let mut doc = Document::opened(id, Some(path.to_path_buf()), job);
    frame(&mut doc);
    doc
}

/// The job file at `path` opened as the app opens it, its models loaded.
fn open_file(path: &Path) -> Document {
    let text = std::fs::read_to_string(path).unwrap();
    opened(1, path, camcraft_session::parse_job(&text, "job").unwrap())
}

/// Every setup generated that wants it, as the app would by itself, by the
/// worker's own code.
fn generate_wanted(doc: &mut Document) {
    for _ in 0..4 {
        let wanted = doc.wanting_runs();
        if wanted.is_empty() {
            break;
        }
        for (name, machine) in wanted {
            doc.refresh_ready(&name);
            let (seq, request) = doc.start_run(&name, machine.as_deref()).unwrap();
            let Reply::Ran(ran) = execute(crate::test_jobs::coarsely(request), &mut |_| {}) else {
                panic!("no run");
            };
            doc.finished(seq, *ran);
        }
    }
}

/// `doc`'s NC program rendered as the app renders it to post.
fn rendered(doc: &Document) -> Posting {
    let program = doc.programs().remove(0);
    assert_eq!(doc.program_blocker(&program), None);
    let request = Request::Post {
        job: Box::new(doc.job.clone()),
        ran: Box::new(doc.run_for_program(&program).unwrap().2),
        program,
        job_dir: doc.dir(),
        models: doc.model_contents(),
    };
    let Reply::Planned(plan) = execute(crate::test_jobs::coarsely(request), &mut |_| {}) else {
        panic!("not rendered");
    };
    plan.unwrap()
}

/// `plan` written as the worker writes it, `replace` as the person answered,
/// and recorded in `doc` where it was written. The files written, or why
/// none was.
fn write(doc: &mut Document, plan: Posting, replace: bool) -> Result<Vec<PathBuf>, String> {
    let files = plan.programs.iter().map(|p| p.path.clone()).collect();
    let posted = plan.posted.clone();
    let request = Request::Write {
        posting: Box::new(plan),
        replace,
    };
    let Reply::Written(written) = execute(crate::test_jobs::coarsely(request), &mut |_| {}) else {
        panic!("not written");
    };
    written.map_err(|e| e.to_string())?;
    crate::test_jobs::record(doc, &posted[0]);
    Ok(files)
}

/// `doc`'s NC program posted as the app posts it where nothing is to be
/// asked: rendered, written into its folder, and recorded. The files written.
fn post(doc: &mut Document) -> Vec<PathBuf> {
    let plan = rendered(doc);
    assert!(!plan.needs_confirming(), "{:?}", plan.in_the_way);
    write(doc, plan, false).unwrap()
}

/// Where `doc`'s NC program stands, as its dot shows it once the worker has
/// looked at the files the job recorded writing.
fn dot(doc: &mut Document) -> ProgramState {
    let program = doc.programs().remove(0);
    doc.refresh_standings();
    let files = doc.wanted_file_looks();
    if !files.is_empty() {
        let Reply::FilesLooked(looked) = execute(Request::LookAtFiles { files }, &mut |_| {})
        else {
            panic!("not looked at");
        };
        doc.files_looked_at(looked);
        doc.refresh_standings();
    }
    doc.program_state(&program)
}

/// Two jobs kept in one folder, each with a setup of the name every new job
/// gives its first, each writing its program beside itself as a new job
/// does (the hunt's first finding). Posting the second does not write over
/// the first's program: the app is told the file is in the way, and what it
/// is, and nothing is written until the person says to replace it. The
/// first job, opened again, shows as up to date while its file is its own,
/// and as changed on disk once the second has replaced it.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn two_jobs_in_one_folder_do_not_take_each_others_programs() {
    let dir = folder("two-jobs");
    let (bracket, bowl) = (dir.join("bracket.camcraft"), dir.join("bowl.camcraft"));

    // The bracket: generated, posted, saved.
    let mut a = opened(1, &bracket, job("Setup 1", 1700));
    generate_wanted(&mut a);
    let files = post(&mut a);
    a.save_to(&bracket).unwrap();
    assert_eq!(dot(&mut a), ProgramState::Current);
    let [file] = files.as_slice() else {
        panic!("one file: {files:?}");
    };
    assert_eq!(file.file_name().unwrap(), "Setup-1.nc");
    let brackets = std::fs::read_to_string(file).unwrap();
    drop(a);

    // The bowl, in the same folder: its program has the bracket's name.
    let mut b = opened(2, &bowl, job("Setup 1", 2500));
    generate_wanted(&mut b);
    let plan = rendered(&b);
    assert!(
        plan.needs_confirming(),
        "the bracket's program is in the way"
    );
    assert_eq!(plan.in_the_way.len(), 1);
    assert_eq!(plan.in_the_way[0].path, *file);
    assert_eq!(plan.in_the_way[0].what, NotOurs::AnotherProgram);
    let refused = write(&mut b, plan.clone(), false).unwrap_err();
    assert!(refused.contains("Setup-1.nc"), "{refused}");
    assert_eq!(
        std::fs::read_to_string(file).unwrap(),
        brackets,
        "untouched"
    );
    assert_eq!(dot(&mut b), ProgramState::NotPosted);

    // The bracket opened again: its program is its own.
    let mut a = open_file(&bracket);
    assert_eq!(dot(&mut a), ProgramState::Current);

    // The bowl posted with the person's word to replace the file.
    assert_eq!(write(&mut b, plan, true).unwrap(), files);
    b.save_to(&bowl).unwrap();
    assert_eq!(dot(&mut b), ProgramState::Current);
    assert_ne!(std::fs::read_to_string(file).unwrap(), brackets);

    // The bracket, still open, once the window comes back to the front, and
    // opened again: not up to date, and said why.
    a.look_at_files_again();
    let shown = dot(&mut a);
    assert_eq!(
        shown,
        ProgramState::ChangedOnDisk("the program Setup-1.nc is not the one this job wrote".into())
    );
    assert_eq!(dot(&mut open_file(&bracket)), shown);
    assert!(a.programs_to_post().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job posted, saved, then changed and posted again, and closed without
/// saving (the hunt's second finding): the file on disk is the changed job's
/// program, and the job as saved records the one it wrote. Opened again, it
/// does not show as up to date; its program deleted, it shows that. Before
/// it is closed, the job says it has posted since it was saved.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn posted_from_changes_that_were_not_saved_is_not_shown_up_to_date() {
    let dir = folder("not-saved");
    let path = dir.join("job.camcraft");
    let mut doc = opened(1, &path, job("top", 1700));
    generate_wanted(&mut doc);
    let files = post(&mut doc);
    assert!(doc.posted_since_saved());
    doc.save_to(&path).unwrap();
    assert!(!doc.dirty() && !doc.posted_since_saved());
    let [file] = files.as_slice() else {
        panic!("one file: {files:?}");
    };
    let saved = std::fs::read_to_string(file).unwrap();

    // The finish fed faster, generated and posted again: its own file, so
    // nothing is asked. Then closed, not saved.
    doc.operation_mut("top", 1).unwrap().passes.feed = 2500.0;
    frame(&mut doc);
    generate_wanted(&mut doc);
    assert_eq!(post(&mut doc), files);
    assert_eq!(dot(&mut doc), ProgramState::Current);
    assert!(doc.dirty() && doc.posted_since_saved());
    drop(doc);
    assert_ne!(std::fs::read_to_string(file).unwrap(), saved);

    // Opened again: the job as saved, whose program is not the one on disk.
    let mut again = open_file(&path);
    assert_eq!(
        dot(&mut again),
        ProgramState::ChangedOnDisk("the program top.nc is not the one this job wrote".into())
    );
    // Posting it finds the file changed, and asks.
    generate_wanted(&mut again);
    let plan = rendered(&again);
    assert_eq!(
        plan.in_the_way.iter().map(|w| &w.what).collect::<Vec<_>>(),
        [&NotOurs::Changed]
    );
    assert_eq!(write(&mut again, plan, true).unwrap(), files);
    assert_eq!(std::fs::read_to_string(file).unwrap(), saved);
    assert_eq!(dot(&mut again), ProgramState::Current);

    // Its program deleted while it is open.
    std::fs::remove_file(file).unwrap();
    again.look_at_files_again();
    assert_eq!(
        dot(&mut again),
        ProgramState::NotOnDisk("the program top.nc is not in its folder".into())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An NC program that posts by itself is never written over a file that is
/// not the job's own: it is held, with why, and not tried again by itself
/// until it is posted by hand or names its files otherwise.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn posting_by_itself_stops_at_a_file_in_the_way() {
    let dir = folder("by-itself");
    let path = dir.join("job.camcraft");
    let anothers = dir.join("top.nc");
    std::fs::write(&anothers, "(top)\n(camcraft 0.24.0+307e750)\nG21\n").unwrap();
    let mut doc = opened(1, &path, job("top", 1700));
    doc.job.machines[0].auto = true;
    let masso = doc.programs().remove(0);
    frame(&mut doc);
    generate_wanted(&mut doc);
    doc.refresh_standings();
    assert_eq!(doc.programs_to_post(), std::slice::from_ref(&masso));

    // As the app does where it is rendered and a file is in the way.
    let plan = rendered(&doc);
    assert!(plan.needs_confirming());
    doc.hold_program(&masso, format!("{}.", plan.in_the_way[0].said()));
    assert!(doc.programs_to_post().is_empty(), "held");
    assert!(doc.program_held(&masso).unwrap().contains("top.nc"));
    // Another edit of the job does not try it again.
    doc.operation_mut("top", 1).unwrap().passes.feed = 1800.0;
    frame(&mut doc);
    generate_wanted(&mut doc);
    doc.refresh_standings();
    assert!(doc.programs_to_post().is_empty(), "still held");

    // Its files named otherwise, it is tried again, once the setup's checks
    // have been read again for the new names (they name its programs).
    doc.job.machines[0].programs[0].file = Some("wedge-top".into());
    frame(&mut doc);
    generate_wanted(&mut doc);
    doc.refresh_standings();
    assert_eq!(doc.program_held(&masso), None);
    assert_eq!(doc.programs_to_post(), std::slice::from_ref(&masso));
    assert_eq!(
        std::fs::read_to_string(&anothers).unwrap(),
        "(top)\n(camcraft 0.24.0+307e750)\nG21\n",
        "never touched"
    );

    // Named as before and posted by hand, with the person's word: no longer
    // held.
    doc.job.machines[0].programs[0].file = None;
    frame(&mut doc);
    generate_wanted(&mut doc);
    let plan = rendered(&doc);
    write(&mut doc, plan, true).unwrap();
    assert_eq!(doc.program_held(&masso), None);
    assert_eq!(dot(&mut doc), ProgramState::Current);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job saved as another file is another job, which has posted nothing:
/// the file it was read from keeps its record, the new one's NC program is
/// not posted yet, and posting it finds the first job's program in the way.
/// Saved again to its own file, it keeps what it has recorded.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_job_saved_as_another_file_has_posted_nothing() {
    let dir = folder("save-as");
    let (first, second) = (dir.join("first.camcraft"), dir.join("second.camcraft"));
    let mut doc = opened(1, &first, job("Setup 1", 1700));
    generate_wanted(&mut doc);
    post(&mut doc);
    doc.save_to(&first).unwrap();
    assert_eq!(dot(&mut doc), ProgramState::Current);
    // Saved to its own file again: as it was.
    doc.save_to(&first).unwrap();
    assert_eq!(dot(&mut doc), ProgramState::Current);

    doc.save_to(&second).unwrap();
    assert!(!doc.dirty());
    assert_eq!(dot(&mut doc), ProgramState::NotPosted);
    assert!(doc.job.machines[0].programs[0].posted.is_none());
    assert!(doc.job.machines[0].programs[0].posted_files.is_none());
    let kept = open_file(&first);
    assert!(kept.job.machines[0].programs[0].posted_files.is_some());

    // Changed, as a copy is, and posted: the first job's program is there.
    doc.operation_mut("Setup 1", 1).unwrap().passes.feed = 2500.0;
    frame(&mut doc);
    generate_wanted(&mut doc);
    let plan = rendered(&doc);
    assert_eq!(
        plan.in_the_way.iter().map(|w| &w.what).collect::<Vec<_>>(),
        [&NotOurs::AnotherProgram]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job closed while a setup of it is generating has its run told to stop
/// (the hunt's reading of `remove_doc`): nobody is left to take what it
/// makes.
#[test]
fn closing_a_job_stops_its_runs() {
    let dir = folder("closing");
    let mut doc = opened(1, &dir.join("job.camcraft"), job("top", 1700));
    doc.refresh_ready("top");
    // Started as the app starts it; the worker would be given the request.
    let machine = doc.shown_machine_of("top");
    let Some((_, Request::Run { control, .. })) = doc.start_run("top", machine.as_deref()) else {
        panic!("a run starts");
    };
    assert_eq!(control.stopped_from(), None);
    // Closed, as the app closes it.
    let (mut docs, mut active) = (vec![doc], 0);
    crate::app::remove_doc(&mut docs, &mut active, 1);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(docs.is_empty());
    assert_eq!(control.stopped_from(), Some(0), "told to stop");
}
