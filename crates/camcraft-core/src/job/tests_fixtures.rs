//! A setup's fixtures: the key read and written, each refusal, and a
//! fixture's model followed through a rename and a removal.

use super::*;

/// A job machining the part from a block, its setup given `fixtures`, the
/// TOML of its `[[setup.fixture]]` tables; a vise and a jig beside the part
/// as models of the job.
fn job_with(fixtures: &str) -> Job {
    read(fixtures).unwrap_or_else(|e| panic!("{e}\n{fixtures}"))
}

/// Fixture `i` of `j`'s setup.
fn fixture(j: &mut Job, i: usize) -> &mut FixtureDef {
    &mut j.setups[0].fixtures[i]
}

/// [`job_with`], as the file is read: refused where the format refuses it.
fn read(fixtures: &str) -> Result<Job, toml::de::Error> {
    let text = format!(
        r#"
version = 4

[tools.t]
kind = "flat"
diameter = 6.0

[[model]]
name = "part"
path = "part.step"

[[model]]
name = "vise"
path = "vise.step"

[[model]]
name = "jig"
box = [10.0, 10.0, 10.0]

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
{fixtures}
[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "t"
"#
    );
    toml::from_str(&text)
}

/// A clamp, a screw and the vise, as the job file says them.
const THREE: &str = r#"
[[setup.fixture]]
name = "left clamp"
shape = "box"
size = [40.0, 25.0]
angle = 30.0
x = { from = "min", offset = -10.0 }
y = { from = "at", coordinate = 30.0 }
top = { ref = "stock-top", offset = 18.0 }

[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 12.0
x = { from = "max", offset = 15.0 }
y = { from = "center" }
top = { ref = "absolute", offset = 4.0 }
clearance = 2.0

[[setup.fixture]]
name = "vise"
shape = "model"
model = "vise"
clearance = 0.0
"#;

/// Each shape is read as written, a clearance left out is 5 mm, an angle
/// left out none; the job is valid, and a fixture's model is one the setup
/// needs loaded.
#[test]
fn fixtures_are_read_as_written() {
    let j = job_with(THREE);
    j.validate().unwrap();
    let f = &j.setups[0].fixtures;
    assert_eq!(f.len(), 3);
    assert_eq!(f[0].name, "left clamp");
    assert_eq!(f[0].clearance, FIXTURE_CLEARANCE);
    assert_eq!(FIXTURE_CLEARANCE, 5.0);
    assert_eq!(
        f[0].shape,
        FixtureShape::Box {
            size: [40.0, 25.0],
            angle: 30.0,
            x: FixturePlace::Min { offset: -10.0 },
            y: FixturePlace::At { coordinate: 30.0 },
            top: Height {
                reference: HeightRef::StockTop,
                offset: 18.0,
            },
        }
    );
    assert_eq!(
        f[1].shape,
        FixtureShape::Cylinder {
            diameter: 12.0,
            x: FixturePlace::Max { offset: 15.0 },
            y: FixturePlace::Center {},
            top: Height {
                reference: HeightRef::Absolute,
                offset: 4.0,
            },
        }
    );
    assert_eq!(f[1].clearance, 2.0);
    assert_eq!(f[2].model(), Some("vise"));
    assert_eq!(f[2].clearance, 0.0);
    assert_eq!(f[0].model(), None);
    let loaded: Vec<&str> = j.models_for(0).iter().map(|m| m.name.as_str()).collect();
    assert_eq!(loaded, ["part", "vise"]);

    let plain = job_with("");
    assert!(plain.setups[0].fixtures.is_empty());
    assert_eq!(plain.setups[0].fixtures, Setup::new("x").fixtures);
}

/// Written out, a setup with fixtures reads back as itself, each default
/// left out; a setup without writes no key for them at all.
#[test]
fn fixtures_round_trip_and_are_written_only_when_set() {
    let j = job_with(THREE);
    let text = toml::to_string(&j).unwrap();
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), j, "{text}");
    assert_eq!(text.matches("[[setup.fixture]]").count(), 3, "{text}");
    // Left at its default, a clearance is not written, nor is an angle.
    assert_eq!(text.matches("clearance = ").count(), 2, "{text}");
    let mut straight = j.clone();
    let FixtureShape::Box { angle, .. } = &mut straight.setups[0].fixtures[0].shape else {
        panic!("a box");
    };
    *angle = 0.0;
    let text = toml::to_string(&straight).unwrap();
    // The operation's own angle aside.
    let (fixtures, _) = text.split_once("[[setup.operation]]").unwrap();
    assert!(!fixtures.contains("angle"), "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), straight);

    let plain = job_with("");
    let text = toml::to_string(&plain).unwrap();
    assert!(!text.contains("fixture"), "{text}");
}

/// A key a fixture does not have, or a shape there is not, is refused as
/// the file is read, naming it.
#[test]
fn a_fixture_the_format_does_not_have_is_not_read() {
    let err = read(
        "[[setup.fixture]]\nname = \"f\"\nshape = \"model\"\nmodel = \"vise\"\nheight = 3.0\n",
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("unknown field `height`"), "{err}");
    let err = read("[[setup.fixture]]\nname = \"f\"\nshape = \"wedge\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("unknown variant `wedge`"), "{err}");
    // A box or a cylinder says where it stands and how high: no default.
    let err = read(
        "[[setup.fixture]]\nname = \"f\"\nshape = \"cylinder\"\ndiameter = 6.0\n\
         x = { from = \"center\" }\ny = { from = \"center\" }\n",
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("missing field `top`"), "{err}");
}

/// Each way a fixture can be wrong is refused on its own terms, saying what
/// to do about it.
#[test]
fn a_fixture_that_cannot_be_is_refused() {
    let refused = |change: &dyn Fn(&mut Job)| {
        let mut j = job_with(THREE);
        change(&mut j);
        let err = j.validate().unwrap_err();
        // The setup alone says the same (by its words: NaN is no NaN).
        assert_eq!(j.check_setup(0).unwrap_err().to_string(), err.to_string());
        err
    };

    let err = refused(&|j| fixture(j, 1).name = " ".into());
    assert_eq!(
        err,
        JobError::FixtureNoName {
            setup: "top".into()
        }
    );
    assert_eq!(
        err.to_string(),
        "a fixture of setup 'top' has no name: give it one, so that what is said of it can say \
         which fixture it means"
    );

    let err = refused(&|j| fixture(j, 1).name = "left clamp".into());
    assert_eq!(
        err.to_string(),
        "setup 'top' has two fixtures called 'left clamp': give each a name of its own"
    );

    // Sizes above zero, numbers everywhere, a clearance at least zero.
    type Change<'a> = (&'a str, &'a dyn Fn(&mut Job));
    let numbers: [Change<'_>; 8] = [
        (
            "setup 'top' fixture 'left clamp'.size must be finite and greater than zero, got 0",
            &|j| {
                if let FixtureShape::Box { size, .. } = &mut fixture(j, 0).shape {
                    size[1] = 0.0;
                }
            },
        ),
        (
            "setup 'top' fixture 'left clamp'.angle must be finite, got NaN",
            &|j| {
                if let FixtureShape::Box { angle, .. } = &mut fixture(j, 0).shape {
                    *angle = f64::NAN;
                }
            },
        ),
        (
            "setup 'top' fixture 'left clamp'.y must be finite, got inf",
            &|j| {
                if let FixtureShape::Box { y, .. } = &mut fixture(j, 0).shape {
                    *y = FixturePlace::At {
                        coordinate: f64::INFINITY,
                    };
                }
            },
        ),
        (
            "setup 'top' fixture 'left clamp'.top.offset must be finite, got NaN",
            &|j| {
                if let FixtureShape::Box { top, .. } = &mut fixture(j, 0).shape {
                    top.offset = f64::NAN;
                }
            },
        ),
        (
            "setup 'top' fixture 'screw'.diameter must be finite and greater than zero, got -12",
            &|j| {
                if let FixtureShape::Cylinder { diameter, .. } = &mut fixture(j, 1).shape {
                    *diameter = -12.0;
                }
            },
        ),
        (
            "setup 'top' fixture 'screw'.x must be finite, got NaN",
            &|j| {
                if let FixtureShape::Cylinder { x, .. } = &mut fixture(j, 1).shape {
                    *x = FixturePlace::Min { offset: f64::NAN };
                }
            },
        ),
        (
            "setup 'top' fixture 'screw'.clearance must be finite and at least zero, got -1",
            &|j| fixture(j, 1).clearance = -1.0,
        ),
        (
            "setup 'top' fixture 'vise'.clearance must be finite and at least zero, got inf",
            &|j| fixture(j, 2).clearance = f64::INFINITY,
        ),
    ];
    for (said, change) in numbers {
        let err = refused(change);
        assert!(matches!(err, JobError::BadValue { .. }), "{err:?}");
        assert_eq!(err.to_string(), said);
    }

    let err = refused(&|j| {
        if let FixtureShape::Cylinder { top, .. } = &mut fixture(j, 1).shape {
            top.reference = HeightRef::Selection;
        }
    });
    assert_eq!(
        err.to_string(),
        "fixture 'screw' of setup 'top' stands as high as the selection, which only an \
         operation has: measure its top from the stock or the models, or give it as a height \
         from the work zero (absolute)"
    );

    // The model: one of the job's, standing where a real transform of its
    // own puts it.
    let err = refused(&|j| {
        fixture(j, 2).shape = FixtureShape::Model {
            model: "x".into(),
            transform: Transform::default(),
        }
    });
    assert_eq!(
        err.to_string(),
        "fixture 'vise' of setup 'top' uses model 'x', which is not in the job"
    );
    let err = refused(&|j| {
        if let FixtureShape::Model { transform, .. } = &mut fixture(j, 2).shape {
            transform.scale = [1.0, 0.0, 1.0];
        }
    });
    assert!(
        matches!(&err, JobError::BadValue { field, .. } if field == "setup 'top' fixture 'vise'.transform.scale"),
        "{err:?}"
    );
    // It stands at its own transform, apart from any part of the same
    // model: a part's model, one a block is around, one a sheet lays, may
    // each be a fixture too, as a part cut before may hold the next.
    for model in ["part", "jig"] {
        let mut j = job_with(THREE);
        j.layouts[0]
            .parts
            .push(LayoutPart::on_sheet("jig", "sheet"));
        j.layouts[0].stocks.push(StockDef {
            name: "sheet".into(),
            material: None,
            expressions: Default::default(),
            spec: StockSpec::Arranged(Arranged::new([400.0, 300.0, 18.0])),
        });
        j.layouts[0].stocks[0].spec = StockSpec::AroundModels {
            models: vec!["part".into()],
            margin: [2.0; 3],
            below: 0.0,
        };
        fixture(&mut j, 2).shape = FixtureShape::Model {
            model: model.into(),
            transform: Transform {
                position: [-60.0, 0.0, 0.0],
                ..Transform::default()
            },
        };
        j.validate().unwrap();
    }
}

/// A model fixture's transform is read and written as a part's is, and left
/// out where it is none.
#[test]
fn a_model_fixtures_transform_reads_back() {
    let text = THREE.replace(
        "model = \"vise\"\n",
        "model = \"vise\"\ntransform = { position = [-40.0, 0.0, 0.0], rotation = [0.0, 0.0, 90.0] }\n",
    );
    let j = job_with(&text);
    j.validate().unwrap();
    assert_eq!(
        j.setups[0].fixtures[2].shape,
        FixtureShape::Model {
            model: "vise".into(),
            transform: Transform {
                position: [-40.0, 0.0, 0.0],
                rotation: [0.0, 0.0, 90.0],
                ..Transform::default()
            }
        }
    );
    let written = toml::to_string(&j).unwrap();
    assert!(
        written.contains("[setup.fixture.transform]") || written.contains("transform = {"),
        "{written}"
    );
    assert_eq!(toml::from_str::<Job>(&written).unwrap(), j);
    let plain = toml::to_string(&job_with(THREE)).unwrap();
    assert!(!plain.contains("transform"), "{plain}");
}

/// A fixture's model renamed is renamed in the fixture; removed, the
/// fixture goes with it, and the caller is told which, so it can say so.
/// Every other fixture stays as it was, and the job stays valid.
#[test]
fn a_fixture_follows_its_model() {
    let mut j = job_with(THREE);
    let mut second = j.setups[0].clone();
    second.name = "again".into();
    second.fixtures.truncate(1);
    second.fixtures.push(FixtureDef {
        name: "jig".into(),
        shape: FixtureShape::Model {
            model: "vise".into(),
            transform: Transform::default(),
        },
        clearance: FIXTURE_CLEARANCE,
    });
    j.setups.push(second);
    j.validate().unwrap();
    assert_eq!(
        j.model_users("vise"),
        [
            "fixture 'vise' of setup 'top'",
            "fixture 'jig' of setup 'again'"
        ]
    );

    j.models[1].name = "holder".into();
    j.rename_model_refs("vise", "holder");
    assert_eq!(j.setups[0].fixtures[2].model(), Some("holder"));
    assert_eq!(j.setups[1].fixtures[1].model(), Some("holder"));
    assert!(j.model_users("vise").is_empty());
    j.validate().unwrap();

    let out = j.remove_model("holder").unwrap();
    assert_eq!(
        out.fixtures,
        [
            ("top".to_string(), "vise".to_string()),
            ("again".to_string(), "jig".to_string())
        ]
    );
    assert!(out.setups.is_empty(), "no setup machined it: {out:?}");
    assert!(out.layouts.is_empty());
    let left = |s: &Setup| {
        s.fixtures
            .iter()
            .map(|f| f.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(left(&j.setups[0]), ["left clamp", "screw"]);
    assert_eq!(left(&j.setups[1]), ["left clamp"]);
    assert!(j.model_users("holder").is_empty());
    j.validate().unwrap();

    // A model no fixture is: nothing said of fixtures.
    assert!(j.remove_model("jig").unwrap().fixtures.is_empty());
}
