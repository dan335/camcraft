//! Whose a file is where a program goes ([decision 0112]): what a job
//! records of the files it writes, what is in the way, what is removed, and
//! where an NC program stands by the disk.
//!
//! [decision 0112]: ../../../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md

use super::tests::{example, into, names, plan, scratch, type_number};
use super::*;
use crate::posting::fingerprint::{Standing, standing};
use crate::posting::on_disk::FileNow;

/// `job`'s NC programs posted from `ran` as a front end posts them: rendered,
/// written where nothing is in the way, and recorded in the job. What was
/// written, or why nothing was.
fn post(job: &mut Job, ran: &Ran, job_dir: &Path) -> Result<Written, SessionError> {
    let p = plan(job, ran, job_dir).unwrap();
    let written = write_posting(&p, false)?;
    p.record(job);
    Ok(written)
}

/// Where `job`'s first program stands.
fn stands(job: &Job, job_dir: &Path) -> Standing {
    standing(job, job.programs().next().unwrap(), job_dir)
}

/// The names of the files in `dir`, sorted.
fn files_in(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// The example job as a second job would be in the same folder: the same
/// setup name and NC program, cut at another work offset, so its programs
/// are named as the first's and say something else.
fn another(job: &Job) -> Job {
    let mut other = job.clone();
    other.machines[0].programs[0].wcs = 56;
    other.machines[0].programs[0].forget_posted();
    other
}

/// A program posted by itself is refused where another program of the job is to
/// write a file of the same name into the same folder: neither takes the
/// other's place, whichever is posted first.
#[test]
fn a_program_does_not_take_anothers_file() {
    let (job, job_dir, ran) = example();
    let dir = scratch("one-file-two-programs");
    let mut job = into(job, &dir);
    let mut second = job.machines[0].clone();
    second.name = "second".into();
    // The same folder, said another way, as the job's own check cannot tell.
    second.programs[0].folder = Some(dir.join(".").display().to_string());
    job.machines.push(second);
    let second_ran = Ran {
        machine: Some("second".into()),
        ..ran.clone()
    };
    let run_of = |_: usize, m: Option<&str>| {
        Some(if m == Some("second") {
            &second_ran
        } else {
            &ran
        })
    };
    let plan = |job: &Job, i: usize| {
        let of = job.programs().nth(i).unwrap();
        plan_posting(job, &[of], &run_of, &job_dir, None, None)
    };
    for i in 0..2 {
        assert!(
            matches!(plan(&job, i), Err(SessionError::SameProgram { .. })),
            "program {i}"
        );
    }
    // Under another name, each is posted.
    job.machines[1].programs[0].file = Some("top-second".into());
    for i in 0..2 {
        plan(&job, i).unwrap();
    }
}

/// Two jobs in one folder whose setups share a name, one writing a file for
/// each tool and the other one file for the setup (the hunt's first proof):
/// posting the second removes none of the first's programs, and the first
/// still stands as current because its files are still what it wrote.
#[test]
fn another_jobs_programs_are_not_removed() {
    let (job, job_dir, ran) = example();
    let first = 1;
    let dir = scratch("two-jobs-removed");
    let mut bracket = into(job, &dir);
    bracket.machines[0].files = Files::PerTool;
    let mut bowl = another(&bracket);
    bowl.machines[0].files = Files::PerSetup;

    post(&mut bracket, &ran, &job_dir).unwrap();
    let brackets = [
        format!("top-01-T{first}.nc"),
        format!("top-02-T{}.nc", first + 1),
    ];
    assert_eq!(files_in(&dir), brackets);

    let written = post(&mut bowl, &ran, &job_dir).unwrap();
    assert_eq!(
        (written.programs, written.removed.len()),
        (1, 0),
        "{written:?}"
    );
    assert!(written.warnings.is_empty(), "{:?}", written.warnings);
    assert_eq!(
        files_in(&dir),
        [
            brackets[0].clone(),
            brackets[1].clone(),
            "top.nc".to_string()
        ]
    );
    assert_eq!(stands(&bracket, &job_dir), Standing::Current);
    assert_eq!(stands(&bowl, &job_dir), Standing::Current);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two jobs in one folder that both write `top.nc` (the hunt's second
/// proof): the second's posting finds the first's program in the way and
/// writes nothing until told to replace it. Replaced, the first job no
/// longer stands as current: its file is not what it wrote. Posted again,
/// the first finds the second's program in the way in its turn.
#[test]
fn another_jobs_program_is_not_written_over_unasked() {
    let (job, job_dir, ran) = example();
    let dir = scratch("two-jobs-over");
    let mut bracket = into(job, &dir);
    bracket.machines[0].files = Files::PerSetup;
    let mut bowl = another(&bracket);

    post(&mut bracket, &ran, &job_dir).unwrap();
    let file = dir.join("top.nc");
    let brackets = std::fs::read_to_string(&file).unwrap();

    let p = plan(&bowl, &ran, &job_dir).unwrap();
    assert!(p.needs_confirming());
    assert_eq!(
        p.in_the_way,
        [InTheWay {
            path: file.clone(),
            machine: "router".into(),
            setup: "top".into(),
            what: NotOurs::AnotherProgram,
        }]
    );
    let refused = write_posting(&p, false).unwrap_err();
    assert!(matches!(refused, SessionError::InTheWay(_)), "{refused}");
    let said = refused.to_string();
    assert!(
        said.contains("top.nc") && said.contains("no record of writing"),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        brackets,
        "untouched"
    );
    assert_eq!(stands(&bracket, &job_dir), Standing::Current);

    // Told to replace it.
    assert_eq!(write_posting(&p, true).unwrap().programs, 1);
    p.record(&mut bowl);
    assert_ne!(std::fs::read_to_string(&file).unwrap(), brackets);
    assert_eq!(stands(&bowl, &job_dir), Standing::Current);
    assert_eq!(
        stands(&bracket, &job_dir),
        Standing::NotAsPosted(vec![(file.clone(), FileNow::Changed)])
    );

    // The first job posted again: the file is no longer the one it wrote.
    let p = plan(&bracket, &ran, &job_dir).unwrap();
    assert_eq!(
        p.in_the_way.iter().map(|w| &w.what).collect::<Vec<_>>(),
        [&NotOurs::Changed]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job posted from changes that were then not saved (the hunt's third
/// proof): the job as saved records the file it wrote, the file on disk is
/// the unsaved job's, and the saved job does not stand as current. Its
/// program deleted, it does not either.
#[test]
fn a_job_whose_file_is_not_what_it_wrote_is_not_current() {
    let (job, job_dir, ran) = example();
    let dir = scratch("not-saved");
    let mut saved = into(job, &dir);
    saved.machines[0].files = Files::PerSetup;
    post(&mut saved, &ran, &job_dir).unwrap();
    assert_eq!(stands(&saved, &job_dir), Standing::Current);

    // Changed, posted again and recorded, in memory only.
    let mut unsaved = saved.clone();
    unsaved.machines[0].programs[0].wcs = 57;
    post(&mut unsaved, &ran, &job_dir).unwrap();
    assert_eq!(stands(&unsaved, &job_dir), Standing::Current);

    let file = dir.join("top.nc");
    assert_eq!(
        stands(&saved, &job_dir),
        Standing::NotAsPosted(vec![(file.clone(), FileNow::Changed)])
    );
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        stands(&saved, &job_dir),
        Standing::NotAsPosted(vec![(file, FileNow::Missing)])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A posting removes the files the job recorded writing that it no longer
/// writes, and only those still as written: one edited since is left and
/// said so, and another job's program named as this setup's might be is not
/// looked at.
#[test]
fn only_files_recorded_and_still_as_written_are_removed() {
    let (job, job_dir, ran) = example();
    let first = 1;
    let t = |n: u32| format!("top-02-T{n}.nc");
    let dir = scratch("recorded-removed");
    let mut job = into(job, &dir);
    job.machines[0].files = Files::PerTool;
    post(&mut job, &ran, &job_dir).unwrap();

    // Another job's program, named as this setup's are, and this job's
    // second program edited by hand.
    let anothers = "top-09-T9.nc";
    std::fs::write(dir.join(anothers), "(top-09-T9)\n(camcraft 0.24.0)\n").unwrap();
    let edited = std::fs::read_to_string(dir.join(t(first + 1))).unwrap() + "(edited)\n";
    std::fs::write(dir.join(t(first + 1)), edited).unwrap();

    type_number(&mut job, "finish-6-ball", first + 2);
    let written = post(&mut job, &ran, &job_dir).unwrap();
    assert!(written.removed.is_empty(), "{written:?}");
    assert_eq!(written.warnings.len(), 1, "{:?}", written.warnings);
    assert!(
        written.warnings[0].contains(&t(first + 1))
            && written.warnings[0].contains("was left: it is not the file this job wrote"),
        "{}",
        written.warnings[0]
    );

    // Its own, as written, is removed.
    type_number(&mut job, "finish-6-ball", first + 3);
    let written = post(&mut job, &ran, &job_dir).unwrap();
    assert_eq!(
        written.removed,
        [Removed {
            machine: "router".into(),
            setup: "top".into(),
            path: dir.join(t(first + 2)),
        }]
    );
    assert!(written.warnings.is_empty(), "{:?}", written.warnings);
    assert_eq!(
        files_in(&dir),
        [
            format!("top-01-T{first}.nc"),
            t(first + 1),
            t(first + 3),
            anothers.to_string()
        ]
    );
    let recorded: Vec<&str> = job.machines[0].programs[0]
        .posted_files
        .as_deref()
        .unwrap()
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(recorded, [format!("top-01-T{first}.nc"), t(first + 3)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job posted by 0.24.0 or earlier has a fingerprint and no files
/// recorded. Posted again, it is asked nothing about the program camcraft
/// wrote under its name, writes over it, and records its files from then
/// on; a file of that name that camcraft did not write is in the way.
#[test]
fn a_job_posted_before_files_were_recorded_is_asked_nothing() {
    let (job, job_dir, ran) = example();
    let dir = scratch("before-records");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = into(job, &dir);
    job.machines[0].files = Files::PerSetup;
    job.machines[0].programs[0].posted = Some("as 0.24.0 recorded it".into());
    let file = dir.join("top.nc");
    std::fs::write(&file, "(top)\n(camcraft 0.24.0+307e750)\nG21\n").unwrap();

    // Nothing is known of its file: it stands by the job alone.
    assert_eq!(stands(&job, &job_dir), Standing::OutOfDate);
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(!p.needs_confirming(), "{:?}", p.in_the_way);
    write_posting(&p, false).unwrap();
    p.record(&mut job);
    let recorded = job.machines[0].programs[0].posted_files.clone().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].name, "top.nc");
    assert_eq!(
        recorded[0].content,
        crate::posting::fingerprint::file_content(&file).unwrap()
    );
    assert_eq!(stands(&job, &job_dir), Standing::Current);

    // A file camcraft did not write is never taken for its own.
    job.machines[0].programs[0].posted_files = None;
    std::fs::write(&file, "(my own program)\nG0 X0\n").unwrap();
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert_eq!(
        p.in_the_way.iter().map(|w| &w.what).collect::<Vec<_>>(),
        [&NotOurs::NotCamcrafts]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that already holds what would be written is not in the way,
/// whoever wrote it: writing it changes nothing.
#[test]
fn a_file_that_holds_what_would_be_written_is_not_in_the_way() {
    let (job, job_dir, ran) = example();
    let dir = scratch("same-content");
    let mut job = into(job, &dir);
    job.machines[0].files = Files::PerSetup;
    let mut copy = job.clone();
    post(&mut copy, &ran, &job_dir).unwrap();
    // The job with nothing recorded, as its file was before it was posted.
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(!p.needs_confirming(), "{:?}", p.in_the_way);
    post(&mut job, &ran, &job_dir).unwrap();
    assert_eq!(stands(&job, &job_dir), Standing::Current);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that comes to be where a program goes after the posting was
/// rendered was shown to nobody: the posting is refused even when told to
/// replace what it found.
#[test]
fn a_file_in_the_way_since_rendering_refuses_the_posting() {
    let (job, job_dir, ran) = example();
    let dir = scratch("since-rendering");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = into(job, &dir);
    job.machines[0].files = Files::PerSetup;
    let p = plan(&job, &ran, &job_dir).unwrap();
    assert!(p.in_the_way.is_empty());
    let file = dir.join("top.nc");
    std::fs::write(&file, "(somebody's)\n").unwrap();
    let refused = write_posting(&p, true).unwrap_err();
    assert!(matches!(refused, SessionError::InTheWay(_)), "{refused}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "(somebody's)\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Written into another folder than the NC program's own, nothing is
/// recorded, so nothing there is known to be the job's: what is there is
/// written over, as the folder was named for it, nothing is removed, and a
/// program camcraft wrote that is named as the setup's are and is no longer
/// written is said to have been left.
#[test]
fn into_another_folder_nothing_is_asked_and_nothing_removed() {
    let (job, job_dir, ran) = example();
    let first = 1;
    let out = scratch("another-folder");
    let mut job = job;
    job.machines[0].files = Files::PerTool;
    let post = |job: &Job, ran: &Ran| {
        let machine = ran.machine.as_deref();
        let p = plan_posting(
            job,
            &[job.programs().next().unwrap()],
            &|i, m| (i == 0 && m == machine).then_some(ran),
            &job_dir,
            Some(&out),
            None,
        )
        .unwrap();
        assert!(!p.needs_confirming(), "{:?}", p.in_the_way);
        assert!(p.posted.is_empty(), "nothing is recorded");
        write_posting(&p, false).unwrap()
    };
    post(&job, &ran);
    job.machines[0].programs[0].wcs = 55;
    type_number(&mut job, "finish-6-ball", first + 2);
    let written = post(&job, &ran);
    assert_eq!(
        (written.programs, written.removed.len()),
        (2, 0),
        "{written:?}"
    );
    assert_eq!(written.warnings.len(), 1, "{:?}", written.warnings);
    assert!(
        written.warnings[0].contains(&format!("top-02-T{}.nc", first + 1))
            && written.warnings[0].contains("was left"),
        "{}",
        written.warnings[0]
    );
    let text = std::fs::read_to_string(out.join(format!("top-01-T{first}.nc"))).unwrap();
    assert!(text.contains("G55"), "written over");
    let _ = std::fs::remove_dir_all(&out);
}

/// Before anything is run, the files in the way of the programs a job is
/// expected to write are found by their names: another job's program where
/// this one's goes, and none for the job that wrote it.
#[test]
fn a_file_in_the_way_is_found_before_the_run() {
    let (job, job_dir, ran) = example();
    let dir = scratch("expected");
    let mut bracket = into(job, &dir);
    let bowl = another(&bracket);
    post(&mut bracket, &ran, &job_dir).unwrap();
    let found = |job: &Job| {
        let programs: Vec<_> = job.programs().collect();
        expected_in_the_way(job, &programs, &job_dir, None).unwrap()
    };
    assert_eq!(found(&bracket), []);
    let theirs = found(&bowl);
    assert_eq!(
        theirs
            .iter()
            .map(|w| (
                w.path.file_name().unwrap().to_string_lossy().into_owned(),
                w.what.clone()
            ))
            .collect::<Vec<_>>(),
        [
            ("top-01-rough.nc".to_string(), NotOurs::AnotherProgram),
            ("top-02-finish.nc".to_string(), NotOurs::AnotherProgram)
        ]
    );
    assert_eq!(names(&plan(&bowl, &ran, &job_dir).unwrap()).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}
