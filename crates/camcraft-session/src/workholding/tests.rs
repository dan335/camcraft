use std::path::Path;

use super::*;
use crate::checks::Group;
use crate::{Ran, load_models, parse_job, run_setup};

/// Setup `index` of the job `text`, run.
fn ran(text: &str, index: usize) -> Ran {
    let job = parse_job(text, "workholding").unwrap();
    let loaded = load_models(&job, Path::new("."), &[index]).unwrap();
    run_setup(&job, index, &crate::models_of(&loaded)).unwrap()
}

/// The finding `code` of the run, with its group, where it has one.
fn found<'a>(ran: &'a Ran, code: &str) -> Option<(&'a Group, &'a Finding)> {
    ran.checks
        .groups
        .iter()
        .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
        .find(|(_, f)| f.code == code)
}

/// A plate 60 by 40 by 12 mm in a block 8 mm wider all round, its layout
/// given `tabs`, then the setups `before`, then setup "cut" with `keys`,
/// cut round by a 6 mm end mill to `bottom` from the block's bottom.
fn plate(bottom: f64, tabs: &str, (before, keys): (&str, &str)) -> String {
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
{before}
[[setup]]
name = "cut"
{keys}
[[setup.place]]
layout = "board"

[[setup.operation]]
name = "cutout"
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

/// A profile that cuts the plate out with no tabs fails CC121, on the
/// operation that cut it out, naming the plate and saying what to do, at
/// the cut nearest it.
#[test]
fn a_cut_out_without_tabs_fails() {
    let run = ran(&plate(-0.2, "", ("", "")), 0);
    let (group, f) = found(&run, "CC121").unwrap_or_else(|| panic!("{:?}", run.checks));
    assert_eq!(f.level, Level::Fail);
    assert_eq!(group.op, Some(0));
    assert_eq!(
        f.message,
        "This operation cuts 'plate' loose from the stock, and nothing holds it then. The tool \
         can catch it and throw it."
    );
    assert!(f.detail.contains("Add tabs on the layout"), "{}", f.detail);
    assert!(f.at_move.is_some());
    assert!(!run.passed());
}

/// The same cut leaving the layout's tabs passes: nothing is said.
#[test]
fn a_cut_out_with_tabs_passes() {
    let run = ran(&plate(-0.2, TABS, ("", "")), 0);
    assert!(found(&run, "CC121").is_none(), "{:?}", run.checks);
}

/// Held down from below, the same cut is only noted, and the program passes.
#[test]
fn held_from_below_the_cut_out_is_noted() {
    let run = ran(&plate(-0.2, "", ("", "held_from_below = true\n")), 0);
    let (_, f) = found(&run, "CC121").unwrap_or_else(|| panic!("{:?}", run.checks));
    assert_eq!(f.level, Level::Note);
    assert_eq!(
        f.message,
        "This operation cuts 'plate' loose from the stock. Only the hold from below keeps it in \
         place then."
    );
    assert!(run.passed(), "{:?}", run.checks.failure_lines());
}

/// A setup that cut round the plate 8 mm deep, then one that starts from
/// it with a clamp across the left side of the block, over the slot the
/// first cut: the clamp is warned of, as the setup starts. Placed on the
/// block's corner, clear of the slot, it is not; nor on the uncut block of
/// a setup that starts from nothing.
#[test]
fn a_clamp_over_stock_cut_away_is_warned() {
    let first = r#"
[[setup]]
name = "first"

[[setup.place]]
layout = "board"

[[setup.operation]]
name = "slot"
strategy = "profile"
tool = "flat-6"

[setup.operation.heights.bottom]
ref = "model-top"
offset = -8.0

[setup.operation.passes]
stepdown = 4.0
feed = 1200.0
"#;
    let clamp = |size: f64, x: f64, y: &str| {
        format!(
            r#"starts_from = "first"

[[setup.fixture]]
name = "clamp"
shape = "box"
size = [{size:?}, {size:?}]
x = {{ from = "min", offset = {x:?} }}
y = {y}
top = {{ ref = "stock-top", offset = 10.0 }}
clearance = 1.0
"#
        )
    };
    // Its middle 6 mm in from the left side: over the 2 mm the slot left of
    // the block there, the slot and the plate.
    let over = ran(
        &plate(
            1.0,
            "",
            (first, &clamp(12.0, -6.0, "{ from = \"center\" }")),
        ),
        1,
    );
    let (group, f) = found(&over, "CC261").unwrap_or_else(|| panic!("{:?}", over.checks));
    assert_eq!(f.level, Level::Warn);
    assert_eq!(group.op, None, "said of the setup as it starts");
    assert_eq!(
        f.message,
        "The stock this setup starts from was cut away under the fixture 'clamp', so it may not \
         hold."
    );
    assert!(f.detail.contains("has nothing under it"), "{}", f.detail);

    // On the corner, 3 mm square, over the block the slot's rounded corner
    // left whole there.
    let corner = ran(
        &plate(
            1.0,
            "",
            (
                first,
                &clamp(3.0, -1.5, "{ from = \"min\", offset = -1.5 }"),
            ),
        ),
        1,
    );
    assert!(found(&corner, "CC261").is_none(), "{:?}", corner.checks);
}

/// A clamp on a block nothing has cut yet says nothing.
#[test]
fn a_clamp_on_uncut_stock_says_nothing() {
    let clamp = r#"
[[setup.fixture]]
name = "clamp"
shape = "box"
size = [10.0, 10.0]
x = { from = "min", offset = -5.0 }
y = { from = "center" }
top = { ref = "stock-top", offset = 10.0 }
clearance = 1.0
"#;
    let run = ran(&plate(-0.2, TABS, ("", clamp)), 0);
    assert!(found(&run, "CC261").is_none(), "{:?}", run.checks);
}

/// The models of a loose piece are named as a sentence names them, a copy
/// by its number where there are several.
#[test]
fn loose_models_are_named() {
    let m = |name: &str, copy, copies| LooseModel {
        name: name.into(),
        copy,
        copies,
    };
    assert_eq!(named(&[]), "a piece of the part");
    assert_eq!(named(&[m("leg", 0, 1)]), "'leg'");
    assert_eq!(
        named(&[m("leg", 1, 4), m("seat", 0, 1)]),
        "copy 2 of 'leg' and 'seat'"
    );
    assert_eq!(
        named(&[m("a", 0, 1), m("b", 0, 1), m("c", 2, 3)]),
        "'a', 'b' and copy 3 of 'c'"
    );
}

/// Several models in one loose piece are said as several.
#[test]
fn several_models_loose_together_are_them() {
    let l = Loose {
        after: 0,
        models: ["left", "back"]
            .map(|n| LooseModel {
                name: n.into(),
                copy: 0,
                copies: 1,
            })
            .to_vec(),
        at: [1.0, 2.0, 3.0],
        area: 100.0,
    };
    assert_eq!(
        loose(&l, false, Lengths(camcraft_core::job::LengthUnit::Mm)).message,
        "This operation cuts 'left' and 'back' loose from the stock, and nothing holds them \
         then. The tool can catch them and throw them."
    );
}

/// A foot over air and a thin web says how much of each, of where it
/// stands over the stock.
#[test]
fn a_foot_says_how_much_of_it_bears_nothing() {
    let f = foot(&Foot {
        fixture: 0,
        name: "left clamp".into(),
        after: Some(2),
        over: 100.0,
        air: 25.0,
        web: 10.0,
        thinnest: Some(2.5),
    });
    assert_eq!(
        f.message,
        "After this operation, the stock was cut away under the fixture 'left clamp', so it \
         may not hold."
    );
    assert_eq!(
        f.detail,
        "Of where it stands over the stock, 25% of it has nothing under it to press on, and 10% \
         of it presses on stock as thin as 2.5 mm, less than half the stock's thickness. Move it \
         onto solid stock, or check that it still holds before you run this."
    );
}
