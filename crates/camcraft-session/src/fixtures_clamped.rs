//! The operations a setup's fixtures cut short ([decision 0080], stage 5),
//! on the held job `fixtures/jobs/clamped.camcraft`: the basic operations'
//! block with a strap clamp over the stock's front edge and over one of its
//! two holes, a screw through the waste at its back right corner, and a
//! vise's two jaws, a model, on its left and right.
//!
//! - The hole under the clamp is not drilled, and CC249 says so, where.
//! - The profile cannot keep off the clamp, which stands on the part's
//!   outline: it leaves out what of its passes would come within the
//!   clearance, CC249 says how much, and CC117, asked of every move, passes.
//! - With only the vise, which no pass of the profile comes near, the profile
//!   is move for move what it is with no fixtures.
//!
//! [decision 0080]: ../../../docs/decisions/0080-fixtures.md

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use camcraft_core::job::Job;
use camcraft_core::path::toolpath::MoveRole;
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic::cuboid;
use glam::{DVec2, DVec3, dvec3};

use crate::Ran;
use crate::checks::{Finding, Level};

/// The vise's two jaws, holding the stock's left and right sides: each a
/// block 15 mm thick, 100 mm long and 10 mm high, against the stock's side.
fn jaws() -> [TriMesh; 2] {
    [
        cuboid(dvec3(60.0, -50.0, 0.0), dvec3(75.0, 50.0, 10.0)),
        cuboid(dvec3(-75.0, -50.0, 0.0), dvec3(-60.0, 50.0, 10.0)),
    ]
}

/// `fixtures/stl/vise-jaws.stl`, the vise of the held job
/// `fixtures/jobs/clamped.camcraft`, is these jaws written as binary STL,
/// byte for byte, as `dish.stl` is its bowl. `CAMCRAFT_FIXTURE=write`
/// writes it.
#[test]
fn the_vise_fixture_is_these_jaws() {
    let jaws = jaws();
    let count: usize = jaws.iter().map(TriMesh::len).sum();
    let mut bytes = vec![0_u8; 80];
    bytes.extend(u32::try_from(count).unwrap().to_le_bytes());
    for mesh in &jaws {
        for i in 0..mesh.len() {
            bytes.extend([0_u8; 12]);
            for v in mesh.triangle(i).unwrap() {
                for c in [v.x, v.y, v.z] {
                    #[allow(clippy::cast_possible_truncation)]
                    bytes.extend((c as f32).to_le_bytes());
                }
            }
            bytes.extend([0_u8; 2]);
        }
    }
    let path = repo("fixtures/stl/vise-jaws.stl");
    if std::env::var("CAMCRAFT_FIXTURE").is_ok_and(|v| v == "write") {
        std::fs::write(&path, &bytes).unwrap();
    }
    let kept = std::fs::read(&path).unwrap();
    assert!(
        kept == bytes,
        "{} is not the jaws as written: write it again with CAMCRAFT_FIXTURE=write",
        path.display()
    );
}

/// A file of the repository, from its root.
fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// The clamped job with only the operations named `ops` and the fixtures
/// named `fixtures`, run, what each tool met read as it was cut.
fn run(ops: &[&str], fixtures: &[&str]) -> Ran {
    run_with(ops, fixtures, |_| {})
}

/// [`run`], the job changed by `change` first.
fn run_with(ops: &[&str], fixtures: &[&str], change: impl FnOnce(&mut Job)) -> Ran {
    let file = repo("fixtures/jobs/clamped.camcraft");
    let mut job: Job = crate::read_job(&file).unwrap();
    let setup = &mut job.setups[0];
    setup.operations.retain(|o| ops.contains(&o.name.as_str()));
    setup
        .fixtures
        .retain(|f| fixtures.contains(&f.name.as_str()));
    change(&mut job);
    let loaded = crate::load_models(&job, &crate::fs::job_dir(&file), &[0]).unwrap();
    let models = crate::models_of(&loaded);
    crate::test_support::run_reading_chips(&job, &models)
}

/// The run's finding `code`, if it has one.
fn finding<'a>(ran: &'a Ran, code: &str) -> Option<&'a Finding> {
    ran.checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .find(|f| f.code == code)
}

/// Every check passed, and CC117 was asked and passed.
fn passed_clear(ran: &Ran) {
    assert!(ran.checks.passed(), "{:?}", ran.checks.failure_lines());
    let kept = finding(ran, "CC117").expect("CC117 asked");
    assert_eq!(kept.level, Level::Pass, "{kept:?}");
}

/// Where the tool comes down into each hole: the points its plunges end.
fn plunged(ran: &Ran) -> Vec<DVec3> {
    let path = &ran.result.operations[0].path;
    path.moves()
        .iter()
        .filter(|m| m.role == MoveRole::Plunge)
        .map(|m| m.to)
        .collect()
}

/// The hole at X35 Y-22, under the strap clamp, is not drilled: no move
/// comes down there, the one at X15 is drilled as it is without the clamp,
/// and CC249 names the clamp and the hole.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_hole_under_the_clamp_is_not_drilled() {
    let all = ["strap clamp", "screw", "vise"];
    let with = run(&["drill"], &all);
    passed_clear(&with);
    let plain = run(&["drill"], &[]);
    let near = |p: &DVec3, x: f64| (p.x - x).abs() < 1e-6 && (p.y + 22.0).abs() < 1e-6;
    let (w, p) = (plunged(&with), plunged(&plain));
    assert!(p.iter().any(|q| near(q, 35.0)) && p.iter().any(|q| near(q, 15.0)));
    assert!(!w.iter().any(|q| near(q, 35.0)), "{w:?}");
    assert!(w.iter().any(|q| near(q, 15.0)), "{w:?}");
    let note = finding(&with, "CC249").expect("CC249");
    assert_eq!(note.level, Level::Note);
    assert!(note.message.contains("'strap clamp'"), "{note:?}");
    assert!(
        note.message.contains("did not cut 1 feature(s)"),
        "{note:?}"
    );
    assert!(
        note.detail.contains("the hole at X35.000 Y-22.000"),
        "{note:?}"
    );
}

/// The cutting moves of the run's one operation, each from where the one
/// before it ended.
fn cuts(ran: &Ran) -> Vec<(DVec3, DVec3)> {
    ran.result.operations[0]
        .path
        .steps()
        .filter(|(_, m)| matches!(m.role, MoveRole::Cut | MoveRole::Ramp))
        .filter_map(|(from, m)| Some((from?, m.to)))
        .collect()
}

/// How far `p` is from the nearest of `moves`.
fn off(p: DVec3, moves: &[(DVec3, DVec3)]) -> f64 {
    moves
        .iter()
        .map(|&(a, b)| {
            let ab = b - a;
            let t = if ab.length_squared() > 0.0 {
                ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            p.distance(a + ab * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The profile round the part cannot keep off the strap clamp, which stands
/// on its outline: it leaves out what of its passes would come within the
/// clamp's and the screw's clearances, every move it keeps on a pass it cuts
/// without them; CC249 says how much it left out, and CC117 passes.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_profile_a_clamp_stands_on_is_cut_short_of_it() {
    let with = run(&["profile"], &["strap clamp", "screw", "vise"]);
    passed_clear(&with);
    let plain = run(&["profile"], &[]);
    let (cw, cp) = (cuts(&with), cuts(&plain));
    let length = |c: &[(DVec3, DVec3)]| c.iter().map(|(a, b)| a.distance(*b)).sum::<f64>();
    let (lw, lp) = (length(&cw), length(&cp));
    // The clamp's 16 mm and its clearance and the tool each side, at each
    // of the profile's levels, at the least.
    assert!(
        lw < lp - 3.0 * 16.0,
        "{lw:.1} mm cut, {lp:.1} without the fixtures"
    );
    for &(a, b) in &cw {
        for p in [a, a.lerp(b, 0.5), b] {
            assert!(off(p, &cp) < 1e-6, "{p}: off the profile's passes");
        }
    }
    let note = finding(&with, "CC249").expect("CC249");
    assert!(note.message.contains("left out"), "{note:?}");
    assert!(note.detail.contains("'strap clamp': left out"), "{note:?}");
    assert!(note.detail.contains("'screw': left out"), "{note:?}");
    assert!(!note.detail.contains("'vise'"), "{note:?}");
}

/// With only the screw, moved 20 mm off the stock's left side, which no
/// move of the profile comes near, the profile is move for move what it is
/// with no fixtures, and CC249 says nothing. (The vise is not far enough:
/// the profile's helix down at the part's front right corner would come
/// within its clearance, and is not made.)
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_profile_no_fixture_reaches_is_as_it_was() {
    use camcraft_core::job::{FixturePlace, FixtureShape};
    let with = run_with(&["profile"], &["screw"], |job| {
        let FixtureShape::Cylinder { x, .. } = &mut job.setups[0].fixtures[0].shape else {
            panic!("the screw is a cylinder");
        };
        *x = FixturePlace::Min { offset: 20.0 };
    });
    passed_clear(&with);
    let plain = run(&["profile"], &[]);
    assert_eq!(
        with.result.operations[0].path.moves(),
        plain.result.operations[0].path.moves()
    );
    assert!(finding(&with, "CC249").is_none());
}

/// How far `p` is from the polygon `ring`, seen from above: nothing inside.
fn off_ring(p: DVec2, ring: &[DVec2]) -> f64 {
    let next = ring.iter().cycle().skip(1);
    let mut inside = false;
    let mut nearest = f64::INFINITY;
    for (&a, &b) in ring.iter().zip(next) {
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        nearest = nearest.min(p.distance(a + ab * t));
    }
    if inside { 0.0 } else { nearest }
}

/// The measurement stage 5 of decision 0080 is judged by, by hand: each
/// operation of the clamped job, with and without its three fixtures, a
/// line of figures each, written as `table.md` into the folder
/// `CAMCRAFT_CLAMPED_DIR` names, or `camcraft-clamped` in the system's
/// temporary folder. A cut is beside a fixture where its tool's centre, at
/// either end, is within the tool's radius, 3 mm (all three of the job's
/// tools are 6 mm across), and 3 mm more of the fixture's clearance
/// outline seen from above.
///
/// `cargo test --release -p camcraft-session --lib -- --ignored --nocapture fixtures_clamped::measure`
#[test]
#[ignore = "a measurement, run by hand (scripts/by-hand.txt)"]
fn measure() {
    use std::fmt::Write as _;

    use camcraft_core::load::sense::{Sense, seconds_of};

    let out = std::env::var("CAMCRAFT_CLAMPED_DIR").map_or_else(
        |_| std::env::temp_dir().join("camcraft-clamped"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&out).unwrap();
    let ops = ["face", "rough", "profile", "finish", "drill"];
    let all = ["strap clamp", "screw", "vise"];
    let job = crate::read_job(&repo("fixtures/jobs/clamped.camcraft")).unwrap();
    let mut table = String::from(
        "| operation | fixtures | passes | fed mm | rapid mm | rapids | lifts | needless lifts | air s | most arc beside, rad | most arc elsewhere, rad | full width mm | CC117 | CC206 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    let mut notes = String::new();
    let mut widths = String::new();
    // The fixtures' clearance outlines, taken from the run with them, so
    // that the run without them is measured beside the same places.
    let mut rings: Vec<Vec<DVec2>> = Vec::new();
    for fixtures in [&all[..], &[][..]] {
        let ran = run(&ops, fixtures);
        if !fixtures.is_empty() {
            rings = ran
                .prepared
                .fixtures
                .iter()
                .flat_map(|f| f.clearance_outlines())
                .map(|(ring, _)| ring)
                .collect();
        }
        for (k, o) in ran.result.operations.iter().enumerate() {
            let path = &o.path;
            let (mut fed, mut rapid, mut rapids, mut full) = (0.0, 0.0, 0, 0.0);
            let (mut beside, mut elsewhere) = (0.0_f64, 0.0_f64);
            let met = o.engagement.as_deref().unwrap();
            for (i, (from, m)) in path.steps().enumerate() {
                let from = from.unwrap_or(m.to);
                let length = from.distance(m.to);
                if m.feed.is_some() {
                    fed += length;
                } else {
                    rapid += length;
                    rapids += 1;
                }
                let read = met.met(i);
                if read.full_width() && m.role == MoveRole::Cut {
                    full += length;
                    if length > 1.0 {
                        let _ = writeln!(
                            widths,
                            "{} {}: full width {:.2} mm deep from ({:.1}, {:.1}, {:.2}) to ({:.1}, {:.1}, {:.2})",
                            o.name,
                            if fixtures.is_empty() { "none" } else { "three" },
                            read.full_width_depth,
                            from.x,
                            from.y,
                            from.z,
                            m.to.x,
                            m.to.y,
                            m.to.z
                        );
                    }
                }
                if m.role == MoveRole::Cut {
                    let near = [from, m.to]
                        .iter()
                        .any(|p| rings.iter().any(|r| off_ring(p.truncate(), r) <= 6.0));
                    let arc = f64::from(read.arc);
                    if near {
                        beside = beside.max(arc);
                    } else {
                        elsewhere = elsewhere.max(arc);
                    }
                }
            }
            let seconds = seconds_of(path, None);
            let sense = Sense::of(
                path,
                met,
                &seconds,
                None,
                &crate::sense::asked(&job.setups[0].operations[k]),
            );
            let air: f64 = sense.air.iter().map(|(s, _)| s).sum();
            let said = |code: &str| {
                ran.checks
                    .groups
                    .iter()
                    .filter(|g| g.op == Some(k))
                    .flat_map(|g| &g.findings)
                    .filter(|f| f.code == code)
                    .map(|f| format!("{:?}: {}", f.level, f.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            let _ = writeln!(
                table,
                "| {} | {} | {} | {fed:.0} | {rapid:.0} | {rapids} | {} | {} | {air:.1} | {beside:.3} | {elsewhere:.3} | {full:.0} | {} | {} |",
                o.name,
                if fixtures.is_empty() { "none" } else { "three" },
                o.passes,
                sense.lifts.len(),
                sense.needless().count(),
                said("CC117"),
                said("CC206"),
            );
            if !fixtures.is_empty() {
                let _ = writeln!(
                    notes,
                    "- {}: {} {}",
                    o.name,
                    said("CC249"),
                    ran.checks
                        .groups
                        .iter()
                        .filter(|g| g.op == Some(k))
                        .flat_map(|g| &g.findings)
                        .filter(|f| f.code == "CC249")
                        .map(|f| f.detail.as_str())
                        .collect::<String>()
                );
            }
        }
    }
    let text = format!(
        "{table}\nCC249, with the fixtures:\n\n{notes}\nCut full width, over 1 mm long:\n\n{widths}"
    );
    println!("{text}");
    std::fs::write(out.join("table.md"), text).unwrap();
}
