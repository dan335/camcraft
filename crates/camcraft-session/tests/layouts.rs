//! One model, a part of two layouts that place it two ways, each held by a
//! setup of its own (decision 0091): read, loaded, laid out and run through
//! what the crate offers, each setup cuts the part where its own layout puts
//! it, and neither where the other's does.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use camcraft_core::job::Transform;
use camcraft_session::{load_models, models_of, parse_job, run_setup};
use glam::DVec3;

/// The job: the hinge jig as its file has it in layout `flat`, and turned a
/// quarter round and moved 200 mm along X in layout `turned`; a block round
/// each, and a setup holding each that faces its block.
const JOB: &str = r#"
version = 4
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
    assert!(
        loaded
            .placed
            .contains_key(&("turned".to_string(), "jig".to_string()))
    );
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
            p.frame.to_setup(want_lo).min(p.frame.to_setup(want_hi)),
            p.frame.to_setup(want_lo).max(p.frame.to_setup(want_hi)),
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
