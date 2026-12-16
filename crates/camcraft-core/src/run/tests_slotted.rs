//! Slot clearing on a made-up part: a boss with a long pocket in its top,
//! the tool kept to a band round it, so the channel round the boss and the
//! pocket are each closed, gone into along a slot down its middle and
//! cleared out from it (decision 0052).

use super::tests_bowl::ringed;
use super::*;
use camcraft_geom::topology::Body;

/// The boss's half length and half width, a rounded box, and its height.
const BOSS: (f64, f64) = (25.0, 15.0);
const TOP: f64 = 12.0;
/// The pocket's half length and half width, an oval, and its floor.
const POCKET: (f64, f64) = (16.0, 8.0);
const FLOOR: f64 = 4.0;

/// The distance from the middle to the oval `(a, b)` at `theta`.
fn oval(theta: f64, (a, b): (f64, f64)) -> f64 {
    1.0 / ((theta.cos() / a).powi(2) + (theta.sin() / b).powi(2)).sqrt()
}

/// The distance from the middle to the rounded box `(a, b)` at `theta`: the
/// curve `|x/a|^4 + |y/b|^4 = 1`.
fn rounded(theta: f64, (a, b): (f64, f64)) -> f64 {
    ((theta.cos() / a).abs().powi(4) + (theta.sin() / b).abs().powi(4)).powf(-0.25)
}

/// The boss standing on Z0 round the origin, 50 × 30 × 12, with an oval
/// pocket 32 × 16 and 8 deep in its top: the pocket's floor 0, its wall 1,
/// the boss's top 2, its wall 3 and its base 4.
pub(super) fn boss() -> Body {
    let pocket = |t: f64| oval(t, POCKET);
    let outside = |t: f64| rounded(t, BOSS);
    ringed(
        &[
            (&pocket, FLOOR),
            (&pocket, TOP),
            (&outside, TOP),
            (&outside, 0.0),
        ],
        &[1, 2, 3],
        4,
    )
}

/// A 6 mm flat roughing it with an Adaptive, kept to 8 mm round its
/// silhouette, in a block 10 mm bigger all round: slot clearing as `slot`.
fn job(slot: bool) -> Job {
    crate::testing::read(&format!(
        r#"
version = 3
tolerance = 0.05

[tools.flat]
kind = "flat"
diameter = 6.0
number = 1
flute_length = 20.0

[[model]]
name = "boss"
path = "boss.stl"
units = "mm"

[[stock]]
name = "block"
kind = "around-models"
margin = [10.0, 10.0, 0.0]

[[setup]]
name = "top"
models = ["boss"]
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat"
slot_clearing = {slot}
passes = {{ stepover = 1.2, stepdown = 5.0, feed = 1500.0, stock_to_leave = {{ radial = 0.5, axial = 0.5 }} }}
heights = {{ clearance = {{ ref = "stock-top", offset = 6.0 }}, bottom = {{ ref = "model-bottom", offset = 2.0 }} }}
boundary = {{ kind = "silhouette", containment = "outside", margin = 8.0 }}
"#
    ))
}

/// Slot clearing goes into the channel round the boss and into the pocket
/// along a slot down each one's middle, at every level each is closed at,
/// and the part is roughed as cleanly in far fewer passes than from a helix.
#[test]
fn a_channel_and_a_pocket_are_each_slotted_and_cleared() {
    let body = boss();
    let bodies: Bodies<'_> = [("boss", &body)].into_iter().collect();
    let ran = |slot: bool| {
        let result = run_setup(&job(slot), 0, &bodies).unwrap();
        assert_eq!(result.verify.gouged, 0, "slot clearing {slot}");
        assert!(
            result.is_clean(),
            "{slot}: {:?}",
            result.warnings(crate::say::Lengths::MM)
        );
        let op = &result.operations[0];
        let StrategyDetail::Adaptive(r) = &op.detail else {
            panic!("{:?}", op.detail);
        };
        (r.clone(), op.passes)
    };
    let (with, passes_with) = ran(true);
    let (without, passes_without) = ran(false);
    // The channel at both levels, the pocket at the upper and at the level on
    // its floor.
    assert_eq!(with.slots, 4, "{with:?}");
    assert_eq!(without.slots, 0);
    assert!(with.left_mm2 < 1.0, "{with:?}");
    assert!(
        passes_with * 2 < passes_without,
        "{passes_with} passes against {passes_without}"
    );
}

/// What the tool meets along the boss's roughing, read as it is cut
/// (decision 0054), changing neither the path nor the material: with nothing left for finishing, the arc its side has in
/// material on the passes that cut along the level is the one the roughing
/// steers by, `acos(1 − stepover / R)`, the middle of them within a few
/// degrees of it; the helixes bore down full width, deeper than half the
/// tool, and with slot clearing the slots down each area's middle run full
/// width along the levels, hundreds of millimetres more, each leg as deep as
/// it takes, at most the 5 mm a level is deep; and every
/// chip is worked out at the feed asked, the tool's two flutes at its
/// 18 000 rev/min.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_roughing_meets_what_it_steers_by() {
    use crate::load::{Chips, SLOT_DEPTH, slots};
    use crate::path::toolpath::MoveRole;
    let body = boss();
    let bodies: Bodies<'_> = [("boss", &body)].into_iter().collect();
    let job_of = |slot: bool| {
        let mut job = job(slot);
        let tool = job.tools.get_mut("flat").unwrap();
        tool.flutes = Some(2);
        tool.rpm = 18000;
        job.setups[0].operations[0].passes.stock_to_leave = Default::default();
        job
    };
    let reading = |slot: bool| {
        let threads = Threads::all().unwrap();
        let result = run_setup_reading_chips(&job_of(slot), 0, &bodies, &threads).unwrap();
        assert!(
            result.is_clean(),
            "{slot}: {:?}",
            result.warnings(crate::say::Lengths::MM)
        );
        result
    };
    let read = reading(false);
    let without = read.operations[0].clone();
    // Not asked, nothing is read, and the path and the material are the same.
    let plain = run_setup(&job_of(false), 0, &bodies).unwrap();
    assert!(plain.operations[0].engagement.is_none());
    assert_eq!(*plain.operations[0].path, *without.path);
    let bits = |r: &SetupResult| -> Vec<u32> {
        let after = r.keyframes.last().unwrap().unpack().unwrap();
        after.top().data().iter().map(|v| v.to_bits()).collect()
    };
    assert!(bits(&plain) == bits(&read), "the material is not the same");
    let met = without.engagement.as_deref().unwrap();
    assert_eq!(met.flutes, Some(2));
    assert!((met.diameter - 6.0).abs() < 1e-12);
    let moves = without.path.moves();
    assert!(met.len() <= moves.len());
    let mut arcs: Vec<f64> = (1..moves.len())
        .filter(|&i| {
            let (a, b) = (moves[i - 1].to, moves[i].to);
            moves[i].role == MoveRole::Cut && (a.z - b.z).abs() < 1e-9
        })
        .filter_map(|i| Some(f64::from(met.met(i).arc)).filter(|a| *a > 0.0))
        .collect();
    assert!(arcs.len() > 1000, "{} level cuts", arcs.len());
    arcs.sort_by(f64::total_cmp);
    let middle = arcs[arcs.len() / 2];
    let target = (1.0 - 1.2 / 3.0_f64).acos();
    eprintln!(
        "the roughing's arc: middle of {} level cuts {:.2}° against its {:.2}°",
        arcs.len(),
        middle.to_degrees(),
        target.to_degrees()
    );
    assert!((middle - target).abs() < 4.0_f64.to_radians(), "{middle}");
    // Only the moves the simulator lets cut are read.
    for (i, m) in moves.iter().enumerate() {
        if matches!(m.role, MoveRole::Rapid | MoveRole::Link) {
            assert!(!met.met(i).engaged(), "a rapid at {i}");
        }
    }
    // Full-width cuts: the helixes bore down full width, a turn's layer at a
    // time; the slots with slot clearing run full width along the levels,
    // each leg of a slot's ramp taking what it goes down, the walls of the
    // slot above it beside it, not in its way, nor the wall the passes
    // widening it take next. None takes more than half the tool across its
    // width (decision 0054, amended 2026-11-27).
    let limit = SLOT_DEPTH * 6.0;
    // How far the full-width cuts deeper than `deeper` go along a level, and
    // down.
    let lengths = |op: &OperationResult, deeper: f64| {
        let met = op.engagement.as_deref().unwrap();
        let moves = op.path.moves();
        (1..moves.len())
            .filter(|&i| f64::from(met.met(i).full_width_depth) > deeper)
            .fold((0.0, 0.0), |(level, down), i| {
                let length = moves[i].length(moves[i - 1].to);
                if (moves[i - 1].to.z - moves[i].to.z).abs() < 1e-9 {
                    (level + length, down)
                } else {
                    (level, down + length)
                }
            })
    };
    let with = reading(true).operations[0].clone();
    let (bare, slotted) = (lengths(&without, limit), lengths(&with, limit));
    let (bare_any, slotted_any) = (lengths(&without, 0.0), lengths(&with, 0.0));
    eprintln!(
        "full width, along a level and down, deeper than {limit} mm: {bare:?} mm without slot \
         clearing, {slotted:?} with it; at any depth: {bare_any:?} and {slotted_any:?}"
    );
    assert!(bare_any.1 > 0.0, "a helix bores down full width");
    assert!(slotted_any.0 > bare_any.0 + 250.0, "the slots");
    assert_eq!((bare, slotted), ((0.0, 0.0), (0.0, 0.0)));
    let found = slots(&with.path, with.engagement.as_deref().unwrap(), limit);
    assert!(found.moves == 0 && found.deepest.is_none(), "{found:?}");
    let chips = Chips::of(&without.path, met, without.rpm, None, (None, None)).unwrap();
    let largest = chips.largest.unwrap();
    // No chip thicker than the feed a tooth: 1500 mm/min at 18 000 × 2.
    assert!(largest.value <= 1500.0 / 36000.0 + 1e-9, "{largest:?}");
    assert!(chips.in_material() > 0.0);
}

/// `fixtures/stl/boss-pocket.stl`, the part the held example job
/// `fixtures/jobs/slotted.camcraft` roughs with slot clearing, is this boss
/// written as binary STL, byte for byte, as `dish.stl` is the bowl.
/// `CAMCRAFT_FIXTURE=write` writes it.
#[test]
fn the_boss_fixture_is_this_boss() {
    let body = boss();
    let mesh = body.mesh();
    let mut bytes = vec![0_u8; 80];
    bytes.extend(u32::try_from(mesh.len()).unwrap().to_le_bytes());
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
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/boss-pocket.stl");
    if std::env::var("CAMCRAFT_FIXTURE").is_ok_and(|v| v == "write") {
        std::fs::write(&path, &bytes).unwrap();
    }
    let kept = std::fs::read(&path).unwrap();
    assert!(
        kept == bytes,
        "{} is not the boss as written: write it again with CAMCRAFT_FIXTURE=write",
        path.display()
    );
}
