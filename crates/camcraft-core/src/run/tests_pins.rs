//! A block turned over, located on two dowel pins (decision 0125): where the
//! holes go, that the setup it is turned from bores them as the pins ask,
//! and that the setup located on them lines up with it.

use std::sync::LazyLock;

use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use glam::{DVec2, DVec3, dvec2, dvec3};

use super::*;
use crate::job::{Locate, Pins, TurnAbout};
use crate::setup::pins::{LEAST_APART, PIN_CLEARANCE, PIN_WALL};

/// A plate 30 mm square and 10 thick with a hole 12 mm across, in a block
/// 30 mm longer each way along X and 8 mm along Y, 1 mm over and under it.
/// From the top: faced, and the hole cut through. Turned over about X and
/// located on 6 mm pins: faced again.
const PINNED: &str = r#"
version = 6
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1

[tools.flat-4]
kind = "flat"
diameter = 4.0
number = 2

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
margin = [30.0, 8.0, 1.0]
below = 1.0

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[setup.origin]
kind = "box-point"
of = "stock"
x = "min"
y = "min"
z = "min"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }

[[setup.operation]]
name = "hole"
strategy = "pocket-clearing"
tool = "flat-4"
passes = { stepdown = 3.0, stepover = 1.6, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 }, bottom = { ref = "stock-bottom", offset = -0.5 } }
boundary = { kind = "bounding-box", containment = "center", margin = -12.0 }

[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "block"
orientation = { z = "-z", x = "+x" }

[setup.origin]
kind = "box-point"
of = "stock"
x = "max"
y = "max"
z = "min"

[setup.locate]
by = "pins"

[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = { stepover = 4.0, feed = 1500.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }
"#;

fn plate() -> Body {
    Body::derived(synthetic::plate_with_hole(15.0, 10.0, 6.0, 64))
}

/// The job, its pin holes kept: an operation of the top setup added for
/// them, first, with the widest tool that can bore them.
fn pinned() -> Job {
    let mut job: Job = toml::from_str(PINNED).unwrap();
    assert!(job.keep_pin_holes(), "no pin holes added");
    job.validate().unwrap();
    job
}

/// Setup `index` of `job` laid out on the plate, starting from `from`, and
/// run.
fn run_from(job: &Job, index: usize, from: &[Left]) -> SetupResult {
    let body = plate();
    let bodies: Bodies<'_> = [("plate", &body)].into_iter().collect();
    let prepared = prepare_from(job, index, &bodies, from).unwrap();
    let operations = job.setups[index].operations.len();
    run_prepared_from(
        &World::alone(job, &prepared, &bodies),
        index,
        None,
        from,
        &[],
        &Control::new(operations),
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap()
}

/// Setup `index` of `job` laid out on the plate from fresh blocks.
fn laid(job: &Job, index: usize) -> Prepared {
    let body = plate();
    let bodies: Bodies<'_> = [("plate", &body)].into_iter().collect();
    crate::setup::prepare(job, index, &bodies).unwrap()
}

/// The top run, and the bottom run from what it left: once.
fn ran() -> &'static (SetupResult, SetupResult) {
    static RAN: LazyLock<(SetupResult, SetupResult)> = LazyLock::new(|| {
        let job = pinned();
        let top = run_from(&job, 0, &[]);
        let bottom = run_from(&job, 1, &[top.left().unwrap()]);
        (top, bottom)
    });
    &RAN
}

#[test]
fn the_pin_holes_are_an_operation_of_the_setup_turned_from() {
    let job = pinned();
    let top = &job.setups[0];
    let op = &top.operations[0];
    assert_eq!(op.name, "Pin holes");
    assert_eq!(op.locates.as_deref(), Some("bottom"));
    assert!(matches!(op.strategy, StrategySpec::Bore { .. }));
    // The 6 mm tool bores a 6.1 mm hole down a helix 0.05 mm round, and is
    // the widest that can.
    assert_eq!(op.tool.as_deref(), Some("flat-6"));
    assert_eq!(top.operations.len(), 3);
    // Kept as it is: nothing more to change.
    let mut again = job.clone();
    assert!(!again.keep_pin_holes());
    assert_eq!(again, job);
}

/// On the line through the middle of the block along X, inside the block by
/// the wall beyond their radius, clear of the plate by their radius, the
/// widest tool's radius and the margin, and as far apart as that allows:
/// one at each end of the block.
#[test]
fn the_holes_go_on_the_line_clear_of_the_models_inside_the_block_far_apart() {
    let job = pinned();
    let top = laid(&job, 0);
    let pins = top.pins.as_ref().unwrap();
    assert_eq!(pins.about, TurnAbout::X);
    assert_eq!(
        (pins.bored_in.as_str(), pins.located.as_str()),
        ("top", "bottom")
    );
    let block = top.stocks[0];
    let r = 0.5 * 6.1;
    assert!((pins.hole - 6.1).abs() < 1e-12);
    assert!((pins.at - 0.5 * (block.min.y + block.max.y)).abs() < 1e-9);
    let [a, b] = pins.centres().unwrap();
    // On the line.
    assert!((a.y - pins.at).abs() < 1e-9 && (b.y - pins.at).abs() < 1e-9);
    // As far apart as the block allows: at its ends, less the wall.
    assert!((a.x - (block.min.x + r + PIN_WALL)).abs() < 1e-9, "{a}");
    assert!((b.x - (block.max.x - r - PIN_WALL)).abs() < 1e-9, "{b}");
    // Clear of the plate, which stands 15 mm either side of the middle.
    let clear = r + 3.0 + PIN_CLEARANCE;
    assert!((pins.clear - clear).abs() < 1e-12);
    let middle = 0.5 * (block.min.x + block.max.x);
    for c in [a, b] {
        assert!((c.x - middle).abs() - 15.0 >= clear, "{c}");
    }
    // Through the block, 1 mm under the plate, and 6 mm on into the
    // spoilboard.
    assert!((pins.top - block.max.z).abs() < 1e-12);
    assert!((pins.stock_bottom - block.min.z).abs() < 1e-12);
    assert!((pins.bottom - (block.min.z - 6.0)).abs() < 1e-12);
}

/// Where the plate comes nearer the block's ends than the holes may, they
/// go no nearer it than they may, the free ground left either side.
#[test]
fn the_holes_keep_clear_of_a_model_near_the_end() {
    let mut job = pinned();
    // 18 mm of block past the plate each way: from the plate's side out to
    // 33 mm, the holes no nearer than 8.05 mm to it and 6.05 to the end.
    if let crate::job::StockSpec::AroundModels { margin, .. } = &mut job.layouts[0].stocks[0].spec {
        margin[0] = 18.0;
    }
    let top = laid(&job, 0);
    let pins = top.pins.as_ref().unwrap();
    let [a, b] = pins.centres().unwrap();
    let block = top.stocks[0];
    let middle = 0.5 * (block.min.x + block.max.x);
    let r = 0.5 * 6.1;
    // The end is nearer than the model allows: at the end, less the wall.
    assert!((a.x - (block.min.x + r + PIN_WALL)).abs() < 1e-9, "{a}");
    assert!((b.x - (block.max.x - r - PIN_WALL)).abs() < 1e-9, "{b}");
    assert!((middle - a.x) - 15.0 >= pins.clear - 1e-9);
    // 12 mm past the plate: the plate keeps out to 23.05 from the middle,
    // the wall from 23.95: no room either side.
    if let crate::job::StockSpec::AroundModels { margin, .. } = &mut job.layouts[0].stocks[0].spec {
        margin[0] = 12.0;
    }
    let top = laid(&job, 0);
    let pins = top.pins.as_ref().unwrap();
    let no = pins.holes.as_ref().unwrap_err();
    assert!(no.free.is_empty(), "{no:?}");
    assert!((no.apart - LEAST_APART * 6.1).abs() < 1e-12);
}

/// The setup turned from bores both holes, down a helix, from the stock's
/// top through it and the spoilboard's 6 mm, and the block is cut through
/// at each, a hole the width the pin and its fit ask.
#[test]
fn the_setup_turned_from_bores_the_holes_the_pins_ask_for() {
    let (top, _) = ran();
    let op = &top.operations[0];
    assert_eq!(op.name, "Pin holes");
    let StrategyDetail::Bore(report) = &op.detail else {
        panic!("not a bore: {:?}", op.detail);
    };
    assert_eq!(report.holes, 2);
    let pins = laid(&pinned(), 0).pins.unwrap();
    let lowest = op
        .path
        .steps()
        .map(|(_, m)| m.to.z)
        .fold(f64::INFINITY, f64::min);
    assert!(
        (lowest - pins.bottom).abs() < 1e-6,
        "{lowest} {}",
        pins.bottom
    );
    let after = top.keyframes[1].unpack().unwrap();
    let z = 0.5 * (pins.top + pins.stock_bottom);
    for c in pins.centres().unwrap() {
        assert!(!after.has_material(c.extend(z)), "not cut at {c}");
        // Cut out to near its wall all round, and nowhere past it by more
        // than the simulation's cells: not made wider by the tool coming
        // in or going out.
        let pitch = after.top().pitch();
        let r = 0.5 * pins.hole;
        for d in [
            dvec2(1.0, 0.0),
            dvec2(0.0, 1.0),
            dvec2(-1.0, 0.0),
            dvec2(0.0, -1.0),
        ] {
            assert!(
                !after.has_material((c + d * (r - 2.0 * pitch)).extend(z)),
                "{c} {d}"
            );
            assert!(
                after.has_material((c + d * (r + 2.0 * pitch)).extend(z)),
                "{c} {d}"
            );
        }
    }
}

/// Another pin, another fit, another depth into the spoilboard: the holes
/// follow, each its width and its depth, and the tool is kept where it can
/// still bore them, and chosen again where it cannot.
#[test]
fn the_holes_follow_the_pins_settings() {
    let mut job = pinned();
    job.setups[1].locate = Locate::Pins(Pins {
        pin: 8.0,
        fit: 0.2,
        into_spoilboard: 3.0,
    });
    // The 6 mm tool bores an 8.2 mm hole, and is kept.
    assert!(!job.keep_pin_holes());
    let pins = laid(&job, 0).pins.unwrap();
    assert!((pins.hole - 8.2).abs() < 1e-12);
    assert!((pins.pin - 8.0).abs() < 1e-12);
    assert!((pins.stock_bottom - pins.bottom - 3.0).abs() < 1e-12);
    let top = run_from(&job, 0, &[]);
    let after = top.keyframes[1].unpack().unwrap();
    let z = 0.5 * (pins.top + pins.stock_bottom);
    let pitch = after.top().pitch();
    for c in pins.centres().unwrap() {
        assert!(!after.has_material((c + dvec2(4.1 - 2.0 * pitch, 0.0)).extend(z)));
        assert!(after.has_material((c + dvec2(4.1 + 2.0 * pitch, 0.0)).extend(z)));
    }
    // A pin the 6 mm tool cannot bore, 5 mm with no fit: the 4 mm, the
    // widest that can, is chosen.
    job.setups[1].locate = Locate::Pins(Pins {
        pin: 5.0,
        fit: 0.0,
        into_spoilboard: 6.0,
    });
    assert!(job.keep_pin_holes());
    assert_eq!(job.setups[0].operations[0].tool.as_deref(), Some("flat-4"));
    job.validate().unwrap();
}

/// The setup located on the pins stands where the one that bored them had
/// them: its work zero's X and Y are the same point of the machine, so each
/// hole is at the same X and Y in both setups' programs; a model point is
/// where it was, turned over about the line; and the holes the top bored
/// are where the bottom's start, carried from it, has them open, to within
/// a cell of the simulation.
#[test]
fn the_setup_located_on_the_pins_lines_up_with_the_one_that_bored_them() {
    let job = pinned();
    let (top, bottom) = ran();
    let t = laid(&job, 0);
    let b = prepare_from(
        &job,
        1,
        &[("plate", &plate())].into_iter().collect(),
        &[top.left().unwrap()],
    )
    .unwrap();
    let (tp, bp) = (t.pins.as_ref().unwrap(), b.pins.as_ref().unwrap());
    let (th, bh) = (tp.centres().unwrap(), bp.centres().unwrap());
    for (x, y) in th.iter().zip(&bh) {
        assert!((*x - *y).abs().max_element() < 1e-9, "{x} against {y}");
    }
    assert!((tp.at - bp.at).abs() < 1e-9);
    // The bottom's work zero is not at its stock's corner, as its origin
    // asks, but where the top's is, on the machine.
    let (tf, bf) = (top.places[0].frame, bottom.places[0].frame);
    // A point of the plate: at the same X, and the same distance the other
    // side of the line, in the bottom as in the top.
    for p in [
        dvec3(12.0, 9.0, 3.0),
        dvec3(-14.0, -11.0, 7.5),
        dvec3(0.0, 0.0, 0.0),
    ] {
        let (a, c) = (tf.to_setup(p), bf.to_setup(p));
        assert!((a.x - c.x).abs() < 1e-9, "{a} against {c}");
        assert!(
            ((a.y - tp.at) + (c.y - tp.at)).abs() < 1e-9,
            "{a} against {c}"
        );
    }
    // The holes the top bored are open in the bottom's start where the
    // bottom has its pins.
    let start = bottom.keyframes[0].unpack().unwrap();
    let z = 0.5 * (bp.top + bp.stock_bottom);
    let pitch = start.top().pitch();
    let r = 0.5 * bp.hole;
    for c in bh {
        assert!(!start.has_material(c.extend(z)), "no hole at {c}");
        for d in [
            dvec2(1.0, 0.0),
            dvec2(0.0, 1.0),
            dvec2(-1.0, 0.0),
            dvec2(0.0, -1.0),
        ] {
            let inside: DVec2 = c + d * (r - 2.0 * pitch);
            let outside: DVec2 = c + d * (r + 2.0 * pitch);
            assert!(!start.has_material(inside.extend(z)), "{inside} not open");
            assert!(start.has_material(outside.extend(z)), "{outside} open");
        }
    }
    // The plate's own hole, cut through by the top, is where the bottom
    // has it too.
    let hole = bf.to_setup(DVec3::ZERO);
    assert!(!start.has_material(dvec3(hole.x, hole.y, z)));
}

/// Located by its edges, the bottom's work zero is where its origin says:
/// its stock's far corner, not the top's.
#[test]
fn located_by_the_edges_the_work_zero_is_where_the_origin_says() {
    let mut job = pinned();
    job.setups[1].locate = Locate::Edges;
    assert!(job.keep_pin_holes(), "the pin holes stayed");
    assert!(job.setups[0].operations.iter().all(|o| o.locates.is_none()));
    let bottom = laid(&job, 1);
    assert!(bottom.pins.is_none());
    let stock = bottom.stock_bounds();
    assert!(
        stock.max.x.abs() < 1e-9 && stock.max.y.abs() < 1e-9,
        "{stock:?}"
    );
    assert!(laid(&job, 0).pins.is_none());
}

/// No room for the holes: the operation boring them cuts nothing.
#[test]
fn with_no_room_the_pin_holes_cut_nothing() {
    let mut job = pinned();
    if let crate::job::StockSpec::AroundModels { margin, .. } = &mut job.layouts[0].stocks[0].spec {
        margin[0] = 8.0;
    }
    let top = run_from(&job, 0, &[]);
    assert!(top.operations[0].path.is_empty());
    assert!(!top.operations[1].path.is_empty());
}

/// Cut tool by tool (decision 0122), the pin holes, listed first and
/// depending on nothing, are cut first: the job as kept, holes, facing with
/// their tool and the hole cleared with another, is cut as listed. Moved
/// down the list by hand, they are grouped as any other operation: listed
/// between a 4 mm contour round the plate and a 4 mm one round its hole,
/// whose marks they do not meet, they are cut after both, the tool changed
/// once and not twice. The holes are bored where they are in either order.
#[test]
fn cut_tool_by_tool_the_pin_holes_are_grouped_as_any_operation() {
    let mut job = pinned();
    job.setups[0].group_by_tool = true;
    let kept = run_from(&job, 0, &[]);
    assert!(kept.order.is_empty(), "cut as listed: {:?}", kept.order);
    assert_eq!(kept.operations[0].name, "Pin holes");

    let op = |text: &str| -> crate::job::Operation { toml::from_str(text).unwrap() };
    let top = &mut job.setups[0];
    top.operations.truncate(1);
    top.operations.insert(
        0,
        op(r#"
name = "outside"
strategy = "contour"
tool = "flat-4"
passes = { stepdown = 2.0, feed = 1200.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }
boundary = { kind = "silhouette", containment = "outside" }
"#),
    );
    top.operations.push(op(r#"
name = "hole wall"
strategy = "contour"
tool = "flat-4"
passes = { stepdown = 2.0, feed = 1200.0 }
heights = { clearance = { ref = "stock-top", offset = 5.0 } }
boundary = { kind = "bounding-box", containment = "center", margin = -8.0 }
"#));
    assert!(!job.keep_pin_holes(), "kept where it was moved");
    job.validate().unwrap();
    let grouped = run_from(&job, 0, &[]);
    assert_eq!(grouped.order, [0, 2, 1], "the order cut");
    let names: Vec<&str> = grouped.operations.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["outside", "hole wall", "Pin holes"]);
    // Bored where they are as listed.
    let pins = laid(&job, 0).pins.unwrap();
    let z = 0.5 * (pins.top + pins.stock_bottom);
    for (ran, after) in [(&kept, 1), (&grouped, 3)] {
        let stock = ran.keyframes[after].unpack().unwrap();
        for c in pins.centres().unwrap() {
            assert!(!stock.has_material(c.extend(z)), "no hole at {c}");
        }
    }
}
