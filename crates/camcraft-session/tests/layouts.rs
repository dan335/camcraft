//! One model, a part of two layouts that place it two ways (decision 0091):
//! read, loaded, laid out and run through what the crate offers. Each held
//! by a setup of its own, each setup cuts the part where its own layout puts
//! it, and neither where the other's does. Held by one setup at several
//! places, the setup cuts it at each, as one place would, moved by the
//! place's position, and a setup that starts from it starts each place
//! from what was cut at it.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]

use std::path::{Path, PathBuf};

use camcraft_core::job::{Job, JobError, LayoutPlace, Origin, PointRef, Snap, Transform};
use camcraft_core::path::toolpath::{Move, MoveRole, starting_at};
use camcraft_core::setup::frame::{Axis, Orientation};
use camcraft_session::{Ran, load_models, models_of, parse_job, run_setup};
use glam::{DVec2, DVec3};

/// The job: the hinge jig as its file has it in layout `flat`, and turned a
/// quarter round and moved 200 mm along X in layout `turned`; a block round
/// each, and a setup holding each that faces its block.
const JOB: &str = r#"
version = 6
tolerance = 0.1

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1

[[model]]
name = "jig"
path = "hinge_jig.step"

[[layout]]
name = "flat"

[[layout.part]]
model = "jig"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]

[[layout]]
name = "turned"

[[layout.part]]
model = "jig"
transform = { position = [200.0, 0.0, 0.0], rotation = [0.0, 0.0, 90.0] }

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]

[[setup]]
name = "as drawn"

[[setup.place]]
layout = "flat"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }

[[setup]]
name = "turned"

[[setup.place]]
layout = "turned"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }
"#;

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

#[test]
fn a_model_in_two_layouts_is_cut_where_each_puts_it() {
    let job = parse_job(JOB, "two layouts").unwrap();
    job.validate().unwrap();
    let loaded = load_models(&job, &here(), &[0, 1]).unwrap();
    // Loaded once, as its file has it, and placed once more for the layout
    // that moves it.
    assert_eq!(loaded.models.len(), 1);
    assert_eq!(loaded.placed.len(), 1);
    assert!(loaded.placed.contains_key(&("turned".to_string(), 0)));
    let file = &loaded.models["jig"];
    let models = models_of(&loaded);

    let turn = Transform {
        position: [200.0, 0.0, 0.0],
        rotation: [0.0, 0.0, 90.0],
        ..Transform::default()
    }
    .matrix();
    let drawn = file.body.mesh().bounds().unwrap();
    let mut moved = file
        .body
        .mesh()
        .vertices()
        .iter()
        .map(|&v| turn.transform_point3(v));
    let first = moved.next().unwrap();
    let (lo, hi) = moved.fold((first, first), |(l, h), v| (l.min(v), h.max(v)));

    for (index, (want_lo, want_hi)) in [(0, (drawn.min, drawn.max)), (1, (lo, hi))] {
        let ran = run_setup(&job, index, &models).unwrap();
        let p = &ran.prepared;
        let b = p.model_bounds;
        assert!(
            b.min.distance(want_lo) < 1e-6 && b.max.distance(want_hi) < 1e-6,
            "setup {index}: the part is at {b:?}, not {want_lo} to {want_hi}"
        );
        // The block is round its own layout's part.
        let s = p.stock_bounds();
        let (s_lo, s_hi) = (
            p.places[0]
                .frame
                .to_setup(want_lo)
                .min(p.places[0].frame.to_setup(want_hi)),
            p.places[0]
                .frame
                .to_setup(want_lo)
                .max(p.places[0].frame.to_setup(want_hi)),
        );
        assert!(
            (s.min.truncate() - (s_lo.truncate() - glam::DVec2::splat(2.0))).length() < 1e-6
                && (s.max.truncate() - (s_hi.truncate() + glam::DVec2::splat(2.0))).length() < 1e-6,
            "setup {index}: the block {s:?} is not round its part"
        );
        // Every cut is over that block, and none over the other layout's.
        let cuts: Vec<DVec3> = ran.result.operations[0]
            .path
            .moves()
            .iter()
            .map(|m| m.to)
            .collect();
        assert!(!cuts.is_empty(), "setup {index} cut nothing");
        for c in &cuts {
            assert!(
                c.x >= s.min.x - 6.0 && c.x <= s.max.x + 6.0,
                "setup {index}: a move at {c}, off its block {s:?}"
            );
        }
    }
    // The two setups are of two places: the turned part lies far along X.
    assert!(lo.x > drawn.max.x + 100.0);
}

/// The job of places: the hinge jig as its file has it in layout `flat`,
/// and turned and moved in layout `turned`, a block round each, a
/// millimetre under it too; setup `placed` holds `flat` at one place, faces
/// its block and cuts round the part's walls, and setup `under`, turned
/// over, starts from what it left and faces the block's other side. The
/// tests stand the layouts at more places. The tool's flutes are long
/// enough for any wall of the jig, whichever way up.
const PLACED: &str = r#"
version = 6
tolerance = 0.1

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1
flute_length = 40.0
stickout = 50.0

[[model]]
name = "jig"
path = "hinge_jig.step"

[[layout]]
name = "flat"

[[layout.part]]
model = "jig"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]
below = 1.0

[[layout]]
name = "turned"

[[layout.part]]
model = "jig"
transform = { position = [200.0, 0.0, 0.0], rotation = [0.0, 0.0, 90.0] }

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]
below = 1.0

[[setup]]
name = "placed"

[[setup.place]]
layout = "flat"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }

[[setup.operation]]
name = "walls"
strategy = "contour"
tool = "flat-6"
passes = { stepdown = 4.0, feed = 1500.0 }

[[setup]]
name = "under"
# Held from below (decision 0123): facing the turned stock takes off the skin the jig stood on, so CC121
# notes the hold rather than fails.
held_from_below = true
starts_from = "placed"

[[setup.place]]
layout = "flat"
orientation = { z = "-z", x = "+x" }

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }
"#;

const UP: Orientation = Orientation {
    z: Axis::PosZ,
    x: Axis::PosX,
};

/// [`PLACED`], read and checked.
fn placed() -> Job {
    let job = parse_job(PLACED, "places").unwrap();
    job.validate().unwrap();
    job
}

/// Setup `index` of `job`, run on the jig, with every setup it starts from.
fn run(job: &Job, index: usize) -> Ran {
    let loaded = load_models(job, &here(), &[0, 1]).unwrap();
    run_setup(job, index, &models_of(&loaded)).unwrap()
}

/// Layout `layout` at `position`, turned `orientation`.
fn place(layout: &str, position: [f64; 3], orientation: Orientation) -> LayoutPlace {
    LayoutPlace {
        position,
        orientation,
        ..LayoutPlace::of(layout)
    }
}

/// How far apart along X places stand, the one-place block's width and
/// more: clear of each other.
fn apart(one: &Ran) -> f64 {
    let b = one.result.stocks[0];
    ((b.max.x - b.min.x) / 10.0).ceil() * 10.0 + 20.0
}

/// The cutting moves of `ran`'s operation `op` over block `block`, as
/// straight pieces a micrometre from their arcs, moved back by `by`: what
/// was cut there, as one place would have it.
fn cuts_at(ran: &Ran, op: usize, block: usize, by: DVec3) -> Vec<(DVec3, DVec3)> {
    let b = ran.result.stocks[block];
    let reach = 10.0;
    let over = |p: DVec3| {
        p.x >= b.min.x - reach
            && p.x <= b.max.x + reach
            && p.y >= b.min.y - reach
            && p.y <= b.max.y + reach
    };
    let moves = ran.result.operations[op].path.moves();
    let Some(first) = moves.first() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (from, m) in starting_at(first.to, moves) {
        if m.role != MoveRole::Cut || !over(from) || !over(m.to) {
            continue;
        }
        let mut at = from;
        for p in m.chords(from, 0.001) {
            out.push((at - by, p - by));
            at = p;
        }
    }
    out
}

/// How far point `p` is from the nearest of `pieces`.
fn off(p: DVec3, pieces: &[(DVec3, DVec3)]) -> f64 {
    pieces
        .iter()
        .map(|&(a, b)| {
            let d = b - a;
            let t = if d.length_squared() > 0.0 {
                ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            p.distance(a + d * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Whether `a` and `b` cut the same: as long in all, to a micrometre and
/// one more for every metre, and every end of each on the other, to a
/// micrometre. A closed loop begun at another point is the same cut.
fn same_cuts(a: &[(DVec3, DVec3)], b: &[(DVec3, DVec3)]) -> Result<(), String> {
    let long = |s: &[(DVec3, DVec3)]| s.iter().map(|(p, q)| p.distance(*q)).sum::<f64>();
    let (la, lb) = (long(a), long(b));
    if (la - lb).abs() > 1e-3 + la * 1e-6 {
        return Err(format!("{la} mm against {lb} mm"));
    }
    for (x, y) in [(a, b), (b, a)] {
        for &(p, q) in x {
            for e in [p, q] {
                let by = off(e, y);
                if by > 1e-3 {
                    return Err(format!("{e} is {by} mm off the other's cuts"));
                }
            }
        }
    }
    Ok(())
}

/// Of operation `op` of `ran`, the length of its cutting moves in all, the
/// length over no block, seen from above, and the furthest any point of them
/// is from every block, in millimetres: each move a micrometre from its arc,
/// taken a quarter millimetre at a time.
fn over_air(ran: &Ran, op: usize) -> (f64, f64, f64) {
    let blocks = &ran.result.stocks;
    let off = |p: DVec3| {
        blocks
            .iter()
            .map(|b| {
                let d = (b.min.truncate() - p.truncate())
                    .max(p.truncate() - b.max.truncate())
                    .max(glam::DVec2::ZERO);
                d.length()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let moves = ran.result.operations[op].path.moves();
    let (mut all, mut air, mut furthest) = (0.0, 0.0, 0.0_f64);
    for (from, m) in starting_at(moves[0].to, moves) {
        if m.role != MoveRole::Cut {
            continue;
        }
        let mut at = from;
        for p in m.chords(from, 0.001) {
            let long = at.distance(p);
            let n = (long / 0.25).ceil().max(1.0);
            for k in 0..n as usize {
                let (a, b) = (k as f64 / n, (k + 1) as f64 / n);
                let mid = at.lerp(p, (a + b) / 2.0);
                all += long / n;
                if off(mid) > 0.0 {
                    air += long / n;
                }
                furthest = furthest.max(off(at.lerp(p, b)));
            }
            at = p;
        }
    }
    (all, air, furthest)
}

/// Facing four blocks apart faces each and runs over none of the air
/// between them: no cutting move is further from every block than the tool
/// reaches past a block's side, its radius and its pass extension, the
/// radius again; and the share of its cutting length over no block is what
/// one block's is, its passes run on past its sides.
#[test]
fn facing_cuts_each_block_and_not_the_air_between() {
    let job = placed();
    let one = run(&job, 0);
    let step = apart(&one);
    let at = [
        [0.0, 0.0, 0.0],
        [step, 0.0, 0.0],
        [0.0, step, 0.0],
        [step, step, 0.0],
    ];
    let mut four = job.clone();
    four.setups[0].places = at.iter().map(|&p| place("flat", p, UP)).collect();
    four.setups[1].places = at.iter().map(|&p| place("flat", p, UP.flipped())).collect();
    let ran = run(&four, 0);
    let (all1, air1, far1) = over_air(&one, 0);
    let (all4, air4, far4) = over_air(&ran, 0);
    eprintln!(
        "facing over no block: one place {:.1} of {:.1} mm, {:.1} %, at most {far1:.3} mm off; \
         four places {:.1} of {:.1} mm, {:.1} %, at most {far4:.3} mm off",
        air1,
        all1,
        100.0 * air1 / all1,
        air4,
        all4,
        100.0 * air4 / all4
    );
    assert!(ran.passed(), "{:?}", ran.checks);
    // The tool's radius, 3, and its pass extension, as much again.
    assert!(far4 <= 6.0 + 1e-6, "{far4}");
    assert!(
        (air4 / all4 - air1 / all1).abs() < 0.02,
        "{air4} of {all4} against {air1} of {all1}"
    );
}

/// The volume of material a run removed, in cubic millimetres.
fn removed(ran: &Ran) -> f64 {
    let k = &ran.result.keyframes;
    k[0].unpack().unwrap().volume() - k.last().unwrap().unpack().unwrap().volume()
}

/// One layout at four places: the checks pass; four times the material is
/// removed, within the grids' sampling; and each place's walls are cut as
/// the one place's are, moved by its position: the cutting moves, for how
/// high the tool lifts between them, and where a loop begins, depend on the
/// material round about and where the tool comes from, which the other
/// blocks change. Facing is held apart
/// (`facing_cuts_each_block_and_not_the_air_between`).
#[test]
fn one_layout_at_four_places_is_cut_at_each() {
    let job = placed();
    let one = run(&job, 0);
    assert!(one.passed(), "{:?}", one.checks);
    let step = apart(&one);
    let at = [
        [0.0, 0.0, 0.0],
        [step, 0.0, 0.0],
        [0.0, step, 0.0],
        [step, step, 0.0],
    ];
    let mut four = job.clone();
    four.setups[0].places = at.iter().map(|&p| place("flat", p, UP)).collect();
    four.setups[1].places = at.iter().map(|&p| place("flat", p, UP.flipped())).collect();
    four.validate().unwrap();
    let ran = run(&four, 0);
    assert!(ran.passed(), "{:?}", ran.checks);
    assert_eq!(ran.result.places.len(), 4);
    assert_eq!(ran.result.stocks.len(), 4);

    let (v1, v4) = (removed(&one), removed(&ran));
    let pitch = |r: &Ran| r.result.keyframes[0].unpack().unwrap().top().pitch();
    eprintln!(
        "removed: one place {v1:.1} mm³ at a {:.4} mm grid, four places {v4:.1} mm³ at a \
         {:.4} mm grid, {:.4} % off four times",
        pitch(&one),
        pitch(&ran),
        (v4 / (4.0 * v1) - 1.0) * 100.0
    );
    assert!((v4 / (4.0 * v1) - 1.0).abs() < 0.01, "{v1} and {v4}");

    // Nothing at all between the blocks, at the start or the end: a column
    // no block covers holds no piece of material, not even a sliver.
    for (when, k) in [("start", 0), ("end", ran.result.keyframes.len() - 1)] {
        let stock = ran.result.keyframes[k].unpack().unwrap();
        let field = stock.top();
        let (mut gap, mut thick, mut pieces) = (0, 0.0_f64, 0);
        for iy in 0..field.ny() {
            for ix in 0..field.nx() {
                let p =
                    field.origin() + glam::DVec2::new(f64::from(ix), f64::from(iy)) * field.pitch();
                let inside = ran.result.stocks.iter().any(|b| {
                    p.x >= b.min.x - field.pitch()
                        && p.x <= b.max.x + field.pitch()
                        && p.y >= b.min.y - field.pitch()
                        && p.y <= b.max.y + field.pitch()
                });
                if inside {
                    continue;
                }
                gap += 1;
                for (lo, hi) in stock.intervals(ix, iy) {
                    thick = thick.max(hi - lo);
                    pieces += 1;
                }
            }
        }
        eprintln!(
            "between the blocks at the {when}: {gap} columns, {pieces} pieces of material, the \
             thickest {thick} mm"
        );
        assert_eq!(
            pieces, 0,
            "between the blocks at the {when}, {thick} mm thick"
        );
    }

    let want = cuts_at(&one, 1, 0, DVec3::ZERO);
    assert!(!want.is_empty());
    for (k, p) in at.iter().enumerate() {
        let got = cuts_at(&ran, 1, k, DVec3::from_array(*p));
        if let Err(e) = same_cuts(&got, &want) {
            panic!("the walls at place {}: {e}", k + 1);
        }
    }
}

/// Two layouts in one setup, the turned one beside the other, and a
/// quarter turned and a face down place beside one as drawn: each is cut
/// where its place stands it, and the checks pass.
#[test]
fn places_of_two_layouts_and_turned_ways_are_each_cut() {
    let job = placed();
    let one = run(&job, 0);
    let step = apart(&one);
    for places in [
        vec![
            place("flat", [0.0; 3], UP),
            place("turned", [-200.0, 2.0 * step, 0.0], UP),
        ],
        vec![
            place("flat", [0.0; 3], UP),
            place(
                "flat",
                [2.0 * step, 0.0, 0.0],
                Orientation {
                    z: Axis::PosZ,
                    x: Axis::PosY,
                },
            ),
            place("flat", [0.0, 2.0 * step, 0.0], UP.flipped()),
        ],
    ] {
        let mut job = job.clone();
        job.setups[0].places = places;
        job.setups.pop();
        job.validate().unwrap();
        let ran = run(&job, 0);
        assert!(ran.passed(), "{:?}", ran.checks);
        // Every block is cut, by the walls round its own copy.
        let walls = &ran.result.operations[1].path;
        for (k, b) in ran.result.stocks.iter().enumerate() {
            let over = walls.moves().iter().filter(|m| {
                m.role != MoveRole::Rapid
                    && m.to.x >= b.min.x
                    && m.to.x <= b.max.x
                    && m.to.y >= b.min.y
                    && m.to.y <= b.max.y
            });
            assert!(over.count() > 10, "place {} not cut", k + 1);
        }
    }
}

/// Two places, then a setup turned over that starts from them: each of its
/// places starts from what was cut at that place, as the one place of the
/// one-place job does, so it removes twice what that one removes.
#[test]
fn a_setup_starts_each_place_from_what_was_cut_at_it() {
    let job = placed();
    let one = run(&job, 1);
    assert!(one.passed(), "{:?}", one.checks);
    let step = apart(&run(&job, 0));
    let mut two = job.clone();
    for (s, up) in two.setups.iter_mut().zip([UP, UP.flipped()]) {
        s.places = vec![
            place("flat", [0.0; 3], up),
            place("flat", [step, 0.0, 0.0], up),
        ];
    }
    two.validate().unwrap();
    let ran = run(&two, 1);
    assert!(ran.passed(), "{:?}", ran.checks);
    assert_eq!(ran.result.started_from, ["placed"]);
    let (v1, v2) = (removed(&one), removed(&ran));
    eprintln!(
        "removed turned over: one place {v1:.1} mm³, two places {v2:.1} mm³, {:.4} % off twice",
        (v2 / (2.0 * v1) - 1.0) * 100.0
    );
    assert!((v2 / (2.0 * v1) - 1.0).abs() < 0.01, "{v1} and {v2}");
    let start = |r: &Ran| r.result.keyframes[0].unpack().unwrap().volume();
    let (s1, s2) = (start(&one), start(&ran));
    assert!((s2 / (2.0 * s1) - 1.0).abs() < 0.01, "{s1} and {s2}");
}

/// What a setup of several places cannot do is refused, saying what to do:
/// blocks of two places over one spot; a setup starting from one that holds
/// its layout another number of times; and a work zero or a Morph picked on
/// a model that stands at two places.
#[test]
fn what_several_places_cannot_do_is_refused() {
    let job = placed();
    let mut over = job.clone();
    over.setups[0]
        .places
        .push(place("flat", [5.0, 0.0, 0.0], UP));
    over.setups.pop();
    over.validate().unwrap();
    let loaded = load_models(&over, &here(), &[0]).unwrap();
    let e = run_setup(&over, 0, &models_of(&loaded))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("place 1 (layout 'flat')") && e.contains("place 2 (layout 'flat')"),
        "{e}"
    );

    let mut counts = job.clone();
    counts.setups[0]
        .places
        .push(place("flat", [500.0, 0.0, 0.0], UP));
    assert!(matches!(
        counts.validate(),
        Err(JobError::StartOtherLayout { .. })
    ));

    let mut zero = counts.clone();
    zero.setups.pop();
    zero.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "jig".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    let e = zero.validate().unwrap_err();
    assert!(
        matches!(e, JobError::ZeroOnCopies { copies: 2, .. }),
        "{e:?}"
    );
    assert!(
        e.to_string()
            .contains("the setup's places stand 2 copies of"),
        "{e}"
    );

    let mut morph = counts;
    morph.setups.pop();
    let mut op = camcraft_core::job::Operation::fresh(
        "morph",
        camcraft_core::job::StrategySpec::named("morph").unwrap(),
        (Some("flat-6".into()), morph.tools.get("flat-6"), None),
    );
    op.selection.edges = vec![camcraft_core::job::FeatureRef {
        model: "jig".into(),
        index: 0,
        at: [0.0; 3],
    }];
    morph.setups[0].operations.push(op);
    let e = morph.validate().unwrap_err();
    assert!(
        matches!(e, JobError::MorphOnCopies { copies: 2, .. }),
        "{e:?}"
    );
}

/// The hinge jig at two places 80 mm apart, and an operation of each
/// strategy that works over an area rather than a pick: each run on the
/// blocks as they start, for [`crossings_measured`].
const SWEEP: &str = r#"
version = 6
tolerance = 0.1

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1
flute_length = 40.0
stickout = 50.0

[tools.ball-6]
kind = "ball"
diameter = 6.0
number = 2
flute_length = 40.0
stickout = 50.0

[[model]]
name = "jig"
path = "hinge_jig.step"

[[layout]]
name = "flat"

[[layout.part]]
model = "jig"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]
below = 2.0

[[setup]]
name = "two"

[[setup.place]]
layout = "flat"

[[setup.place]]
layout = "flat"
position = [80.0, 0.0, 0.0]

[[setup.operation]]
name = "adaptive"
strategy = "adaptive"
tool = "flat-6"
passes = { stepdown = 3.0, stepover = 1.5, feed = 1500.0 }

[[setup.operation]]
name = "pocket clearing"
strategy = "pocket-clearing"
tool = "flat-6"
passes = { stepdown = 3.0, stepover = 2.0, feed = 1500.0 }

[[setup.operation]]
name = "2d adaptive"
strategy = "adaptive-2d"
tool = "flat-6"
passes = { stepdown = 1.0, stepover = 1.5, feed = 1500.0 }
heights = { bottom = { ref = "stock-top", offset = -2.0 } }

[[setup.operation]]
name = "2d pocket"
strategy = "pocket"
tool = "flat-6"
passes = { stepdown = 1.0, stepover = 2.0, feed = 1500.0 }
heights = { bottom = { ref = "stock-top", offset = -2.0 } }

[[setup.operation]]
name = "2d contour"
strategy = "profile"
tool = "flat-6"
passes = { stepdown = 3.0, feed = 1500.0 }

[[setup.operation]]
name = "contour"
strategy = "contour"
tool = "flat-6"
passes = { stepdown = 3.0, feed = 1500.0 }

[[setup.operation]]
name = "parallel"
strategy = "parallel"
tool = "ball-6"
passes = { stepover = 2.0, feed = 1500.0 }

[[setup.operation]]
name = "scallop"
strategy = "scallop"
tool = "ball-6"
passes = { stepover = 2.0, feed = 1500.0 }

[[setup.operation]]
name = "3d spiral"
strategy = "3d-spiral"
tool = "ball-6"
passes = { stepover = 2.0, feed = 1500.0 }

[[setup.operation]]
name = "flat"
strategy = "flat"
tool = "flat-6"
passes = { stepover = 2.0, feed = 1500.0 }

[[setup.operation]]
name = "ramp"
strategy = "ramp"
tool = "ball-6"
passes = { stepdown = 2.0, feed = 1500.0 }

[[setup.operation]]
name = "pencil"
strategy = "pencil"
tool = "ball-6"
passes = { feed = 1500.0 }
"#;

/// How often operation `op` of `ran` goes from cutting one group of blocks
/// to cutting another, a group being blocks within 10 mm of each other seen
/// from above, a cut counted for the group nearest it; and what it travels
/// between, from the last cut in one to the first in the next: moves at a
/// feed, their length in millimetres and their time in seconds, and rapids,
/// their length. A cutting move that itself runs from one group to another
/// is counted too, as travel at its feed. Last, of that travel, what is
/// over a gap, farther than 3 mm (a 6 mm tool's radius) from every block
/// seen from above: its length at a feed, and the lowest height of any move
/// there, `None` where nothing went over one.
fn crossings(ran: &Ran, op: usize) -> (usize, f64, f64, f64, f64, Option<f64>) {
    let boxes: Vec<(DVec2, DVec2)> = ran
        .result
        .stocks
        .iter()
        .map(|b| (b.min.truncate(), b.max.truncate()))
        .collect();
    let apart =
        |a: (DVec2, DVec2), b: (DVec2, DVec2)| (a.0 - b.1).max(b.0 - a.1).max(DVec2::ZERO).length();
    // Each block's group: the least block it reaches, through the others.
    let mut group: Vec<usize> = (0..boxes.len()).collect();
    for _ in 0..boxes.len() {
        for i in 0..boxes.len() {
            for j in 0..boxes.len() {
                if apart(boxes[i], boxes[j]) <= 10.0 {
                    let g = group[i].min(group[j]);
                    group[i] = g;
                    group[j] = g;
                }
            }
        }
    }
    let of = |p: DVec3| {
        let q = p.truncate();
        let k = (0..boxes.len())
            .min_by(|&a, &b| apart(boxes[a], (q, q)).total_cmp(&apart(boxes[b], (q, q))))
            .unwrap();
        group[k]
    };
    // Of a move from `from`, the length over a gap and the lowest height
    // there, sampled every half millimetre.
    let over_gap = |from: DVec3, m: &Move| {
        let (mut over, mut low) = (0.0, None::<f64>);
        let mut at = from;
        for p in m.chords(from, 0.001) {
            let long = at.distance(p);
            let n = (long / 0.5).ceil().max(1.0);
            for k in 0..n as usize {
                let mid = at.lerp(p, (k as f64 + 0.5) / n);
                let q = mid.truncate();
                if boxes.iter().all(|&b| apart(b, (q, q)) > 3.0) {
                    over += long / n;
                    low = Some(low.map_or(mid.z, |l: f64| l.min(mid.z)));
                }
            }
            at = p;
        }
        (over, low)
    };
    let lower = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let moves = ran.result.operations[op].path.moves();
    let (mut count, mut fed, mut time, mut rapid) = (0, 0.0, 0.0, 0.0);
    let (mut gap_fed, mut gap_low) = (0.0, None::<f64>);
    let (mut at, mut since) = (None::<usize>, (0.0, 0.0, 0.0));
    let mut since_gap = (0.0, None::<f64>);
    for (from, m) in starting_at(moves[0].to, moves) {
        let long = m.length(from);
        let (over, low) = over_gap(from, m);
        if m.role != MoveRole::Cut {
            if m.feed.is_some() {
                since_gap.0 += over;
            }
            since_gap.1 = lower(since_gap.1, low);
            match m.feed {
                Some(f) => {
                    since.0 += long;
                    since.1 += long / f * 60.0;
                }
                None => since.2 += long,
            }
            continue;
        }
        let (g0, g1) = (of(from), of(m.to));
        if at.is_some_and(|g| g != g0) {
            count += 1;
            fed += since.0;
            time += since.1;
            rapid += since.2;
            gap_fed += since_gap.0;
            gap_low = lower(gap_low, since_gap.1);
        }
        if g0 != g1 {
            count += 1;
            fed += long;
            time += long / m.feed.unwrap() * 60.0;
            gap_fed += over;
            gap_low = lower(gap_low, low);
        }
        at = Some(g1);
        since = (0.0, 0.0, 0.0);
        since_gap = (0.0, None);
    }
    (count, fed, time, rapid, gap_fed, gap_low)
}

/// Each operation's crossings between groups of blocks apart
/// ([`crossings`]), on the four-place held job, both setups, and on
/// [`SWEEP`]'s operations at two places: a measurement, printed.
/// `cargo test -p camcraft-session --test layouts crossings_measured -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run by hand: each operation's crossings between blocks apart"]
fn crossings_measured() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jobs/four-places.camcraft");
    let four = camcraft_session::read_job(&file).unwrap();
    let loaded = load_models(&four, file.parent().unwrap(), &[0, 1]).unwrap();
    let mut runs: Vec<(String, Ran)> = Vec::new();
    for setup in 0..2 {
        let ran = run_setup(&four, setup, &models_of(&loaded)).unwrap();
        runs.push((format!("four-places {}", four.setups[setup].name), ran));
    }
    let sweep = parse_job(SWEEP, "sweep").unwrap();
    sweep.validate().unwrap();
    let loaded = load_models(&sweep, &here(), &[0]).unwrap();
    runs.push((
        "two places".into(),
        run_setup(&sweep, 0, &models_of(&loaded)).unwrap(),
    ));
    for (what, ran) in &runs {
        for (op, o) in ran.result.operations.iter().enumerate() {
            let (count, fed, time, rapid, gap_fed, gap_low) = crossings(ran, op);
            let top = ran
                .result
                .stocks
                .iter()
                .map(|b| b.max.z)
                .fold(f64::MIN, f64::max);
            let low = gap_low.map_or("nothing".into(), |z| {
                format!("{:.1} mm over the highest block", z - top)
            });
            println!(
                "{what}, {} ({}): {count} crossing(s); between groups {fed:.1} mm at a feed, \
                 {time:.1} s, and {rapid:.1} mm at rapid; over a gap {gap_fed:.1} mm at a \
                 feed, the lowest {low}",
                o.name, o.strategy
            );
        }
    }
}

/// Every place where the held jobs of layouts leave material more than the
/// limit above the part (CC206), setup by setup, largest first: a
/// measurement, printed, to say what each is.
/// `cargo test -p camcraft-session --test layouts leftover_listed -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run by hand: where the held jobs of layouts leave material"]
fn leftover_listed() {
    for name in ["two-layouts", "four-places"] {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../fixtures/jobs/{name}.camcraft"));
        let job = camcraft_session::read_job(&file).unwrap();
        let loaded = load_models(&job, file.parent().unwrap(), &[0, 1]).unwrap();
        for setup in 0..job.setups.len() {
            let ran = run_setup(&job, setup, &models_of(&loaded)).unwrap();
            let r = &ran.result;
            println!(
                "{name}, {}: {} place(s) over {:.2} mm",
                job.setups[setup].name,
                r.leftover.len(),
                r.leftover_limit
            );
            for l in &r.leftover {
                println!(
                    "  {:.2} mm2 from X{:.2} Y{:.2} to X{:.2} Y{:.2}, up to {:.2} mm",
                    l.area_mm2, l.lo.x, l.lo.y, l.hi.x, l.hi.y, l.tallest_mm
                );
            }
        }
    }
}

/// Two layouts of the hinge jig whose blocks stand at different heights, the
/// second 5 mm taller, at two places 80 mm apart, and two 2D operations over
/// the whole stock, each cut half a millimetre down from the top.
const HEIGHTS: &str = r#"
version = 6
tolerance = 0.1

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1
flute_length = 40.0
stickout = 50.0

[[model]]
name = "jig"
path = "hinge_jig.step"

[[layout]]
name = "low"

[[layout.part]]
model = "jig"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]
below = 2.0

[[layout]]
name = "high"

[[layout.part]]
model = "jig"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 6.0]
below = 2.0

[[setup]]
name = "both"

[[setup.place]]
layout = "low"

[[setup.place]]
layout = "high"
position = [80.0, 0.0, 0.0]

[[setup.operation]]
name = "2d pocket"
strategy = "pocket"
tool = "flat-6"
passes = { stepdown = 1.0, stepover = 2.0, feed = 1500.0 }
heights = { bottom = { ref = "stock-top", offset = -0.5 } }

[[setup.operation]]
name = "2d adaptive"
strategy = "adaptive-2d"
tool = "flat-6"
passes = { stepdown = 1.0, stepover = 1.5, feed = 1500.0 }
heights = { bottom = { ref = "stock-top", offset = -0.5 } }
"#;

/// A 2D operation over blocks of different heights cuts each from its own
/// top: over the lower block nothing is cut above its top, and something
/// is cut at it; over the taller, its own top is cut.
#[test]
fn a_2d_operation_cuts_each_block_from_its_own_top() {
    let job = parse_job(HEIGHTS, "heights").unwrap();
    job.validate().unwrap();
    let loaded = load_models(&job, &here(), &[0]).unwrap();
    let ran = run_setup(&job, 0, &models_of(&loaded)).unwrap();
    let blocks = &ran.result.stocks;
    assert_eq!(blocks.len(), 2);
    let (low, high) = (blocks[0], blocks[1]);
    assert!(
        (high.max.z - low.max.z - 5.0).abs() < 1e-6,
        "{low:?} {high:?}"
    );
    let over = |(lo, hi): (DVec3, DVec3), p: DVec3| {
        p.x >= lo.x - 3.0 && p.x <= hi.x + 3.0 && p.y >= lo.y - 3.0 && p.y <= hi.y + 3.0
    };
    for (op, o) in ran.result.operations.iter().enumerate() {
        let moves = o.path.moves();
        let cuts: Vec<DVec3> = starting_at(moves[0].to, moves)
            .filter(|(_, m)| m.role == MoveRole::Cut)
            .map(|(_, m)| m.to)
            .collect();
        let on_low: Vec<&DVec3> = cuts
            .iter()
            .filter(|p| over((low.min, low.max), **p))
            .collect();
        let on_high: Vec<&DVec3> = cuts
            .iter()
            .filter(|p| over((high.min, high.max), **p))
            .collect();
        assert!(
            !on_low.is_empty() && !on_high.is_empty(),
            "{}: {op}",
            o.name
        );
        let highest = |ps: &[&DVec3]| ps.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
        assert!(
            highest(&on_low) <= low.max.z + 1e-6,
            "{}: cut at {} over the lower block, whose top is {}",
            o.name,
            highest(&on_low),
            low.max.z
        );
        assert!(
            highest(&on_high) > low.max.z + 4.0,
            "{}: the taller block is cut from {} only",
            o.name,
            highest(&on_high)
        );
    }
}

/// Each operation, of the four-place held job, both setups, and of
/// [`SWEEP`]'s at two places, cuts each group of blocks apart whole before
/// the next: it goes from one to another one time fewer than there are
/// groups, and never at a feed across the gap but on its way off one block
/// and onto the next.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn each_operation_cuts_blocks_apart_one_after_another() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jobs/four-places.camcraft");
    let four = camcraft_session::read_job(&file).unwrap();
    let loaded = load_models(&four, file.parent().unwrap(), &[0, 1]).unwrap();
    let mut runs: Vec<(Ran, usize)> = Vec::new();
    for setup in 0..2 {
        runs.push((run_setup(&four, setup, &models_of(&loaded)).unwrap(), 4));
    }
    let sweep = parse_job(SWEEP, "sweep").unwrap();
    let loaded = load_models(&sweep, &here(), &[0]).unwrap();
    runs.push((run_setup(&sweep, 0, &models_of(&loaded)).unwrap(), 2));
    for (ran, groups) in &runs {
        for (op, o) in ran.result.operations.iter().enumerate() {
            let (count, ..) = crossings(ran, op);
            assert_eq!(count, groups - 1, "{} ({})", o.name, o.strategy);
        }
    }
}
