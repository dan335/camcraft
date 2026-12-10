//! Format 3 read as format 4 (decision 0091): each case the step from
//! models, stocks and setups to models, layouts and setups has to decide,
//! and each it refuses.

use glam::DVec3;

use super::migrate::migrate;
use super::*;
use crate::setup::frame::{Axis, Orientation};

/// The job format-3 text `text` says, read as format 4, and what reading it
/// so noted.
fn migrated(text: &str) -> (Job, Vec<String>) {
    let mut file: toml::Table = toml::from_str(text).unwrap();
    let mut notes = Vec::new();
    assert_eq!(migrate(&mut file, &mut notes).unwrap(), Some(3));
    let job: Job = toml::Value::Table(file).try_into().unwrap();
    (job, notes)
}

/// Why format-3 text `text` cannot be read as format 4.
fn refused(text: &str) -> String {
    let mut file: toml::Table = toml::from_str(text).unwrap();
    migrate(&mut file, &mut Vec::new()).unwrap_err().to_string()
}

/// Format 3's head, a tool and models `a`, `b` and `c`; `more` after them.
fn v3(more: &str) -> String {
    format!(
        r#"
version = 3

[tools.t]
kind = "flat"
diameter = 6.0

[[model]]
name = "a"
path = "a.step"

[[model]]
name = "b"
path = "b.step"

[[model]]
name = "c"
path = "c.step"
{more}"#
    )
}

const OP: &str = "\n[[setup.operation]]\nname = \"o\"\nstrategy = \"parallel\"\ntool = \"t\"\n";

/// A sheet's parts are its layout's, each saying its sheet, with its
/// copies, its turns (the part's grain, as `rotation` was) and their
/// formulas; the sheet lists none. The model's transform is the part's.
#[test]
fn a_sheets_part_says_its_sheet() {
    let text = v3(&format!(
        r#"
[[stock]]
name = "sheet"
kind = "arranged"
size = [1000.0, 500.0, 18.0]
parts = [{{ model = "a", copies = 3, rotation = "half-turn" }}, {{ model = "b" }}]
expressions = {{ "parts.0.copies" = "1 + 2", "parts.1.rotation.step" = "45" }}

[[setup]]
name = "top"
models = ["a", "b"]
stocks = ["sheet"]
{OP}"#
    ))
    .replace(
        "path = \"b.step\"\n",
        "path = \"b.step\"\ntransform = { rotation = [90.0, 0.0, 0.0] }\n",
    );
    let (j, notes) = migrated(&text);
    assert!(notes.is_empty(), "{notes:?}");
    j.validate().unwrap();
    assert_eq!(j.layouts.len(), 1);
    let l = &j.layouts[0];
    assert_eq!(l.name, "sheet");
    assert_eq!(
        l.parts[0],
        LayoutPart {
            copies: 3,
            turns: Some(Rotation::HalfTurn),
            expressions: [("copies".to_string(), "1 + 2".to_string())].into(),
            ..LayoutPart::on_sheet("a", "sheet")
        }
    );
    assert_eq!(l.parts[1].sheet.as_deref(), Some("sheet"));
    assert_eq!(l.parts[1].transform.rotation, [90.0, 0.0, 0.0]);
    assert_eq!(l.parts[1].expressions["turns.step"], "45");
    assert!(l.stocks[0].expressions.is_empty());
    let StockSpec::Arranged(_) = &l.stocks[0].spec else {
        panic!("not a sheet")
    };
    let s = &j.setups[0];
    assert_eq!(s.places, [LayoutPlace::of("sheet")]);
    assert!(s.models.is_empty(), "the layout's parts, in its order");
    // Written in format 4, it has no `parts` and the models no transform.
    let written = toml::to_string(&j).unwrap();
    assert!(!written.contains("parts ="), "{written}");
    assert!(written.contains("sheet = \"sheet\""), "{written}");
}

/// A block around no models named was around each setup's own; shared along
/// `starts_from`, it is one block, and names the models of the setup that
/// starts from fresh blocks, where that is not every part of the layout.
#[test]
fn a_shared_block_around_no_models_names_the_first_setups() {
    let text = v3(&format!(
        r#"
[[stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 1.0]

[[setup]]
name = "top"
models = ["a"]
stocks = ["block"]
{OP}
[[setup]]
name = "bottom"
models = ["a", "c"]
stocks = ["block"]
starts_from = "top"
{OP}"#
    ));
    let (j, _) = migrated(&text);
    j.validate().unwrap();
    assert_eq!(j.layouts.len(), 1, "one block, so one layout");
    let l = &j.layouts[0];
    assert!(l.models().eq(["a", "c"]));
    assert_eq!(l.stocks[0].spec.models(), ["a"], "the top's");
    assert_eq!(j.setups[0].models, ["a"]);
    assert!(j.setups[1].models.is_empty(), "every part: a and c");
    assert_eq!(j.setups[1].starts_from.as_deref(), Some("top"));

    // Where the first setup's are every part, the block names none.
    let (j, _) = migrated(&text.replace("models = [\"a\", \"c\"]", "models = [\"a\"]"));
    assert!(j.layouts[0].stocks[0].spec.models().is_empty());
    // Two setups starting from fresh blocks of one stock, each around its
    // own models, are two blocks, so two layouts.
    let (j, _) = migrated(&text.replace("starts_from = \"top\"\n", ""));
    assert_eq!(j.layouts.len(), 2);
    assert_eq!(j.layouts[0].name, "block");
    assert_eq!(j.layouts[1].name, "bottom");
    assert!(j.layouts[1].models().eq(["a", "c"]));
    j.validate().unwrap();
}

/// A model that is a fixture stands where its transform put it on the bed of
/// the setup turned the way up it was: its transform as it was, the default
/// way up; otherwise turned with the setup, to a millionth of a millimetre.
#[test]
fn a_model_fixture_stands_where_it_stood_on_the_bed() {
    let fixture = "\n[[setup.fixture]]\nname = \"vise\"\nshape = \"model\"\nmodel = \"c\"\n";
    let text = |orientation: &str| {
        v3(&format!(
            r#"
[[stock]]
name = "block"
kind = "around-models"

[[setup]]
name = "top"
models = ["a"]
stocks = ["block"]
{orientation}{fixture}{OP}"#
        ))
        .replace(
            "path = \"c.step\"\n",
            "path = \"c.step\"\ntransform = { position = [-40.0, 5.0, 2.5], rotation = [10.0, \
             -35.0, 120.0], scale = [1.0, 2.0, 0.5] }\n",
        )
    };
    let model = Transform {
        position: [-40.0, 5.0, 2.5],
        rotation: [10.0, -35.0, 120.0],
        scale: [1.0, 2.0, 0.5],
    };
    let shape = |j: &Job| match &j.setups[0].fixtures[0].shape {
        FixtureShape::Model { model, transform } => {
            assert_eq!(model, "c");
            transform.clone()
        }
        other => panic!("{other:?}"),
    };
    let (j, _) = migrated(&text(""));
    j.validate().unwrap();
    assert_eq!(shape(&j), model, "the default way up: as it was");
    assert!(!j.layouts[0].holds("c"), "a fixture is not a part");

    let points = [
        DVec3::ZERO,
        DVec3::new(10.0, -3.0, 7.0),
        DVec3::new(-2.5, 8.0, -1.0),
    ];
    let mut turned = 0;
    for z in Axis::ALL {
        for x in Axis::ALL {
            let o = Orientation { z, x };
            if o.check().is_err() || o == Orientation::default() {
                continue;
            }
            let (z_word, x_word) = (axis_word(z), axis_word(x));
            let (j, _) = migrated(&text(&format!(
                "orientation = {{ z = \"{z_word}\", x = \"{x_word}\" }}\n"
            )));
            j.validate().unwrap();
            assert_eq!(j.setups[0].places[0].orientation, o);
            let on_bed = shape(&j).matrix();
            for p in points {
                let was = o.apply(model.matrix().transform_point3(p));
                let now = on_bed.transform_point3(p);
                assert!(
                    was.distance(now) < 1e-6,
                    "{o:?}: {p} stood at {was}, now {now}"
                );
            }
            turned += 1;
        }
    }
    assert_eq!(turned, 23, "every way up but the default");
}

/// How the file writes axis `a`.
fn axis_word(a: Axis) -> &'static str {
    match a {
        Axis::PosX => "+x",
        Axis::NegX => "-x",
        Axis::PosY => "+y",
        Axis::NegY => "-y",
        Axis::PosZ => "+z",
        Axis::NegZ => "-z",
    }
}

/// A model in no setup, stock or fixture is a shape alone: where it was put
/// is dropped, and reading the file says so. One that stood nowhere but its
/// own zero says nothing.
#[test]
fn a_model_used_nowhere_loses_its_transform_with_a_note() {
    let text = v3(&format!(
        r#"
[[stock]]
name = "block"
kind = "around-models"

[[setup]]
name = "top"
models = ["a"]
stocks = ["block"]
{OP}"#
    ))
    .replace(
        "path = \"c.step\"\n",
        "path = \"c.step\"\ntransform = { position = [5.0, 0.0, 0.0] }\nexpressions = { \
         \"transform.position.0\" = \"2 + 3\" }\n",
    );
    let (j, notes) = migrated(&text);
    j.validate().unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].contains("model 'c'") && notes[0].contains("dropped"),
        "{notes:?}"
    );
    assert!(j.models[2].expressions.is_empty());
    assert!(j.layouts.iter().all(|l| !l.holds("c")));
    assert!(!toml::to_string(&j).unwrap().contains("transform"));
}

/// A layout is named after its one stock where that name is free, else
/// after the first setup that cuts it, numbered where that is taken; a
/// stock no setup uses is a layout of its own, with the models it names.
#[test]
fn layouts_are_named_after_their_stock_or_first_setup() {
    let text = v3(&format!(
        r#"
[[stock]]
name = "block"
kind = "around-models"

[[stock]]
name = "plank"
kind = "around-models"
models = ["b"]

[[stock]]
name = "spare"
kind = "around-models"
models = ["c"]

[[setup]]
name = "spare"
models = ["a", "b"]
stocks = ["block", "plank"]
{OP}"#
    ));
    let (j, _) = migrated(&text);
    j.validate().unwrap();
    let names: Vec<&str> = j.layouts.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["spare", "spare 2"]);
    assert!(j.layouts[0].models().eq(["a", "b"]));
    assert_eq!(j.layouts[0].stocks.len(), 2);
    assert_eq!(j.layouts[0].stocks[1].spec.models(), ["b"]);
    assert!(j.layouts[1].models().eq(["c"]), "the models it names");
    assert_eq!(j.layouts[1].stocks[0].name, "spare");
    assert_eq!(j.setups[0].places[0].layout, "spare");
}

/// The way up moves to the setup's place, and the models a setup machines
/// are written where they are not every part of its layout in its order.
#[test]
fn a_setups_way_up_and_models_go_where_they_now_belong() {
    let text = v3(&format!(
        r#"
[[stock]]
name = "block"
kind = "around-models"
models = ["a", "b"]

[[setup]]
name = "top"
models = ["b", "a"]
stocks = ["block"]
{OP}
[[setup]]
name = "bottom"
models = ["a"]
stocks = ["block"]
starts_from = "top"
orientation = {{ z = "-z", x = "+x" }}
{OP}"#
    ));
    let (j, _) = migrated(&text);
    j.validate().unwrap();
    let l = &j.layouts[0];
    assert!(l.models().eq(["b", "a"]), "the first setup's order");
    assert!(j.setups[0].models.is_empty());
    assert_eq!(j.setups[1].models, ["a"]);
    assert_eq!(
        j.setups[1].places[0].orientation,
        Orientation::default().flipped()
    );
    assert_eq!(j.setups[0].places[0].orientation, Orientation::default());
}

/// What cannot be read faithfully is refused, saying what to change: a
/// setup naming a stock the job does not have, and a model laid by two
/// sheets of the same blocks.
#[test]
fn what_has_no_faithful_reading_is_refused() {
    let unknown = v3(&format!(
        "\n[[setup]]\nname = \"top\"\nmodels = [\"a\"]\nstocks = [\"nowhere\"]\n{OP}"
    ));
    let e = refused(&unknown);
    assert!(
        e.contains("stock 'nowhere'") && e.contains("add the stock"),
        "{e}"
    );

    let two = v3(&format!(
        r#"
[[stock]]
name = "one"
kind = "arranged"
size = [500.0, 500.0, 18.0]
parts = [{{ model = "a" }}]

[[stock]]
name = "two"
kind = "arranged"
size = [500.0, 500.0, 18.0]
parts = [{{ model = "a" }}]

[[setup]]
name = "top"
models = ["a"]
stocks = ["one", "two"]
{OP}"#
    ));
    let e = refused(&two);
    assert!(e.contains("'a'"), "{e}");
}
