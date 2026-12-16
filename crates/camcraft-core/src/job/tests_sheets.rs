//! Arranged sheets in a job file: their shape, their defaults, the parts of
//! their layout they lay, and what is refused.

use super::*;
use crate::arrange::{Corner, Direction};

/// A job of a layout whose sheet lays `bracket` and `side`, and a setup
/// holding it.
const SHEET: &str = r#"
version = 5
tolerance = 0.05

[tools.flat6]
kind = "flat"
diameter = 6.0
number = 1

[[model]]
name = "bracket"
path = "bracket.step"

[[model]]
name = "side"
path = "side.step"

[[model]]
name = "jig"
path = "jig.step"

[[layout]]
name = "sheet"

[[layout.part]]
model = "bracket"
sheet = "sheet"

[[layout.part]]
model = "side"
sheet = "sheet"
transform = { rotation = [90.0, 0.0, 0.0] }

[[layout.stock]]
name = "sheet"
kind = "arranged"
size = [2440.0, 1220.0, 18.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "sheet"

[[setup.operation]]
name = "cut"
strategy = "face"
tool = "flat6"
passes = { stepover = 3.0, feed = 1000.0 }
linking = { retract_feed = 1000.0, plunge_feed = 300.0 }
"#;

fn sheet_job() -> Job {
    toml::from_str(SHEET).unwrap()
}

fn sheet(j: &mut Job) -> &mut Arranged {
    let StockSpec::Arranged(a) = &mut j.layouts[0].stocks[0].spec else {
        panic!("not a sheet");
    };
    a
}

/// Part `i` of the job's layout.
fn part(j: &mut Job, i: usize) -> &mut LayoutPart {
    &mut j.layouts[0].parts[i]
}

/// Left out, a sheet's settings are its defaults: at the origin, 10 apart and
/// 10 in, by quarter turns, from the front left along X, on its bottom.
#[test]
fn a_sheet_left_out_has_its_defaults() {
    let mut j = sheet_job();
    j.validate().unwrap();
    let a = sheet(&mut j).clone();
    assert_eq!(a, Arranged::new([2440.0, 1220.0, 18.0]));
    assert_eq!(a.corner, [0.0; 3]);
    assert_eq!((a.spacing, a.border), (10.0, 10.0));
    assert_eq!(a.rotation, Rotation::QuarterTurns);
    assert_eq!(
        (a.from, a.along, a.seat),
        (Corner::FrontLeft, Direction::X, Seat::Bottom)
    );
    // Its size is not: a sheet is the size it is.
    let no_size = SHEET.replace("size = [2440.0, 1220.0, 18.0]\n", "");
    assert!(toml::from_str::<Job>(&no_size).is_err());
}

/// Every setting is written and read back the same, the corner only where it
/// is not the origin, and each way of saying the rotation.
#[test]
fn a_sheet_reads_back_as_written() {
    let mut j = sheet_job();
    let text = toml::to_string(&j).unwrap();
    assert!(!text.contains("corner"), "{text}");
    assert!(text.contains("kind = \"arranged\""), "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), j);

    for rotation in [
        Rotation::None,
        Rotation::HalfTurn,
        Rotation::QuarterTurns,
        Rotation::Step(15.0),
    ] {
        *sheet(&mut j) = Arranged {
            size: [1000.0, 500.0, 12.0],
            corner: [-5.0, 20.0, -12.0],
            spacing: 6.5,
            border: 4.0,
            rotation,
            from: Corner::BackRight,
            along: Direction::Y,
            seat: Seat::Top,
        };
        let stock = &j.layouts[0].stocks[0];
        let text = toml::to_string(stock).unwrap();
        let again: StockDef = toml::from_str(&text).unwrap();
        assert_eq!(&again, stock, "{text}");
        assert!(text.contains("from = \"back-right\""), "{text}");
        assert!(text.contains("along = \"y\""), "{text}");
        assert!(text.contains("seat = \"top\""), "{text}");
        assert!(text.contains("corner = [-5.0, 20.0, -12.0]"), "{text}");
    }
    // As a person writes them.
    for (written, rotation) in [
        ("\"none\"", Rotation::None),
        ("\"half-turn\"", Rotation::HalfTurn),
        ("\"quarter-turns\"", Rotation::QuarterTurns),
        ("{ step = 15.0 }", Rotation::Step(15.0)),
        ("{ step = 30 }", Rotation::Step(30.0)),
    ] {
        let text = SHEET.replace(
            "size = [2440.0",
            &format!("rotation = {written}\nsize = [2440.0"),
        );
        let mut read: Job = toml::from_str(&text).unwrap();
        assert_eq!(sheet(&mut read).rotation, rotation, "{written}");
    }
    for wrong in ["\"quarter\"", "{ steps = 15.0 }", "{}", "15.0"] {
        let text = SHEET.replace(
            "size = [2440.0",
            &format!("rotation = {wrong}\nsize = [2440.0"),
        );
        assert!(toml::from_str::<Job>(&text).is_err(), "{wrong}");
    }
    // A part says what a part says, and nothing else.
    let text = SHEET.replace("model = \"side\"\n", "model = \"side\"\ncount = 2\n");
    assert!(toml::from_str::<Job>(&text).is_err());
    // A sheet lists no parts: they are its layout's that name it.
    let text = SHEET.replace(
        "kind = \"arranged\"\n",
        "kind = \"arranged\"\nparts = [{ model = \"bracket\" }]\n",
    );
    assert!(toml::from_str::<Job>(&text).is_err());
}

/// A part's copies and turns read as a person writes them, and are written
/// back the same: each left out where it is as a part starts, one copy turned
/// as its sheet allows.
#[test]
fn a_parts_copies_and_turns_read_back_as_written() {
    let text = SHEET
        .replace(
            "model = \"bracket\"\nsheet = \"sheet\"\n",
            "model = \"bracket\"\nsheet = \"sheet\"\ncopies = 6\n",
        )
        .replace(
            "model = \"side\"\nsheet = \"sheet\"\n",
            "model = \"side\"\nsheet = \"sheet\"\nturns = \"half-turn\"\n",
        );
    let mut j: Job = toml::from_str(&text).unwrap();
    j.validate().unwrap();
    assert_eq!(
        j.layouts[0].parts[0],
        LayoutPart {
            copies: 6,
            ..LayoutPart::on_sheet("bracket", "sheet")
        }
    );
    assert_eq!(
        j.layouts[0].parts[1],
        LayoutPart {
            turns: Some(Rotation::HalfTurn),
            transform: Transform {
                rotation: [90.0, 0.0, 0.0],
                ..Transform::default()
            },
            ..LayoutPart::on_sheet("side", "sheet")
        }
    );
    let layout = &j.layouts[0];
    assert_eq!(layout.copies("bracket"), (6, Some("sheet")));
    assert_eq!(layout.copies("side").0, 1);
    assert_eq!(layout.copies("jig"), (0, None), "no part of it");

    let written = toml::to_string(&j.layouts[0]).unwrap();
    assert!(written.contains("copies = 6"), "{written}");
    assert!(written.contains("turns = \"half-turn\""), "{written}");
    assert!(!written.contains("copies = 1"), "{written}");
    assert_eq!(toml::from_str::<Layout>(&written).unwrap(), j.layouts[0]);
    // A step of its own, as the sheet's is written.
    part(&mut j, 1).turns = Some(Rotation::Step(30.0));
    let written = toml::to_string(&j.layouts[0]).unwrap();
    assert!(written.contains("step = 30.0"), "{written}");
    assert_eq!(toml::from_str::<Layout>(&written).unwrap(), j.layouts[0]);
    // One copy, turned as the sheet allows, is written as a part always was.
    let plain = sheet_job();
    let written = toml::to_string(&plain.layouts[0]).unwrap();
    assert!(!written.contains("copies"), "{written}");
    assert!(!written.contains("turns ="), "{written}");
}

/// A part asking for no copy, or for more than a sheet lays, is refused, and
/// says how many it may have; so are turns by a step that is not one.
#[test]
fn a_parts_copies_and_turns_are_held_to_what_a_sheet_lays() {
    let mut j = sheet_job();
    for copies in [0, MOST_COPIES + 1] {
        part(&mut j, 0).copies = copies;
        let e = j.validate().unwrap_err();
        assert_eq!(
            e,
            JobError::Copies {
                stock: "sheet".into(),
                model: "bracket".into(),
                copies
            }
        );
        assert!(
            e.to_string()
                .contains(&format!("from 1 to {MOST_COPIES} copies")),
            "{e}"
        );
    }
    for copies in [1, MOST_COPIES] {
        part(&mut j, 0).copies = copies;
        j.validate().unwrap();
    }
    for step in [0.5, 181.0, f64::NAN] {
        part(&mut j, 1).turns = Some(Rotation::Step(step));
        match j.validate().unwrap_err() {
            JobError::BadValue { field, .. } => {
                assert_eq!(field, "layout 'sheet' part 'side'.turns.step");
            }
            other => panic!("{other}"),
        }
    }
    part(&mut j, 1).turns = Some(Rotation::Step(180.0));
    j.validate().unwrap();
}

/// The work zero picked on a part of several copies is no one place, and a
/// Morph's curves picked on one are two on each copy: both are refused from
/// the job alone, before anything is run, and say what to do instead. On a
/// part of one copy, each is as it ever was.
#[test]
fn what_means_one_place_is_refused_on_a_part_of_several_copies() {
    let mut j = sheet_job();
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "bracket".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    j.validate().unwrap();
    part(&mut j, 0).copies = 3;
    let e = j.validate().unwrap_err();
    assert_eq!(
        e,
        JobError::ZeroOnCopies {
            setup: "top".into(),
            model: "bracket".into(),
            copies: 3,
            how: "stock 'sheet' lays 3 copies of".into()
        }
    );
    assert!(e.to_string().contains("pick it on the stock"), "{e}");

    let mut j = sheet_job();
    let mut morph = Operation::fresh(
        "morph",
        StrategySpec::named("morph").unwrap(),
        (Some("flat6".into()), j.tools.get("flat6"), None),
    );
    morph.selection.edges = vec![FeatureRef {
        model: "side".into(),
        index: 0,
        at: [0.0; 3],
    }];
    j.setups[0].operations.push(morph);
    j.validate().unwrap();
    part(&mut j, 1).copies = 2;
    let e = j.validate().unwrap_err();
    assert_eq!(
        e,
        JobError::MorphOnCopies {
            op: "top/morph".into(),
            model: "side".into(),
            copies: 2,
            how: "stock 'sheet' lays 2 copies of".into()
        }
    );
    assert!(
        e.to_string()
            .contains("Morph cannot yet morph across copies"),
        "{e}"
    );
    assert!(e.to_string().contains("a Morph of its own"), "{e}");
    // Turned off, it is not run, so not refused.
    j.setups[0].operations[1].enabled = false;
    j.validate().unwrap();
}

/// What the layout names follows its models: a rename, what has to let go of
/// one, and what a setup needs loaded.
#[test]
fn a_layout_names_its_models() {
    let mut j = sheet_job();
    assert!(j.layouts[0].models().eq(["bracket", "side"]));
    assert_eq!(j.model_users("side"), ["layout 'sheet'"]);
    j.rename_model_refs("side", "panel");
    assert!(j.layouts[0].models().eq(["bracket", "panel"]));
    assert_eq!(j.layouts[0].parts[1].sheet.as_deref(), Some("sheet"));
    assert!(
        j.layouts[0]
            .sheet_parts("sheet")
            .map(|p| &p.model)
            .eq(["bracket", "panel"])
    );
    // A setup needs every part of its layout, as every one decides where
    // the others stand, or stands as material: what it machines narrows
    // nothing it loads.
    let mut j = sheet_job();
    j.setups[0].models = vec!["bracket".into()];
    j.validate().unwrap();
    let wanted: Vec<&str> = j.models_for(0).iter().map(|m| m.name.as_str()).collect();
    assert_eq!(wanted, ["bracket", "side"]);
    assert_eq!(j.setups[0].machined(&j.layouts[0]), ["bracket"]);
    j.setups[0].models.clear();
    assert_eq!(j.setups[0].machined(&j.layouts[0]), ["bracket", "side"]);
}

/// Each way a sheet or its parts can be wrong is refused, naming what is
/// wrong.
#[test]
fn a_sheet_that_cannot_be_arranged_is_refused() {
    let refused = |change: &dyn Fn(&mut Job)| {
        let mut j = sheet_job();
        change(&mut j);
        j.validate().unwrap_err()
    };
    let field = |e: JobError| match e {
        JobError::BadValue { field, .. } => field,
        other => panic!("{other}"),
    };
    assert_eq!(
        field(refused(&|j| sheet(j).size[2] = 0.0)),
        "stock 'sheet'.size"
    );
    assert_eq!(
        field(refused(&|j| sheet(j).corner[0] = f64::NAN)),
        "stock 'sheet'.corner"
    );
    assert_eq!(
        field(refused(&|j| sheet(j).spacing = -1.0)),
        "stock 'sheet'.spacing"
    );
    assert_eq!(
        field(refused(&|j| sheet(j).border = -1.0)),
        "stock 'sheet'.border"
    );
    // Twice the border is the whole width, so nothing fits between.
    assert_eq!(
        field(refused(&|j| sheet(j).border = 610.0)),
        "stock 'sheet'.border"
    );
    sheet_job().validate().unwrap();
    for step in [0.5, 181.0, f64::INFINITY] {
        assert_eq!(
            field(refused(&|j| sheet(j).rotation = Rotation::Step(step))),
            "stock 'sheet'.rotation.step"
        );
    }
    for step in [1.0, 180.0] {
        let mut j = sheet_job();
        sheet(&mut j).rotation = Rotation::Step(step);
        j.validate().unwrap();
    }

    assert_eq!(
        refused(&|j| j.layouts[0]
            .parts
            .push(LayoutPart::on_sheet("ghost", "sheet"))),
        JobError::UnknownModel {
            owner: "layout 'sheet'".into(),
            model: "ghost".into()
        }
    );
    assert_eq!(
        refused(&|j| j.layouts[0].parts.push(LayoutPart::of("side"))),
        JobError::RepeatedPart {
            layout: "sheet".into(),
            model: "side".into()
        }
    );
    assert_eq!(
        refused(&|j| j.layouts[0]
            .parts
            .push(LayoutPart::on_sheet("jig", "offcut"))),
        JobError::UnknownSheet {
            layout: "sheet".into(),
            model: "jig".into(),
            sheet: "offcut".into()
        }
    );
    // Copies and turns are a sheet's to lay: off one, they would do nothing.
    for change in [
        &(|p: &mut LayoutPart| p.copies = 2) as &dyn Fn(&mut LayoutPart),
        &|p: &mut LayoutPart| p.turns = Some(Rotation::HalfTurn),
    ] {
        let e = refused(&|j| {
            let mut jig = LayoutPart::of("jig");
            change(&mut jig);
            j.layouts[0].parts.push(jig);
        });
        assert_eq!(
            e,
            JobError::OffSheet {
                layout: "sheet".into(),
                model: "jig".into()
            }
        );
    }
    // The same model laid by a sheet of another layout as well is two parts,
    // each its own.
    let mut j = sheet_job();
    let mut other = j.layouts[0].clone();
    other.name = "offcut".into();
    j.layouts.push(other);
    j.validate().unwrap();
    // Its sheet places it: a position would do nothing.
    let e = refused(&|j| part(j, 1).transform.position = [10.0, 0.0, 0.0]);
    assert_eq!(
        e,
        JobError::PlacedBySheet {
            model: "side".into(),
            position: [10.0, 0.0, 0.0],
            stock: "sheet".into()
        }
    );
    assert!(e.to_string().contains("does nothing"), "{e}");
    // Its own rotation and scale say which face is up, and stay its own.
    let mut j = sheet_job();
    part(&mut j, 1).transform.scale = [2.0; 3];
    j.validate().unwrap();
    // A part no sheet lays may stand anywhere.
    j.layouts[0].parts.push(LayoutPart {
        transform: Transform {
            position: [10.0, 0.0, 0.0],
            ..Transform::default()
        },
        ..LayoutPart::of("jig")
    });
    j.validate().unwrap();
}

/// `sheet_job` with picks on `side` and on `bracket`: a face and an edge
/// its operation has, a surface group's faces, and the work zero on `side`.
fn picked_job() -> Job {
    let mut j = sheet_job();
    let pick = |m: &str| FeatureRef {
        model: m.into(),
        index: 1,
        at: [0.0; 3],
    };
    let op = &mut j.setups[0].operations[0];
    // A strategy that takes surface groups, as a face does not.
    op.strategy = StrategySpec::Parallel { angle: 0.0 };
    op.selection.faces = vec![pick("side"), pick("bracket")];
    op.selection.edges = vec![pick("side")];
    op.surfaces.groups.push(SurfaceGroup {
        action: SurfaceAction::Avoid,
        radial: 1.0,
        axial: 0.0,
        faces: vec![pick("side"), pick("bracket")],
    });
    j.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "side".into(),
            snap: Snap::Vertex,
            index: 2,
            at: [1.0, 2.0, 3.0],
        },
        offset: [0.0; 3],
    };
    j.setups[0].models = vec!["bracket".into(), "side".into()];
    j.validate().unwrap();
    j
}

/// Left out of what a setup machines, a model is still a part of its layout,
/// and a pick on it still reads; taken out as `take_model_out` does, its
/// picks go with it, the others stay, the work zero goes back to the
/// design's own, and it runs. A pick on a model no layout of the setup holds
/// is refused.
#[test]
fn a_model_taken_out_of_a_setup_takes_its_picks_with_it() {
    let mut j = picked_job();
    j.setups[0].models.retain(|m| m != "side");
    j.check_setup(0).unwrap();
    if let Origin::Point { point, .. } = &mut j.setups[0].origin {
        point.model = "jig".into();
    }
    assert!(
        matches!(j.check_setup(0), Err(JobError::PickedFromOtherModel { .. })),
        "{:?}",
        j.check_setup(0)
    );

    let mut j = picked_job();
    assert!(j.setups[0].take_model_out("side"));
    let s = &j.setups[0];
    assert_eq!(s.models, ["bracket"]);
    assert_eq!(s.origin, Origin::default());
    let op = &s.operations[0];
    let models = |refs: &[FeatureRef]| refs.iter().map(|r| r.model.clone()).collect::<Vec<_>>();
    assert_eq!(models(&op.selection.faces), ["bracket"]);
    assert!(op.selection.edges.is_empty());
    let group = &op.surfaces.groups[0];
    assert_eq!(models(&group.faces), ["bracket"]);
    assert_eq!(group.action, SurfaceAction::Avoid, "the group kept");
    j.check_setup(0).unwrap();
    // Nothing of it left, nothing changes.
    assert!(!j.setups[0].take_model_out("side"));
}

/// A model removed from the job goes from every layout, stock and setup that
/// names it, its picks with it, and the job stays valid; a sheet no longer
/// lays it, nor its copies; a box placed against it is placed against the
/// rest.
#[test]
fn a_model_removed_leaves_nothing_naming_it() {
    let mut j = picked_job();
    part(&mut j, 1).copies = 3;
    j.layouts[0].parts.push(LayoutPart::of("jig"));
    j.layouts[0].stocks.push(StockDef {
        expressions: Default::default(),
        name: "box".into(),
        material: None,
        spec: StockSpec::AroundModels {
            models: vec!["side".into(), "jig".into()],
            margin: [2.0; 3],
            below: 0.0,
        },
    });
    let out = j.remove_model("side").unwrap();
    assert_eq!(out.setups, ["top"]);
    assert_eq!(out.layouts, ["sheet"]);
    assert!(j.model("side").is_none());
    assert!(j.layouts[0].models().eq(["bracket", "jig"]));
    assert_eq!(j.layouts[0].stocks[1].spec.models(), ["jig"]);
    assert!(j.model_users("side").is_empty());
    j.validate().unwrap();
    // A part alone: removed, and taken out of its stock.
    let out = j.remove_model("jig").unwrap();
    assert!(out.setups.is_empty());
    assert_eq!(out.layouts, ["sheet"]);
    assert!(j.layouts[0].stocks[1].spec.models().is_empty());
    assert!(j.remove_model("jig").is_none(), "not in the job");
}

/// A sheet removed lets go of its parts, which stand where their transforms
/// put them, one copy each; a layout with no stock left is refused.
#[test]
fn a_stock_removed_frees_its_parts() {
    let mut j = sheet_job();
    part(&mut j, 0).copies = 4;
    part(&mut j, 1).turns = Some(Rotation::None);
    part(&mut j, 0)
        .expressions
        .insert("copies".into(), "2 * 2".into());
    assert_eq!(
        j.remove_stock("sheet", "sheet").unwrap(),
        ["bracket", "side"]
    );
    let layout = &j.layouts[0];
    assert!(layout.stocks.is_empty());
    assert!(layout.parts.iter().all(|p| p.sheet.is_none()
        && p.copies == 1
        && p.turns.is_none()
        && p.expressions.is_empty()));
    assert!(matches!(j.check_setup(0), Err(JobError::NoStock(_))));
    assert!(j.remove_stock("sheet", "sheet").is_none());
    assert!(j.remove_stock("nowhere", "sheet").is_none());
}
