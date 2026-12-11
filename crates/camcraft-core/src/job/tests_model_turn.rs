//! A model's own rotation and scale: the keys, their checks, the matrix they
//! make and the formulas that set them (decision 0099).

use super::*;
use glam::{DAffine3, DVec3};

/// A job of one model, `part`, with `keys` added under it, laid in one
/// layout.
fn job_with(keys: &str) -> Job {
    toml::from_str(&text_with(JOB_VERSION, keys)).unwrap()
}

/// That job's text, in format `version`.
fn text_with(version: u32, keys: &str) -> String {
    format!(
        r#"
version = {version}

[[model]]
name = "part"
path = "part.step"
{keys}

[[layout]]
name = "block"

[[layout.part]]
model = "part"
"#
    )
}

/// The keys need no step of their own: a file of format 4 that has them is
/// read as this format with them as they were, and one without them reads
/// the model as drawn.
#[test]
fn a_file_of_format_4_keeps_its_models_turn() {
    for (keys, rotation, scale) in [
        (
            "rotation = [90.0, 0.0, 30.0]\nscale = 2.5",
            [90.0, 0.0, 30.0],
            2.5,
        ),
        ("", [0.0; 3], 1.0),
    ] {
        let mut file: toml::Table = toml::from_str(&text_with(4, keys)).unwrap();
        let from = super::migrate::migrate(&mut file, &mut Vec::new()).unwrap();
        assert_eq!(from, Some(4));
        let job: Job = toml::Value::Table(file).try_into().unwrap();
        assert_eq!(
            (job.models[0].rotation, job.models[0].scale),
            (rotation, scale)
        );
    }
}

fn near(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1e-12
}

/// Left out, a model is read as drawn and written without the keys; given,
/// they are read, checked and written back as they were.
#[test]
fn the_keys_are_read_and_left_out_as_drawn() {
    let plain = job_with("");
    let m = &plain.models[0];
    assert_eq!((m.rotation, m.scale), ([0.0; 3], 1.0));
    assert!(m.as_drawn());
    assert_eq!(m.matrix(), DAffine3::IDENTITY);
    let text = toml::to_string(&plain).unwrap();
    assert!(
        !text.contains("rotation") && !text.contains("scale"),
        "{text}"
    );

    let turned = job_with("rotation = [90.0, 0.0, 0.0]\nscale = 2.0");
    turned.check_common().unwrap();
    let m = &turned.models[0];
    assert_eq!((m.rotation, m.scale), ([90.0, 0.0, 0.0], 2.0));
    assert!(!m.as_drawn());
    let text = toml::to_string(&turned).unwrap();
    assert!(text.contains("scale = 2.0"), "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), turned);
}

/// A scale of nothing flattens the model and one below it mirrors it, so
/// both are refused, as an angle that is no number is, each naming the
/// model and the key.
#[test]
fn a_scale_of_nothing_a_mirror_and_no_angle_are_refused() {
    for (keys, key) in [
        ("scale = 0.0", "model 'part'.scale"),
        ("scale = -1.0", "model 'part'.scale"),
        ("rotation = [0.0, nan, 0.0]", "model 'part'.rotation"),
        ("rotation = [inf, 0.0, 0.0]", "model 'part'.rotation"),
    ] {
        let why = job_with(keys).check_common().unwrap_err().to_string();
        assert!(why.contains(key), "{keys}: {why}");
    }
}

/// The model is scaled, then turned about X, then Y, then Z, about its
/// file's origin, which stays where it is.
#[test]
fn it_turns_and_scales_about_the_files_origin() {
    let m = |keys: &str| job_with(keys).models.remove(0).matrix();
    let quarter_x = m("rotation = [90.0, 0.0, 0.0]");
    assert!(near(quarter_x.transform_point3(DVec3::Y), DVec3::Z));
    assert!(near(quarter_x.transform_point3(DVec3::ZERO), DVec3::ZERO));
    // About X, then Z: X stays X, then becomes Y; Y becomes Z, which Z
    // leaves.
    let both = m("rotation = [90.0, 0.0, 90.0]");
    assert!(near(both.transform_point3(DVec3::X), DVec3::Y));
    assert!(near(both.transform_point3(DVec3::Y), DVec3::Z));
    let scaled = m("rotation = [90.0, 0.0, 0.0]\nscale = 2.0");
    assert!(near(scaled.transform_point3(DVec3::Y), 2.0 * DVec3::Z));
    // The same turn as a layout's: a layout's transform turns a model's
    // points as the model's own does.
    let as_part = Transform {
        rotation: [90.0, 0.0, 90.0],
        ..Transform::default()
    }
    .matrix();
    assert_eq!(as_part, both);
}

/// Formulas set the turn and the scale. In a job in inches an angle is
/// still degrees and a scale still a ratio.
#[test]
fn formulas_set_the_turn_and_the_scale() {
    let mut job = job_with("expressions = { \"rotation.2\" = \"30 + 15\", scale = \"3 / 2\" }");
    job.unit = LengthUnit::Inch;
    let faults = job.work_out_expressions();
    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(
        job.models[0].rotation,
        [0.0, 0.0, 45.0],
        "degrees, not inches"
    );
    assert_eq!(job.models[0].scale, 1.5);
}
