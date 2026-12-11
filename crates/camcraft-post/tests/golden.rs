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
use common::{BUILD, drilled, drilling, fixture, spec};

fn check(profile_name: &str) {
    let profile = Profile::builtin(profile_name)
        .unwrap_or_else(|| panic!("no builtin profile {profile_name}"))
        .unwrap();
    // Written in the profile's units, as a session posts it, zeroed as a
    // new setup is, saying so under the header.
    let spec = ProgramSpec {
        units: profile.units,
        work_zero: Some(Origin::stock_corner()),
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
        "ad317aca759f60aa30fca08ca3259935ef47f90f51ef5792bb9c56c66fe9ca2f",
    ),
    (
        "masso-inch",
        3,
        "c1be5a47e18034f425d06a6b253126a365493119604dc4c7dff55bdcf6ed688f",
    ),
    (
        "grbl",
        2,
        "bcbc9048d72ce582d5297b7f336844d3e363cea6090761df8322d57f9d2f9021",
    ),
    (
        "centroid-avid",
        2,
        "1a83dabe81473cda3323710ac07c170f9337c85d5c142445b1728c4646c5563a",
    ),
    (
        "centroid-avid-inch",
        3,
        "dcaa39fe182af01e70e56a6dffc9494a3623b8da9028b7b40aaf00665a3381c9",
    ),
    (
        "cutcontrol",
        2,
        "30ff1e2de8a58b357dca993cdb621ee6db68bb2cadd1e015f481bbbb2bfd4851",
    ),
    (
        "cutcontrol-inch",
        3,
        "eb3c80d2736d0b1df4ad06c4d66d377712fc6a687b44e870813966b8d61aa3ab",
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
