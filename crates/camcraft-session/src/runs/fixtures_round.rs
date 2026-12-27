//! The operations that clear by levels go round a setup's fixtures
//! ([decision 0080], stage 4): adaptive clearing, pocket clearing, contour,
//! ramp and flat finishing, a 2D pocket and 2D adaptive clearing, each run on
//! the basic operations' block with four fixtures, as a whole job runs, and
//! held to the same job without them.
//!
//! The four, round the part `fixtures/step/ops_block.step`, a block 100 by 70
//! by 20 (X -50 to 50, Y -35 to 35) with a pocket with round corners (X -40
//! to 0, Y -18 to 18, its floor at 14), a round pocket (24 across about X25
//! Y10, its floor at 12) and two small holes, in a block of stock 5 mm
//! bigger each way:
//!
//! - **a clamp on the stock's edge**, its -X side, reaching over the part's
//!   top 7 mm into the pocket, 10 mm over the stock, 3 mm clear;
//! - **a screw in the pocket**, standing 3 mm off its floor, 2 mm clear: the
//!   levels above it go over it, those below round it;
//! - **a tall clamp on the stock's +Y edge**, 12 mm over the stock, 3 mm
//!   clear, beside the round pocket: the cutter in that pocket never comes
//!   within its clearance, but the holder above it, 40 mm across and 20 mm
//!   over the tip, would where the tip is under 15 mm, so the pocket's lower
//!   levels keep further off it than its higher;
//! - **a vise**, a model fixture, two stepped jaws holding the stock's ±Y
//!   sides, their tops 8 and 4 mm under the stock's top, 2 mm clear: met from
//!   above, the tool clears the stock over them and stops at their clearance.
//!
//! Each run passes every check, CC117 among them, and cuts nothing into the
//! part; what a clearing leaves that the same job without the fixtures does
//! not is within the fixtures' reach, the outline grown by the tool and the
//! clearance, and the corners its roundness leaves; and the finishing passes
//! are stretches of those the job without them has, none round a fixture.
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic::cuboid;
use camcraft_toolpath::path::toolpath::MoveRole;
use glam::{DVec2, DVec3, dvec2, dvec3};

use crate::checks::Level;
use crate::test_support::cuts;
use crate::{Ran, load_models, models_of, parse_job};

/// The tools, the part, its stock and the setup, without fixtures or an
/// operation: a 6 mm flat on a 6 mm shank 20 mm out of a holder 30 mm across.
const BASE: &str = r#"
version = 2
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
rpm = 18000
flute_length = 15.0
shank_diameter = 6.0
stickout = 20.0

[tools.flat-6.holder]
name = "collet"
segments = [{ length = 40.0, diameter = 40.0 }]

[[model]]
name = "part"
path = "PART"

[[model]]
name = "vise"
path = "VISE"
units = "mm"

[[stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "top"
models = ["part"]
# Held from below (decision 0123): the clearing cuts the part free of the block, so CC121
# notes the hold rather than fails.
held_from_below = true
stocks = ["block"]
"#;

/// The four fixtures, as the job file has them.
const FIXTURES: &str = r#"
[[setup.fixture]]
name = "edge clamp"
shape = "box"
size = [20.0, 12.0]
x = { from = "min", offset = -12.0 }
y = { from = "center" }
top = { ref = "stock-top", offset = 10.0 }
clearance = 3.0

[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 6.0
x = { from = "min", offset = -35.0 }
y = { from = "center" }
top = { ref = "stock-top", offset = -3.0 }
clearance = 2.0

[[setup.fixture]]
name = "tall clamp"
shape = "box"
size = [20.0, 10.0]
x = { from = "min", offset = -80.0 }
y = { from = "max", offset = 2.0 }
top = { ref = "stock-top", offset = 12.0 }
clearance = 3.0

[[setup.fixture]]
name = "vise"
shape = "model"
model = "vise"
clearance = 2.0
"#;

/// Where each fixture stands, seen from above, for the tests' own reckoning:
/// its footprint's corners, its clearance, and the height under which the
/// tool's holder, 20 mm round its axis and 20 mm over its tip, would come
/// within that clearance of its top, where it is the holder and not the
/// cutter, 3 mm round, that keeps the tool off. The stock is at X -55 to 55,
/// Y -40 to 40, Z 0 to 20.
struct Stands {
    lo: DVec2,
    hi: DVec2,
    clearance: f64,
    holder_under: f64,
}

/// The cutter's radius, and the holder's.
const CUTTER: f64 = 3.0;
const HOLDER: f64 = 20.0;

/// The four fixtures' footprints, the vise's two jaws apart.
fn stands() -> Vec<Stands> {
    let at = |lo: DVec2, hi: DVec2, clearance: f64, top: f64| Stands {
        lo,
        hi,
        clearance,
        holder_under: top + clearance - 20.0,
    };
    vec![
        at(dvec2(-53.0, -6.0), dvec2(-33.0, 6.0), 3.0, 30.0),
        at(dvec2(-23.0, -3.0), dvec2(-17.0, 3.0), 2.0, 17.0),
        at(dvec2(15.0, 37.0), dvec2(35.0, 47.0), 3.0, 32.0),
        at(dvec2(-60.0, -55.0), dvec2(60.0, -40.0), 2.0, 16.0),
        at(dvec2(-60.0, 40.0), dvec2(60.0, 55.0), 2.0, 16.0),
    ]
}

/// How far `p` is from the box `lo` to `hi`, seen from above: nothing inside.
fn off_box(p: DVec2, lo: DVec2, hi: DVec2) -> f64 {
    let d = (lo - p).max(p - hi).max(DVec2::ZERO);
    d.length()
}

/// How far `p` is from the nearest fixture's reach for a tool whose tip is
/// at `z`: its footprint grown by its clearance and the widest of the tool
/// that can come near it there.
fn off_reach(p: DVec2, z: f64) -> f64 {
    stands()
        .iter()
        .map(|s| {
            let widest = if z < s.holder_under { HOLDER } else { CUTTER };
            off_box(p, s.lo, s.hi) - s.clearance - widest
        })
        .fold(f64::INFINITY, f64::min)
}
/// A vise's two stepped jaws holding the stock's ±Y sides, as an STL in
/// millimetres: each a block 15 mm thick along the stock's whole length and
/// more, its top 8 mm under the stock's, and on its outer half a step 4 mm
/// higher.
///
/// Every test of this module reads the file, several at once and in several
/// runs at once, so it is written once a run, under another name and then
/// renamed, and not at all where it is already there as it should be: a
/// reader never meets a file half written.
fn vise_stl(dir: &Path) -> PathBuf {
    static WRITTEN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    WRITTEN.get_or_init(|| write_vise_stl(dir)).clone()
}

fn write_vise_stl(dir: &Path) -> PathBuf {
    let jaw = |s: f64| {
        let low = cuboid(dvec3(-60.0, 40.0, 0.0), dvec3(60.0, 55.0, 12.0));
        let high = cuboid(dvec3(-60.0, 47.5, 0.0), dvec3(60.0, 55.0, 16.0));
        let flip = |m: TriMesh| m.mapped(|p| dvec3(p.x, s * p.y, p.z)).unwrap();
        [flip(low), flip(high)]
    };
    let [a, b] = jaw(1.0);
    let [c, d] = jaw(-1.0);
    let mut text = String::from("solid vise\n");
    for mesh in [&a, &b, &c, &d] {
        for k in 0..mesh.len() {
            let [p, q, r] = mesh.triangle(k).unwrap();
            let n = (q - p).cross(r - p).normalize_or_zero();
            let _ = writeln!(text, "facet normal {} {} {}\nouter loop", n.x, n.y, n.z);
            for v in [p, q, r] {
                let _ = writeln!(text, "vertex {} {} {}", v.x, v.y, v.z);
            }
            text.push_str("endloop\nendfacet\n");
        }
    }
    text.push_str("endsolid vise\n");
    let path = dir.join("vise.stl");
    let as_it_should_be = || std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str());
    if !as_it_should_be() {
        let fresh = dir.join(format!("vise-{}.stl.new", std::process::id()));
        std::fs::write(&fresh, &text).unwrap();
        // Another run may have put the file there in the meantime: that is as
        // good, and only a file that is still wrong is a failure.
        if let Err(e) = std::fs::rename(&fresh, &path) {
            let _ = std::fs::remove_file(&fresh);
            assert!(as_it_should_be(), "{}: {e}", path.display());
        }
    }
    path
}

/// The job: `op`, an operation's table, on the part, with the four fixtures
/// where `fixtures`.
fn job_text(op: &str, fixtures: bool) -> String {
    let dir = std::env::temp_dir().join("camcraft-fixtures-round");
    std::fs::create_dir_all(&dir).unwrap();
    let vise = vise_stl(&dir);
    let part = crate::test_support::fixture("ops_block.step");
    let slashed = |p: &Path| p.display().to_string().replace('\\', "/");
    let mut text = BASE
        .replace("PART", &slashed(&part))
        .replace("VISE", &slashed(&vise));
    if fixtures {
        text.push_str(FIXTURES);
    }
    text.push_str(op);
    text
}

/// `op` run, with the four fixtures where `fixtures`: what its tool met read
/// as it was cut.
fn run(op: &str, fixtures: bool) -> Ran {
    let job = parse_job(&job_text(op, fixtures), "round").unwrap();
    let loaded = load_models(&job, Path::new("."), &[0]).unwrap();
    let models = models_of(&loaded);
    crate::test_support::run_reading_chips(&job, &models)
}

/// The run passed every check, CC117 among them, and cut nothing into the
/// part; CC117 was asked where there are fixtures.
fn passed(ran: &Ran, fixtures: bool) {
    assert!(ran.checks.passed(), "{:?}", ran.checks.failure_lines());
    assert_eq!(ran.result.verify.gouged, 0, "gouged");
    let kept = ran
        .checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .find(|f| f.code == "CC117");
    match kept {
        Some(f) => {
            assert!(fixtures, "CC117 without fixtures: {f:?}");
            assert_eq!(f.level, Level::Pass, "{f:?}");
        }
        None => assert!(!fixtures, "no CC117 with fixtures"),
    }
}

/// Points along `moves` no more than `step` apart.
fn along(moves: &[(DVec3, DVec3)], step: f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    for &(a, b) in moves {
        let n = (a.distance(b) / step).ceil().max(1.0);
        let steps = (0u32..).map(f64::from).take_while(|k| *k <= n);
        out.extend(steps.map(|k| a.lerp(b, k / n)));
    }
    out
}

/// What a clearing left that the same job without the fixtures did not, its
/// cells compared one for one, each against the highest and the lowest of it
/// and the cells round it without them: those higher by more than `by`, each
/// where it is, how much higher and how far past the fixtures' reach for the
/// depth cut there without them, seen from above;
/// and how many are lower, cut where the job without them did not.
fn left_more(with: &Ran, plain: &Ran, by: f64) -> (Vec<(DVec2, f64, f64)>, usize) {
    let after = |r: &Ran| r.result.keyframes.last().unwrap().unpack().unwrap();
    let (a, b) = (after(with), after(plain));
    let (ta, tb) = (a.top(), b.top());
    assert_eq!((ta.nx(), ta.ny()), (tb.nx(), tb.ny()));
    let (mut higher, mut lower) = (Vec::new(), 0);
    for iy in 0..ta.ny() {
        for ix in 0..ta.nx() {
            let Some(ha) = ta.get(ix, iy) else {
                continue;
            };
            // The cells round it without the fixtures, so that a wall's
            // edge a cell to one side or the other is not counted.
            let round: Vec<f64> = (iy.saturating_sub(1)..=iy + 1)
                .flat_map(|y| (ix.saturating_sub(1)..=ix + 1).map(move |x| (x, y)))
                .filter_map(|(x, y)| tb.get(x, y))
                .collect();
            let (Some(hb), Some(highest), Some(lowest)) = (
                tb.get(ix, iy),
                round.iter().copied().reduce(f64::max),
                round.iter().copied().reduce(f64::min),
            ) else {
                continue;
            };
            let p = ta.position(ix, iy).unwrap();
            if ha > highest + by {
                higher.push((p, ha - hb, off_reach(p, hb)));
            } else if ha < lowest - by {
                lower += 1;
            }
        }
    }
    (higher, lower)
}

/// A clearing, with and without the fixtures: both pass, and what it leaves
/// with them that it does not without lies within their reach, give or take
/// the corners a round tool leaves, `corner` mm past it, and a cell; nothing
/// is cut that is not without them. What it left more is written for a
/// picture, `x,y,higher,past` a cell, as `left-<tag>.csv` in the system's
/// temporary folder's `camcraft-fixtures-round`.
fn clears_round(op: &str, tag: &str, corner: f64) {
    let with = run(op, true);
    passed(&with, true);
    let plain = run(op, false);
    passed(&plain, false);
    let pitch = with.result.keyframes[0].pitch();
    let (higher, lower) = left_more(&with, &plain, 0.1);
    let mut csv = String::from("x,y,higher,past\n");
    for (p, h, past) in &higher {
        let _ = writeln!(csv, "{},{},{h},{past}", p.x, p.y);
    }
    let dir = std::env::temp_dir().join("camcraft-fixtures-round");
    std::fs::write(dir.join(format!("left-{tag}.csv")), csv).unwrap();
    assert!(!higher.is_empty(), "the fixtures left nothing");
    let (at, h, furthest) = higher
        .iter()
        .copied()
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .unwrap();
    assert!(
        furthest <= corner + 2.0 * pitch,
        "left {h:.3} mm more at {at}, {furthest:.3} mm past the fixtures' reach"
    );
    assert_eq!(lower, 0, "cut where the job without fixtures did not");
}
/// A finish, with and without the fixtures: both pass; with them, every
/// point it cuts lies within `near` of a pass it cuts without them, so it
/// laid none round a fixture, and it cuts less.
fn finishes_round(op: &str, near: f64) {
    let with = run(op, true);
    passed(&with, true);
    let plain = run(op, false);
    passed(&plain, false);
    let (cw, cp) = (
        cuts(&with.result.operations[0].path),
        cuts(&plain.result.operations[0].path),
    );
    assert!(!cw.is_empty() && !cp.is_empty());
    let length = |c: &[(DVec3, DVec3)]| c.iter().map(|(a, b)| a.distance(*b)).sum::<f64>();
    assert!(length(&cw) < length(&cp), "{} {}", length(&cw), length(&cp));
    for p in along(&cw, 0.5) {
        let off = crate::test_support::off(p, &cp);
        assert!(
            off <= near,
            "{p}: {off:.3} mm off every pass cut without the fixtures"
        );
    }
}

const ADAPTIVE: &str = r#"
[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat-6"
passes = { stepover = 2.0, stepdown = 6.0, feed = 1500.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

const POCKET_CLEARING: &str = r#"
[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "flat-6"
passes = { stepover = 3.0, stepdown = 4.0, feed = 1500.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

const POCKET_2D: &str = r#"
[[setup.operation]]
name = "pocket"
strategy = "pocket"
tool = "flat-6"
passes = { stepover = 3.0, stepdown = 2.0, feed = 1500.0, stock_to_leave = { radial = 0.0, axial = 0.0 } }
outline = "selection"
selection = { faces = [
  { model = "part", index = 11, at = [-20.0, 0.0, 14.0] },
  { model = "part", index = 5, at = [25.0, 10.0, 12.0] },
] }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

const ADAPTIVE_2D: &str = r#"
[[setup.operation]]
name = "pocket"
strategy = "adaptive-2d"
tool = "flat-6"
passes = { stepover = 2.0, stepdown = 2.0, feed = 1500.0, stock_to_leave = { radial = 0.0, axial = 0.0 } }
outline = "selection"
selection = { faces = [
  { model = "part", index = 11, at = [-20.0, 0.0, 14.0] },
  { model = "part", index = 5, at = [25.0, 10.0, 12.0] },
] }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

const CONTOUR: &str = r#"
[[setup.operation]]
name = "walls"
strategy = "contour"
tool = "flat-6"
passes = { stepdown = 2.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

const RAMP: &str = r#"
[[setup.operation]]
name = "walls"
strategy = "ramp"
tool = "flat-6"
passes = { stepdown = 2.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

const FLAT: &str = r#"
[[setup.operation]]
name = "floors"
strategy = "flat"
tool = "flat-6"
passes = { stepover = 3.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

/// Adaptive clearing goes round the four fixtures.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn adaptive_clearing_goes_round() {
    clears_round(ADAPTIVE, "adaptive", 3.0);
}

/// Pocket clearing goes round the four fixtures.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn pocket_clearing_goes_round() {
    clears_round(POCKET_CLEARING, "pocket-clearing", 3.0);
}

/// A 2D pocket of the part's two pockets goes round the clamp reaching into
/// one, the screw in it and the tall clamp's holder beside the other.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_2d_pocket_goes_round() {
    clears_round(POCKET_2D, "pocket", 3.0);
}

/// 2D adaptive clearing of the part's two pockets goes round the clamp
/// reaching into one, the screw in it and the tall clamp's holder beside the
/// other.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn adaptive_2d_goes_round() {
    clears_round(ADAPTIVE_2D, "adaptive-2d", 3.0);
}

/// Contour finishing leaves out the stretches of its passes within a
/// clearance, and gains none round a fixture.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn contour_leaves_out_what_is_within_a_clearance() {
    finishes_round(CONTOUR, 0.05);
}

/// Ramp finishing leaves out what is within a clearance, the walls a
/// fixture breaks cut at their levels, and gains nothing round a fixture.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn ramp_leaves_out_what_is_within_a_clearance() {
    finishes_round(RAMP, 1.0);
}

/// Flat finishing clears the floors but what is within a clearance, the
/// island round the screw in the pocket as a boss's, and nothing else.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn flat_leaves_out_what_is_within_a_clearance() {
    clears_round(FLAT, "flat", 3.0);
}

/// The measurement stage 4 of decision 0080 is judged by, by hand:
/// adaptive clearing and pocket clearing of the block, with and without the
/// four fixtures, each a line of figures, and each path written as CSV, a
/// move a line, `x0,y0,z0,x1,y1,z1,role,arc`, with the fixtures' footprints,
/// for a picture from above. Into the folder `CAMCRAFT_ROUND_DIR` names, or
/// `camcraft-fixtures-round` in the system's temporary folder.
///
/// `cargo test -p camcraft-session --lib -- --ignored --nocapture runs::fixtures_round::measure`
#[test]
#[ignore = "a measurement, run by hand (scripts/by-hand.txt)"]
fn measure() {
    use camcraft_engine::run::StrategyDetail;
    use camcraft_toolpath::load::sense::{Sense, seconds_of};
    let out = std::env::var("CAMCRAFT_ROUND_DIR").map_or_else(
        |_| std::env::temp_dir().join("camcraft-fixtures-round"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&out).unwrap();
    let mut boxes = String::from("x0,y0,x1,y1,clearance,reach,holder_under\n");
    for s in stands() {
        let _ = writeln!(
            boxes,
            "{},{},{},{},{},{CUTTER},{}",
            s.lo.x, s.lo.y, s.hi.x, s.hi.y, s.clearance, s.holder_under
        );
    }
    std::fs::write(out.join("fixtures.csv"), boxes).unwrap();
    let mut table = String::from(
        "| run | passes | fed mm | rapid mm | rapids | lifts | needless lifts (CC243) | air s | most arc near, rad | most arc elsewhere, rad | limit, rad | run s |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (name, op) in [("adaptive", ADAPTIVE), ("pocket-clearing", POCKET_CLEARING)] {
        for fixtures in [false, true] {
            let started = std::time::Instant::now();
            let ran = run(op, fixtures);
            let run_s = started.elapsed().as_secs_f64();
            passed(&ran, fixtures);
            let job = parse_job(&job_text(op, fixtures), "round").unwrap();
            let o = &ran.result.operations[0];
            let path = &o.path;
            let met = o.engagement.as_deref().unwrap();
            let mut csv = String::from("x0,y0,z0,x1,y1,z1,role,arc\n");
            let (mut fed, mut rapid, mut rapids) = (0.0, 0.0, 0);
            let (mut near, mut elsewhere) = (0.0_f64, 0.0_f64);
            for (i, (from, m)) in path.steps().enumerate() {
                let from = from.unwrap_or(m.to);
                let length = from.distance(m.to);
                let arc = f64::from(met.met(i).arc);
                if m.feed.is_some() {
                    fed += length;
                } else {
                    rapid += length;
                    rapids += 1;
                }
                if m.role == MoveRole::Cut {
                    // Beside a fixture: within 3 mm of where its clearance
                    // keeps the tool's centre.
                    if off_reach(from.truncate(), from.z).min(off_reach(m.to.truncate(), m.to.z))
                        <= 3.0
                    {
                        near = near.max(arc);
                    } else {
                        elsewhere = elsewhere.max(arc);
                    }
                }
                let _ = writeln!(
                    csv,
                    "{},{},{},{},{},{},{:?},{arc}",
                    from.x, from.y, from.z, m.to.x, m.to.y, m.to.z, m.role
                );
            }
            let tag = format!("{name}-{}", if fixtures { "fixtures" } else { "plain" });
            std::fs::write(out.join(format!("{tag}.csv")), csv).unwrap();
            let seconds = seconds_of(path, None);
            let sense = Sense::of(
                path,
                met,
                &seconds,
                None,
                (
                    &crate::checks::sense::asked(&job.setups[0].operations[0], o.spindle),
                    None,
                ),
            );
            let air: f64 = sense.air.iter().map(|(s, _)| s).sum();
            let needless = ran
                .checks
                .groups
                .iter()
                .flat_map(|g| &g.findings)
                .filter(|f| f.code == "CC243")
                .map(|f| f.message.clone())
                .collect::<Vec<_>>()
                .join("; ");
            let limit = match &o.detail {
                StrategyDetail::Adaptive(r) => format!("{:.3}", r.guards.limit),
                _ => "-".into(),
            };
            let _ = writeln!(
                table,
                "| {tag} | {} | {fed:.0} | {rapid:.0} | {rapids} | {} | {needless} | {air:.1} | {near:.3} | {elsewhere:.3} | {limit} | {run_s:.1} |",
                o.passes,
                sense.lifts.len(),
            );
        }
    }
    println!("{table}");
    std::fs::write(out.join("table.md"), table).unwrap();
}
