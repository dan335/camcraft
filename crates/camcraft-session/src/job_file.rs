//! Job files: how a job is read and written.
//!
//! A file is read by its format ([`camcraft_core::job::migrate`]): one of an
//! older format is read as this build's, a step at a time, and one newer than
//! this build is refused. A file is written in this build's format, saying
//! which camcraft wrote it ([`BUILD`]).

use std::path::Path;

use camcraft_core::job::migrate::{self, Formats};
use camcraft_core::job::{JOB_VERSION, Job, WrittenBy};

use crate::{SessionError, fs};

/// The camcraft that writes a job: what a saved job's `written_by` says.
pub const BUILD: &str = concat!("camcraft ", env!("CAMCRAFT_BUILD"));

/// This build's name, as the build script worked it out (`build.rs`): the
/// version and the commit, `0.11.1+a1b2c3d`, with `.dirty` where tracked files
/// differed from it, or the version alone where there was no repository. Each
/// posted program's header names it, so a job and its programs say the same.
pub const BUILD_NAME: &str = env!("CAMCRAFT_BUILD");

/// A job as its file was read.
#[derive(Debug, Clone)]
pub struct JobFile {
    /// The job, in this build's format.
    pub job: Job,
    /// The format it was read from, where that is older than this build's:
    /// the file still is, until it is saved.
    pub read_from: Option<u32>,
    /// What reading it as this build's format did that the person should
    /// know ([`migrate::Step`]), each a sentence: none for a file of this
    /// build's format.
    pub notes: Vec<String>,
}

impl JobFile {
    /// Which camcraft saved file `name`, where it says.
    pub fn saved_by(&self, name: &str) -> Option<String> {
        let by = self.job.written_by.as_str()?;
        Some(format!("{name} was saved by {by}"))
    }

    /// That file `name` was read from an older format, and which, where it
    /// was, with what reading it so did that the person should know.
    pub fn read_from_older(&self, name: &str) -> Option<String> {
        let from = self.read_from?;
        let mut said = format!(
            "{name} is a job of format {from}, read as format {JOB_VERSION}: it cuts as it \
             did, and the file is left as it is until it is saved, in format {JOB_VERSION}"
        );
        for note in &self.notes {
            said.push_str("; ");
            said.push_str(note);
        }
        Some(said)
    }
}

/// Read a job file.
pub fn read_job(path: &Path) -> Result<Job, SessionError> {
    open_job(path).map(|f| f.job)
}

/// Read a job file, and say which format it was read from.
pub fn open_job(path: &Path) -> Result<JobFile, SessionError> {
    let name = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|source| SessionError::JobIo {
        path: name.clone(),
        source,
    })?;
    parse_job_file(&text, &name)
}

/// Read a job from its text; `name` says where it came from, for errors.
pub fn parse_job(text: &str, name: &str) -> Result<Job, SessionError> {
    parse_job_file(text, name).map(|f| f.job)
}

/// Read a job from its text, and say which format it was read from.
pub fn parse_job_file(text: &str, name: &str) -> Result<JobFile, SessionError> {
    parse_job_by(text, name, &migrate::FORMATS)
}

/// [`parse_job_file`], reading the formats `formats` says.
fn parse_job_by(text: &str, name: &str, formats: &Formats<'_>) -> Result<JobFile, SessionError> {
    let parse = |source| SessionError::JobParse {
        path: name.to_string(),
        source,
    };
    // The version first, so a file of another format is named for what it is
    // rather than refused over whichever field it lacks.
    let mut file: toml::Table = toml::from_str(text).map_err(parse)?;
    let mut notes = Vec::new();
    let read_from = migrate::migrate_by(&mut file, formats, &mut notes)?;
    // A file of this build's format is read from its own text, so what is
    // wrong in it is shown where it is; one taken through the steps, from
    // the text they leave, named as that.
    let migrated;
    let (text, name) = match read_from {
        None => (text, name.to_string()),
        Some(from) => {
            migrated = toml::to_string(&file)?;
            (
                migrated.as_str(),
                format!("{name} (read from format {from} as {JOB_VERSION})"),
            )
        }
    };
    let mut job: Job = toml::from_str(text).map_err(|source| match misplaced(text, &source) {
        Some((key, section)) => SessionError::JobMisplaced {
            path: name.clone(),
            key,
            section,
            source: Box::new(source),
        },
        None => SessionError::JobParse {
            path: name.clone(),
            source,
        },
    })?;
    // Settings as their expressions have them now: the tool may have been
    // edited in the file since. One that cannot be worked out keeps what it
    // was saved with, and checking the setup says why.
    job.work_out_expressions();
    Ok(JobFile {
        job,
        read_from,
        notes,
    })
}

/// The sections of an operation a setting may belong in.
const SECTIONS: [&str; 3] = ["passes", "heights", "linking"];

/// Where a setting refused as unknown in an operation belongs, if it is one of
/// that operation's sections': found by moving it there and reading the job again,
/// so the answer follows the format rather than a list kept beside it.
fn misplaced(text: &str, error: &toml::de::Error) -> Option<(String, &'static str)> {
    let key = error
        .message()
        .strip_prefix("unknown field `")?
        .split('`')
        .next()?
        .to_string();
    let table: toml::Table = toml::from_str(text).ok()?;
    SECTIONS.into_iter().find_map(|section| {
        let mut moved = table.clone();
        let mut found = false;
        for op in migrate::operations_mut(&mut moved) {
            if let Some(value) = op.remove(&key) {
                found = true;
                let into = op
                    .entry(section)
                    .or_insert_with(|| toml::Value::Table(toml::Table::new()));
                into.as_table_mut()?.insert(key.clone(), value);
            }
        }
        if !found {
            return None;
        }
        let refused_again = match toml::Value::Table(moved).try_into::<Job>() {
            Ok(_) => false,
            Err(e) => e.message().contains(&format!("`{key}`")),
        };
        (!refused_again).then(|| (key.clone(), section))
    })
}

/// A job as the text of its file, in this build's format, saying this build
/// wrote it.
pub fn job_text(job: &Job) -> Result<String, SessionError> {
    let stamped = Job {
        written_by: WrittenBy::new(BUILD),
        ..job.clone()
    };
    let body = toml::to_string(&stamped)?;
    Ok(format!("# camcraft job. Written by camcraft.\n\n{body}"))
}

/// Write a job file, whole or not at all.
pub fn write_job(path: &Path, job: &Job) -> Result<(), SessionError> {
    let text = job_text(job)?;
    fs::write_atomically(path, &text).map_err(|source| SessionError::JobWrite {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests {
    use camcraft_core::job::JobError;
    use camcraft_core::job::migrate::keep_default;

    use super::*;

    /// The job files kept in the repository, each with the format it is
    /// read from where that is not this build's: the examples, written in
    /// this build's format; the fixtures, kept in format 1 so that every
    /// program held from them is posted from a file read from format 1; and
    /// the clamped block, in format 3, as format 1 has no fixtures; and
    /// the block posted for two machines, in format 3, one machine giving
    /// tools numbers of its own. The fixtures stay in the formats they were
    /// written in, so that each held program is posted through every step.
    const JOBS: [(&str, Option<u32>); 9] = [
        ("examples/rail-jig.camcraft", None),
        ("examples/sheet.camcraft", None),
        ("fixtures/jobs/ops-3d.camcraft", Some(1)),
        ("fixtures/jobs/passes.camcraft", Some(1)),
        ("fixtures/jobs/dish.camcraft", Some(1)),
        ("fixtures/jobs/grain.camcraft", Some(1)),
        ("fixtures/jobs/slotted.camcraft", Some(1)),
        ("fixtures/jobs/clamped.camcraft", Some(3)),
        ("fixtures/jobs/two-machines.camcraft", Some(3)),
    ];

    use crate::test_support::repo;

    /// The example job reads, and a job written and read back is the same job.
    #[test]
    fn jobs_read_and_write() {
        let example = repo("examples/rail-jig.camcraft");
        let job = read_job(&example).unwrap();
        job.validate().unwrap();
        let dir = std::env::temp_dir().join(format!("camcraft-session-job-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("again.camcraft");
        write_job(&path, &job).unwrap();
        assert_eq!(read_job(&path).unwrap(), job);
    }

    /// Every job file kept reads, each from the format it is kept in as this build's; is
    /// saved, in this build's format, as it was written before saved jobs
    /// said who saved them but for that one line, after the format; and
    /// reads back the same, every setting of it, of this build's format.
    #[test]
    fn every_kept_job_saves_as_before_but_for_who_saved_it() {
        let line = format!("written_by = \"{BUILD}\"\n");
        for (path, read_from) in JOBS {
            let file = open_job(&repo(path)).unwrap();
            assert_eq!(file.read_from, read_from, "{path}");
            file.job.validate().unwrap();
            assert!(!file.job.outputs.is_empty(), "{path}");
            assert_eq!(
                file.job.written_by.as_str(),
                None,
                "{path}: written by hand"
            );
            let saved = job_text(&file.job).unwrap();
            let before = format!(
                "# camcraft job. Written by camcraft.\n\n{}",
                toml::to_string(&file.job).unwrap()
            );
            assert!(
                saved.starts_with(&format!(
                    "# camcraft job. Written by camcraft.\n\nversion = {JOB_VERSION}\n{line}"
                )),
                "{path}:\n{saved}"
            );
            assert_eq!(saved.replacen(&line, "", 1), before, "{path}");
            let again = parse_job_file(&saved, path).unwrap();
            assert_eq!(again.read_from, None, "{path}");
            assert_eq!(again.job.written_by.as_str(), Some(BUILD));
            // Every setting, compared by what it prints, not by equality,
            // which takes no notice of who saved it.
            let unsaid = Job {
                written_by: WrittenBy::default(),
                ..again.job
            };
            assert_eq!(format!("{unsaid:?}"), format!("{:?}", file.job), "{path}");
        }
    }

    /// What a file says saved it is kept as it says when the file is only
    /// read, said, and never a reason to refuse it; saving says this build.
    #[test]
    fn who_saved_a_job_is_only_said() {
        let text = "version = 1\nwritten_by = \"camcraft 0.9.0\"\ntolerance = 0.02\n";
        let file = parse_job_file(text, "old.camcraft").unwrap();
        assert_eq!(file.job.written_by.as_str(), Some("camcraft 0.9.0"));
        assert_eq!(
            file.saved_by("old.camcraft").as_deref(),
            Some("old.camcraft was saved by camcraft 0.9.0")
        );
        let plain = parse_job("version = 1\ntolerance = 0.02\n", "plain").unwrap();
        assert_eq!(file.job, plain, "who saved it is not part of the job");
        let someone = parse_job("version = 1\nwritten_by = \"anything at all\"\n", "x").unwrap();
        assert_eq!(someone.written_by.as_str(), Some("anything at all"));
        assert!(
            job_text(&file.job)
                .unwrap()
                .contains(&format!("written_by = \"{BUILD}\""))
        );
    }

    /// A saved job names the build as its programs do: the version, and the
    /// commit where the build had one, and reads back saying so.
    #[test]
    fn a_saved_job_names_the_build_its_programs_do() {
        assert_eq!(BUILD, format!("camcraft {BUILD_NAME}"));
        let version = env!("CARGO_PKG_VERSION");
        let commit = BUILD_NAME.strip_prefix(version).unwrap();
        let commit = commit.strip_suffix(".dirty").unwrap_or(commit);
        assert!(
            commit.is_empty()
                || commit
                    .strip_prefix('+')
                    .is_some_and(|c| { c.len() == 7 && c.chars().all(|c| c.is_ascii_hexdigit()) }),
            "{BUILD_NAME}"
        );
        let saved = job_text(&parse_job("version = 1\n", "x").unwrap()).unwrap();
        let again = parse_job_file(&saved, "saved").unwrap();
        assert_eq!(again.job.written_by.as_str(), Some(BUILD));
    }

    /// A section's setting written directly in an operation is refused, and
    /// named with the section it belongs in; a setting no section has is refused
    /// as unknown.
    #[test]
    fn a_misplaced_setting_is_named_with_its_section() {
        let job = |line: &str| {
            format!(
                "version = 1\n[[setup]]\nname = \"s\"\n[[setup.operation]]\nname = \"o\"\n\
                 strategy = \"profile\"\n{line}\n"
            )
        };
        for (line, key, section) in [
            ("stepdown = 6.35", "stepdown", "passes"),
            ("safe_distance = 1.0", "safe_distance", "linking"),
            (
                "clearance = { ref = \"stock-top\" }",
                "clearance",
                "heights",
            ),
        ] {
            match parse_job(&job(line), "lego.camcraft") {
                Err(SessionError::JobMisplaced {
                    key: k, section: s, ..
                }) => {
                    assert_eq!((k.as_str(), s), (key, section));
                }
                other => panic!("{line}: {other:?}"),
            }
        }
        assert!(matches!(
            parse_job(&job("stepdwon = 6.35"), "lego.camcraft"),
            Err(SessionError::JobParse { .. })
        ));
    }

    /// A file of a newer format is refused naming both formats, not over a
    /// field; one older than any is named as another format.
    #[test]
    fn a_newer_format_is_refused_naming_both() {
        let newer = JOB_VERSION + 1;
        let err = parse_job(
            &format!("version = {newer}\nwhatever = 1\n"),
            "new.camcraft",
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                SessionError::Job(JobError::NewerVersion { file, build })
                    if file == newer && build == JOB_VERSION
            ),
            "{err:?}"
        );
        let said = err.to_string();
        assert!(said.contains(&format!("format {newer}")), "{said}");
        assert!(said.contains(&format!("format {JOB_VERSION}")), "{said}");
        assert!(said.contains("newer camcraft"), "{said}");
        assert!(matches!(
            parse_job("version = 0\n", "old.camcraft"),
            Err(SessionError::Job(JobError::UnsupportedVersion(0)))
        ));
    }

    /// A made-up format 0, whose operations' ramp angle was 4° where left
    /// out and whose tolerance was `tol`, read as this build's.
    fn zero_to_one(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
        if let Some(tol) = file.remove("tol") {
            file.insert("tolerance".into(), tol);
        }
        for op in migrate::operations_mut(file) {
            keep_default(op, &["linking", "ramp_angle"], 4.0.into())?;
        }
        Ok(())
    }

    /// The made-up format 0, then this build's own formats.
    const WITH_FORMAT_ZERO: Formats<'static> = Formats {
        oldest: 0,
        steps: &[
            zero_to_one,
            migrate::FORMATS.steps[0],
            migrate::FORMATS.steps[1],
            migrate::FORMATS.steps[2],
            migrate::FORMATS.steps[3],
            migrate::FORMATS.steps[4],
        ],
    };

    /// A scallop of a format-4 file that leaves its direction out cut both
    /// ways, and still does: saved, the file is this build's format and says
    /// so, and reads back the same. The same file of this build's format
    /// climbs (decision 0096). The held fixtures' scallops, kept in format 1,
    /// cut both ways.
    #[test]
    fn an_old_scallop_still_cuts_both_ways_and_saves_saying_so() {
        use camcraft_core::job::CutDirection;
        let ops = "[[setup]]\nname = \"top\"\n\
                   [[setup.operation]]\nname = \"finish\"\nstrategy = \"scallop\"\n";
        let file = parse_job_file(&format!("version = 4\n{ops}"), "old.camcraft").unwrap();
        assert_eq!(file.read_from, Some(4));
        let direction = |job: &Job| job.setups[0].operations[0].strategy.direction();
        assert_eq!(direction(&file.job), Some(CutDirection::BothWays));
        let saved = job_text(&file.job).unwrap();
        assert!(
            saved.contains(&format!("version = {JOB_VERSION}\n"))
                && saved.contains("direction = \"both-ways\""),
            "{saved}"
        );
        let again = parse_job_file(&saved, "saved").unwrap();
        assert_eq!((again.read_from, &again.job), (None, &file.job));

        let now = parse_job_file(&format!("version = {JOB_VERSION}\n{ops}"), "new").unwrap();
        assert_eq!(direction(&now.job), Some(CutDirection::Climb));
        assert!(!job_text(&now.job).unwrap().contains("direction"));

        for path in [
            "fixtures/jobs/ops-3d.camcraft",
            "fixtures/jobs/passes.camcraft",
        ] {
            let job = open_job(&repo(path)).unwrap().job;
            let scallops: Vec<_> = job
                .setups
                .iter()
                .flat_map(|s| &s.operations)
                .filter(|o| o.strategy.name() == "scallop")
                .map(|o| o.strategy.direction())
                .collect();
            assert!(!scallops.is_empty(), "{path}");
            assert!(
                scallops.iter().all(|d| *d == Some(CutDirection::BothWays)),
                "{path}: {scallops:?}"
            );
        }
    }

    /// A file of an older format is read through its steps as this build's
    /// job, says which format it was read from, and is read from its own
    /// text unchanged when it is this build's.
    #[test]
    fn an_older_format_is_read_as_this_one() {
        assert_eq!(WITH_FORMAT_ZERO.current(), JOB_VERSION);
        let text = "version = 0\ntol = 0.02\n[[setup]]\nname = \"s\"\n\
                    [[setup.operation]]\nname = \"left out\"\nstrategy = \"parallel\"\n\
                    [[setup.operation]]\nname = \"given\"\nstrategy = \"parallel\"\n\
                    linking = { ramp_angle = 5.0 }\n";
        let file = parse_job_by(text, "old.camcraft", &WITH_FORMAT_ZERO).unwrap();
        assert_eq!(file.read_from, Some(0));
        assert_eq!(file.job.version, JOB_VERSION);
        assert_eq!(file.job.tolerance, 0.02);
        let angles: Vec<f64> = file.job.setups[0]
            .operations
            .iter()
            .map(|o| o.linking.ramp_angle)
            .collect();
        assert_eq!(angles, [4.0, 5.0]);
        let note = file.read_from_older("old.camcraft").unwrap();
        assert!(note.contains("format 0") && note.contains(&format!("format {JOB_VERSION}")));
        assert!(note.contains("until it is saved"), "{note}");
        // Saved, it is this build's format, the old default written out.
        let saved = job_text(&file.job).unwrap();
        let again = parse_job_file(&saved, "saved").unwrap();
        assert_eq!((again.read_from, &again.job), (None, &file.job));

        let current = format!("version = {JOB_VERSION}\ntolerance = 0.02\n");
        let file = parse_job_by(&current, "new.camcraft", &WITH_FORMAT_ZERO).unwrap();
        assert_eq!(file.read_from, None);
        assert_eq!(file.read_from_older("new.camcraft"), None);

        // What is wrong in a file read from an older format is named as that.
        match parse_job_by(
            "version = 0\nnot_a_setting = 1\n",
            "old.camcraft",
            &WITH_FORMAT_ZERO,
        ) {
            Err(SessionError::JobParse { path, .. }) => {
                assert!(
                    path.contains("old.camcraft") && path.contains("format 0"),
                    "{path}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    /// A job read works every formula out, so a variable changed by hand in
    /// the file takes effect where it is read: in a job in inches, a stock's
    /// height comes from the variable, whatever the file holds for it.
    #[test]
    fn a_variable_changed_in_the_file_takes_effect() {
        let text = |height: &str| {
            format!(
                "version = {JOB_VERSION}\nunit = \"inch\"\n\
                 [variables]\nstock_height = {height}\n\
                 [[layout]]\nname = \"l\"\n[[layout.stock]]\nname = \"blank\"\nkind = \"fixed-box\"\n\
                 size = [100.0, 100.0, 25.4]\n\
                 x = {{ from = \"center\" }}\ny = {{ from = \"center\" }}\n\
                 z = {{ from = \"max\", offset = 0.0 }}\n\
                 expressions = {{ \"size.2\" = \"stock_height\" }}\n"
            )
        };
        let height = |job: &Job| match &job.layouts[0].stocks[0].spec {
            camcraft_core::job::StockSpec::FixedBox(b) => b.size[2],
            other => panic!("{other:?}"),
        };
        assert_eq!(height(&parse_job(&text("1"), "a").unwrap()), 25.4);
        assert_eq!(height(&parse_job(&text("1.5"), "b").unwrap()), 38.1);
    }
}
