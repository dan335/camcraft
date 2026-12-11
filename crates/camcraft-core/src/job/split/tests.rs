use super::*;
use crate::job::StockSpec;

/// A job of one file of three bodies, `house`, a part on a sheet that a box
/// is also around, machined by one setup whose operation picks faces 2 and 9
/// of it, one in a surface group.
const HOUSE: &str = r#"
version = 5
tolerance = 0.05

[tools.flat6]
kind = "flat"
diameter = 6.0
number = 1

[[model]]
name = "house"
path = "house.step"

[[model]]
name = "other"
path = "other.step"

[[layout]]
name = "sheet"

[[layout.part]]
model = "house"
sheet = "sheet"
copies = 2
transform = { rotation = [90.0, 0.0, 0.0] }

[[layout.part]]
model = "other"

[[layout.stock]]
name = "sheet"
kind = "arranged"
size = [2440.0, 1220.0, 18.0]

[[layout.stock]]
name = "block"
kind = "around-models"
models = ["other", "house"]

[[setup]]
name = "top"
models = ["house", "other"]

[[setup.place]]
layout = "sheet"

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "flat6"
passes = { stepover = 1.0, feed = 1000.0 }
linking = { retract_feed = 1000.0, plunge_feed = 300.0 }
selection = { faces = [{ model = "house", index = 2, at = [1.0, 2.0, 3.0] }] }
"#;

fn house() -> Job {
    let mut j: Job = toml::from_str(HOUSE).unwrap();
    j.setups[0].operations[0]
        .surfaces
        .groups
        .push(crate::job::SurfaceGroup {
            action: crate::job::SurfaceAction::Avoid,
            radial: 0.0,
            axial: 0.0,
            faces: vec![FeatureRef {
                model: "house".into(),
                index: 9,
                at: [4.0, 5.0, 6.0],
            }],
        });
    j
}

/// Bodies of 4, 3 and 5 faces: faces 0 to 3, 4 to 6 and 7 to 11.
fn parts() -> Vec<Part> {
    [("wall", 0..4), ("roof", 4..7), ("floor", 7..12)]
        .into_iter()
        .zip(1..)
        .map(|((name, faces), body)| Part {
            name: name.into(),
            body,
            faces,
        })
        .collect()
}

/// Split, the whole is its parts wherever the job named it, each of the
/// same file and placed as it was; a face picked on it is on the part that
/// holds it, by its number there, at the same point.
#[test]
fn a_split_model_is_its_parts_everywhere() {
    let mut j = house();
    j.split_model("house", &parts()).unwrap();
    j.validate().unwrap();
    let names: Vec<&str> = j.models.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["wall", "roof", "floor", "other"]);
    for (m, body) in j.models.iter().zip(1..=3) {
        assert_eq!(m.body, Some(body));
        assert_eq!(m.path, "house.step");
    }
    for p in &j.layouts[0].parts[..3] {
        assert_eq!(p.transform.rotation, [90.0, 0.0, 0.0]);
    }
    assert_eq!(j.setups[0].models, ["wall", "roof", "floor", "other"]);
    assert!(matches!(
        j.layouts[0].stocks[0].spec,
        StockSpec::Arranged(_)
    ));
    let laid: Vec<(&str, u32)> = j.layouts[0]
        .sheet_parts("sheet")
        .map(|p| (p.model.as_str(), p.copies))
        .collect();
    assert_eq!(laid, [("wall", 2), ("roof", 2), ("floor", 2)]);
    assert_eq!(
        j.layouts[0].stocks[1].spec.models(),
        ["other", "wall", "roof", "floor"]
    );
    let op = &j.setups[0].operations[0];
    assert_eq!(
        op.selection.faces,
        [FeatureRef {
            model: "wall".into(),
            index: 2,
            at: [1.0, 2.0, 3.0]
        }]
    );
    assert_eq!(
        op.surfaces.groups[0].faces,
        [FeatureRef {
            model: "floor".into(),
            index: 2,
            at: [4.0, 5.0, 6.0]
        }]
    );
}

/// What a split cannot carry is refused, saying why, and nothing changes: an
/// edge or a point picked on it, a fixture that is it, a face its parts do
/// not hold, a part's name taken, a model already a part, or one body.
#[test]
fn what_a_split_cannot_carry_is_refused() {
    let refused = |change: &dyn Fn(&mut Job), parts: &[Part], says: &str| {
        let mut j = house();
        change(&mut j);
        let before = j.clone();
        let why = j.split_model("house", parts).unwrap_err();
        assert!(why.contains(says), "{why}");
        assert_eq!(j, before, "{why}");
    };
    let edge = FeatureRef {
        model: "house".into(),
        index: 0,
        at: [0.0; 3],
    };
    refused(
        &|j| j.setups[0].operations[0].selection.edges.push(edge.clone()),
        &parts(),
        "kept to edges picked on it",
    );
    refused(
        &|j| {
            j.setups[0].origin = Origin::Point {
                point: crate::job::PointRef {
                    model: "house".into(),
                    snap: crate::job::Snap::Vertex,
                    index: 0,
                    at: [0.0; 3],
                },
                offset: [0.0; 3],
            };
        },
        &parts(),
        "work zero at a point picked on it",
    );
    refused(
        &|j| j.setups[0].operations[0].selection.faces[0].index = 12,
        &parts(),
        "picks face 12 of it, which none of its parts holds",
    );
    let mut taken = parts();
    taken[1].name = "other".into();
    refused(&|_| {}, &taken, "the name 'other' is taken");
    refused(&|_| {}, &parts()[..1], "its file holds one body");
    refused(
        &|j| j.models[0].body = Some(1),
        &parts(),
        "one part of its file already",
    );
}

/// A part on a box or an STL is refused by the job, as is body 0.
#[test]
fn a_body_of_a_box_an_stl_or_nought_is_refused() {
    let refused = |change: &dyn Fn(&mut ModelDef), says: &str| {
        let mut j = house();
        change(&mut j.models[1]);
        let why = j.validate().unwrap_err().to_string();
        assert!(why.contains(says), "{why}");
    };
    refused(
        &|m| {
            m.path.clear();
            m.box_size = Some([1.0; 3]);
            m.body = Some(1);
        },
        "is a box, which has no bodies",
    );
    refused(
        &|m| {
            m.path = "other.STL".into();
            m.units = Some(crate::job::LengthUnit::Mm);
            m.body = Some(2);
        },
        "is an STL file, which has no bodies",
    );
    refused(&|m| m.body = Some(0), "counted from 1");
    // In its file it is `body = 2`, and left out for the whole file.
    let mut j = house();
    j.models[1].body = Some(2);
    let text = toml::to_string(&j).unwrap();
    assert!(text.contains("body = 2"), "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), j);
    assert!(!toml::to_string(&house()).unwrap().contains("body ="));
}

/// A model turned and scaled as its file is read keeps its turn and scale
/// in each part it is split into: they are facts about the file, which each
/// part is read from.
#[test]
fn a_turned_model_splits_into_turned_parts() {
    let mut j = house();
    j.models[0].rotation = [90.0, 0.0, 30.0];
    j.models[0].scale = 2.0;
    j.split_model("house", &parts()).unwrap();
    j.validate().unwrap();
    for m in &j.models[..3] {
        assert_eq!(m.rotation, [90.0, 0.0, 30.0], "{}", m.name);
        assert!((m.scale - 2.0).abs() < f64::EPSILON, "{}", m.name);
    }
    assert!(j.models[3].as_drawn(), "the other model is as it was");
}
