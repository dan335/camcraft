//! What the command-line tests share: fixtures, scratch folders, and the binary.

// Each test file uses its own part of this, and the rest would be dead to it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A STEP file from the repository's fixtures, as an argument.
pub fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// A fresh directory per test, under the target directory Cargo provides.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A job facing the top of the block part with a 6 mm flat, posted for a
/// Masso, written to `dir`: its path. Quick to run.
pub fn face_job(dir: &Path) -> String {
    let text = format!(
        r#"
version = 1
tolerance = 0.01

[tools.flat6]
kind = "flat"
diameter = 6.0
number = 1
rpm = 18000
flute_length = 20.0
shank_diameter = 6.0
stickout = 22.5

[[model]]
name = "part"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 2.0]

[[setup]]
name = "top"
models = ["part"]
stocks = ["block"]
post = "masso"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat6"
passes = {{ feed = 1500.0 }}
"#,
        fixture("ops_block.step").replace('\\', "/")
    );
    let path = dir.join("block.camcraft");
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

/// A job whose tool's holder runs into the material, so its setup fails its
/// checks, written to `dir`: its path. Its one operation is `finish`.
pub fn failing_job(dir: &Path) -> String {
    let text = format!(
        r#"
version = 2
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 6.0
number = 1
rpm = 18000
flute_length = 2.0
shank_diameter = 6.0
stickout = 4.0

[[model]]
name = "hinge"
path = "{}"

[[stock]]
name = "block"
kind = "around-models"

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
"#,
        fixture("hinge_jig.step").replace('\\', "/")
    );
    let path = dir.join("failing.camcraft");
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

/// A program that only moves over the stock and cuts nothing.
pub const AIR: &str =
    "G90 G94 G17\nG21\nG54\nS18000 M3\nG0 X0 Y0 Z40.\nG1 X20. Y10. F1500.\nG0 Z50.\nM30\n";

/// Run the binary with `args`, whatever its exit status.
pub fn camcraft(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_camcraft"))
        .args(args)
        .output()
        .unwrap()
}
