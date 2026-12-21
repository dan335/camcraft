//! Golden-file tests for the post processors.
//!
//! One committed instruction stream, rendered through every profile, diffed against
//! committed output. This is what catches dialect drift: a change to the renderer
//! that looks harmless in isolation shows up here as a line that moved.
//!
//! It also proves the IR stays machine-independent. The same fixture feeds every
//! profile; if a profile needed the fixture changed, the abstraction would be
//! leaking.
//!
//! Each program is also read back as a controller would (`readback`) and must
//! cut the path it was posted from, so a golden file cannot be updated to
//! something wrong without a test saying so.
//!
//! Regenerate deliberately, never casually:
//!
//! ```sh
//! UPDATE_GOLDEN=1 cargo test -p camcraft-post --test golden
//! ```
//!
//! Then read the diff. A golden file updated without reading the diff is a test
//! that has been switched off.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use camcraft_core::job::Origin;
use camcraft_core::path::toolpath::Toolpath;
use camcraft_post::op::{ProgramSpec, lower};
use camcraft_post::profile::Profile;
use camcraft_post::readback;
use camcraft_post::render::render;
use camcraft_post::work_zero::{StockAround, WorkZero};
use common::{BUILD, drilled, drilling, fixture, spec};
use glam::DVec3;

fn check(profile_name: &str) {
    let profile = Profile::builtin(profile_name)
        .unwrap_or_else(|| panic!("no builtin profile {profile_name}"))
        .unwrap();
    // Written in the profile's units, as a session posts it, zeroed as a
    // new setup is, saying so under the header.
    let spec = ProgramSpec {
        units: profile.units,
        work_zero: Some(WorkZero {
            origin: Origin::stock_corner(),
            stock: StockAround::of(&[(DVec3::ZERO, DVec3::new(100.0, 60.0, 20.0))], 0.05),
            pins: None,
        }),
        ..spec()
    };
    check_against(&profile, &fixture(), &spec, profile_name);
}

/// Render `path` for `profile` and compare with `tests/golden/<file>.nc`.
fn check_against(profile: &Profile, path: &Toolpath, spec: &ProgramSpec, file: &str) {
    let profile_name = file;
    let ops = lower(path, spec).unwrap();
    let (got, report) = render(&ops, profile, "golden", BUILD).unwrap();

    assert!(report.lines > 10, "suspiciously short program");
    // Read back as a controller would, it cuts the path it was posted from.
    if let Err(p) = readback::check(&got, path, spec, profile) {
        panic!("{profile_name}.nc does not read back to its path: {p}\n{got}");
    }

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{file}.nc"));

    if std::env::var("UPDATE_GOLDEN").is_ok() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(&path, &got).unwrap();
        return;
    }

    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e}\nrun with UPDATE_GOLDEN=1 to create it",
            path.display()
        )
    });
    // Compare line by line so a failure names the line rather than dumping two files.
    let want = want.replace("\r\n", "\n");
    for (i, (a, b)) in want.lines().zip(got.lines()).enumerate() {
        assert_eq!(
            a,
            b,
            "{profile_name}.nc line {}: golden {a:?} but rendered {b:?}",
            i + 1
        );
    }
    assert_eq!(
        want.lines().count(),
        got.lines().count(),
        "{profile_name}.nc has a different number of lines"
    );
}

#[test]
fn masso_output_is_stable() {
    check("masso");
}

#[test]
fn masso_inch_output_is_stable() {
    check("masso-inch");
}

#[test]
fn grbl_output_is_stable() {
    check("grbl");
}

#[test]
fn centroid_avid_output_is_stable() {
    check("centroid-avid");
}

#[test]
fn centroid_avid_inch_output_is_stable() {
    check("centroid-avid-inch");
}

/// The small gantry mill's own control: no tool change, the helix written as
/// straight moves, and no end word.
#[test]
fn cutcontrol_output_is_stable() {
    check("cutcontrol");
}

#[test]
fn cutcontrol_inch_output_is_stable() {
    check("cutcontrol-inch");
}

fn masso_with_cycles() -> Profile {
    let mut p = Profile::builtin("masso").unwrap().unwrap();
    p.drill_cycles = true;
    p
}

#[test]
fn drilling_cycles_are_stable() {
    let p = masso_with_cycles();
    check_against(&p, &drilled(None), &drilling(None, None), "masso-drill");
    check_against(
        &p,
        &drilled(Some(2.0)),
        &drilling(Some(2.0), None),
        "masso-peck",
    );
    check_against(
        &p,
        &drilled(None),
        &drilling(None, Some(0.5)),
        "masso-dwell",
    );
}

/// Every builtin profile must have a golden file. Adding a profile without one
/// would leave it untested by exactly the test meant to cover it.
#[test]
fn every_builtin_profile_has_a_golden_file() {
    for name in Profile::builtin_names() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden")
            .join(format!("{name}.nc"));
        assert!(
            path.exists() || std::env::var("UPDATE_GOLDEN").is_ok(),
            "profile {name} has no golden file at {}",
            path.display()
        );
    }
}

/// Each built-in profile, its revision, and the SHA-256 of its held program
/// (`tests/golden/<name>.nc`, its lines ended `\n`) at that revision.
const REVISIONS: &[(&str, u32, &str)] = &[
    (
        "masso",
        2,
        "90467d26c6d252b38377306e7102c36b02535787f4b49ef673c3d0702d73fc68",
    ),
    (
        "masso-inch",
        3,
        "71a2f1a693bf61e8b5ad1e7213bcf0dd48755ca9780dc5ba44d36cd872aaaa98",
    ),
    (
        "grbl",
        2,
        "2c801e207e6a884a2e0669b4bb42eeacc1d0a5e598a7eef61afad6cd389a01a4",
    ),
    (
        "centroid-avid",
        2,
        "1d000e436c62f6a3f6d3250ce8399b35d9b2c25b906a838a3380bc8971d2d02f",
    ),
    (
        "centroid-avid-inch",
        3,
        "875b62e5d8a7eac24591e4b192d534f390aab834853d5a2901af48db0ecb4133",
    ),
    (
        "cutcontrol",
        2,
        "8003cd7c4e3bcb283efd47f0c6e4ec06625e6bc3b3a92036bab74a1418a83e23",
    ),
    (
        "cutcontrol-inch",
        3,
        "fecb8d8e953e89f7d402a2b8ceb33e6e5b67e3bcbeed11494e0b126b62cce93c",
    ),
];

/// A built-in profile whose held program changes is revised: a program's
/// fingerprint takes a built-in post by its name and its revision, so a
/// program posted by a build whose post wrote otherwise reads as out of
/// date only where the revision was raised. Each profile says its revision
/// in its file, and the held program's hash is recorded beside it here.
#[test]
fn a_profile_that_writes_otherwise_is_revised() {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in Profile::builtin_names() {
        let file = std::fs::read_to_string(dir.join(format!("profiles/{name}.toml"))).unwrap();
        assert!(
            file.lines().any(|l| l.starts_with("revision")),
            "profiles/{name}.toml does not say its revision"
        );
        let revision = Profile::builtin(name).unwrap().unwrap().revision;
        let held = std::fs::read_to_string(dir.join(format!("tests/golden/{name}.nc")))
            .unwrap()
            .replace("\r\n", "\n");
        let hash = Sha256::digest(held.as_bytes())
            .iter()
            .fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            });
        let Some(&(_, was, recorded)) = REVISIONS.iter().find(|(n, ..)| *n == name) else {
            panic!("{name} is not in REVISIONS: add (\"{name}\", {revision}, \"{hash}\")");
        };
        assert!(
            hash == recorded || revision > was,
            "{name}.nc is not what revision {was} of {name} wrote: raise the revision in \
             profiles/{name}.toml to {}, and record it here with the hash {hash}",
            was + 1
        );
        assert!(
            (revision, hash.as_str()) == (was, recorded),
            "{name} is at revision {revision} and its held program hashes {hash}: record them \
             in REVISIONS"
        );
    }
}

/// The same instruction stream drives every profile. If one needed a different
/// fixture, the IR would not be machine-independent.
#[test]
fn one_fixture_serves_every_profile() {
    let ops = lower(&fixture(), &spec()).unwrap();
    let mut seen = Vec::new();
    for name in Profile::builtin_names() {
        let p = Profile::builtin(name).unwrap().unwrap();
        let (text, _) = render(&ops, &p, "golden", BUILD).unwrap();
        assert!(!text.is_empty());
        seen.push(text);
    }
    let first = seen.first().unwrap();
    assert!(
        seen.iter().any(|t| t != first),
        "all profiles produced identical output, so none of them is doing anything"
    );
}
