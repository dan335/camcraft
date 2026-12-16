//! CC258, stock left where the part has an opening no tool fits into, and
//! CC259, tabs that hold less than asked, on jobs run whole.

use std::path::Path;

use super::*;
use crate::{Ran, load_models, parse_job, run_setup};

/// Setup `index` of the job `text`, run.
fn ran(text: &str, index: usize) -> Ran {
    let job = parse_job(text, "left").unwrap();
    let loaded = load_models(&job, Path::new("."), &[index]).unwrap();
    run_setup(&job, index, &crate::models_of(&loaded)).unwrap()
}

/// The finding `code` of the run, where it has one.
fn found<'a>(ran: &'a Ran, code: &str) -> Option<&'a Finding> {
    ran.checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .find(|f| f.code == code)
}

const TOOLS: &str = r#"version = 5
tolerance = 0.05

[tools.flat-12]
kind = "flat"
diameter = 12.0
number = 1
rpm = 16000
flute_length = 30.0
shank_diameter = 12.0
stickout = 40.0

[tools.flat-6]
kind = "flat"
diameter = 6.0
number = 2
rpm = 18000
flute_length = 25.0
shank_diameter = 6.0
stickout = 30.0
"#;

/// A tube 40 mm across with a hole `inner` across through it, cleared from
/// above with `tool`.
fn tube(inner: f64, tool: &str) -> String {
    format!(
        r#"{TOOLS}
[[model]]
name = "tube"
shape = {{ kind = "tube", outer = 40.0, inner = {inner:?}, height = 15.0 }}

[[layout]]
name = "board"

[[layout.part]]
model = "tube"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [8.0, 8.0, 1.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "board"

[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "{tool}"
passes = {{ stepover = 3.0, stepdown = 8.0, feed = 1500.0, stock_to_leave = {{ radial = 0.0, axial = 0.0 }} }}
"#
    )
}

/// An 8 mm hole through a tube, cleared with a 12 mm tool, is left full,
/// and CC258 says so, though no column of the part is under it for CC206
/// to judge; cleared with a 6 mm tool, which fits, it says nothing.
#[test]
fn stock_left_in_a_hole_no_tool_fits_is_warned() {
    let big = ran(&tube(8.0, "flat-12"), 0);
    let f = found(&big, "CC258").unwrap_or_else(|| panic!("{:?}", big.checks));
    assert_eq!(f.level, Level::Warn);
    assert!(
        f.message
            .starts_with("Stock is left in 1 place where the model has a hole"),
        "{}",
        f.message
    );
    assert!(
        f.detail.contains("The narrowest tool is 12 mm across"),
        "{}",
        f.detail
    );
    let [place] = big.result.opened.as_slice() else {
        panic!("{:?}", big.result.opened)
    };
    // The hole, 8 mm across, less the reach of its wall all round, standing
    // 16 mm: the tube's 15 and the stock's 1 over it.
    assert!(place.area_mm2 > 35.0 && place.area_mm2 < 50.3, "{place:?}");
    assert!((place.tallest_mm - 16.0).abs() < 0.01, "{place:?}");
    assert!(place.lo.x > -4.0 && place.hi.x < 4.0, "{place:?}");
    let fits = ran(&tube(8.0, "flat-6"), 0);
    assert!(found(&fits, "CC258").is_none(), "{:?}", fits.checks);
}

/// Two blocks in one layout 4 mm apart, cut round with a 6 mm tool, stay
/// joined by the stock between them, and CC258 says so; 10 mm apart, the
/// tool goes between them.
#[test]
fn stock_left_in_a_gap_no_tool_fits_is_warned() {
    let job = |gap: f64| {
        format!(
            r#"{TOOLS}
[[model]]
name = "left"
box = [20.0, 30.0, 10.0]

[[model]]
name = "right"
box = [20.0, 30.0, 10.0]

[[layout]]
name = "board"

[[layout.part]]
model = "left"

[[layout.part]]
model = "right"
transform = {{ position = [{x:?}, 0.0, 0.0] }}

[[layout.stock]]
name = "stock"
kind = "around-models"
margin = [8.0, 8.0, 0.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "board"

[[setup.operation]]
name = "round"
strategy = "contour"
tool = "flat-6"
passes = {{ stepdown = 5.0, feed = 1500.0 }}
"#,
            x = 20.0 + gap
        )
    };
    let narrow = ran(&job(4.0), 0);
    let f = found(&narrow, "CC258").unwrap_or_else(|| panic!("{:?}", narrow.checks));
    assert_eq!(f.level, Level::Warn);
    let [place] = narrow.result.opened.as_slice() else {
        panic!("{:?}", narrow.result.opened)
    };
    assert!(place.lo.x > 20.0 && place.hi.x < 24.0, "{place:?}");
    assert!(place.hi.y - place.lo.y > 25.0, "all along it: {place:?}");
    let wide = ran(&job(10.0), 0);
    assert!(found(&wide, "CC258").is_none(), "{:?}", wide.checks);
}

/// A first side that leaves a hole for the second is not asked of it: the
/// second, which starts from it, is, of the stock both left.
#[test]
fn an_opening_is_asked_of_the_last_side() {
    let two = format!(
        r#"{}
[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "board"

[setup.place.orientation]
z = "-z"
x = "+x"

[[setup.operation]]
name = "rough-under"
strategy = "adaptive"
tool = "flat-12"
passes = {{ stepover = 3.0, stepdown = 8.0, feed = 1500.0 }}
"#,
        tube(8.0, "flat-12")
    );
    let top = ran(&two, 0);
    assert!(top.result.openings.is_none());
    assert!(found(&top, "CC258").is_none(), "{:?}", top.checks);
    let bottom = ran(&two, 1);
    assert!(found(&bottom, "CC258").is_some(), "{:?}", bottom.checks);
}

/// A plate 60 by 40 by 12 mm cut out with tabs 2 mm high, its Bottom
/// `bottom` from the stock's bottom, after `before`, the setups before it.
fn plate(bottom: f64, before: &str, after: &str) -> String {
    format!(
        r#"{TOOLS}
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
margin = [8.0, 8.0, 0.0]
{before}
[[setup]]
name = "cut"
{after}
[[setup.place]]
layout = "board"
{orientation}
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

[setup.operation.passes.tabs]
width = 6.0
height = 2.0
spacing = 60.0
"#,
        orientation = if after.is_empty() {
            ""
        } else {
            "\n[setup.place.orientation]\nz = \"-z\"\nx = \"+x\"\n"
        }
    )
}

/// Tabs 2 mm high on a cut-out that goes 2 mm under the stock's bottom
/// stand wholly under it and hold nothing: CC259 says how many and how
/// much. Through by 0.2 mm, they hold 1.8 mm, and it says nothing.
#[test]
fn tabs_under_the_stock_are_warned() {
    let under = ran(&plate(-2.0, "", ""), 0);
    let f = found(&under, "CC259").unwrap_or_else(|| panic!("{:?}", under.checks));
    assert_eq!(f.level, Level::Warn);
    let tabs = under.result.operations[0].tabs.as_ref().unwrap();
    let n = tabs.held.len();
    assert!(n >= 2, "{tabs:?}");
    assert_eq!(
        f.message,
        format!(
            "{n} of the {n} tabs hold only 0.0 mm of stock, less than half the 2 mm asked for."
        )
    );
    let through = ran(&plate(-0.2, "", ""), 0);
    assert!(found(&through, "CC259").is_none(), "{:?}", through.checks);
    let tabs = through.result.operations[0].tabs.as_ref().unwrap();
    assert!(
        tabs.held.iter().all(|(_, h)| (h - 1.8).abs() < 0.01),
        "{tabs:?}"
    );
}

/// A plate cut half way round from above, then turned over and cut out
/// from below with tabs: the tabs stand where the first side cut the stock
/// away, and hold nothing, which CC259 sees in the stock as the first side
/// left it.
#[test]
fn tabs_where_the_other_side_cut_are_warned() {
    let first = r#"
[[setup]]
name = "first"

[[setup.place]]
layout = "board"

[[setup.operation]]
name = "half"
strategy = "profile"
tool = "flat-6"

[setup.operation.heights.bottom]
ref = "model-top"
offset = -8.0

[setup.operation.passes]
stepdown = 4.0
feed = 1200.0
"#;
    let two = plate(-0.2, first, "starts_from = \"first\"\n");
    let cut = ran(&two, 1);
    let f = found(&cut, "CC259").unwrap_or_else(|| panic!("{:?}", cut.checks));
    assert!(
        f.message
            .contains("hold only 0.0 mm of stock, less than half the 2 mm asked for."),
        "{}",
        f.message
    );
}
