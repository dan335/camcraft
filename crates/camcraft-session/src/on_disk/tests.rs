use super::*;
use camcraft_core::job::{OutputSetup, PostedFile};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-on-disk-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file is as written while it holds what was recorded, changed once it
/// holds anything else, and missing once it is gone.
#[test]
fn a_file_is_as_written_changed_or_missing() {
    let dir = scratch("look");
    let path = dir.join("top.nc");
    std::fs::write(&path, "(top)\nG0 X0\n").unwrap();
    let content = content_of(b"(top)\nG0 X0\n");
    let seen = look(&path, &content, None);
    assert_eq!(seen.now, FileNow::AsWritten);

    std::fs::write(&path, "(top)\nG0 X1\n").unwrap();
    assert_eq!(look(&path, &content, None).now, FileNow::Changed);

    std::fs::remove_file(&path).unwrap();
    assert_eq!(look(&path, &content, Some(&seen)).now, FileNow::Missing);

    // A folder of that name is not the file.
    std::fs::create_dir(&path).unwrap();
    assert_eq!(look(&path, &content, None).now, FileNow::Changed);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file whose size and date are what they were when it was last read is
/// not read again: what was seen then stands. One of another size is read.
#[test]
fn a_file_unchanged_by_size_and_date_is_not_read_again() {
    let dir = scratch("stamp");
    let path = dir.join("top.nc");
    std::fs::write(&path, "abcdef").unwrap();
    let content = content_of(b"abcdef");
    let seen = look(&path, &content, None);
    assert_eq!(seen.now, FileNow::AsWritten);

    // Told it was changed when seen, with the same size and date: believed,
    // so it was not read.
    let mut said_changed = seen.clone();
    said_changed.now = FileNow::Changed;
    assert_eq!(
        look(&path, &content, Some(&said_changed)).now,
        FileNow::Changed
    );
    // Held to another content than it was seen with, it is read.
    assert_eq!(
        look(&path, &content_of(b"other"), Some(&seen)).now,
        FileNow::Changed
    );
    // Of another size, it is read.
    std::fs::write(&path, "abcdefg").unwrap();
    assert_eq!(look(&path, &content, Some(&seen)).now, FileNow::Changed);
    // A file just written, not looked at yet, is read when it is.
    assert_eq!(
        look(&path, &content, Some(&Seen::written(content.clone()))).now,
        FileNow::Changed
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The files a job records are found in each NC program's own folder, by
/// the names recorded; a setup with none recorded has none.
#[test]
fn recorded_files_are_in_the_nc_programs_folder() {
    let mut job = Job::default();
    let mut masso = NcProgram::new("masso", "router");
    masso.folder = Some("nc".into());
    let mut top = OutputSetup::new("top");
    top.posted = Some("f".into());
    top.posted_files = Some(vec![
        PostedFile {
            name: "top-01-T1.nc".into(),
            content: "a".into(),
        },
        PostedFile {
            name: "top-02-T2.nc".into(),
            content: "b".into(),
        },
    ]);
    let mut before = OutputSetup::new("bottom");
    before.posted = Some("g".into());
    masso.setups = vec![top, before];
    job.outputs.push(masso);
    let found = recorded_files(&job, Path::new("jobs"));
    let paths: Vec<PathBuf> = found.iter().map(|r| r.path.clone()).collect();
    assert_eq!(
        paths,
        [
            Path::new("jobs").join("nc").join("top-01-T1.nc"),
            Path::new("jobs").join("nc").join("top-02-T2.nc")
        ]
    );
    assert!(
        found
            .iter()
            .all(|r| r.output == "masso" && r.setup == "top")
    );
}

/// A standing that says the job is as posted is made true of the disk; any
/// other is left as it is.
#[test]
fn current_is_said_only_where_the_files_are_as_written() {
    let gone = vec![(PathBuf::from("top.nc"), FileNow::Missing)];
    assert_eq!(Standing::Current.on_disk(Vec::new()), Standing::Current);
    assert_eq!(
        Standing::Current.on_disk(gone.clone()),
        Standing::NotAsPosted(gone.clone())
    );
    let stale = Standing::OutOfDate(vec!["top".into()]);
    assert_eq!(stale.clone().on_disk(gone.clone()), stale);
    assert_eq!(Standing::NotOutput.on_disk(gone), Standing::NotOutput);
}
