//! `--json`: what a command found as one document on standard output, and
//! the text it logs for people on standard error as before
//! (docs/command-line.md).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Output;

use common::{camcraft, face_job, failing_job, scratch};
use serde_json::Value;

/// A file of the repository, from the root.
fn repo(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// The document `out` wrote, which must be all its standard output.
fn document(out: &Output) -> Value {
    let text = String::from_utf8(out.stdout.clone()).unwrap();
    serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "standard output is not one JSON document ({e}):\n{text}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// `text` without the escapes that colour a terminal's text.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // `ESC [ ... m`
            for k in chars.by_ref() {
                if k.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Each check code the text logged for a finding, failures, warnings and
/// notes, and how many times.
fn logged_codes(stderr: &str) -> BTreeMap<String, usize> {
    let mut codes = BTreeMap::new();
    for line in plain(stderr).lines() {
        // A finding's line: its level, then its code and its group.
        let Some(at) = line.find(" CC") else { continue };
        let code: String = line[at + 1..].chars().take(5).collect();
        let level = &line[..at];
        if code.len() == 5
            && code[2..].chars().all(|c| c.is_ascii_digit())
            && (level.ends_with("ERROR") || level.ends_with("WARN") || level.ends_with("INFO"))
        {
            *codes.entry(code).or_default() += 1;
        }
    }
    codes
}

/// Each check code in the document other than those that passed, and how
/// many times; and how many passed.
fn document_codes(doc: &Value) -> (BTreeMap<String, usize>, usize) {
    let mut codes = BTreeMap::new();
    let mut passed = 0;
    for setup in doc["setups"].as_array().unwrap() {
        let mut counted = 0;
        for check in setup["checks"].as_array().unwrap() {
            counted += 1;
            if check["level"] == "pass" {
                passed += 1;
            } else {
                *codes
                    .entry(check["code"].as_str().unwrap().to_string())
                    .or_default() += 1;
            }
        }
        let counts = &setup["counts"];
        let sum: u64 = ["fail", "warning", "note", "pass"]
            .iter()
            .map(|k| counts[*k].as_u64().unwrap())
            .sum();
        assert_eq!(sum, counted, "{counts}");
    }
    (codes, passed)
}

/// Run `job FILE --json`, and hold its document to the text it logged: the
/// same findings, code for code, and as many passed as the text says.
fn holds_the_text(file: &str, extra: &[&str]) -> (Value, Output) {
    let mut args = vec!["job", file, "--json"];
    args.extend_from_slice(extra);
    let out = camcraft(&args);
    let doc = document(&out);
    let err = plain(&String::from_utf8_lossy(&out.stderr));
    assert_eq!(doc["format"], 1);
    assert_eq!(doc["command"], "job");
    let (codes, passed) = document_codes(&doc);
    assert_eq!(codes, logged_codes(&err), "{err}");
    // "setup NAME: all N checks passed", for each setup that passed.
    let said: usize = err
        .lines()
        .filter_map(|l| {
            let rest = &l[l.find(": all ")? + 6..];
            rest.strip_suffix(" checks passed")?.parse::<usize>().ok()
        })
        .sum();
    let failed = doc["setups"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["counts"]["fail"].as_u64() > Some(0));
    if !failed {
        assert_eq!(passed, said, "{err}");
    }
    (doc, out)
}

/// The rail jig's document holds every check the text logs, its two
/// operations with their figures, and its one NC program, not written; and
/// with `--chips`, what each tool met.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_rail_jigs_document_holds_what_the_text_says() {
    let (doc, out) = holds_the_text(&repo("examples/rail-jig.camcraft"), &["--chips"]);
    assert!(matches!(out.status.code(), Some(0 | 2)));
    let setup = &doc["setups"][0];
    assert_eq!(setup["setup"], "top");
    let ops = setup["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 2);
    for op in ops {
        assert!(op["fed_mm"].as_f64().unwrap() > 0.0, "{op}");
        assert!(op["time"]["asked_s"].as_f64().unwrap() > 0.0, "{op}");
        assert!(op["load"]["in_material_s"].as_f64().unwrap() > 0.0, "{op}");
    }
    let program = &doc["programs"][0];
    assert_eq!(program["name"], "top");
    assert_eq!(program["machine"], "router");
    assert_eq!(program["post"], "masso");
    assert_eq!(program["written"], false);
    assert!(program["reason"].as_str().unwrap().contains("--post"));
}

/// Both setups of the two-sided job, the top run first for the bottom to
/// start from, each with every check the text logs; written into a folder,
/// each program's file is named as the command was given the folder.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_two_sided_jobs_document_holds_both_setups() {
    let dir = scratch("json_two_sides");
    let out_dir = dir.join("out");
    let (doc, out) = holds_the_text(
        &repo("fixtures/jobs/two-sides.camcraft"),
        &["--out", out_dir.to_str().unwrap()],
    );
    assert!(matches!(out.status.code(), Some(0 | 2)));
    let names: Vec<&str> = doc["setups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["setup"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["top", "bottom"]);
    assert_eq!(doc["setups"][1]["started_from"][0], "top");
    // A program for each setup, a file for each operation, the job's machine
    // saying nothing otherwise: three on top, four on the bottom.
    let programs = doc["programs"].as_array().unwrap();
    let mut files = Vec::new();
    for (program, (setup, n)) in programs.iter().zip([("top", 3), ("bottom", 4)]) {
        assert_eq!(program["written"], true, "{program}");
        assert_eq!(program["setup"], setup, "{program}");
        let its = program["files"].as_array().unwrap();
        assert_eq!(its.len(), n, "{program}");
        files.extend(its);
    }
    assert_eq!(files.len(), 7, "{programs:?}");
    for f in files {
        assert!(f["lines"].as_u64().unwrap() > 0, "{f}");
        let path = f["path"].as_str().unwrap();
        assert!(Path::new(path).is_file(), "{path}");
        assert!(!path.contains('\\'), "{path}");
    }
}

/// The clamped job passes, CC117 among its checks, and its document says,
/// with a note for each of its five operations, what its fixtures made it
/// leave: the roughing went round them, the rest left out passes or a hole.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_clamped_jobs_document_says_what_its_fixtures_left() {
    let (doc, out) = holds_the_text(&repo("fixtures/jobs/clamped.camcraft"), &[]);
    assert!(matches!(out.status.code(), Some(0 | 2)));
    let checks = doc["setups"][0]["checks"].as_array().unwrap();
    let of = |code: &str| {
        checks
            .iter()
            .filter(|c| c["code"] == code)
            .collect::<Vec<_>>()
    };
    let kept = of("CC117");
    assert!(
        !kept.is_empty() && kept.iter().all(|c| c["level"] == "pass"),
        "{kept:?}"
    );
    let left: Vec<&str> = of("CC249")
        .iter()
        .map(|c| c["operation"].as_str().unwrap())
        .collect();
    assert_eq!(
        left,
        ["face", "rough", "profile", "finish", "drill"],
        "{left:?}"
    );
    assert!(of("CC249").iter().all(|c| c["level"] == "note"));
}

/// A job whose tool's holder runs into the material fails its checks: the
/// document says which, and that nothing passed, and the command ends 1.
#[test]
fn a_failing_job_gives_its_failures() {
    let dir = scratch("json_failing");
    let file = failing_job(&dir);
    let (doc, out) = holds_the_text(&file, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(doc["passed"], false);
    assert!(
        doc["error"].as_str().unwrap().ends_with("check(s) failed"),
        "{}",
        doc["error"]
    );
    let setup = &doc["setups"][0];
    assert_eq!(setup["passed"], false);
    assert!(setup["counts"]["fail"].as_u64().unwrap() > 0);
    assert!(
        setup["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["level"] == "fail")
    );
}

/// Written with `--profile`, an NC program's document names the post it was
/// written with, not its machine's.
#[test]
fn a_program_written_with_another_profile_names_it() {
    let dir = scratch("json_profile");
    let job = face_job(&dir);
    let into = dir.join("out");
    let into = into.to_str().unwrap();
    let out = camcraft(&["job", &job, "--out", into, "--profile", "grbl", "--json"]);
    assert!(matches!(out.status.code(), Some(0 | 2)));
    let program = &document(&out)["programs"][0];
    assert_eq!(program["written"], true, "{program}");
    assert_eq!(program["post"], "grbl", "{program}");
}

/// `job --from-operation` writes one program that resumes the setup, named
/// for where it starts, in place of the NC programs, and says so under
/// `resumed`; by its name or its number, the operation is the same.
#[test]
fn a_resumed_program_is_written_and_said() {
    let dir = scratch("json_resume");
    let job = face_job(&dir);
    let into = dir.join("out");
    let into = into.to_str().unwrap();
    let resumed = |op: &str| {
        let out = camcraft(&[
            "job",
            &job,
            "--out",
            into,
            "--setup",
            "top",
            "--from-operation",
            op,
            "--from-move",
            "5",
            "--json",
        ]);
        assert!(
            matches!(out.status.code(), Some(0 | 2)),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        document(&out)
    };
    let doc = resumed("face");
    let r = &doc["resumed"];
    assert_eq!(r["setup"], "top", "{r}");
    assert_eq!(r["operation"], "face");
    assert_eq!(r["operation_number"], 1);
    assert_eq!(r["asked_move"], 5);
    let from = r["from_move"].as_u64().unwrap();
    assert!(from <= 5, "{r}");
    // Named for the program it resumes and where it starts.
    let of = r["resumes"].as_str().unwrap();
    let file = format!("{}-from-01-{from}.nc", of.trim_end_matches(".nc"));
    assert!(r["path"].as_str().unwrap().ends_with(&file), "{r}");
    assert!(r["then"].as_array().unwrap().is_empty());
    assert!(r["lines"].as_u64().unwrap() > 10);
    let written = Path::new(into).join(&file);
    assert!(written.is_file());
    // Only it: no NC program's file is written.
    let files: Vec<_> = std::fs::read_dir(into).unwrap().collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(
        doc["programs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["written"] == false)
    );
    assert_eq!(resumed("1")["resumed"], *r);
}

/// A file camcraft did not write where the resumed program goes stops it
/// with `--out` as with `--post`, and `--replace` writes over it.
#[test]
fn a_resumed_program_replaces_a_file_only_when_told() {
    let dir = scratch("json_resume_replace");
    let job = face_job(&dir);
    let into = dir.join("out");
    let into = into.to_str().unwrap();
    let run = |extra: &[&str]| {
        let mut args = vec![
            "job",
            job.as_str(),
            "--out",
            into,
            "--setup",
            "top",
            "--from-operation",
            "face",
            "--json",
        ];
        args.extend_from_slice(extra);
        camcraft(&args)
    };
    let first = run(&[]);
    assert!(matches!(first.status.code(), Some(0 | 2)));
    let doc = document(&first);
    let written = Path::new(into).join(
        Path::new(doc["resumed"]["path"].as_str().unwrap())
            .file_name()
            .unwrap(),
    );
    let text = std::fs::read_to_string(&written).unwrap();
    // Its own is written over without asking.
    assert!(matches!(run(&[]).status.code(), Some(0 | 2)));
    // Another file is not.
    std::fs::write(&written, "G0 X0\n").unwrap();
    let refused = run(&[]);
    assert_eq!(refused.status.code(), Some(1));
    let said = document(&refused);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("camcraft did not write it"),
        "{said}"
    );
    assert_eq!(std::fs::read_to_string(&written).unwrap(), "G0 X0\n");
    let replaced = run(&["--replace"]);
    assert!(
        matches!(replaced.status.code(), Some(0 | 2)),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    assert_eq!(std::fs::read_to_string(&written).unwrap(), text);
}

/// A setup that did not pass its checks is not resumed without `--force`.
#[test]
fn a_failing_setup_is_not_resumed() {
    let dir = scratch("json_resume_failing");
    let job = failing_job(&dir);
    let into = dir.join("out");
    let out = camcraft(&[
        "job",
        &job,
        "--out",
        into.to_str().unwrap(),
        "--setup",
        "top",
        "--from-operation",
        "finish",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let doc = document(&out);
    assert_eq!(doc["resumed"], Value::Null);
    assert!(!into.join("top-from-01-0.nc").exists());
}

/// `post --json` is one document: the one setup it ran and the one program it
/// wrote, under the profile it was written with.
#[test]
fn posts_document_holds_its_setup_and_its_program() {
    let dir = scratch("json_post");
    let into = dir.join("dish.nc");
    let model = repo("fixtures/stl/dish.stl");
    let out = camcraft(&[
        "post",
        &model,
        "--units",
        "mm",
        "--stepover",
        "2",
        "--tolerance",
        "0.1",
        "--profile",
        "grbl",
        "--out",
        into.to_str().unwrap(),
        "--json",
    ]);
    assert!(
        matches!(out.status.code(), Some(0 | 2)),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc = document(&out);
    assert_eq!(doc["command"], "post");
    assert_eq!(doc["setups"].as_array().unwrap().len(), 1);
    let programs = doc["programs"].as_array().unwrap();
    assert_eq!(programs.len(), 1);
    assert_eq!(programs[0]["written"], true, "{}", programs[0]);
    assert_eq!(programs[0]["post"], "grbl");
    let files = programs[0]["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert!(into.is_file());
}

/// `compare --json` is one document: the setup run, each comparison, and
/// whether it passed; the command ends `0` where the setup passed and `1`
/// where it did not, its comparison written all the same.
#[test]
fn compares_document_says_whether_its_setup_passed() {
    let dir = scratch("json_compare");
    let air = dir.join("air.nc");
    std::fs::write(&air, common::AIR).unwrap();
    for (job, op, passed) in [
        (face_job(&dir), "face", true),
        (failing_job(&dir), "finish", false),
    ] {
        let pair = format!("{op}={}", air.display());
        let out = camcraft(&["compare", &job, &pair, "--json"]);
        assert_eq!(out.status.code(), Some(if passed { 0 } else { 1 }), "{op}");
        let doc = document(&out);
        assert_eq!(doc["command"], "compare");
        assert_eq!(doc["passed"], passed, "{op}");
        assert_eq!(doc["setups"][0]["passed"], passed, "{op}");
        let compared = doc["compared"].as_array().unwrap();
        assert_eq!(compared.len(), 1, "{op}");
        assert_eq!(compared[0]["operation"], op);
        assert!(
            compared[0]["camcraft"]["moves"].as_u64().unwrap() > 0,
            "{op}"
        );
    }
}

/// A job that does not read is a document too: its error, in the sentence
/// the text logs, and nothing run; the command ends 1.
#[test]
fn a_job_that_does_not_read_is_an_error_document() {
    let dir = scratch("json_unreadable");
    let file = dir.join("broken.camcraft");
    std::fs::write(&file, "this is not = a job [").unwrap();
    let out = camcraft(&["job", file.to_str().unwrap(), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let doc = document(&out);
    let error = doc["error"].as_str().unwrap();
    assert!(!error.is_empty());
    assert!(
        plain(&String::from_utf8_lossy(&out.stderr)).contains(error),
        "{error}"
    );
    assert_eq!(doc["passed"], false);
    assert_eq!(doc["setups"].as_array().unwrap().len(), 0);
    // A model that is not there, the same.
    let missing = dir.join("missing.camcraft");
    std::fs::write(
        &missing,
        "version = 2\n[[model]]\nname = \"m\"\npath = \"nowhere.step\"\n\
         [[stock]]\nname = \"s\"\nkind = \"around-models\"\n\
         [[setup]]\nname = \"top\"\nmodels = [\"m\"]\nstocks = [\"s\"]\n",
    )
    .unwrap();
    let out = camcraft(&["job", missing.to_str().unwrap(), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let doc = document(&out);
    assert!(
        doc["error"].as_str().unwrap().contains("nowhere.step"),
        "{doc}"
    );
}
