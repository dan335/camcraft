use std::path::Path;

use camcraft_job::Job;

use super::*;
use crate::checks::Group;
use crate::{Ran, load_models, run_setup};

/// The job `text`, its pin holes kept as the app keeps them, and setup
/// `index` of it run.
fn ran(text: &str, index: usize) -> (Job, Ran) {
    let mut job: Job = toml::from_str(text).unwrap();
    job.keep_pin_holes();
    job.validate().unwrap();
    let loaded = load_models(&job, Path::new("."), &[0, 1]).unwrap();
    let ran = run_setup(&job, index, &crate::models_of(&loaded)).unwrap();
    (job, ran)
}

/// Each finding `code` of the run, with its group.
fn found<'a>(ran: &'a Ran, code: &str) -> Vec<(&'a Group, &'a Finding)> {
    ran.checks
        .groups
        .iter()
        .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
        .filter(|(_, f)| f.code == code)
        .collect()
}

/// A plate 60 by 40 by 12 mm in a block `margin` longer each way along X,
/// 8 mm along Y and 1 mm over and under it, faced from the top with a 6 mm
/// end mill whose flutes are `flutes` long, then turned over about X onto
/// 6 mm pins and faced again; `top` and `bottom` added to each setup.
fn block(margin: f64, flutes: f64, (top, bottom): (&str, &str)) -> String {
    format!(
        r#"version = 9
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
rpm = 18000
flute_length = {flutes:?}
shank_diameter = 6.0
stickout = 30.0

[[model]]
name = "plate"
box = [60.0, 40.0, 12.0]

[[layout]]
name = "board"

[[layout.part]]
model = "plate"

[[layout.stock]]
name = "stock"
kind = "around-models"
margin = [{margin:?}, 8.0, 1.0]
below = 1.0

[[setup]]
name = "top"

[[setup.place]]
layout = "board"
{top}
[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = {{ stepover = 4.0, feed = 1500.0 }}

[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "board"
orientation = {{ z = "-z", x = "+x" }}

[setup.locate]
by = "pins"
{bottom}
[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat-6"
passes = {{ stepover = 4.0, feed = 1500.0 }}
"#
    )
}

/// A clamp 10 mm square over the left end of the block, on the line it
/// turns about, its middle 6 mm in from the end: over the hole there, whose
/// middle is 6.05 mm in.
const CLAMP: &str = r#"
[[setup.fixture]]
name = "clamp"
shape = "box"
size = [10.0, 10.0]
x = { from = "min", offset = -6.0 }
y = { from = "center" }
top = { ref = "stock-top", offset = 10.0 }
clearance = 1.0
"#;

#[test]
fn pins_clear_of_everything_say_nothing() {
    let text = block(30.0, 25.0, ("", ""));
    for index in [0, 1] {
        let (_, ran) = ran(&text, index);
        for code in ["CC122", "CC263", "CC256"] {
            assert!(found(&ran, code).is_empty(), "{code}: {:?}", ran.checks);
        }
    }
}

#[test]
fn a_pin_hole_under_a_fixture_is_warned() {
    let (_, top) = ran(&block(30.0, 25.0, (CLAMP, "")), 0);
    let said = found(&top, "CC263");
    let [(group, f)] = said.as_slice() else {
        panic!("{:?}", top.checks);
    };
    assert_eq!(f.level, Level::Warn);
    assert_eq!(group.op, Some(0), "said of the operation boring the holes");
    assert!(
        f.message.starts_with("The pin hole at ")
            && f.message.ends_with("would hit the fixture 'clamp'."),
        "{}",
        f.message
    );
    assert!(f.detail.contains("'bottom'"), "{}", f.detail);

    // The setup located on them, its fixture over a pin.
    let (_, bottom) = ran(&block(30.0, 25.0, ("", CLAMP)), 1);
    let said = found(&bottom, "CC263");
    let [(group, f)] = said.as_slice() else {
        panic!("{:?}", bottom.checks);
    };
    assert_eq!(group.op, None, "said of the setup");
    assert!(
        f.message.contains("stands where the fixture 'clamp' is"),
        "{}",
        f.message
    );
}

#[test]
fn with_no_room_for_the_holes_the_setup_fails() {
    // 8 mm beyond the plate: a 6 mm hole needs 3 mm to the block's end and
    // 3 + 3 + 2 to the plate.
    let (_, top) = ran(&block(8.0, 25.0, ("", "")), 0);
    let said = found(&top, "CC122");
    let [(group, f)] = said.as_slice() else {
        panic!("{:?}", top.checks);
    };
    assert_eq!(f.level, Level::Fail);
    assert_eq!(group.op, Some(0));
    assert_eq!(
        f.message,
        "There is no room for the pin holes that setup 'bottom' is located on."
    );
    assert!(f.detail.contains("Nowhere on it is free."), "{}", f.detail);
    assert!(top.checks.failures().next().is_some());
}

#[test]
fn holes_deeper_than_the_flutes_fail() {
    // Through 14 mm of stock and 6 into the spoilboard: 20 mm.
    let (_, top) = ran(&block(30.0, 15.0, ("", "")), 0);
    let said = found(&top, "CC122");
    let [(_, f)] = said.as_slice() else {
        panic!("{:?}", top.checks);
    };
    assert_eq!(
        f.message,
        "The pin holes are 20.00 mm deep, deeper than the tool's flutes, 15.00 mm long."
    );
}

/// A clearing of the whole block of the setup located on the pins, down to
/// the plate's bottom.
const CLEARING: &str = r#"
[[setup.operation]]
name = "clear"
strategy = "pocket-clearing"
tool = "flat-6"
passes = { stepdown = 4.0, stepover = 2.5, feed = 1500.0 }
"#;

/// A contour round the plate, which stays near it.
const ROUND: &str = r#"
[[setup.operation]]
name = "round"
strategy = "contour"
tool = "flat-6"
passes = { stepdown = 4.0, feed = 1500.0 }
"#;

#[test]
fn an_operation_that_cuts_over_a_pin_is_warned() {
    // The plate 12 mm thick, 1 mm of stock over and under it, one of them
    // faced off by the setup before: this one's facing leaves 12 mm of the
    // block standing, and the clearing none.
    let text = block(30.0, 25.0, ("", ""));
    let (_, bottom) = ran(&format!("{text}{CLEARING}"), 1);
    let said = found(&bottom, "CC265");
    let [(facing, face), (clearing, clear)] = said.as_slice() else {
        panic!("{said:?}");
    };
    assert_eq!((facing.op, clearing.op), (Some(0), Some(1)));
    assert!(said.iter().all(|(_, f)| f.level == Level::Warn));
    assert!(
        face.message.starts_with("The tool cuts over both pins"),
        "{}",
        face.message
    );
    assert!(
        face.detail.contains("must stand less than 12.00 mm above"),
        "{}",
        face.detail
    );
    assert!(
        clear.detail.contains("no pin can stand there"),
        "{}",
        clear.detail
    );
    // Shown at the move that goes there.
    let at = clear.at_move.unwrap();
    let path = &bottom.result.operations[1].path;
    assert!((path.moves()[at].to.z - bottom.prepared.heights().stock_bottom).abs() < 0.02);
}

#[test]
fn what_stays_clear_of_the_pins_or_bores_their_holes_is_not_warned() {
    // The setup that bores the holes, its facing and its clearing: no pin
    // stands yet.
    let text = block(30.0, 25.0, (CLEARING, ""));
    let (_, top) = ran(&text, 0);
    assert!(found(&top, "CC265").is_empty(), "{:?}", top.checks);
    // A contour round the plate passes no nearer a pin than its clearance.
    let (_, bottom) = ran(&format!("{}{ROUND}", block(30.0, 25.0, ("", ""))), 1);
    let said = found(&bottom, "CC265");
    assert!(
        said.iter().all(|(g, _)| g.op == Some(0)),
        "only the facing: {said:?}"
    );
    assert!(bottom.result.operations[1].path.len() > 10);
}

#[test]
fn a_move_is_as_low_as_it_goes_within_a_circle() {
    let at = |x: f64, z: f64| DVec3::new(x, 0.0, z);
    // To a billionth of a millimetre, past its rounding.
    let low = |a, b, r| lowest_within(a, b, DVec2::ZERO, r).map(|z| (z * 1e9).round() / 1e9);
    // Down a slope of 1 in 1 through the circle: as low as where it leaves.
    assert_eq!(low(at(-10.0, 0.0), at(10.0, -20.0), 2.0), Some(-12.0));
    // Ending inside it, and passing it by.
    assert_eq!(low(at(-10.0, 0.0), at(0.0, -10.0), 2.0), Some(-10.0));
    assert_eq!(low(at(-10.0, 0.0), at(-3.0, -7.0), 2.0), None);
    // Straight down in it, and beside it.
    assert_eq!(low(at(1.0, 0.0), at(1.0, -5.0), 2.0), Some(-5.0));
    assert_eq!(low(at(3.0, 0.0), at(3.0, -5.0), 2.0), None);
}
