//! A setup located on dowel pins (decision 0125): how the job file says it,
//! what the job checks of it, and the operation boring the holes, kept for
//! it.

use super::*;

/// Two setups of one block, the second the first turned over about X and
/// located on pins; the first cuts with `tools`, each a flat end mill of
/// that diameter named by it, one operation each.
fn pinned(tools: &[f64]) -> Job {
    let mut text = String::from("version = 6\n");
    for (n, d) in tools.iter().enumerate() {
        text += &format!(
            "\n[tools.\"flat {d:?}\"]\nkind = \"flat\"\ndiameter = {d:?}\nnumber = {}\n",
            n + 1
        );
    }
    text += r#"
[[model]]
name = "part"
path = "part.step"

[[layout]]
name = "block"

[[layout.part]]
model = "part"

[[layout.stock]]
name = "block"
kind = "around-models"

[[setup]]
name = "top"

[[setup.place]]
layout = "block"
"#;
    for d in tools {
        text += &format!(
            "\n[[setup.operation]]\nname = \"rough {d:?}\"\nstrategy = \"pocket-clearing\"\n\
             tool = \"flat {d:?}\"\npasses = {{ stepdown = 3.0 }}\n"
        );
    }
    let first = tools.first().copied().unwrap_or(6.0);
    text += r#"
[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "block"
orientation = { z = "-z", x = "+x" }

[setup.locate]
by = "pins"
pin = 6.0

[[setup.operation]]
name = "finish"
strategy = "parallel"
"#;
    text += &format!(
        "tool = \"flat {first:?}\"\n\n[machines.router]\npost = \"masso\"\n\n[[output]]\nname = \"router\"\nmachine = \"router\"\n\n[[output.setup]]\n\
         name = \"top\"\noperations = [\"rough {first:?}\"]\n\n[[output.setup]]\nname = \"bottom\"\n"
    );
    let mut job: Job = toml::from_str(&text).unwrap();
    job.keep_pin_holes();
    job
}

/// Left out, a setup is located by its edges, and writes nothing of it; on
/// pins, the file says so with its settings, and reads back the same.
#[test]
fn locate_reads_and_writes_as_by_and_its_pins() {
    let job = pinned(&[6.0, 3.0]);
    assert_eq!(job.setups[0].locate, Locate::Edges);
    assert_eq!(
        job.setups[1].locate,
        Locate::Pins(Pins {
            pin: 6.0,
            fit: FIT,
            into_spoilboard: INTO_SPOILBOARD,
        })
    );
    let text = toml::to_string(&job).unwrap();
    assert!(
        text.contains("[setups.locate]") || text.contains("[setup.locate]"),
        "{text}"
    );
    assert!(text.contains("by = \"pins\""), "{text}");
    assert!(text.contains("locates = \"bottom\""), "{text}");
    let back: Job = toml::from_str(&text).unwrap();
    assert_eq!(back, job);
    // A setup located by its edges says nothing of it.
    let top = toml::to_string(&job.setups[0]).unwrap();
    assert!(!top.contains("locate ="), "{top}");
    assert!(!top.contains("[locate]"), "{top}");
    // A key it does not know is refused.
    let bad = toml::from_str::<Locate>("by = \"pins\"\npins = 6.0\n");
    assert!(bad.is_err(), "{bad:?}");
}

/// The operation boring the holes is added first in the setup turned from,
/// with the widest tool there that can bore them down a helix, and listed
/// by the NC program that lists that setup's operations; the job is then
/// valid.
#[test]
fn the_holes_are_added_first_with_the_widest_tool_that_can_bore_them() {
    let job = pinned(&[3.0, 6.0, 8.0]);
    let op = &job.setups[0].operations[0];
    assert_eq!(op.name, "Pin holes");
    assert_eq!(op.locates.as_deref(), Some("bottom"));
    // 8 mm is wider than the 6.1 mm hole, 3 mm no wider than half of it.
    assert_eq!(op.tool.as_deref(), Some("flat 6.0"));
    assert!(op.selection.is_empty());
    assert_eq!(
        job.outputs[0].setups[0].operations.as_deref(),
        Some(&["Pin holes".to_string(), "rough 3.0".to_string()][..])
    );
    job.validate().unwrap();
    assert_eq!(job.pin_holes_of(0), Some((0, 1)));
    assert_eq!(job.pinned_from(1), Some(0));
    assert_eq!(job.pin_holes_of(1), None);
    assert_eq!(job.pinned_from(0), None);
    // The widest tool either setup cuts round the models with, but for the
    // one boring the holes.
    assert!((job.pin_reach(0, 1) - 4.0).abs() < 1e-12);
}

/// No tool of the setup can bore the holes: the operation is added with
/// none, and the job says why and what to do.
#[test]
fn with_no_tool_that_can_bore_them_the_job_says_so() {
    let job = pinned(&[3.0, 8.0]);
    assert_eq!(job.setups[0].operations[0].tool, None);
    let err = job.validate().unwrap_err();
    assert!(matches!(err, JobError::PinHoles { .. }), "{err}");
    let text = err.to_string();
    assert!(
        text.contains("no tool of 'top' can bore the 6.100 mm holes"),
        "{text}"
    );
    // A tool added that can: chosen when the holes are kept again.
    let mut job = job;
    job.tools.insert(
        "flat 5".into(),
        toml::from_str("kind = \"flat\"\ndiameter = 5.0\nnumber = 9").unwrap(),
    );
    job.setups[0].operations[1].tool = Some("flat 5".into());
    assert!(job.keep_pin_holes());
    assert_eq!(job.setups[0].operations[0].tool.as_deref(), Some("flat 5"));
    job.validate().unwrap();
}

/// A tool given that cannot bore them is refused, saying why.
#[test]
fn a_tool_that_cannot_bore_the_holes_is_refused() {
    let mut job = pinned(&[6.0, 8.0]);
    job.setups[0].operations[0].tool = Some("flat 8.0".into());
    let err = job.validate().unwrap_err().to_string();
    assert!(err.contains("too wide to bore"), "{err}");
}

/// Located by its edges again, or renamed, or deleted: the holes follow.
#[test]
fn the_holes_follow_the_setup_located_on_them() {
    let mut job = pinned(&[6.0]);
    job.rename_setup_refs("bottom", "under");
    job.setups[1].name = "under".into();
    assert_eq!(
        job.setups[0].operations[0].locates.as_deref(),
        Some("under")
    );
    assert!(!job.keep_pin_holes());
    job.validate().unwrap();
    // Back to the edges: the holes go, and out of the NC program's list.
    job.setups[1].locate = Locate::Edges;
    assert!(job.keep_pin_holes());
    assert!(job.setups[0].operations.iter().all(|o| o.locates.is_none()));
    assert_eq!(
        job.outputs[0].setups[0].operations.as_deref(),
        Some(&["rough 6.0".to_string()][..])
    );
    job.validate().unwrap();
    // On pins again, then the setup deleted: the holes go with it.
    job.setups[1].locate = Locate::Pins(Pins::default());
    assert!(job.keep_pin_holes());
    job.remove_setup("under");
    assert!(job.setups[0].operations.iter().all(|o| o.locates.is_none()));
    job.validate().unwrap();
}

/// Pins locate a block turned over end over end about X or Y, from a
/// setup that starts from fresh stock and holds it once: anything else is
/// refused, saying why.
#[test]
fn what_cannot_be_located_on_pins_is_refused() {
    let refused = |job: &Job, said: &str| {
        let err = job.validate().unwrap_err();
        assert!(matches!(err, JobError::Pins { .. }), "{err}");
        assert!(err.to_string().contains(said), "{err}");
    };
    // Starting from fresh stock: nothing turned over.
    let mut job = pinned(&[6.0]);
    job.setups[1].starts_from = None;
    job.keep_pin_holes();
    refused(&job, "starts from fresh stock");
    // Stood on its side.
    let mut job = pinned(&[6.0]);
    job.setups[1].places[0].orientation = crate::setup::frame::Orientation {
        z: crate::setup::frame::Axis::PosX,
        x: crate::setup::frame::Axis::PosY,
    };
    refused(&job, "end over end about X or Y");
    // Turned about Y is a turn the pins locate.
    let mut job = pinned(&[6.0]);
    job.setups[1].places[0].orientation = crate::setup::frame::Orientation {
        z: crate::setup::frame::Axis::NegZ,
        x: crate::setup::frame::Axis::NegX,
    };
    job.validate().unwrap();
    // Two places.
    let mut job = pinned(&[6.0]);
    let mut second = job.setups[1].places[0].clone();
    second.position = [500.0, 0.0, 0.0];
    job.setups[1].places.push(second.clone());
    job.setups[0].places.push(LayoutPlace {
        orientation: Default::default(),
        ..second
    });
    refused(&job, "one block at one place");
    // Its holes not bored, as a file written by hand may leave out.
    let mut job = pinned(&[6.0]);
    job.setups[0].operations.remove(0);
    refused(&job, "has no operation boring its pin holes");
    // A pin no pin can be.
    let mut job = pinned(&[6.0]);
    job.setups[1].locate = Locate::Pins(Pins {
        pin: 0.0,
        ..Pins::default()
    });
    let err = job.validate().unwrap_err();
    assert_eq!(
        err.to_string(),
        "setup 'bottom' locate.pin must be from 1 to 50 mm, got 0"
    );
}

/// The turns pins locate: end over end about X or Y, and no other.
#[test]
fn a_block_turns_over_about_x_or_y() {
    use crate::setup::frame::{Axis, Orientation};
    let up = Orientation::default();
    let o = |z, x| Orientation { z, x };
    assert_eq!(
        turn_about(up, o(Axis::NegZ, Axis::PosX)),
        Some(TurnAbout::X)
    );
    assert_eq!(
        turn_about(up, o(Axis::NegZ, Axis::NegX)),
        Some(TurnAbout::Y)
    );
    assert_eq!(turn_about(up, o(Axis::NegZ, Axis::PosY)), None);
    assert_eq!(turn_about(up, o(Axis::PosZ, Axis::PosX)), None);
    assert_eq!(turn_about(up, o(Axis::PosX, Axis::PosY)), None);
    // From a block already turned: back again.
    let turned = o(Axis::NegZ, Axis::PosX);
    assert_eq!(turn_about(turned, up), Some(TurnAbout::X));
}

/// What a tool needs to bore a pin hole: a flat or bull-nose end mill,
/// narrower than the hole and wider than half of it.
#[test]
fn a_pin_hole_is_bored_by_an_end_mill_between_half_its_width_and_its_width() {
    let tool = |kind: &str, d: f64| -> ToolSpec {
        toml::from_str(&format!("kind = \"{kind}\"\ndiameter = {d:?}")).unwrap()
    };
    assert_eq!(cannot_bore(&tool("flat", 6.0), 6.1), None);
    assert_eq!(cannot_bore(&tool("flat", 6.35), 6.45), None);
    assert_eq!(cannot_bore(&tool("bullnose", 4.0), 6.1), None);
    assert!(cannot_bore(&tool("flat", 6.1), 6.1).is_some());
    assert!(cannot_bore(&tool("flat", 3.05), 6.1).is_some());
    assert!(cannot_bore(&tool("ball", 5.0), 6.1).is_some());
    assert!(cannot_bore(&tool("drill", 6.1), 6.1).is_some());
}

/// Each setup says what it has to do with the pins, for what the operator
/// is told: the first bores the holes the second is set on; the work
/// offsets of the two are read from the NC program that writes both.
#[test]
fn each_setup_says_what_it_has_to_do_with_the_pins() {
    let mut job = pinned(&[6.0]);
    assert_eq!(
        job.pin_role(0),
        Some(PinRole::Bores {
            located: "bottom".into()
        })
    );
    assert_eq!(job.pin_role(1), Some(PinRole::On { from: "top".into() }));
    assert_eq!(job.pinned_offsets(1, None), Some((54, 54)));
    assert_eq!(job.pinned_offsets(0, None), None);
    job.outputs[0].setups[1].wcs = 55;
    assert_eq!(job.pinned_offsets(1, Some("router")), Some((55, 54)));
    assert_eq!(job.pinned_offsets(1, Some("another")), None);
    // Located by the edges, neither has anything to do with pins.
    job.setups[1].locate = Locate::Edges;
    assert_eq!(job.pin_role(1), None);
    assert_eq!(job.pin_role(0), None);
}
