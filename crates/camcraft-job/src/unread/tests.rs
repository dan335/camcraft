use super::*;
use crate::defaults::strategy_names;
use crate::metal::METALS;
use crate::{Finishing, MadeFor, ProfileSide, ToolSpec};

fn of(text: &str) -> Operation {
    toml::from_str(text).unwrap()
}

/// The places of what `op` does not read.
fn places(op: &Operation) -> Vec<&'static str> {
    op.unread().iter().map(|e| e.path).collect()
}

/// A setting a file gives that its strategy does not read is told, a group as
/// one; what it reads, and what it gives at its default, is not.
#[test]
fn what_a_file_gives_in_vain_is_told() {
    let op = of(r#"
name = "walls"
strategy = "contour"
outline = "selection"
passes = { stepdown = 1.0, feed = 900.0, fine_stepdown = 0.2, max_cut_step = 2.0, smoothing = true }
linking = { entry = "helix", helix_diameter = 3.0, lead_radius = 1.0, reorder = false }
"#);
    assert_eq!(
        places(&op),
        [
            "outline",
            "passes.fine_stepdown",
            "linking.reorder",
            "linking.entry",
            "linking.helix_diameter"
        ]
    );
    let whole = of(r#"
name = "round"
strategy = "parallel"
passes = { stepover = 1.0, finishing = { passes = 2, feed = 300.0 } }
linking = { leads = { radius = 2.0 } }
"#);
    assert_eq!(places(&whole), ["passes.finishing", "linking.leads"]);
    let plain = of(r#"
name = "holes"
strategy = "drill"
passes = { max_cut_step = 0.5, smoothing = false }
linking = { reorder = true }
"#);
    assert_eq!(places(&plain), [""; 0]);
}

/// A drilling's Top, which no hole starts from, and its break-through where
/// a Bottom says how deep the holes go; not one left as a new drilling has it.
#[test]
fn a_drilling_says_what_its_bottom_overrules() {
    let drill = |text: &str| of(&format!("name = \"holes\"\nstrategy = \"drill\"\n{text}"));
    let bottom = "heights = { bottom = { ref = \"model-bottom\", offset = 0.0 } }";
    assert_eq!(places(&drill("break_through = 3.0")), [""; 0]);
    assert_eq!(
        places(&drill(&format!("break_through = 3.0\n{bottom}"))),
        ["break_through"]
    );
    assert_eq!(
        places(&drill(&format!("break_through = 1.0\n{bottom}"))),
        [""; 0]
    );
    assert_eq!(
        places(&drill(
            "heights = { top = { ref = \"model-top\", offset = 2.0 } }"
        )),
        ["heights.top"]
    );
}

/// A way of keeping the shaft and the holder clear that its strategy's
/// passes do not take, and one it does.
#[test]
fn a_holder_mode_not_taken_is_told() {
    for (strategy, mode, told) in [
        ("profile", "trim", true),
        ("profile", "fail", false),
        ("parallel", "pull-away", false),
        ("contour", "trim", false),
        ("trace", "fail", true),
    ] {
        let op = of(&format!(
            "name = \"a\"\nstrategy = \"{strategy}\"\n\
             passes = {{ holder = {{ mode = \"{mode}\" }} }}\n"
        ));
        assert_eq!(!op.unread().is_empty(), told, "{strategy} {mode}");
    }
}

/// What the app writes by itself is never told: a new operation of any
/// strategy, in either unit, in any metal, with a tool and a preset that
/// gives every setting, the preset then taken away.
#[test]
fn nothing_the_app_writes_is_told() {
    let metals = std::iter::once(None).chain(METALS.iter().map(Some));
    let tool: ToolSpec = toml::from_str("kind = \"flat\"\ndiameter = 6.0\n").unwrap();
    for made_for in metals.flat_map(|metal| {
        [LengthUnit::Mm, LengthUnit::Inch].map(|unit| MadeFor {
            metal,
            rough_conventional: true,
            unit,
        })
    }) {
        for name in strategy_names() {
            let strategy = StrategySpec::named(&name).unwrap();
            for preset in [None, Some(Preset::of_every(3.0))] {
                let mut op = Operation::fresh_for(
                    "a",
                    strategy,
                    (Some("t".into()), Some(&tool), preset.as_ref()),
                    made_for,
                );
                op.preset = None;
                assert_eq!(places(&op), [""; 0], "{name} {made_for:?}");
                // Nor once it is saved and read again.
                let again = of(&toml::to_string(&op).unwrap());
                assert_eq!(places(&again), [""; 0], "{name} read again");
            }
        }
    }
}

/// Which settings are read is the strategy's as it is set: a profile on the
/// line has no wall to finish.
#[test]
fn a_profile_on_the_line_has_no_finishing_passes() {
    let mut op = Operation::new("cut", StrategySpec::named("profile").unwrap());
    op.passes.finishing = Some(Finishing::default());
    assert_eq!(places(&op), [""; 0]);
    if let StrategySpec::Profile { side, .. } = &mut op.strategy {
        *side = ProfileSide::On;
    }
    assert_eq!(places(&op), ["passes.finishing"]);
}
