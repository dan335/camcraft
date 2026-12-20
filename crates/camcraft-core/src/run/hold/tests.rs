use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use glam::{DVec3, dvec3};

use super::super::{SetupResult, run_setup};
use super::*;
use crate::setup::Bodies;

/// A plate 60 by 40 by 12 mm in a block 8 mm wider all round, cut round by
/// a 6 mm end mill down to `bottom` from the block's bottom, `stepdown` at a
/// time, its layout given `tabs`, and its setup `setup`'s keys.
fn plate(bottom: f64, tabs: &str, setup: &str) -> String {
    format!(
        r#"version = 6
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 1
rpm = 18000
flute_length = 25.0
shank_diameter = 6.0
stickout = 30.0

[[model]]
name = "plate"
box = [60.0, 40.0, 12.0]

[[layout]]
name = "board"
{tabs}
[[layout.part]]
model = "plate"

[[layout.stock]]
name = "stock"
kind = "around-models"
margin = [8.0, 8.0, 0.0]

[[setup]]
name = "cut"
{setup}
[[setup.place]]
layout = "board"

[[setup.operation]]
name = "round"
strategy = "profile"
tool = "flat-6"

[setup.operation.heights.bottom]
ref = "stock-bottom"
offset = {bottom:?}

[setup.operation.passes]
stepdown = 6.0
feed = 1200.0
"#
    )
}

const TABS: &str = "
[layout.tabs]
width = 6.0
height = 2.0
spacing = 60.0
";

/// The job `text`, run, its plate a box from the origin.
fn run(text: &str) -> SetupResult {
    let job = crate::testing::read(text);
    let body = Body::derived(synthetic::cuboid(DVec3::ZERO, dvec3(60.0, 40.0, 12.0)));
    let bodies: Bodies<'_> = [("plate", &body)].into_iter().collect();
    run_setup(&job, 0, &bodies).unwrap()
}

/// Cut round and through with nothing left to hold it, the plate is loose
/// after the cut, said once, by name, with how much of the top it covers:
/// the plate's 60 by 40, within a cell or two all round.
#[test]
fn a_part_cut_out_with_no_tabs_is_loose() {
    let ran = run(&plate(-0.2, "", ""));
    let found = &ran.workholding;
    assert_eq!(found.loose.len(), 1, "{found:?}");
    let l = &found.loose[0];
    assert_eq!(l.after, 0);
    assert_eq!(
        l.models,
        vec![LooseModel {
            name: "plate".into(),
            copy: 0,
            copies: 1
        }]
    );
    assert!((l.area - 2400.0).abs() < 100.0, "{l:?}");
    assert!(found.feet.is_empty());
}

/// The same cut leaving the layout's tabs, or stopping short of the
/// block's bottom, leaves the plate held.
#[test]
fn tabs_or_a_web_hold_the_part() {
    assert_eq!(
        run(&plate(-0.2, TABS, "")).workholding,
        Workholding::default()
    );
    assert_eq!(run(&plate(1.0, "", "")).workholding, Workholding::default());
}

/// A part freed by a later operation is said of that operation, not of the
/// one before it that only went part way down.
#[test]
fn the_operation_that_frees_it_is_the_one_said() {
    let mut text = plate(6.0, "", "");
    text.push_str(
        r#"
[[setup.operation]]
name = "through"
strategy = "profile"
tool = "flat-6"

[setup.operation.heights.bottom]
ref = "stock-bottom"
offset = -0.2

[setup.operation.passes]
stepdown = 6.0
feed = 1200.0
"#,
    );
    let ran = run(&text);
    let after: Vec<usize> = ran.workholding.loose.iter().map(|l| l.after).collect();
    assert_eq!(after, vec![1]);
}

/// A screw through the middle of the part holds it when it is cut out.
#[test]
fn a_fixture_standing_on_the_part_holds_it() {
    let screw = r#"
[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 8.0
x = { from = "center" }
y = { from = "center" }
top = { ref = "stock-top", offset = 3.0 }
"#;
    let ran = run(&plate(-0.2, "", screw));
    assert!(ran.workholding.loose.is_empty(), "{:?}", ran.workholding);
    assert!(ran.workholding.feet.is_empty(), "{:?}", ran.workholding);
}
