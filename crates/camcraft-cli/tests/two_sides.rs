//! A job cut from both sides of one block: the setup turned over starts from
//! what the first left (`starts_from`, decision 0079), so it runs after it,
//! whatever the file's order or the setups asked for.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{camcraft, fixture, scratch};

/// The hinge jig finished from above, then turned over and finished from
/// below, starting from what the top left: the bottom first in the file.
fn job(dir: &Path) -> String {
    let text = format!(
        r#"
version = 2
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 6.0
number = 1
rpm = 18000
# Longer than the hinge is tall: with the lengths assumed, the shank meets
# the underside's deep walls (CC108).
flute_length = 40.0
stickout = 50.0

[[model]]
name = "hinge"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"

[[setup]]
name = "bottom"
models = ["hinge"]
stocks = ["block"]
starts_from = "top"
orientation = {{ z = "-z", x = "+x" }}

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "ball"
passes = {{ stepover = 2.0, feed = 1200.0 }}
heights = {{ clearance = {{ ref = "model-top", offset = 5.0 }} }}

[[setup]]
name = "top"
models = ["hinge"]
stocks = ["block"]

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "ball"
passes = {{ stepover = 2.0, feed = 1200.0 }}
heights = {{ clearance = {{ ref = "model-top", offset = 5.0 }} }}

[[output]]
name = "nc"
post = "masso"

[[output.setup]]
name = "top"
wcs = 54

[[output.setup]]
name = "bottom"
wcs = 55
"#,
        fixture("hinge_jig.step").replace('\\', "/")
    );
    let path = dir.join("two-sides.camcraft");
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The programs written into `dir`, by file name, sorted.
fn written(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Where `needle` first is in `text`, which must hold it.
fn at(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("no {needle:?} in:\n{text}"))
}

/// Asked for the bottom alone, the top runs first and is checked, for the
/// bottom to start from, and only the bottom's program is written.
#[test]
fn asking_for_the_bottom_runs_the_top_first() {
    let dir = scratch("two_sides_bottom");
    let file = job(&dir);
    let out_dir: PathBuf = dir.join("out");
    let out = camcraft(&[
        "job",
        &file,
        "--setup",
        "bottom",
        "--out",
        out_dir.to_str().unwrap(),
    ]);
    let err = stderr(&out);
    assert!(matches!(out.status.code(), Some(0 | 2)), "{err}");
    let top = at(&err, "setup 'top':");
    // The top's NC program named no machine: read as format 3, it is on
    // `masso`, which says nothing but its post (decision 0081).
    let from = at(
        &err,
        "starts from what 'top' (its run for machine 'masso') left",
    );
    let bottom = at(&err, "setup 'bottom':");
    assert!(top < bottom && bottom < from, "{err}");
    assert!(
        at(&err, "setup top on machine 'masso': all")
            < at(&err, "setup bottom on machine 'masso': all"),
        "{err}"
    );
    let names = written(&out_dir);
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].contains("bottom"), "{names:?}");
}

/// The whole job runs each setup once, the top first though the file has
/// the bottom first, and writes both.
#[test]
fn a_whole_job_runs_each_setup_once() {
    let dir = scratch("two_sides_whole");
    let file = job(&dir);
    let out_dir: PathBuf = dir.join("out");
    let out = camcraft(&["job", &file, "--out", out_dir.to_str().unwrap()]);
    let err = stderr(&out);
    assert!(matches!(out.status.code(), Some(0 | 2)), "{err}");
    assert_eq!(err.matches("setup 'top':").count(), 1, "{err}");
    assert_eq!(err.matches("setup 'bottom':").count(), 1, "{err}");
    assert!(
        at(&err, "setup 'top':") < at(&err, "setup 'bottom':"),
        "{err}"
    );
    assert_eq!(written(&out_dir).len(), 2, "{:?}", written(&out_dir));
}
