//! A setup that starts from what another left (decision 0079): its first
//! keyframe carried from the setups it starts from, on a grid laid on theirs,
//! kept with the setup made ready so a run kept from another puts its operations back,
//! and played back as any run is.

use std::sync::{Arc, LazyLock};

use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_sim::stock::{MoveClass, SimMove, Stock};
use camcraft_toolpath::path::position::Position;
use camcraft_toolpath::testing::flat;
use glam::{DVec3, dvec3};

use super::pitch::FINEST_PITCH;
use super::replay::{Live, Replay};
use super::*;
use crate::setup::frame::Frame;
use crate::setup::prepare;

/// A plate 30 mm square and 10 thick with a hole 12 mm across, in a block
/// 8 mm wider all round and 1 mm thicker top and bottom. From the top: the
/// block faced to the plate, a band round the plate cleared to 4 mm above its
/// bottom, and the hole cut right through. From the bottom, turned over: the
/// block faced to the plate, and the band cleared to 5 mm under its top.
const TWO_SIDES: &str = r#"
version = 9
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0

[[model]]
name = "plate"
path = "plate.stl"
units = "mm"

[[layout]]
name = "block"

[[layout.part]]
model = "plate"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [8.0, 8.0, 1.0]
below = 1.0

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }

[[setup.operation]]
name = "band"
strategy = "pocket-clearing"
tool = "flat-6"
passes = { stepdown = 3.0, stepover = 2.4, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 }, bottom = { ref = "model-bottom", offset = 4.0 } }

[[setup.operation]]
name = "hole"
strategy = "pocket-clearing"
tool = "flat-6"
passes = { stepdown = 3.0, stepover = 2.4, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 }, bottom = { ref = "stock-bottom", offset = -0.5 } }
boundary = { kind = "bounding-box", containment = "center", margin = -12.0 }

[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "block"
orientation = { z = "-z", x = "+x" }

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }

[[setup.operation]]
name = "band"
strategy = "pocket-clearing"
tool = "flat-6"
passes = { stepdown = 3.0, stepover = 2.4, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 }, bottom = { ref = "model-bottom", offset = 5.0 } }
"#;

fn plate() -> Body {
    Body::derived(synthetic::plate_with_hole(15.0, 10.0, 6.0, 64))
}

fn two_sides() -> Job {
    let job: Job = toml::from_str(TWO_SIDES).unwrap();
    job.validate().unwrap();
    job
}

/// Setup `index` of `job` on the plate, laid out afresh, starting from
/// `from`, on `threads`.
fn run_from(
    job: &Job,
    index: usize,
    from: &[Left],
    threads: &Threads,
) -> Result<SetupResult, RunError> {
    let body = plate();
    let bodies: Bodies<'_> = [("plate", &body)].into_iter().collect();
    let prepared = prepare_from(job, index, &bodies, from)?;
    run_laid_out(job, index, (&prepared, from), &bodies, &[], threads)
}

/// As [`run_from`], on the grid the job asks for: where how the cut lies on
/// the material is what is asked.
fn run_from_finely(
    job: &Job,
    index: usize,
    from: &[Left],
    threads: &Threads,
) -> Result<SetupResult, RunError> {
    let body = plate();
    let bodies: Bodies<'_> = [("plate", &body)].into_iter().collect();
    let prepared = prepare_from(job, index, &bodies, from)?;
    let control = Control::new(job.setups[index].operations.len());
    run_controlled(
        job,
        index,
        (&prepared, from),
        &bodies,
        &[],
        threads,
        &control,
    )
}

/// Setup `index` of `job` laid out as `prepared`, starting from `from`,
/// planned as `plans` say, on a grid three times as coarse as its own.
fn run_laid_out(
    job: &Job,
    index: usize,
    (prepared, from): (&Prepared, &[Left]),
    bodies: &Bodies<'_>,
    plans: &[Plan],
    threads: &Threads,
) -> Result<SetupResult, RunError> {
    let control = Control::new(job.setups[index].operations.len());
    control.simulate_less_finely();
    run_controlled(
        job,
        index,
        (prepared, from),
        bodies,
        plans,
        threads,
        &control,
    )
}

/// As [`run_laid_out`], as `control` asks.
fn run_controlled(
    job: &Job,
    index: usize,
    (prepared, from): (&Prepared, &[Left]),
    bodies: &Bodies<'_>,
    plans: &[Plan],
    threads: &Threads,
    control: &Control,
) -> Result<SetupResult, RunError> {
    run_prepared_from(
        &World::alone(job, prepared, bodies),
        index,
        None,
        from,
        plans,
        control,
        threads,
        &mut |_| {},
    )
}

/// The top run, and the bottom run from what it left, on every core: once,
/// for every test that reads them unchanged.
fn ran() -> &'static (SetupResult, SetupResult) {
    static RAN: LazyLock<(SetupResult, SetupResult)> = LazyLock::new(|| {
        let job = two_sides();
        let threads = Threads::all().unwrap();
        let top = run_from_finely(&job, 0, &[], &threads).unwrap();
        let bottom = run_from_finely(&job, 1, &[top.left().unwrap()], &threads).unwrap();
        (top, bottom)
    });
    &RAN
}

/// The bottom setup with the setting off: from fresh blocks. Once.
fn fresh_bottom() -> &'static SetupResult {
    static RAN: LazyLock<SetupResult> = LazyLock::new(|| {
        let mut job = two_sides();
        job.setups[1].starts_from = None;
        run_from(&job, 1, &[], &Threads::all().unwrap()).unwrap()
    });
    &RAN
}

/// The column of `stock` nearest setup point `p`.
fn column(stock: &Stock, p: DVec3) -> (u32, u32) {
    let f = stock.top();
    let at = |v: f64, o: f64| {
        let i = ((v - o) / f.pitch()).round();
        assert!(i >= 0.0, "{p} is off the grid");
        i as u32
    };
    (at(p.x, f.origin().x), at(p.y, f.origin().y))
}

/// The pieces of material in `stock`'s column nearest model point `(x, y)`,
/// in `frame`, each as its model heights `(low, high)`, lowest first.
fn model_pieces(stock: &Stock, frame: &Frame, x: f64, y: f64) -> Vec<(f64, f64)> {
    let (ix, iy) = column(stock, frame.to_setup(dvec3(x, y, 0.0)));
    let model_z = |z: f64| frame.to_model(dvec3(0.0, 0.0, z)).z;
    let mut out: Vec<(f64, f64)> = stock
        .intervals(ix, iy)
        .map(|(a, b)| {
            let (p, q) = (model_z(a), model_z(b));
            (p.min(q), p.max(q))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Whether `stock`, in `frame`, holds material at model point `p`.
fn solid(stock: &Stock, frame: &Frame, p: DVec3) -> bool {
    stock.has_material(frame.to_setup(p))
}

/// That `pieces` are `want`, each end within `tol`.
fn pieces_are(pieces: &[(f64, f64)], want: &[(f64, f64)], tol: f64) {
    assert_eq!(pieces.len(), want.len(), "{pieces:?} against {want:?}");
    for (p, w) in pieces.iter().zip(want) {
        assert!(
            (p.0 - w.0).abs() <= tol && (p.1 - w.1).abs() <= tol,
            "{pieces:?} against {want:?}"
        );
    }
}

/// The bottom's first keyframe is the block less what the top cut, turned
/// over: it is nowhere below the part, and its columns hold the top's cuts as
/// raised bottoms, read by hand in the model's heights. Under the plate the
/// top faced it to the plate's top (10); in the band round the plate it
/// cleared it to 4; through the hole it cut right through. The simulated
/// block reaches a millimetre past the block's bottom, as every stock's does,
/// so that a cut through reads as through; a carried start stands on the
/// block's own bottom, so nothing stands past the block's top turned over.
#[test]
fn the_bottom_starts_from_what_the_top_cut() {
    let (top, bottom) = ran();
    assert!(top.started_from.is_empty());
    assert_eq!(bottom.started_from, ["top"]);
    let start = bottom.keyframes[0].unpack().unwrap();
    assert!(start.under().is_some(), "nothing carried");
    let checked = start.verify(&bottom.part, bottom.verify_budget, LEFTOVER_LIMIT);
    assert_eq!(checked.gouged, 0, "{checked:?}");
    let frame = &bottom.places[0].frame;
    // Under the plate: the block from its bottom (-1) to the plate's top.
    pieces_are(
        &model_pieces(&start, frame, 10.0, 10.0),
        &[(-1.0, 10.0)],
        1e-4,
    );
    // In the band, 4 mm out from the plate's side: to 4.
    pieces_are(
        &model_pieces(&start, frame, -19.0, 0.0),
        &[(-1.0, 4.0)],
        1e-4,
    );
    // Through the hole: nothing.
    pieces_are(&model_pieces(&start, frame, 0.0, 0.0), &[], 1e-4);
    // What the top left says the same, the right way up, on its floor a
    // millimetre under the block, as every stock not carried.
    let left = top.keyframes.last().unwrap().unpack().unwrap();
    pieces_are(
        &model_pieces(&left, &top.places[0].frame, 0.0, 0.0),
        &[(-2.0, -1.5)],
        1e-4,
    );
    pieces_are(
        &model_pieces(&left, &top.places[0].frame, -19.0, 0.0),
        &[(-2.0, 4.0)],
        1e-4,
    );
}

/// The bottom stands on what the top left (decision 0108). The top started
/// on the block as bought and faced all of its top away. Turned over, that
/// faced top is the bottom's underside: the block is 11 mm thick, not 12,
/// its bottom 1 mm above the block's as bought and its top where it was,
/// and the bottom's heights are measured on it. Run from fresh blocks, it
/// stands on the block as bought.
#[test]
fn the_bottom_stands_on_what_the_top_left() {
    let (top, bottom) = ran();
    let bought: Vec<_> = top.stocks.iter().copied().map(Some).collect();
    assert_eq!(top.standing, bought);
    assert_eq!(top.stood.len(), top.keyframes.len());
    let start = &top.stood[0];
    assert_eq!(start.top_against(start), TopStands::Whole);
    assert_eq!(top.stood[1].top_against(start), TopStands::Gone);

    let (block, stands) = (bottom.stocks[0], bottom.standing[0].unwrap());
    assert!((block.max.z - block.min.z - 12.0).abs() < 1e-9, "{block:?}");
    assert!(
        (stands.min.z - block.min.z - 1.0).abs() < 0.01,
        "{stands:?} on {block:?}"
    );
    assert_eq!(stands.max.z, block.max.z);
    // Nothing was cut off its sides.
    assert_eq!(stands.min.truncate(), block.min.truncate());
    assert_eq!(stands.max.truncate(), block.max.truncate());
    assert_eq!(bottom.heights.stock_bottom, stands.min.z);
    assert_eq!(bottom.heights.stock_top, stands.max.z);

    let fresh = fresh_bottom();
    assert_eq!(fresh.standing[0], Some(fresh.stocks[0]));
    assert_eq!(fresh.heights.stock_bottom, fresh.stocks[0].min.z);
}

/// Played back, the bottom starts from what the top left and ends where its
/// run ended: the first keyframe is the carried start, through
/// [`ReplaySource`](super::replay::ReplaySource) as the app reads it.
#[test]
fn the_bottom_plays_back_from_its_carried_start() {
    let (_, bottom) = ran();
    let job = two_sides();
    let replay = Replay::new(&job, &job.setups[1], bottom).unwrap();
    let mut live = Live::new(&replay, usize::MAX).unwrap();
    let start = bottom.keyframes[0].unpack().unwrap();
    assert!(start.under().is_some());
    assert!(*live.stock() == start, "played back from another start");
    let last = replay.ops() - 1;
    let end = Position {
        op: last,
        moves: replay.moves_in(last),
    };
    while !live.seek(&replay, end, 0.0, usize::MAX).1 {}
    let ended = bottom.keyframes.last().unwrap().unpack().unwrap();
    assert!(*live.stock() == ended, "played back to another end");
}

/// From what the top left, the bottom removes less than from a fresh block:
/// the band, which the top took half of from the other side, and the hole,
/// which is gone; and it ends with less material.
#[test]
fn the_bottom_removes_less_than_from_a_fresh_block() {
    let (_, carried) = ran();
    let fresh = fresh_bottom();
    assert!(fresh.started_from.is_empty());
    let removed = |r: &SetupResult| r.operations.iter().map(|o| o.sim.removed_mm3).sum::<f64>();
    let (c, f) = (removed(carried), removed(fresh));
    assert!(c > 0.0 && c < f, "carried {c}, fresh {f}");
    let volume = |r: &SetupResult| r.keyframes.last().unwrap().unpack().unwrap().volume();
    assert!(volume(carried) < volume(fresh));
}

/// A rapid straight down the hole, which the top cut right through, meets
/// nothing in what the top left, and meets the block in a fresh one.
#[test]
fn a_rapid_through_what_the_top_cut_is_no_contact() {
    let (_, bottom) = ran();
    let fresh = fresh_bottom();
    let at = |z: f64| SimMove {
        to: bottom.places[0].frame.to_setup(dvec3(0.0, 0.0, z)),
        class: MoveClass::Rapid,
        arc: None,
    };
    // From over the block, turned over, to half a millimetre short of the
    // block's other face.
    let down = [at(-6.0), at(10.5)];
    let tool = flat(3.0);
    let mut carried = bottom.keyframes[0].unpack().unwrap();
    assert_eq!(carried.apply(&down, &tool).rapid_contacts, 0);
    let mut block = fresh.keyframes[0].unpack().unwrap();
    assert!(block.apply(&down, &tool).rapid_contacts > 0);
}

/// Turned over, the bottom's grid lies on the top's: every node of it is a
/// node of the top's, so the top's tops are carried exactly as bottoms.
/// Where its own pitch is finer than any whole division of the top's allows,
/// it keeps its own grid, from its blocks' corner.
#[test]
fn the_grid_lies_on_the_top_grid_or_its_own() {
    let (top, bottom) = ran();
    let (before, after) = (
        top.keyframes.last().unwrap().unpack().unwrap(),
        bottom.keyframes[0].unpack().unwrap(),
    );
    let (e, l) = (before.top(), after.top());
    assert_eq!(e.pitch(), l.pitch(), "the same pitch on their own");
    for (ix, iy) in [(0, 0), (l.nx() - 1, l.ny() - 1), (l.nx() / 2, l.ny() / 3)] {
        let p = l.position(ix, iy).unwrap().extend(0.0);
        // In the top's frame: on a node of its grid.
        let q = top.places[0]
            .frame
            .to_setup(bottom.places[0].frame.to_model(p));
        for (v, o) in [(q.x, e.origin().x), (q.y, e.origin().y)] {
            let k = (v - o) / e.pitch();
            assert!((k - k.round()).abs() < 1e-9, "{k}");
        }
    }
    // Exact in height: under the plate the bottom of the material over the
    // void is the top's height there, turned over, to the f32 it is kept in.
    let (bx, by) = column(
        &after,
        bottom.places[0].frame.to_setup(dvec3(10.0, 10.0, 0.0)),
    );
    let (tx, ty) = column(
        &before,
        top.places[0].frame.to_setup(dvec3(10.0, 10.0, 0.0)),
    );
    let h = before.top().get(tx, ty).unwrap();
    let raised = after
        .intervals(bx, by)
        .map(|(a, _)| a)
        .fold(f64::NEG_INFINITY, f64::max);
    let turned = bottom.places[0]
        .frame
        .to_setup(top.places[0].frame.to_model(dvec3(0.0, 0.0, h)))
        .z;
    let ulp = f64::from((turned as f32).next_up() - turned as f32);
    assert!((raised - turned).abs() <= ulp, "{raised} against {turned}");

    // A tool so fine, on an operation turned off, that the bottom's own
    // pitch is the finest there is, which no whole division of the top's is:
    // its own grid, carried all the same.
    let mut job = two_sides();
    job.tools.insert(
        "fine".into(),
        toml::from_str("kind = \"flat\"\ndiameter = 0.1").unwrap(),
    );
    let mut fine = job.setups[1].operations[0].clone();
    fine.name = "fine".into();
    fine.tool = Some("fine".into());
    fine.enabled = false;
    job.setups[1].operations.push(fine);
    let from = [top.left().unwrap()];
    let own = run_from_finely(&job, 1, &from, &Threads::all().unwrap()).unwrap();
    let start = own.keyframes[0].unpack().unwrap();
    assert_eq!(start.top().pitch(), FINEST_PITCH);
    assert!((e.pitch() / FINEST_PITCH).fract() > 1e-6);
    assert_eq!(start.top().origin(), own.stock_min);
    assert!(start.under().is_some(), "carried all the same");
    pieces_are(
        &model_pieces(&start, &own.places[0].frame, 0.0, 0.0),
        &[],
        1e-4,
    );
}

/// A block is its layout's, around every part of it where it names none, so
/// it is one block in every setup holding the layout, whatever each
/// machines: the top machines a pin beside the plate that the bottom leaves
/// alone, and the bottom starts from what the top left, the pin standing in
/// it as material. A run given nothing, or what another setup left, is
/// refused as given nothing to start from.
#[test]
fn a_start_is_from_one_block_and_none_is_refused() {
    let (top, _) = ran();
    let text = TWO_SIDES
        .replace(
            "[[layout]]",
            "[[model]]\nname = \"pin\"\npath = \"pin.stl\"\nunits = \"mm\"\n\n[[layout]]",
        )
        .replace(
            "model = \"plate\"\n",
            "model = \"plate\"\n\n[[layout.part]]\nmodel = \"pin\"\n",
        )
        .replace(
            "starts_from = \"top\"\n",
            "starts_from = \"top\"\nmodels = [\"plate\"]\n",
        );
    let job: Job = toml::from_str(&text).unwrap();
    job.validate().unwrap();
    let (plate, pin) = (
        plate(),
        Body::derived(synthetic::cuboid(
            dvec3(16.0, -2.0, 0.0),
            dvec3(20.0, 2.0, 14.0),
        )),
    );
    let bodies: Bodies<'_> = [("plate", &plate), ("pin", &pin)].into_iter().collect();
    let threads = Threads::all().unwrap();
    let first = prepare(&job, 0, &bodies).unwrap();
    let other = run_laid_out(&job, 0, (&first, &[]), &bodies, &[], &threads).unwrap();
    let from = [other.left().unwrap()];
    let second = prepare_from(&job, 1, &bodies, &from).unwrap();
    assert!(first.machines("pin") && !second.machines("pin"));
    // The same block, turned over: as long, as wide and as thick.
    let extent = |p: &crate::setup::Prepared| p.stocks[0].max - p.stocks[0].min;
    assert!(extent(&first).distance(extent(&second)) < 1e-9);
    run_laid_out(&job, 1, (&second, &from), &bodies, &[], &threads).unwrap();
    // Laid out on the block as bought, it is refused: it would be measured
    // on stock that is not there.
    let bought = prepare(&job, 1, &bodies).unwrap();
    let err = run_laid_out(&job, 1, (&bought, &from), &bodies, &[], &threads).unwrap_err();
    assert!(
        matches!(&err, RunError::StandsOtherwise(setup) if setup == "bottom"),
        "{err}"
    );

    let job = two_sides();
    let mut elsewhere = top.left().unwrap();
    elsewhere.setup = "another".into();
    for from in [vec![], vec![elsewhere]] {
        let err = run_from(&job, 1, &from, &threads).unwrap_err();
        assert!(
            matches!(&err, RunError::StartNotMade { setup, from } if setup == "bottom" && from == "top"),
            "{err}"
        );
    }
}

/// Run again from the same setup made ready and the same material, with its second
/// operation changed, the bottom keeps its first, put back as it was rather
/// than cut again: its start is the one kept with the setup made ready. Made ready
/// afresh, it is cut again, into the same material, to the same end.
#[test]
fn a_rerun_from_the_same_start_puts_back_what_it_keeps() {
    let (top, _) = ran();
    let mut job = two_sides();
    let body = plate();
    let bodies: Bodies<'_> = [("plate", &body)].into_iter().collect();
    let threads = Threads::all().unwrap();
    let from = [top.left().unwrap()];
    let prepared = prepare_from(&job, 1, &bodies, &from).unwrap();
    let first = run_laid_out(&job, 1, (&prepared, &from), &bodies, &[], &threads).unwrap();
    job.setups[1].operations[1].passes.feed = 1200.0;
    let plans = [
        Plan::Keep(Box::new(Kept {
            result: first.operations[0].clone(),
            between: first.between(0),
        })),
        Plan::Generate,
    ];
    let again = run_laid_out(&job, 1, (&prepared, &from), &bodies, &plans, &threads).unwrap();
    assert_eq!(again.operations[0].made, Made::Kept);
    assert_eq!(again.operations[1].made, Made::Generated);
    assert!(
        Arc::ptr_eq(&again.keyframes[1], &first.keyframes[1]),
        "the face was cut again"
    );
    // The same moves at the new feed.
    let at = |p: &camcraft_toolpath::path::toolpath::Toolpath| {
        p.moves().iter().map(|m| m.to).collect::<Vec<_>>()
    };
    assert_eq!(at(&again.operations[1].path), at(&first.operations[1].path));
    assert_ne!(again.operations[1].path, first.operations[1].path);

    let afresh = prepare_from(&job, 1, &bodies, &from).unwrap();
    let cut = run_laid_out(&job, 1, (&afresh, &from), &bodies, &plans, &threads).unwrap();
    assert_eq!(cut.operations[0].made, Made::Kept);
    assert!(!Arc::ptr_eq(&cut.keyframes[1], &first.keyframes[1]));
    assert!(cut.keyframes[1].unpack().unwrap() == first.keyframes[1].unpack().unwrap());
}

/// A chain of three: the top, the bottom from it, and a side from the
/// bottom, which starts from both, in the order they run, whatever order it
/// is given them in. The block stood on its side, the side's start has the
/// hole the top cut, the band the bottom cleared under where the top
/// stopped, and the plate with nothing over it. The side's own pitch is
/// finer than any whole division of the bottom's allows, so it keeps its
/// own grid.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_chain_of_three_starts_from_both() {
    let mut job = two_sides();
    let mut side = job.setups[1].clone();
    side.name = "side".into();
    side.starts_from = Some("bottom".into());
    side.places[0].orientation = Orientation {
        z: Axis::NegY,
        x: Axis::PosX,
    };
    job.setups.push(side);
    job.validate().unwrap();
    assert_eq!(job.starts(2).unwrap(), [0, 1]);

    let threads = Threads::all().unwrap();
    let top = run_from_finely(&job, 0, &[], &threads).unwrap();
    let bottom = run_from_finely(&job, 1, &[top.left().unwrap()], &threads).unwrap();
    let side = run_from_finely(
        &job,
        2,
        &[bottom.left().unwrap(), top.left().unwrap()],
        &threads,
    )
    .unwrap();
    assert_eq!(side.started_from, ["top", "bottom"]);
    let start = side.keyframes[0].unpack().unwrap();
    assert!(start.under().is_some());
    assert!(
        start
            .verify(&side.part, side.verify_budget, LEFTOVER_LIMIT)
            .gouged
            == 0
    );
    let at = |x: f64, y: f64, z: f64| solid(&start, &side.places[0].frame, dvec3(x, y, z));
    assert!(at(0.0, -10.0, 2.0), "the plate");
    assert!(at(0.0, -10.0, 8.0), "the plate");
    assert!(!at(0.0, 0.0, 2.0), "the hole, from the top");
    assert!(!at(0.0, -19.0, 8.0), "the band, from the top");
    assert!(
        !at(0.0, -19.0, 2.0),
        "the band under the top's, from the bottom"
    );
    assert!(at(10.0, 10.0, 9.0), "the plate, under its top");
    assert!(!at(10.0, 10.0, 10.5), "over the plate, from the top");
    assert!(!at(-19.0, -19.0, 10.5), "over the band, from the top");
    let (b, s) = (
        bottom.keyframes[0].unpack().unwrap(),
        side.keyframes[0].unpack().unwrap(),
    );
    assert!((b.top().pitch() / s.top().pitch()).fract() > 1e-6);
    assert_eq!(s.top().origin(), side.stock_min);
}

/// Two places of the block, the top's and then the bottom's, turned over:
/// each place of the bottom starts from what the top cut at its own place,
/// as the one place of the one-place job does. The grid lies on the top's
/// as the first place is turned; the second place is read between the
/// top's columns. How far each is off the one-place start, column by column
/// in model heights, is measured and printed (decision 0091, stage 3). The
/// hole is left out: its boundary is
/// the box round every model the setup machines, which two places make
/// another box.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn each_place_starts_from_what_was_cut_at_it() {
    let mut job = two_sides();
    job.setups[0].operations.truncate(2);
    let threads = Threads::all().unwrap();
    let top_alone = run_from(&job, 0, &[], &threads).unwrap();
    let one = run_from(&job, 1, &[top_alone.left().unwrap()], &threads).unwrap();
    for s in &mut job.setups {
        let mut second = s.places[0].clone();
        second.position = [60.0, 0.0, 0.0];
        s.places.push(second);
    }
    job.validate().unwrap();
    let top = run_from(&job, 0, &[], &threads).unwrap();
    let bottom = run_from(&job, 1, &[top.left().unwrap()], &threads).unwrap();
    assert_eq!(bottom.places.len(), 2);
    let start = bottom.keyframes[0].unpack().unwrap();
    let alone = one.keyframes[0].unpack().unwrap();
    assert_eq!(
        start
            .verify(&bottom.part, bottom.verify_budget, LEFTOVER_LIMIT)
            .gouged,
        0
    );
    // What was read by hand of the one place, at each.
    for place in &bottom.places {
        let frame = &place.frame;
        pieces_are(
            &model_pieces(&start, frame, 10.0, 10.0),
            &[(-1.0, 10.0)],
            1e-4,
        );
        pieces_are(
            &model_pieces(&start, frame, -19.0, 0.0),
            &[(-1.0, 4.0)],
            1e-4,
        );
    }
    // Column by column over the block, each place against the one place.
    let mut worst = [0.0_f64; 2];
    let mut differ = [0_usize; 2];
    let mut off = [0_usize; 2];
    let mut read = 0;
    for i in -44..=44 {
        for j in -44..=44 {
            let (x, y) = (f64::from(i) * 0.5, f64::from(j) * 0.5);
            let want = model_pieces(&alone, &one.places[0].frame, x, y);
            read += 1;
            for (k, place) in bottom.places.iter().enumerate() {
                let got = model_pieces(&start, &place.frame, x, y);
                if got.len() != want.len() {
                    differ[k] += 1;
                    continue;
                }
                let by = got
                    .iter()
                    .zip(&want)
                    .map(|(g, w)| (g.0 - w.0).abs().max((g.1 - w.1).abs()))
                    .fold(0.0, f64::max);
                worst[k] = worst[k].max(by);
                if by > 0.01 {
                    off[k] += 1;
                }
            }
        }
    }
    eprintln!(
        "carried by place, of {read} columns 0.5 mm apart, against the one place's start at a \
         {:.4} mm grid, the two places' at a {:.4} mm grid: place 1 (lined up) off by at most \
         {:.6} mm, {} columns more than 0.01 mm off, {} of another count of pieces; place 2 \
         (read between columns) off by at most {:.6} mm, {} columns more than 0.01 mm off, {} \
         of another count",
        alone.top().pitch(),
        start.top().pitch(),
        worst[0],
        off[0],
        differ[0],
        worst[1],
        off[1],
        differ[1]
    );
    // The two grids differ, so a column at a wall the cuts left may read
    // either side of it, as much as the wall is high (the band's floor at 4
    // under the plate's top at 10): at the walls only, a few in a hundred.
    for k in 0..2 {
        assert_eq!(differ[k], 0, "place {}", k + 1);
        assert!(off[k] * 20 < read, "place {}: {off:?} of {read}", k + 1);
        assert!(worst[k] <= 6.0 + 1e-6, "place {}: {worst:?}", k + 1);
    }
}

/// The carried start, and the run from it, are the same on one thread as
/// on eight.
#[test]
fn carried_runs_are_deterministic() {
    let (top, _) = ran();
    let job = two_sides();
    let on = |count: usize| {
        let ran = run_from(
            &job,
            1,
            &[top.left().unwrap()],
            &Threads::new(count).unwrap(),
        )
        .unwrap();
        assert_eq!(ran.threads, count, "worked on the wrong threads");
        ran
    };
    let (one, eight) = (on(1), on(8));
    assert!(one.keyframes[0].unpack().unwrap() == eight.keyframes[0].unpack().unwrap());
    assert!(one.operations.iter().all(|o| !o.path.is_empty()));
    for (a, b) in one.operations.iter().zip(&eight.operations) {
        assert_eq!(a.path, b.path, "{}: one thread and eight disagree", a.name);
        assert_eq!(a.sim, b.sim, "{}", a.name);
    }
    assert_eq!(one.verify, eight.verify);
}

/// The plate job with the bottom's band cleared by `strategy` to 2 mm under
/// the plate's top, to the model's 8: below the 4 the top cleared the band
/// to from the other side. It leaves 0.3 mm on the plate's sides: with
/// nothing to leave, pocket clearing takes the part's own columns for
/// material, and runs a ring along a wall that stands, though nothing is
/// left beside it, carried or not.
fn deeper_band(strategy: &str) -> Job {
    let (head, tail) = TWO_SIDES
        .rsplit_once(r#"strategy = "pocket-clearing""#)
        .unwrap();
    let tail = tail
        .replace(
            r#"ref = "model-bottom", offset = 5.0"#,
            r#"ref = "model-bottom", offset = 2.0"#,
        )
        .replace(
            "feed = 1500.0 }",
            "feed = 1500.0, stock_to_leave = { radial = 0.3, axial = 0.0 } }",
        );
    let job: Job = toml::from_str(&format!("{head}strategy = \"{strategy}\"{tail}")).unwrap();
    job.validate().unwrap();
    job
}

/// The cutting moves of `result`'s band, as model points.
fn band_cuts(result: &SetupResult) -> Vec<DVec3> {
    let band = &result.operations[1];
    assert_eq!(band.name, "band");
    band.path
        .moves()
        .iter()
        .filter(|m| m.role == camcraft_toolpath::path::toolpath::MoveRole::Cut)
        .map(|m| result.places[0].frame.to_model(m.to))
        .collect()
}

/// `strategy` clearing the band from what the top left clears only what
/// stands between each level and the one above it: the deepest level, at 8,
/// has nothing over it but the 4 to 5 the level above it clears, so it cuts
/// nowhere, the block's edge included; and the hole, which the top cut
/// through, is cut at no level. From a fresh block it cuts both. Either way
/// the band ends cleared to 8.
///
/// The bottom's grid, laid on the top's, has a row of cells a few hundredths
/// past the block's edge, which its fresh block reaches: they take what the
/// top left at the edge, so no wall stands there for pocket clearing, which
/// reads the stock as it stands, to reach for. Adaptive clearing is given what
/// was carried grown by a cell of its grid, so never less than stands: the
/// hole's edge reads a cell further in, and a pass that takes stock at that
/// edge starts where the tool touches it so. Its first cut can end up to a cell
/// inside the hole for that, and no further; pocket clearing's none.
fn a_carried_band_cuts_only_what_stands(strategy: &str) {
    let job = deeper_band(strategy);
    let threads = Threads::all().unwrap();
    let (top, _) = ran();
    let carried = run_from_finely(&job, 1, &[top.left().unwrap()], &threads).unwrap();
    assert_eq!(carried.started_from, ["top"]);
    let mut off = job.clone();
    off.setups[1].starts_from = None;
    let fresh = run_from_finely(&off, 1, &[], &threads).unwrap();
    // Deep, anywhere: up to the block's edge and past it.
    let deep = |p: &&DVec3| p.z > 7.5;
    let start = carried.keyframes[0].unpack().unwrap();
    let grown = if strategy == "adaptive" {
        start.top().pitch()
    } else {
        0.0
    };
    let in_hole = |p: &&DVec3| p.truncate().length() < 3.0 - grown - 1e-6;
    let (c, f) = (band_cuts(&carried), band_cuts(&fresh));
    assert!(f.iter().any(|p| deep(&p)), "{strategy}");
    assert!(f.iter().any(|p| in_hole(&p)), "{strategy}");
    let stray: Vec<&DVec3> = c.iter().filter(|p| deep(p) || in_hole(p)).collect();
    assert!(
        stray.is_empty(),
        "{strategy}: {} cuts where nothing stands, the first at {:?}, over {:?}",
        stray.len(),
        stray.first(),
        stray
            .first()
            .map(|p| model_pieces(&start, &carried.places[0].frame, p.x, p.y))
    );
    assert!(carried.operations[1].sim.removed_mm3 > 0.0, "{strategy}");
    // In the band, 4 and 6 mm out from the plate's side, nothing is left
    // under 8.
    let left = carried.keyframes.last().unwrap().unpack().unwrap();
    for x in [-19.0, -21.0] {
        let pieces = model_pieces(&left, &carried.places[0].frame, x, 0.0);
        assert!(
            pieces.iter().all(|&(a, _)| a >= 8.0 - 0.05),
            "{strategy} at {x}: {pieces:?}"
        );
    }
}

/// The band of [`deeper_band`] cleared by pocket clearing and by adaptive,
/// from what the top left and from a fresh block: each one's moves, in the
/// model's frame, written to the folder `CAMCRAFT_MEASURE_OUT` names, for a
/// picture, with how many of its cutting moves are at each level. By hand:
/// `cargo test -p camcraft-engine --lib run::tests_carry::carried_band_drawn
/// -- --ignored --nocapture`.
#[test]
#[ignore = "by hand: a picture (scripts/by-hand.txt)"]
fn carried_band_drawn() {
    use std::fmt::Write as _;

    let out = std::env::var_os("CAMCRAFT_MEASURE_OUT").map(std::path::PathBuf::from);
    let threads = Threads::all().unwrap();
    let (top, _) = ran();
    for strategy in ["pocket-clearing", "adaptive"] {
        let job = deeper_band(strategy);
        let mut off = job.clone();
        off.setups[1].starts_from = None;
        let runs = [
            (
                "carried",
                run_from(&job, 1, &[top.left().unwrap()], &threads).unwrap(),
            ),
            ("fresh", run_from(&off, 1, &[], &threads).unwrap()),
        ];
        for (name, ran) in runs {
            let band = &ran.operations[1];
            let mut rows = String::from("x0,y0,z0,x1,y1,z1,role\n");
            let mut levels: Vec<(i64, usize)> = Vec::new();
            for (from, m) in band.path.steps() {
                let Some(from) = from else {
                    continue;
                };
                let (a, b) = (
                    ran.places[0].frame.to_model(from),
                    ran.places[0].frame.to_model(m.to),
                );
                let _ = writeln!(
                    rows,
                    "{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:?}",
                    a.x, a.y, a.z, b.x, b.y, b.z, m.role
                );
                if m.role == camcraft_toolpath::path::toolpath::MoveRole::Cut {
                    let z = (b.z * 100.0).round() as i64;
                    match levels.iter_mut().find(|(at, _)| *at == z) {
                        Some((_, n)) => *n += 1,
                        None => levels.push((z, 1)),
                    }
                }
            }
            levels.sort_unstable();
            println!(
                "{strategy} {name}: removed {:.0} mm3, {} moves; cutting moves at each model level (z x 100, count) {levels:?}",
                band.sim.removed_mm3,
                band.path.moves().len()
            );
            if let Some(dir) = &out {
                std::fs::write(dir.join(format!("{strategy}-{name}.csv")), rows).unwrap();
            }
        }
    }
}

/// Pocket clearing, from what the top left ([decision 0079], stage 6).
///
/// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
#[test]
fn a_carried_pocket_clears_only_what_stands() {
    a_carried_band_cuts_only_what_stands("pocket-clearing");
}

/// Adaptive, from what the top left: it does not start in material the top
/// removed ([decision 0079], stage 6).
///
/// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
#[test]
fn a_carried_adaptive_clears_only_what_stands() {
    a_carried_band_cuts_only_what_stands("adaptive");
}
