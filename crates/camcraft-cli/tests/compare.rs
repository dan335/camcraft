//! `camcraft compare`: any G-code program cut from the same stock as one of a
//! job's operations, and compared with camcraft's own program for it.
//!
//! Given camcraft's own program for the operation, the two must leave the same
//! material, column for column; given a program that cuts nothing, every
//! column camcraft cut is camcraft's alone.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::path::Path;

use common::{camcraft, face_job, scratch};

/// What `camcraft compare` printed for the job at `job` and `face=program`,
/// having passed.
fn compared(job: &str, program: &Path) -> String {
    let pair = format!("face={}", program.display());
    let run = camcraft(&["compare", job, &pair]);
    assert!(
        run.status.code() == Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn camcrafts_own_program_leaves_the_same_material() {
    let dir = scratch("compare-own");
    let job = face_job(&dir);
    let out = dir.join("out");
    let run = camcraft(&["job", &job, "--out", &out.to_string_lossy()]);
    assert!(
        run.status.code() == Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report = compared(&job, &out.join("top-01-face.nc"));
    assert!(report.contains("== face"), "{report}");
    assert!(
        report.contains("alike within 0.01 mm 100.0%, camcraft lower 0.0% (most 0.000), other lower 0.0% (most 0.000)"),
        "{report}"
    );
    assert!(
        report.contains("difference, mm: p50 0.000  p95 0.000  p99 0.000  most 0.000"),
        "{report}"
    );
}

/// A few hand-written lines that only move over the stock cut nothing: every
/// column camcraft's facing cut, camcraft cut lower.
#[test]
fn a_program_that_cuts_nothing_leaves_every_column_to_camcraft() {
    let dir = scratch("compare-nothing");
    let job = face_job(&dir);
    let program = dir.join("air.nc");
    std::fs::write(&program, common::AIR).unwrap();
    let report = compared(&job, &program);
    assert!(
        report.contains("alike within 0.01 mm 0.0%, camcraft lower 100.0%"),
        "{report}"
    );
}

/// An operation the setup does not have, or a program that is not there, is
/// refused before anything is run, naming it.
#[test]
fn what_cannot_be_compared_is_refused_before_the_run() {
    let dir = scratch("compare-refused");
    let job = face_job(&dir);
    let air = dir.join("air.nc");
    std::fs::write(&air, common::AIR).unwrap();
    let missing = dir.join("missing.nc");
    for (pair, said) in [
        (
            format!("rough={}", air.display()),
            "has no operation called 'rough': its operations are 'face'".to_string(),
        ),
        (
            format!("face={}", missing.display()),
            format!("cannot read {}", missing.display()),
        ),
    ] {
        let run = camcraft(&["compare", &job, &pair]);
        assert_eq!(run.status.code(), Some(1), "{pair}");
        let err = String::from_utf8_lossy(&run.stderr);
        assert!(err.contains(&said), "{pair}: {err}");
        assert!(!err.contains("checks passed"), "{pair}: ran: {err}");
    }
}
