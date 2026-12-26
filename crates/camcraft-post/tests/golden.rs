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

/// Each built-in profile, its revision, and the SHA-256 of its held program
/// (`tests/golden/<name>.nc`, its lines ended `\n`) at that revision.
const REVISIONS: &[(&str, u32, &str)] = &[
    (
        "masso",
        3,
        "0bec8df53c9f7b3a1caa661acf882cfebeb357ae1780e761aa0e0baf5d8b6976",
    ),
    (
        "masso-inch",
        4,
        "8f883c8e397198070f9c1a05091b160cf5fa616fdbb70a2645730549bfaf0f74",
    ),
    (
        "grbl",
        3,
        "a4b71875811a625af0766a068acdb54e18cf53d69fe20d37d8365f2838b0432e",
    ),
    (
        "centroid-avid",
        3,
        "45cf7843e0c0dd3572fe4eb97f62b1a5f00b16e3a6fc2c09ae7097ebccc63d60",
    ),
    (
        "centroid-avid-inch",
        4,
        "ebbb322e213f15a7f59927ccfb85b595ac6ded124b00a96dcf7fc8f593189553",
    ),
    (
        "cutcontrol",
        3,
        "4be06a18d9e3b0708cd487f8cd62fa45d048fa9c1bbe7c5fabc4e9540cf420ba",
    ),
    (
        "cutcontrol-inch",
        4,
        "1756063987e8f540394e23dd139d9dd28c141def86a31111e3ab1ac363f44cc5",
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
